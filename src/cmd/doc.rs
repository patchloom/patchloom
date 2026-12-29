// size-waiver: CLI doc query/write surface plus include-walk dest resolve #2533
use crate::cli::global::GlobalFlags;
use crate::exit;
use crate::ops::doc::{diff_values, flatten_value, parse_value};
use crate::plan::Operation;
use clap::Args;
use serde::Serialize;

#[derive(Debug, Args)]
#[command(after_help = "\
EXAMPLES:
  patchloom doc get package.json version
  patchloom doc set config.yaml database.port 5433 --apply
  patchloom doc set d.json a 2 --if-exists --apply
  patchloom doc keys config.toml
  patchloom doc merge config.json --value '{\"debug\": true}' --apply")]
pub struct DocArgs {
    #[command(subcommand)]
    pub action: DocAction,
    // ref:doc-mode:as
    /// Override format detection (`json`, `jsonc`, `yaml`, `toml`, `env`, `ini`, `properties`).
    /// Distinct from write `--format`, which runs a post-write formatter.
    #[arg(long = "as", global = true, value_name = "FORMAT")]
    pub as_format: Option<String>,
    #[command(flatten)]
    pub write: crate::cli::global::WriteFlags,
}

#[derive(Debug, Clone, clap::Subcommand)]
pub enum DocAction {
    /// Read a value at a selector path.
    Get {
        /// File path (JSON, YAML, or TOML).
        file: String,
        /// Selector path (e.g. `server.port`, `items[0].name`).
        selector: String,
    },
    /// Check whether a selector path exists.
    Has {
        /// File path (JSON, YAML, or TOML).
        file: String,
        /// Selector path (e.g. `server.port`, `items[0].name`).
        selector: String,
    },
    /// List object keys at a path.
    Keys {
        /// File path (JSON, YAML, or TOML).
        file: String,
        /// Selector path for one object (e.g. `database`, `items[0]`).
        /// Defaults to `.` (document root) when omitted.
        #[arg(default_value = ".")]
        selector: String,
    },
    /// Count items in an array or object.
    Len {
        /// File path (JSON, YAML, or TOML).
        file: String,
        /// Selector path for one object or array (e.g. `database`, `items`).
        /// Defaults to `.` (document root) when omitted.
        #[arg(default_value = ".")]
        selector: String,
    },
    /// Set or create a value at a selector path.
    Set {
        /// File path (JSON, YAML, or TOML).
        file: String,
        /// Selector path (e.g. `server.port`, `items[0].name`).
        /// Use `.` to replace the whole document (same root as `doc keys FILE .`).
        /// Single concrete path only (keys and indexes). Not for
        /// predicates or wildcards (`items[name=foo].v`, `items[*].v`);
        /// use `doc update` for multi-match writes.
        selector: String,
        /// Value (JSON literal or bare string).
        /// Omit dest and this trailing value when `--glob` / `--files-from`
        /// supplies files (`doc set --glob '**/package.json' version 2.0.0`).
        value: Option<String>,
        // ref:doc-mode:if-exists
        /// Soft-skip when the file is missing or the selector is not present
        /// (do not create the key). Same as plan/MCP/batch `if_exists`.
        #[arg(long)]
        if_exists: bool,
    },
    /// Remove a value at a selector path.
    Delete {
        /// File path (JSON, YAML, or TOML).
        file: String,
        /// Selector path (e.g. `server.port`, `items[0].name`).
        selector: String,
    },
    /// Delete array items matching a predicate.
    DeleteWhere {
        /// File path (JSON, YAML, or TOML).
        file: String,
        /// Selector path (e.g. `server.port`, `items[0].name`).
        selector: String,
        // ref:doc-mode:predicate
        /// Predicate in key=value format. For object arrays use a field
        /// (e.g. `name=react`). For scalar arrays match the element with
        /// `.=a`, `_=a`, or `value=a` (the last is accepted as an agent prior).
        #[arg(long)]
        predicate: String,
    },
    /// Merge a partial object from stdin or argument.
    Merge {
        /// File path (JSON, YAML, or TOML).
        file: String,
        /// Selector path for the merge target (e.g. `0` for multi-document YAML).
        /// When omitted, merges into the document root.
        #[arg(long)]
        selector: Option<String>,
        // ref:doc-mode:stdin
        /// Read the merge overlay as JSON from stdin (mutually exclusive with `--value`).
        #[arg(long)]
        stdin: bool,
        /// Merge overlay as a JSON object literal (e.g. `{"debug":true}`). Mutually exclusive with `--stdin`.
        #[arg(long)]
        value: Option<String>,
    },
    /// Append to an array.
    Append {
        /// File path (JSON, YAML, or TOML).
        file: String,
        /// Selector path to an array (e.g. items, dependencies).
        selector: String,
        /// Value to append (JSON literal or bare string).
        value: Option<String>,
    },
    /// Prepend to an array.
    Prepend {
        /// File path (JSON, YAML, or TOML).
        file: String,
        /// Selector path to an array (e.g. items, dependencies).
        selector: String,
        /// Value to prepend (JSON literal or bare string).
        value: Option<String>,
    },
    /// Filter array items by predicate.
    Select {
        /// File path (JSON, YAML, or TOML).
        file: String,
        /// Selector path with a predicate (e.g. items[name=foo]).
        selector: String,
    },
    /// Update all matching nodes.
    Update {
        /// File path (JSON, YAML, or TOML).
        file: String,
        /// Selector path. Supports wildcards and selector predicates
        /// (e.g. `server.port`, `items[*].enabled`, `items[name=foo].v`).
        /// Filters live in the selector string; there is no separate --where flag
        /// (unlike `doc delete-where --predicate`).
        selector: String,
        /// New value (JSON literal or bare string).
        value: Option<String>,
    },
    /// Move or rename a selector path.
    Move {
        /// File path (JSON, YAML, or TOML).
        file: String,
        /// Source selector path.
        from: String,
        /// Destination selector path.
        to: String,
    },
    /// Ensure a value exists (idempotent set).
    Ensure {
        /// File path (JSON, YAML, or TOML).
        file: String,
        /// Selector path (e.g. `server.port`, `items[0].name`).
        /// Single concrete path only (same rule as `doc set`). For
        /// predicates or wildcards use `doc update`.
        selector: String,
        /// Value to set if missing (JSON literal or bare string).
        value: Option<String>,
    },
    /// List all leaf selector paths and their values.
    Flatten {
        /// File path (JSON, YAML, or TOML).
        file: String,
    },
    /// Compare two structured files and show differences.
    Diff {
        /// First file to compare.
        file_a: String,
        /// Second file to compare.
        file_b: String,
    },
}

