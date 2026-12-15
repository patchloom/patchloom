//! MCP (Model Context Protocol) server for patchloom.
//!
//! Exposes patchloom operations as structured MCP tools that AI agents
//! can call directly, eliminating the shell-command construction tax.
//!
//! Run with: `patchloom mcp-server`
//!
//! ## Module layout
//!
//! - [`validation`] - Resource limits and input validation helpers.
//! - [`registry`]   - Auto-generated tool registry (1:1 Operation mappings).
//! - [`surface`]    - Registry vs custom tool inventory (MCP surface honesty).
//! - [`handlers`]   - Hand-written `#[tool]` handlers (must be listed in `surface`).
//! - [`transport`]  - `ServerHandler` impl and server startup (stdio/HTTP).
//! - [`params`]     - Parameter structs for hand-written MCP tools.
//! - [`ast_tools`]  - AST MCP handler implementations (feature-gated).
//!
//! ## Surface policy
//!
//! **Registry is the default** for 1:1 write `Operation` tools. **Custom
//! handlers are the exception** and must be justified in
//! [`surface::custom_mcp_tools`]. Do not migrate multi-file search/replace,
//! batch tools, full plans, or AST analyze tools into the registry just to
//! shrink the custom count.

use rmcp::handler::server::router::tool::{ToolRoute, ToolRouter};
use rmcp::handler::server::tool::ToolCallContext;
use rmcp::model::{
    CallToolResult, ContentBlock, ErrorData as McpError, JsonObject, Tool, ToolAnnotations,
};
use std::path::PathBuf;
use std::sync::{Arc, RwLock};

use crate::cmd::mcp::registry::inject_write_preconditions;
use crate::containment::PathGuard;
use crate::exit;
use crate::plan::{Operation, Plan};

// ---------------------------------------------------------------------------
// Submodules
// ---------------------------------------------------------------------------

mod handlers;
#[cfg(feature = "mcp-http")]
mod http_auth;
mod list_files;
mod params;
mod registry;
mod surface;
mod transport;
mod validation;

#[cfg(feature = "ast")]
mod ast_tools;

// Re-export validation helpers for use by sibling modules (params, handlers, registry).
use validation::*;

// Re-export param types so tests can use them via `super::*`.
#[cfg(test)]
use params::*;

// Re-export transport entry points for use by cmd/mod.rs.
pub(crate) use transport::run_mcp_server;
#[cfg(feature = "mcp-http")]
pub(crate) use transport::{McpHttpListen, resolve_bearer_token, run_mcp_http_server};

use registry::{MCP_TOOL_REGISTRY, handle_simple_op, inject_strict_into_schema};

// ---------------------------------------------------------------------------
// Path containment (test-only helper)
// ---------------------------------------------------------------------------