impl DocAction {
    /// Whether this action mutates a file (vs read-only query).
    fn is_write(&self) -> bool {
        matches!(
            self,
            DocAction::Set { .. }
                | DocAction::Delete { .. }
                | DocAction::DeleteWhere { .. }
                | DocAction::Merge { .. }
                | DocAction::Append { .. }
                | DocAction::Prepend { .. }
                | DocAction::Update { .. }
                | DocAction::Move { .. }
                | DocAction::Ensure { .. }
        )
    }

    /// The primary file path for this action, if any.
    fn file_path(&self) -> Option<&str> {
        // All single-file variants share a `file` field; only `Diff` uses two files.
        macro_rules! single_file {
            ($($Variant:ident),+ $(,)?) => {
                match self {
                    $(DocAction::$Variant { file, .. } => Some(file.as_str()),)+
                    DocAction::Diff { .. } => None,
                }
            };
        }
        single_file!(
            Get,
            Has,
            Keys,
            Len,
            Set,
            Delete,
            DeleteWhere,
            Merge,
            Append,
            Prepend,
            Select,
            Update,
            Move,
            Ensure,
            Flatten
        )
    }

    /// Resolve all file paths against `cwd` so the command does not depend
    /// on the process-global current directory.
    ///
    /// Spellings with `..` are opened at the resolved entry. A directory
    /// symlink is followed before `..` is collapsed, and the final name
    /// is not followed.
    fn resolve_files(&mut self, cwd: &std::path::Path) -> anyhow::Result<()> {
        fn resolve_one(cwd: &std::path::Path, file: &str) -> anyhow::Result<String> {
            let joined = cwd.join(file);
            let resolved = crate::containment::path_for_io_entry(&joined)
                .map_err(|err| anyhow::anyhow!("failed to resolve path {file}: {err}"))?;
            Ok(resolved.to_string_lossy().into_owned())
        }
        macro_rules! resolve_single {
            ($($Variant:ident),+ $(,)?) => {
                match self {
                    $(DocAction::$Variant { file, .. } => {
                        *file = resolve_one(cwd, file)?;
                    })+
                    DocAction::Diff { file_a, file_b } => {
                        *file_a = resolve_one(cwd, file_a)?;
                        *file_b = resolve_one(cwd, file_b)?;
                    }
                }
            };
        }
        resolve_single!(
            Get,
            Has,
            Keys,
            Len,
            Set,
            Delete,
            DeleteWhere,
            Merge,
            Append,
            Prepend,
            Select,
            Update,
            Move,
            Ensure,
            Flatten
        );
        Ok(())
    }
}

fn load_file(io: &str, display: &str) -> anyhow::Result<serde_json::Value> {
    crate::ops::doc::load_for_query_display(std::path::Path::new(io), display)
}

// ---------------------------------------------------------------------------
// Write-mode output & operation builder
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize)]
struct DocWriteOutput {
    ok: bool,
    path: String,
    /// Whether the staged mutation would (or did) change the file.
    /// Always present so agents can distinguish idempotent no-ops from real
    /// writes when exit code is 0 (e.g. delete / delete-where with zero matches).
    changed: bool,
    /// For `doc delete` / `doc delete-where`: how many values or array items
    /// were removed (`0` on idempotent no-match). Omitted for other write ops.
    #[serde(skip_serializing_if = "Option::is_none")]
    removed: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    diff: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    applied: Option<bool>,
    /// Backup session id after a successful apply (#1802).
    #[serde(skip_serializing_if = "Option::is_none")]
    backup_session: Option<String>,
    /// YAML presentation style shifted (e.g. indented block sequence collapsed)
    /// even when values are correct (#2070). Omitted when false.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    style_changed: bool,
}

fn require_doc_value(value: &Option<String>) -> anyhow::Result<&str> {
    value.as_deref().ok_or_else(|| {
        crate::exit::InvalidInputError {
            msg: "value is required (or pass --glob / --files-from and omit dest)".into(),
        }
        .into()
    })
}

fn set_doc_action_file(action: &mut DocAction, path: String) {
    match action {
        DocAction::Set { file, .. }
        | DocAction::Delete { file, .. }
        | DocAction::DeleteWhere { file, .. }
        | DocAction::Merge { file, .. }
        | DocAction::Append { file, .. }
        | DocAction::Prepend { file, .. }
        | DocAction::Update { file, .. }
        | DocAction::Move { file, .. }
        | DocAction::Ensure { file, .. } => *file = path,
        _ => {}
    }
}

fn set_doc_op_path(op: &mut Operation, path: String) {
    match op {
        Operation::DocSet { path: p, .. }
        | Operation::DocDelete { path: p, .. }
        | Operation::DocDeleteWhere { path: p, .. }
        | Operation::DocMerge { path: p, .. }
        | Operation::DocAppend { path: p, .. }
        | Operation::DocPrepend { path: p, .. }
        | Operation::DocUpdate { path: p, .. }
        | Operation::DocMove { path: p, .. }
        | Operation::DocEnsure { path: p, .. } => *p = path,
        _ => {}
    }
}

fn resolve_doc_write_paths(
    action: &mut DocAction,
    global: &GlobalFlags,
) -> anyhow::Result<Vec<String>> {
    let cwd = global.resolve_cwd()?;
    let walk = crate::cmd::write_targets::write_walk_requested(global);
    let explicit = match action {
        DocAction::Set {
            file,
            selector,
            value,
            ..
        }
        | DocAction::Append {
            file,
            selector,
            value,
            ..
        }
        | DocAction::Prepend {
            file,
            selector,
            value,
            ..
        }
        | DocAction::Update {
            file,
            selector,
            value,
            ..
        }
        | DocAction::Ensure {
            file,
            selector,
            value,
            ..
        } => {
            let (explicit, sel, val) = crate::cmd::write_targets::shift_doc_set_args(
                walk,
                file.clone(),
                selector.clone(),
                value.clone(),
            )?;
            *file = explicit.first().cloned().unwrap_or_default();
            *selector = sel;
            *value = Some(val);
            explicit
        }
        DocAction::Delete { file, .. }
        | DocAction::DeleteWhere { file, .. }
        | DocAction::Merge { file, .. }
        | DocAction::Move { file, .. } => vec![file.clone()],
        _ => Vec::new(),
    };
    crate::cmd::write_targets::resolve_write_targets(
        global,
        &cwd,
        &explicit,
        crate::cmd::write_targets::TargetKind::StructuredDoc,
    )
}