/// Validate all paths in a list of operations.
/// Checks both syntactic containment and symlink resolution.
#[cfg(test)]
fn validate_operation_paths(
    operations: &[Operation],
    cwd: &std::path::Path,
) -> Result<(), McpError> {
    let guard = crate::containment::PathGuard::new(
        cwd.to_path_buf(),
        crate::containment::AbsolutePathPolicy::Reject,
    )
    .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
    for op in operations {
        for path in op.declared_paths() {
            guard
                .check_path(&path)
                .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        }
        // Note: PatchApply paths are now covered by declared_paths() which
        // parses the diff. The block below is retained as defense-in-depth.
        if let Operation::PatchApply { diff, .. } = op {
            if crate::ops::begin_patch::looks_like_begin_patch(diff)
                || crate::ops::search_replace::looks_like_search_replace(diff)
            {
                continue;
            }
            let patch_files = crate::ops::patch::parse_patch(diff).map_err(|e| {
                McpError::invalid_params(
                    format!("failed to parse diff for path validation: {e}"),
                    None,
                )
            })?;
            for pf in &patch_files {
                guard
                    .check_path(&pf.path)
                    .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Service
// ---------------------------------------------------------------------------

/// Tools that only read the workspace. Everything else takes the write lock.
const READ_ONLY_MCP_TOOLS: &[&str] = &[
    "read_file",
    "doc_get",
    "doc_query",
    "doc_diff",
    "search_files",
    "md_lint",
    "list_files",
    "git_status",
    "explain_plan",
    "tidy_check",
    "undo_list",
    "server_info",
    "operation_schema",
    "ast_list",
    "ast_read",
    "ast_validate",
    "ast_search",
    "ast_refs",
    "ast_deps",
    "ast_map",
    "ast_diff",
    "ast_impact",
];

fn io_annotations(read_only: bool) -> ToolAnnotations {
    let ann = ToolAnnotations::new()
        .read_only(read_only)
        .open_world(false);
    if read_only {
        ann
    } else {
        ann.destructive(true)
    }
}

fn stamp_io_annotations(router: &mut ToolRouter<PatchloomService>) {
    for route in router.map.values_mut() {
        let read_only = READ_ONLY_MCP_TOOLS.contains(&route.attr.name.as_ref());
        route.attr.annotations = Some(io_annotations(read_only));
    }
}

#[derive(Debug, Clone)]
pub struct PatchloomService {
    /// Shared across `blocking()` clones so each tool call does not copy
    /// the 58-entry `ToolRouter` HashMap (#2551).
    tool_router: Arc<ToolRouter<Self>>,
    /// Path guard: validates and canonicalizes paths relative to cwd.
    path_guard: crate::containment::PathGuard,
    /// Optional path for logging MCP tool calls as JSONL.
    /// Set via `--log <path>` or `PATCHLOOM_MCP_LOG` env var.
    call_log: Option<PathBuf>,
    /// Active tool inventory (`PATCHLOOM_MCP_SURFACE`).
    surface: surface::McpSurface,
    /// `[exclude] globs` from `.patchloom.toml` at the server root (#2540).
    /// Merged ahead of per-request `exclude_patterns` on walker tools.
    config_exclude: Vec<String>,
    /// Serializes tool bodies that read or write the workspace (#2610).
    /// Write tools take this exclusively. Read tools take it shared.
    /// `clone()` shares this `Arc`. HTTP sessions share it only when the
    /// listener passes the same `Arc` into each session (`new_sharing_gate`).
    io_gate: Arc<RwLock<()>>,
}

impl PatchloomService {
    /// Build a service using `PATCHLOOM_MCP_SURFACE` from the environment.
    ///
    /// Unset or `full` registers the full inventory. `core` registers only
    /// [`surface::CORE_MCP_TOOL_NAMES`] (see `docs/plans/mcp-surface-tiers.md`).
    pub fn new(cwd: PathBuf, log_flag: Option<String>) -> anyhow::Result<Self> {
        let surface = surface::McpSurface::from_env().map_err(|e| {
            anyhow::Error::new(crate::exit::InvalidInputError { msg: e.to_string() })
        })?;
        Self::new_with_surface(cwd, log_flag, surface)
    }

    /// Like [`new`](Self::new), but every service built with this `io_gate`
    /// shares one write lock. The HTTP listener uses one gate for every session.
    pub(crate) fn new_sharing_gate(
        cwd: PathBuf,
        log_flag: Option<String>,
        io_gate: Arc<RwLock<()>>,
    ) -> anyhow::Result<Self> {
        let surface = surface::McpSurface::from_env().map_err(|e| {
            anyhow::Error::new(crate::exit::InvalidInputError { msg: e.to_string() })
        })?;
        Self::build(cwd, log_flag, surface, io_gate)
    }

    /// Build a service with an explicit surface (tests and hosts that inject config).
    pub(crate) fn new_with_surface(
        cwd: PathBuf,
        log_flag: Option<String>,
        surface: surface::McpSurface,
    ) -> anyhow::Result<Self> {
        Self::build(cwd, log_flag, surface, Arc::new(RwLock::new(())))
    }

    fn build(
        cwd: PathBuf,
        log_flag: Option<String>,
        surface: surface::McpSurface,
        io_gate: Arc<RwLock<()>>,
    ) -> anyhow::Result<Self> {
        // Allow absolute paths inside the workspace: agents often copy
        // server_info.cwd + relative into an absolute path. Outside workspace
        // still fails closed via PathGuard resolution.
        let path_guard = crate::containment::PathGuard::new(
            cwd.clone(),
            crate::containment::AbsolutePathPolicy::AllowIfContained,
        )
        .map_err(|e| {
            anyhow::Error::new(crate::exit::InvalidInputError {
                msg: format!("failed to initialize path guard: {e}"),
            })
        })?;
        let config_exclude = match crate::config::find_and_load_strict(&cwd)? {
            Some((config, _)) => config.exclude.globs,
            None => Vec::new(),
        };
        // --log flag takes precedence over PATCHLOOM_MCP_LOG env var.
        let call_log = log_flag
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("PATCHLOOM_MCP_LOG").map(PathBuf::from));
        let mut tool_router = handlers::new_tool_router();

        // Register auto-generated tools from the registry. Each tool derives
        // its input schema from the corresponding Operation variant and uses
        // the generic `handle_simple_op` dispatcher.
        for meta in MCP_TOOL_REGISTRY {
            if !surface.allows(meta.tool_name) {
                continue;
            }
            let mut schema = crate::schema::operation_variant_schema(meta.op_name)?;
            if meta.has_strict {
                schema = inject_strict_into_schema(schema);
            }
            if meta.tool_name != "read_file" {
                inject_write_preconditions(&mut schema);
            }
            // Collect the set of allowed field names from the schema properties
            // so handle_simple_op can reject unknown fields (deny_unknown_fields).
            let allowed_fields: Arc<std::collections::HashSet<String>> = Arc::new(
                schema
                    .get("properties")
                    .and_then(|p| p.as_object())
                    .map(|props| props.keys().cloned().collect())
                    .unwrap_or_default(),
            );

            let input_schema: JsonObject = serde_json::from_value(schema).map_err(|e| {
                anyhow::anyhow!("operation_variant_schema must produce a valid JSON object: {e}")
            })?;

            let write = meta.tool_name != "read_file";
            tool_router.add_route(ToolRoute::new_dyn(
                Tool::new(
                    meta.tool_name,
                    meta.interned_description(),
                    Arc::new(input_schema),
                ),
                move |ctx: ToolCallContext<'_, PatchloomService>| {
                    let fields = Arc::clone(&allowed_fields);
                    let svc = ctx.service.clone();
                    let args = ctx.arguments.unwrap_or_default();
                    Box::pin(async move {
                        // Dyn routes must return CallToolResponse (rmcp 3.x MRTR).
                        // Individual handlers still produce CallToolResult; map via From.
                        let run = move |svc: &PatchloomService| {
                            let args_value = serde_json::Value::Object(args);
                            handle_simple_op(svc, meta, args_value, &fields)
                        };
                        let result = if write {
                            svc.blocking(run).await
                        } else {
                            svc.blocking_read(run).await
                        };
                        result.map(Into::into)
                    })
                },
            ));
        }

        // Hand-written tools are always built by #[tool_router]; drop any that
        // are outside the active surface (core pack excludes most custom tools).
        if surface != surface::McpSurface::Full {
            let to_remove: Vec<String> = tool_router
                .list_all()
                .into_iter()
                .map(|t| t.name.to_string())
                .filter(|name| !surface.allows(name))
                .collect();
            for name in to_remove {
                tool_router.remove_route(&name);
            }
        }
        stamp_io_annotations(&mut tool_router);

        Ok(Self {
            tool_router: Arc::new(tool_router),
            path_guard,
            call_log,
            surface,
            config_exclude,
            io_gate,
        })
    }

    /// Config `[exclude] globs` first, then the request `exclude_patterns`.
    fn walker_excludes(&self, request: Vec<String>) -> Vec<String> {
        let mut merged = self.config_exclude.clone();
        merged.extend(request);
        merged
    }

    /// Active MCP tool surface (`full` or `core`).
    #[must_use]
    pub(crate) fn surface(&self) -> surface::McpSurface {
        self.surface
    }

    /// Validate a path for both syntactic containment and symlink resolution.
    /// Combines the two checks that must always be called together.
    fn check_path(&self, path: &str) -> Result<(), McpError> {
        self.path_guard
            .check_path(path)
            .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        Ok(())
    }

    /// Entry-mode path check (delete / path-only rename): do not follow the
    /// final path component (#2115).
    fn check_path_entry(&self, path: &str) -> Result<(), McpError> {
        self.path_guard
            .check_path_entry(path)
            .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        Ok(())
    }

    /// The workspace root directory (non-canonicalized).
    fn cwd(&self) -> &std::path::Path {
        self.path_guard.root()
    }

    /// True when `clone()` shares the same `ToolRouter` allocation (#2551).
    #[cfg(test)]
    pub(crate) fn shares_tool_router_with(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.tool_router, &other.tool_router)
    }

    /// True when both services take the same write lock (#2610).
    #[cfg(test)]
    pub(crate) fn shares_io_gate_with(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.io_gate, &other.io_gate)
    }

    /// Run a synchronous closure on the blocking thread pool.
    ///
    /// All MCP handlers perform synchronous file I/O. Wrapping them in
    /// `spawn_blocking` prevents blocking the tokio async runtime, which
    /// matters for HTTP transport where concurrent requests would otherwise
    /// serialize on a single async task.
    ///
    /// Note: the `JoinError` arm below is **not** panic recovery. Release
    /// builds set `panic = "abort"` (`Cargo.toml`), so a panicking handler
    /// takes the whole server process down before it can become a `JoinError`.
    /// Keeping `abort` is deliberate — the fix for a panicking tool is to fix
    /// the panic, not to survive it (#2379). The arm remains because the
    /// signature requires it and it is reachable under `cargo test`, which
    /// builds with the unwinding dev profile.
    async fn blocking<F, R>(&self, f: F) -> Result<R, McpError>
    where
        F: FnOnce(&PatchloomService) -> Result<R, McpError> + Send + 'static,
        R: Send + 'static,
    {
        self.blocking_locked(true, f).await
    }

    /// Shared lock: read tools may overlap. They still wait for an in-flight write.
    async fn blocking_read<F, R>(&self, f: F) -> Result<R, McpError>
    where
        F: FnOnce(&PatchloomService) -> Result<R, McpError> + Send + 'static,
        R: Send + 'static,
    {
        self.blocking_locked(false, f).await
    }

    async fn blocking_locked<F, R>(&self, write: bool, f: F) -> Result<R, McpError>
    where
        F: FnOnce(&PatchloomService) -> Result<R, McpError> + Send + 'static,
        R: Send + 'static,
    {
        let svc = self.clone();
        let gate = Arc::clone(&self.io_gate);
        tokio::task::spawn_blocking(move || {
            // A failed plan parse returns before TxOutput is built, so a
            // previous tool's unknown-key warning can still sit on this
            // worker. Drop it before the handler records a new one.
            let _ = crate::plan::take_unknown_plan_key_warnings();
            // Hold the guard until the handler returns. The two `Option`s
            // exist because read and write guards are different types.
            let _write_guard;
            let _read_guard;
            if write {
                _write_guard = Some(gate.write().unwrap_or_else(|err| err.into_inner()));
                _read_guard = None;
            } else {
                _write_guard = None;
                _read_guard = Some(gate.read().unwrap_or_else(|err| err.into_inner()));
            }
            let result = f(&svc);
            drop(_write_guard);
            drop(_read_guard);
            result
        })
        .await
        .map_err(|e| McpError::internal_error(format!("task join error: {e}"), None))?
    }

    /// Write a JSONL log entry for a tool call if logging is enabled.
    async fn log_tool_call(
        &self,
        tool: &str,
        duration_ms: u64,
        result: &Result<rmcp::model::CallToolResponse, McpError>,
    ) {
        let Some(ref log_path) = self.call_log else {
            return;
        };
        let (ok, error) = match result {
            Ok(rmcp::model::CallToolResponse::Complete(r)) => (!r.is_error.unwrap_or(false), None),
            // MRTR / tasks intermediate results (and future non-exhaustive variants)
            // are not protocol failures for call-log purposes.
            Ok(_) => (true, None),
            Err(e) => (false, Some(format!("{e}"))),
        };
        let ts = {
            let d = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default();
            d.as_millis()
        };
        let mut entry = serde_json::json!({
            "ts": ts,
            "tool": tool,
            "duration_ms": duration_ms,
            "ok": ok,
        });
        if let Some(err_msg) = error {
            entry["error"] = serde_json::Value::String(err_msg);
        }
        let log_path = log_path.clone();
        let line = entry.to_string();
        let _ = tokio::task::spawn_blocking(move || {
            if let Ok(mut f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(log_path)
            {
                use std::io::Write;
                let _ = writeln!(f, "{line}");
            }
        })
        .await;
    }

    /// Helper to execute one or more operations as a plan.
    /// Reduces repetitive boilerplate across single-op and batch MCP tools.
    fn run_ops(
        &self,
        ops: Vec<Operation>,
        strict: Option<bool>,
    ) -> Result<CallToolResult, McpError> {
        self.run_ops_ex(ops, strict, false, None)
    }

    fn run_ops_ex(
        &self,
        ops: Vec<Operation>,
        strict: Option<bool>,
        agent_preset: bool,
        expected_sha256: Option<std::collections::BTreeMap<String, String>>,
    ) -> Result<CallToolResult, McpError> {
        let mut plan = make_plan_strict(ops, strict);
        plan.agent_preset = agent_preset;
        plan.expected_sha256 = expected_sha256;
        execute_plan_validated(plan, self.cwd(), Some(&self.path_guard))
    }

    /// Helper for single-op case to reduce vec! boilerplate in handlers.
    fn run_one_op(&self, op: Operation, strict: Option<bool>) -> Result<CallToolResult, McpError> {
        self.run_ops(vec![op], strict)
    }

    /// Validate paths for a single operation (including embedded paths for PatchApply).
    fn validate_op_paths(&self, op: &Operation) -> Result<(), McpError> {
        if let Operation::PatchApply { diff, .. } = op
            && crate::ops::begin_patch::looks_like_begin_patch(diff)
        {
            let ops = crate::ops::begin_patch::parse_begin_patch(diff).map_err(|e| {
                McpError::invalid_params(
                    format!("failed to parse diff for path validation: {e}"),
                    None,
                )
            })?;
            for (path, entry) in crate::ops::begin_patch::begin_patch_containment_checks(&ops) {
                if entry {
                    self.check_path_entry(&path)?;
                } else {
                    self.check_path(&path)?;
                }
            }
            return Ok(());
        }
        if let Operation::PatchApply { diff, .. } = op
            && crate::ops::search_replace::looks_like_search_replace(diff)
        {
            let paths =
                crate::ops::search_replace::search_replace_declared_paths(diff).map_err(|e| {
                    McpError::invalid_params(
                        format!("failed to parse diff for path validation: {e}"),
                        None,
                    )
                })?;
            for path in paths {
                self.check_path(&path)?;
            }
            return Ok(());
        }
        let entry = op.uses_entry_containment();
        for declared in op.declared_paths() {
            if entry {
                self.check_path_entry(&declared)?;
            } else {
                self.check_path(&declared)?;
            }
        }
        if let Operation::PatchApply { diff, .. } = op {
            let patch_files = crate::ops::patch::parse_patch(diff).map_err(|e| {
                McpError::invalid_params(
                    format!("failed to parse diff for path validation: {e}"),
                    None,
                )
            })?;
            for pf in &patch_files {
                // Git rename and empty-hunk delete are path-only; content
                // hunks and leftover hunked-delete rewrites follow.
                if pf.uses_entry_containment() {
                    self.check_path_entry(&pf.path)?;
                    if let Some(from) = &pf.rename_from {
                        self.check_path_entry(from)?;
                    }
                } else {
                    self.check_path(&pf.path)?;
                }
            }
        }
        Ok(())
    }
}

/// Execute a plan whose paths have already been validated by the caller.
///
/// Each individual MCP tool validates paths via `check_path` before calling
/// this function, so this wrapper does not repeat that pre-validation.
/// The `guard` is still passed through so `execute_plan_direct` can enforce
/// containment checks during actual writes.
fn execute_plan_validated(
    plan: Plan,
    cwd: &std::path::Path,
    guard: Option<&PathGuard>,
) -> Result<CallToolResult, McpError> {
    validate_plan_ops_size_limits(&plan.operations)?;
    let (code, json) = crate::cmd::tx::execute_plan_direct(plan, cwd, guard)
        .map_err(|e| McpError::internal_error(format!("plan execution failed: {e}"), None))?;
    let json = relativize_workspace_paths_in_json(&json, cwd);

    exit_code_to_result(code, &json, "Operation completed successfully.")
}

/// The tx engine reports the canonical absolute path. MCP callers passed a
/// workspace-relative path, and on macOS `/tmp` canonicalizes to `/private/tmp`.
/// Strip that workspace prefix from string fields so the error names the path
/// the caller sent.
fn relativize_workspace_paths_in_json(json: &str, cwd: &std::path::Path) -> String {
    let Ok(mut value) = serde_json::from_str::<serde_json::Value>(json) else {
        return json.to_string();
    };
    let mut prefixes = vec![cwd.display().to_string()];
    if let Ok(canon) = cwd.canonicalize() {
        let canon = canon.display().to_string();
        if canon != prefixes[0] {
            prefixes.push(canon);
        }
    }
    rewrite_workspace_prefixes(&mut value, &prefixes);
    serde_json::to_string(&value).unwrap_or_else(|_| json.to_string())
}

fn rewrite_workspace_prefixes(value: &mut serde_json::Value, prefixes: &[String]) {
    match value {
        serde_json::Value::String(text) => {
            for prefix in prefixes {
                let with_slash = format!("{prefix}/");
                let with_backslash = format!("{prefix}\\");
                if text.contains(&with_slash) || text.contains(&with_backslash) {
                    *text = text.replace(&with_slash, "").replace(&with_backslash, "");
                }
            }
        }
        serde_json::Value::Array(items) => {
            for item in items {
                rewrite_workspace_prefixes(item, prefixes);
            }
        }
        serde_json::Value::Object(map) => {
            for item in map.values_mut() {
                rewrite_workspace_prefixes(item, prefixes);
            }
        }
        _ => {}
    }
}

/// Return a successful result with a "no results" message.
///
/// Use for valid queries that produce no matches (e.g. `ast_refs` finding no
/// references, `search_files` with no hits). These are correct answers, not
/// errors. Returning `isError: false` prevents LLM agents from entering
/// unnecessary recovery mode. See #1270.
/// Re-serialize a JSON payload without indentation. Non-JSON text is unchanged.
fn compact_json_text(text: &str) -> String {
    match serde_json::from_str::<serde_json::Value>(text) {
        Ok(value) => serde_json::to_string(&value).unwrap_or_else(|_| text.to_string()),
        Err(_) => text.to_string(),
    }
}

fn no_results(msg: &str) -> Result<CallToolResult, McpError> {
    Ok(CallToolResult::success(vec![ContentBlock::text(msg)]))
}

/// Convert an exit code + output string into a `CallToolResult`.
///
/// When `output` is non-empty it is used as-is. Otherwise `fallback` is used
/// for both success and error results so callers can provide a descriptive
/// message regardless of exit code. If both are empty and the code indicates
/// failure, a generic "Operation failed with exit code N." message is returned.
fn exit_code_to_result(code: u8, output: &str, fallback: &str) -> Result<CallToolResult, McpError> {
    let msg = if output.trim().is_empty() {
        if fallback.is_empty() && code != exit::SUCCESS {
            format!("Operation failed with exit code {code}.")
        } else {
            fallback.to_string()
        }
    } else {
        compact_json_text(output.trim())
    };
    if code == exit::SUCCESS {
        Ok(CallToolResult::success(vec![ContentBlock::text(msg)]))
    } else {
        Ok(CallToolResult::error(vec![ContentBlock::text(msg)]))
    }
}

/// Execute a read-only doc operation directly (no subprocess).
fn doc_readonly(action: &crate::cmd::doc::DocAction) -> Result<CallToolResult, McpError> {
    let (output, code) =
        match crate::cmd::doc::execute_with_mode(action, crate::cmd::doc::OutputMode::Json) {
            Ok(v) => v,
            // Typed agent errors (type_error on multi-doc bare key, not_found,
            // …) must be tool errors with error_kind, not protocol
            // internal_error (CLI --json parity).
            Err(e) => {
                if crate::exit::classify_typed_error(&e).is_some() {
                    let (payload, _code) = crate::exit::structured_error_payload(&e);
                    let text = serde_json::to_string(&payload).unwrap_or_else(|_| e.to_string());
                    return Ok(CallToolResult::error(vec![ContentBlock::text(text)]));
                }
                return Err(McpError::internal_error(format!("{e}"), None));
            }
        };
    // CHANGES_DETECTED (2) is a valid success for doc diff (differences found).
    // After #1843, doc has always exits 0 for true/false, so do not promote
    // NO_MATCHES (real get/keys/len misses) to success.
    let effective = if code == exit::CHANGES_DETECTED {
        exit::SUCCESS
    } else {
        code
    };
    // CLI --json uses an ok/value envelope (#1838). MCP tools keep returning
    // the bare value so existing agent prompts and tests stay stable.
    let text = if effective == exit::SUCCESS {
        peel_doc_query_success_value(&output)
    } else {
        output
    };
    exit_code_to_result(effective, &text, "No results.")
}

/// If `output` is a successful CLI doc-query envelope, return pretty `value`.
/// Otherwise return the original string (errors, doc diff, already-bare).
fn peel_doc_query_success_value(output: &str) -> String {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(output) else {
        return output.to_string();
    };
    if v.get("ok").and_then(|o| o.as_bool()) != Some(true) {
        return output.to_string();
    }
    let Some(value) = v.get("value") else {
        return output.to_string();
    };
    match serde_json::to_string(value) {
        Ok(s) => s,
        Err(_) => output.to_string(),
    }
}

fn make_plan_strict(operations: Vec<Operation>, strict: Option<bool>) -> Plan {
    Plan {
        version: crate::plan::SCHEMA_VERSION,
        cwd: None,
        write_policy: None,
        strict,
        operations,
        format: None,
        validate: None,
        verify: None,
        for_each: None,
        agent_preset: false,
        expected_sha256: None,
    }
}

#[cfg(test)]
mod tests;