/// Convert a write [`DocAction`] into the corresponding [`Operation`] variant.
fn action_to_operation(action: &DocAction) -> anyhow::Result<Operation> {
    match action {
        DocAction::Set {
            file,
            selector,
            value,
            if_exists,
        } => {
            crate::verbose!(
                "doc: set file={}, selector={:?}, value={:?}, if_exists={}",
                file,
                selector,
                value,
                if_exists
            );
            Ok(Operation::DocSet {
                path: file.clone(),
                selector: selector.clone(),
                value: parse_value(require_doc_value(value)?),
                if_exists: *if_exists,
            })
        }
        DocAction::Delete { file, selector } => {
            crate::verbose!("doc: delete file={}, selector={:?}", file, selector);
            Ok(Operation::DocDelete {
                path: file.clone(),
                selector: selector.clone(),
            })
        }
        DocAction::DeleteWhere {
            file,
            selector,
            predicate,
        } => {
            crate::verbose!(
                "doc: delete-where file={}, selector={:?}, predicate={:?}",
                file,
                selector,
                predicate
            );
            Ok(Operation::DocDeleteWhere {
                path: file.clone(),
                selector: selector.clone(),
                predicate: predicate.clone(),
            })
        }
        DocAction::Merge {
            file,
            selector,
            stdin,
            value,
        } => {
            crate::verbose!(
                "doc: merge file={}, selector={:?}, stdin={}",
                file,
                selector,
                stdin
            );
            if *stdin && value.is_some() {
                // Surface as plain anyhow; run() maps merge validation via
                // emit_error_json_kind before staging when possible.
                return Err(anyhow::Error::new(crate::exit::InvalidInputError {
                    msg: "merge: --stdin and --value are mutually exclusive".into(),
                }));
            }
            let merge_str = if *stdin {
                std::io::read_to_string(std::io::stdin())?
            } else if let Some(v) = value {
                v.clone()
            } else {
                return Err(anyhow::Error::new(crate::exit::InvalidInputError {
                    msg: "merge requires --stdin or --value".into(),
                }));
            };
            Ok(Operation::DocMerge {
                path: file.clone(),
                selector: selector.clone(),
                value: parse_value(&merge_str),
            })
        }
        DocAction::Append {
            file,
            selector,
            value,
        } => {
            crate::verbose!(
                "doc: append file={}, selector={:?}, value={:?}",
                file,
                selector,
                value
            );
            Ok(Operation::DocAppend {
                path: file.clone(),
                selector: selector.clone(),
                value: parse_value(require_doc_value(value)?),
            })
        }
        DocAction::Prepend {
            file,
            selector,
            value,
        } => {
            crate::verbose!(
                "doc: prepend file={}, selector={:?}, value={:?}",
                file,
                selector,
                value
            );
            Ok(Operation::DocPrepend {
                path: file.clone(),
                selector: selector.clone(),
                value: parse_value(require_doc_value(value)?),
            })
        }
        DocAction::Update {
            file,
            selector,
            value,
        } => {
            crate::verbose!(
                "doc: update file={}, selector={:?}, value={:?}",
                file,
                selector,
                value
            );
            Ok(Operation::DocUpdate {
                path: file.clone(),
                selector: selector.clone(),
                value: parse_value(require_doc_value(value)?),
            })
        }
        DocAction::Move { file, from, to } => {
            crate::verbose!("doc: move file={}, from={:?}, to={:?}", file, from, to);
            Ok(Operation::DocMove {
                path: file.clone(),
                from: from.clone(),
                to: to.clone(),
            })
        }
        DocAction::Ensure {
            file,
            selector,
            value,
        } => {
            crate::verbose!(
                "doc: ensure file={}, selector={:?}, value={:?}",
                file,
                selector,
                value
            );
            Ok(Operation::DocEnsure {
                path: file.clone(),
                selector: selector.clone(),
                value: parse_value(require_doc_value(value)?),
            })
        }
        _ => anyhow::bail!("not a write action"),
    }
}

// ---------------------------------------------------------------------------
// Output formatting
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OutputMode {
    Text,
    Json,
    Jsonl,
}

fn format_value(value: &serde_json::Value, mode: OutputMode) -> String {
    match mode {
        OutputMode::Json => format_json_value(value, false),
        OutputMode::Jsonl => format_json_value(value, true),
        OutputMode::Text => match value {
            serde_json::Value::String(s) => s.clone(),
            serde_json::Value::Number(n) => n.to_string(),
            serde_json::Value::Bool(b) => b.to_string(),
            serde_json::Value::Null => "null".to_string(),
            // Compound values (arrays, objects) always render as JSON.
            _ => format_json_value(value, false),
        },
    }
}

/// Serialize a [`serde_json::Value`] for stdout. Fail-closed: never return an
/// empty string on serialize error (same class as #1651 / `json_emit`).
fn format_json_value(value: &serde_json::Value, compact: bool) -> String {
    let result = if compact {
        serde_json::to_string(value)
    } else {
        serde_json::to_string_pretty(value)
    };
    match result {
        Ok(s) => s,
        Err(e) => crate::json_emit::fallback_envelope(&e.to_string(), compact),
    }
}

/// Agent JSON envelope for successful doc query results (#1838).
///
/// Text mode stays bare (jq-friendly / human). Json/Jsonl wrap `value` so
/// agents can branch on `ok` like other commands.
fn format_query_success(
    value: serde_json::Value,
    mode: OutputMode,
    path: &str,
    selector: Option<&str>,
) -> anyhow::Result<String> {
    match mode {
        OutputMode::Text => Ok(format_value(&value, mode)),
        OutputMode::Json | OutputMode::Jsonl => {
            let mut payload = serde_json::json!({
                "ok": true,
                "value": value,
                "path": path,
            });
            if let Some(sel) = selector {
                payload["selector"] = serde_json::Value::String(sel.to_string());
            }
            if mode == OutputMode::Json {
                Ok(serde_json::to_string_pretty(&payload)?)
            } else {
                Ok(serde_json::to_string(&payload)?)
            }
        }
    }
}

/// Format a no-match result for the given output mode.
///
/// Used by read-only doc subcommands (get, keys, len, flatten) to produce
/// consistent no-match output without repeating the Json/Jsonl/Text match.
fn format_no_match(error_msg: &str, mode: OutputMode, quiet: bool) -> anyhow::Result<(String, u8)> {
    format_error(error_msg, mode, quiet, exit::NO_MATCHES, Some("no_matches"))
}

/// Map typed keys/len errors through the shared classify table (no extra kinds).
fn format_typed_query_error(
    err: &anyhow::Error,
    mode: OutputMode,
    quiet: bool,
) -> anyhow::Result<(String, u8)> {
    match exit::classify_typed_error(err) {
        Some((kind, code)) => format_error(&err.to_string(), mode, quiet, code, Some(kind)),
        None => Err(anyhow::anyhow!("{err}")),
    }
}

/// Soft no-match text, with a sibling-key did-you-mean when one is close.
fn no_match_selector_msg(root: &serde_json::Value, selector: &str) -> String {
    crate::ops::doc::query::with_similar_object_key_hint(
        format!("no match for selector: {selector}"),
        root,
        selector,
    )
}

/// Format an error result for the given output mode and exit code.
///
/// In Json/Jsonl mode, wraps the message in a `{"ok": false, "error": ...}`
/// envelope (plus optional `error_kind`). In Text mode, prints to stderr
/// (unless quiet). Returns the supplied exit code.
fn format_error(
    error_msg: &str,
    mode: OutputMode,
    quiet: bool,
    code: u8,
    error_kind: Option<&'static str>,
) -> anyhow::Result<(String, u8)> {
    let mut payload = serde_json::json!({"ok": false, "error": error_msg});
    if let Some(kind) = error_kind {
        payload["error_kind"] = serde_json::Value::String(kind.into());
    }
    let output = match mode {
        OutputMode::Json => serde_json::to_string_pretty(&payload)?,
        OutputMode::Jsonl => serde_json::to_string(&payload)?,
        OutputMode::Text => {
            if !quiet {
                eprintln!("{error_msg}");
            }
            String::new()
        }
    };
    Ok((output, code))
}

// ---------------------------------------------------------------------------
// Core execution (returns output text + exit code for testability)
// ---------------------------------------------------------------------------

pub(crate) fn execute_with_mode(
    action: &DocAction,
    output_mode: OutputMode,
) -> anyhow::Result<(String, u8)> {
    execute_with_mode_inner(action, output_mode, false, None)
}

/// JSON `path` for a read. `display_file` is the path the user typed.
/// `file` is the resolved IO path after [`DocAction::resolve_files`].
fn query_json_path<'a>(display_file: Option<&'a str>, file: &'a str) -> &'a str {
    display_file.unwrap_or(file)
}

fn execute_with_mode_inner(
    action: &DocAction,
    output_mode: OutputMode,
    quiet: bool,
    display_file: Option<&str>,
) -> anyhow::Result<(String, u8)> {
    match action {
        DocAction::Get { file, selector } | DocAction::Select { file, selector } => {
            crate::verbose!("doc: get/select file={}, selector={:?}", file, selector);
            let root = load_file(file, query_json_path(display_file, file))?;
            let selector = crate::ops::doc::selector_for_path_value(file, &root, selector);
            match crate::ops::doc::query::query_get(&root, selector.as_ref())? {
                crate::ops::doc::query::QueryResult::NoMatch => format_no_match(
                    &no_match_selector_msg(&root, selector.as_ref()),
                    output_mode,
                    quiet,
                ),
                crate::ops::doc::query::QueryResult::Values(vals) => {
                    let value = if vals.len() == 1 {
                        vals.into_iter().next().unwrap_or(serde_json::Value::Null)
                    } else {
                        serde_json::Value::Array(vals)
                    };
                    Ok((
                        format_query_success(
                            value,
                            output_mode,
                            query_json_path(display_file, file),
                            Some(selector.as_ref()),
                        )?,
                        exit::SUCCESS,
                    ))
                }
            }
        }

        DocAction::Has { file, selector } => {
            crate::verbose!("doc: has file={}, selector={:?}", file, selector);
            let root = load_file(file, query_json_path(display_file, file))?;
            let selector = crate::ops::doc::selector_for_path_value(file, &root, selector);
            let found = crate::ops::doc::query::query_has(&root, selector.as_ref())?;
            // Boolean query: missing is a valid answer (exit 0), not no_matches (#1843).
            Ok((
                format_query_success(
                    serde_json::Value::Bool(found),
                    output_mode,
                    query_json_path(display_file, file),
                    Some(selector.as_ref()),
                )?,
                exit::SUCCESS,
            ))
        }

        DocAction::Keys { file, selector } => {
            crate::verbose!("doc: keys file={}, selector={:?}", file, selector);
            let root = load_file(file, query_json_path(display_file, file))?;
            let selector = crate::ops::doc::selector_for_path_value(file, &root, selector);
            match crate::ops::doc::query::keys_at(&root, selector.as_ref()) {
                Ok(keys) => {
                    let output = match output_mode {
                        OutputMode::Text => keys.join("\n"),
                        OutputMode::Json | OutputMode::Jsonl => format_query_success(
                            serde_json::Value::Array(
                                keys.into_iter().map(serde_json::Value::String).collect(),
                            ),
                            output_mode,
                            query_json_path(display_file, file),
                            Some(selector.as_ref()),
                        )?,
                    };
                    Ok((output, exit::SUCCESS))
                }
                Err(e) => format_typed_query_error(&e, output_mode, quiet),
            }
        }

        DocAction::Len { file, selector } => {
            crate::verbose!("doc: len file={}, selector={:?}", file, selector);
            let root = load_file(file, query_json_path(display_file, file))?;
            let selector = crate::ops::doc::selector_for_path_value(file, &root, selector);
            match crate::ops::doc::query::len_at(&root, selector.as_ref()) {
                Ok(len) => Ok((
                    format_query_success(
                        serde_json::json!(len),
                        output_mode,
                        query_json_path(display_file, file),
                        Some(selector.as_ref()),
                    )?,
                    exit::SUCCESS,
                )),
                Err(e) => format_typed_query_error(&e, output_mode, quiet),
            }
        }

        DocAction::Flatten { file } => {
            crate::verbose!("doc: flatten file={}", file);
            let root = load_file(file, query_json_path(display_file, file))?;
            let mut entries = Vec::new();
            let mut path_buf = String::new();
            flatten_value(&root, &mut path_buf, &mut entries);
            if entries.is_empty() {
                return format_no_match(
                    "document has no leaf values to flatten",
                    output_mode,
                    quiet,
                );
            }
            match output_mode {
                OutputMode::Json | OutputMode::Jsonl => {
                    let obj: serde_json::Map<String, serde_json::Value> =
                        entries.into_iter().map(|(k, v)| (k, v.clone())).collect();
                    Ok((
                        format_query_success(
                            serde_json::Value::Object(obj),
                            output_mode,
                            query_json_path(display_file, file),
                            None,
                        )?,
                        exit::SUCCESS,
                    ))
                }
                OutputMode::Text => {
                    let lines: Vec<String> = entries
                        .iter()
                        .map(|(k, v)| format!("{k} = {}", format_value(v, OutputMode::Text)))
                        .collect();
                    Ok((lines.join("\n"), exit::SUCCESS))
                }
            }
        }

        DocAction::Diff { file_a, file_b } => {
            crate::verbose!("doc: diff file_a={}, file_b={}", file_a, file_b);
            let val_a = load_file(file_a, file_a)?;
            let val_b = load_file(file_b, file_b)?;
            let mut entries = Vec::new();
            let mut diff_buf = String::new();
            diff_values(&val_a, &val_b, &mut diff_buf, &mut entries);
            if entries.is_empty() {
                let out = match output_mode {
                    OutputMode::Json => serde_json::to_string_pretty(&serde_json::json!({
                        "identical": true, "differences": []
                    }))?,
                    OutputMode::Jsonl => serde_json::to_string(&serde_json::json!({
                        "identical": true, "differences": []
                    }))?,
                    OutputMode::Text => "identical".to_string(),
                };
                return Ok((out, exit::SUCCESS));
            }
            match output_mode {
                OutputMode::Json => Ok((
                    serde_json::to_string_pretty(&serde_json::json!({
                        "identical": false,
                        "differences": entries,
                    }))?,
                    exit::CHANGES_DETECTED,
                )),
                OutputMode::Jsonl => Ok((
                    entries
                        .iter()
                        .map(serde_json::to_string)
                        .collect::<Result<Vec<_>, _>>()?
                        .join("\n"),
                    exit::CHANGES_DETECTED,
                )),
                OutputMode::Text => {
                    use std::fmt::Write;
                    let mut out = String::new();
                    for e in &entries {
                        match e.kind {
                            "added" => {
                                if let Some(v) = e.new_value.as_ref() {
                                    let _ = writeln!(
                                        out,
                                        "+ {} = {}",
                                        e.path,
                                        format_value(v, OutputMode::Text)
                                    );
                                }
                            }
                            "removed" => {
                                if let Some(v) = e.old_value.as_ref() {
                                    let _ = writeln!(
                                        out,
                                        "- {} = {}",
                                        e.path,
                                        format_value(v, OutputMode::Text)
                                    );
                                }
                            }
                            "changed" => {
                                if let (Some(old), Some(new)) =
                                    (e.old_value.as_ref(), e.new_value.as_ref())
                                {
                                    let _ = writeln!(
                                        out,
                                        "~ {} = {} -> {}",
                                        e.path,
                                        format_value(old, OutputMode::Text),
                                        format_value(new, OutputMode::Text)
                                    );
                                }
                            }
                            _ => {}
                        }
                    }
                    Ok((out, exit::CHANGES_DETECTED))
                }
            }
        }

        // Write-mode subcommands are dispatched through run() (engine-backed
        // via execute_via_engine / stage_for_write, not write_dispatch).
        _ => {
            anyhow::bail!("write operations require the run() entry point")
        }
    }
}

/// Resolve the read for IO, and keep the typed path in JSON `path`.
fn read_only_output(
    action: &mut DocAction,
    cwd: &std::path::Path,
    output_mode: OutputMode,
    quiet: bool,
) -> anyhow::Result<(String, u8)> {
    let display_file = action.file_path().map(str::to_string);
    action.resolve_files(cwd)?;
    execute_with_mode_inner(action, output_mode, quiet, display_file.as_deref())
}

// ---------------------------------------------------------------------------
// Public entry point
// ---------------------------------------------------------------------------

pub fn run(mut args: DocArgs, global: &GlobalFlags) -> anyhow::Result<u8> {
    crate::verbose!("doc: action={:?}", std::mem::discriminant(&args.action));

    let override_fmt = match args.as_format.as_deref() {
        Some(name) => match crate::ops::doc::parse_format_name(name) {
            Ok(fmt) => Some(fmt),
            Err(e) => {
                global.emit_error_json_kind(Some("invalid_input"), &e.to_string())?;
                return Ok(exit::FAILURE);
            }
        },
        None => None,
    };
    let _format_guard = crate::ops::doc::FormatOverrideGuard::apply(override_fmt);

    if args.action.is_write() {
        let paths = match resolve_doc_write_paths(&mut args.action, global) {
            Ok(p) => p,
            Err(e) => {
                if exit::is_no_match(&e) {
                    global.emit_error_json_kind(Some("no_matches"), &e.to_string())?;
                    return Ok(exit::NO_MATCHES);
                }
                if exit::is_invalid_input(&e) {
                    global.emit_error_json_kind(Some("invalid_input"), &e.to_string())?;
                    return Ok(exit::FAILURE);
                }
                return Err(e);
            }
        };
        let display_path = if paths.len() == 1 {
            paths[0].clone()
        } else {
            format!("{} files", paths.len())
        };
        let ops = match paths
            .iter()
            .map(|p| {
                let mut action = args.action.clone();
                set_doc_action_file(&mut action, p.clone());
                let mut op = action_to_operation(&action)?;
                set_doc_op_path(&mut op, p.clone());
                Ok(op)
            })
            .collect::<anyhow::Result<Vec<_>>>()
        {
            Ok(ops) => ops,
            Err(e) => {
                let msg = e.to_string();
                // Merge flag validation and other write-op build errors.
                if msg.contains("mutually exclusive")
                    || msg.contains("requires --stdin or --value")
                    || msg.contains("not a write action")
                    || exit::is_invalid_input(&e)
                {
                    global.emit_error_json_kind(Some("invalid_input"), &msg)?;
                    return Ok(exit::FAILURE);
                }
                return Err(e);
            }
        };

        let check_msg = format!("would modify {display_path}");
        let apply_msg = format!("updated {display_path}");

        // Stage first so we can report `changed` / `removed` in JSON for
        // idempotent delete no-ops (exit 0 with removed: 0). See #1434 / #1439.
        // Remove counts come from the engine mutation summary (same source as MCP/tx).
        let path_clone = display_path;
        match (|| -> anyhow::Result<u8> {
            let (cwd, result) = crate::cmd::output::stage_for_write(
                crate::tx::engine::WriteSource::Operations(ops),
                global,
            )?;
            let changed = result.has_changes;
            let removed = match &args.action {
                DocAction::Delete { .. } | DocAction::DeleteWhere { .. } => Some(
                    result
                        .exec_result
                        .tx_mutations
                        .iter()
                        .map(|m| m.removed)
                        .sum(),
                ),
                _ => None,
            };
            // Presentation honesty (#2070): flag YAML sequence indent / style shifts.
            let style_changed =
                result
                    .exec_result
                    .changes
                    .iter()
                    .any(|(path, original, new_text)| {
                        crate::ops::doc::style_changed_for_path(
                            &path.to_string_lossy(),
                            original,
                            new_text,
                        )
                    });
            crate::cmd::write_mode::finalize_execution_result(
                global,
                &cwd,
                result,
                |phase, diff, _backup| DocWriteOutput {
                    ok: true,
                    path: path_clone.clone(),
                    changed,
                    removed,
                    diff,
                    applied: phase.applied_flag(),
                    backup_session: _backup,
                    style_changed,
                },
                crate::cmd::write_mode::WriteMessages {
                    check: &check_msg,
                    apply: &apply_msg,
                    post_confirm: None,
                },
                crate::cmd::write_mode::RenderPolicy::default(),
            )
        })() {
            Ok(code) => return Ok(code),
            Err(e) => {
                // Prefer shared classification so new typed kinds (e.g.
                // format_failed) cannot be dropped here while present in
                // global --json dispatch. Also peels backup_session for
                // post-write format failures.
                let (payload, code) = exit::structured_error_payload(&e);
                if !global.emit_json(&payload)? && !global.quiet {
                    eprintln!("{}", e);
                }
                return Ok(code);
            }
        }
    }

    // Read-only operations: resolve file paths for direct filesystem access.
    let cwd = global.resolve_cwd()?;
    // --contain on read-only doc paths (writes use execute_via_engine guard).
    match &args.action {
        DocAction::Diff { file_a, file_b } => {
            for p in [file_a.as_str(), file_b.as_str()] {
                if crate::containment::is_blank_path(p) {
                    global.emit_error_json_kind(Some("invalid_input"), "path must not be empty")?;
                    return Ok(exit::FAILURE);
                }
            }
            global.check_paths_contained(&cwd, [file_a.as_str(), file_b.as_str()])?;
        }
        _ => {
            if let Some(p) = args.action.file_path() {
                if crate::containment::is_blank_path(p) {
                    global.emit_error_json_kind(Some("invalid_input"), "path must not be empty")?;
                    return Ok(exit::FAILURE);
                }
                global.check_paths_contained(&cwd, [p])?;
            }
        }
    }
    let output_mode = if global.json {
        OutputMode::Json
    } else if global.jsonl {
        OutputMode::Jsonl
    } else {
        OutputMode::Text
    };

    let (output, code) = read_only_output(&mut args.action, &cwd, output_mode, global.quiet)?;
    if !output.is_empty() && (global.json || global.jsonl || !global.quiet) {
        let newline = !output.ends_with('\n');
        crate::json_emit::write_stdout_ignore_epipe(output.as_bytes(), newline)?;
    }
    Ok(code)
}

#[path = "doc_tests.rs"]
#[cfg(test)]
mod tests;
