use crate::cli::global::GlobalFlags;
use crate::diff::{DiffResult, format_diff_result_colored, unified_diff};
use crate::exit;
use crate::plan::{self, Plan};
use crate::tx::{
    CommitError, TxArgs, TxExecResult, TxOutput, build_applied_with_error_output,
    build_error_output_with_suggested_op, build_full_tx_output, exit_code_from_tx_output,
    format_error_with_backup_hint, run_lifecycle,
};
use crate::write::run_format_command;

use std::path::{Path, PathBuf};

// ---------------------------------------------------------------------------
// Diff output helper
// ---------------------------------------------------------------------------

/// Print tx structured output. Returns whether primary serialization
/// succeeded. On failure, prints a non-empty fallback envelope and callers
/// must map exit to [`exit::FAILURE`] (#1651).
fn emit_output_json(output: &TxOutput, compact: bool) -> bool {
    #[cfg(test)]
    {
        JSON_EMIT_COUNT.with(|c| c.set(c.get() + 1));
        LAST_JSON_ERROR.with(|c| {
            *c.borrow_mut() = match (&output.error_kind, &output.error) {
                (Some(kind), Some(text)) => Some((kind.clone(), text.clone())),
                (Some(kind), None) => Some((kind.clone(), String::new())),
                (None, _) => None,
            };
        });
    }
    crate::json_emit::print_structured(output, compact)
}

#[cfg(test)]
thread_local! {
    static JSON_EMIT_COUNT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static LAST_JSON_ERROR: std::cell::RefCell<Option<(String, String)>> =
        const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
fn take_json_emit_count() -> usize {
    JSON_EMIT_COUNT.with(|c| c.replace(0))
}

#[cfg(test)]
#[cfg_attr(not(feature = "ast"), allow(dead_code))]
fn take_last_json_error() -> Option<(String, String)> {
    LAST_JSON_ERROR.with(|c| c.borrow_mut().take())
}

fn emit_error_json(
    error_kind: &str,
    error: &str,
    backup_session: Option<&str>,
    compact: bool,
) -> bool {
    emit_error_json_with_suggested_op(error_kind, error, backup_session, None, compact)
}

fn emit_error_json_with_suggested_op(
    error_kind: &str,
    error: &str,
    backup_session: Option<&str>,
    suggested_op: Option<&str>,
    compact: bool,
) -> bool {
    emit_output_json(
        &build_error_output_with_suggested_op(error_kind, error, backup_session, suggested_op),
        compact,
    )
}

fn exit_after_emit(primary_ok: bool, planned: u8) -> u8 {
    crate::json_emit::exit_after_emit(primary_ok, planned)
}

fn print_diffs(changes: &[(PathBuf, String, String)], cwd: &Path, color: bool) {
    let diffs: Vec<_> = changes
        .iter()
        .map(|(p, old, new)| {
            let display = crate::files::relative_display(p, cwd);
            unified_diff(&display.to_string_lossy(), old, new)
        })
        .collect();
    let result = DiffResult { diffs };
    print!("{}", format_diff_result_colored(&result, color));
}

/// Human-mode soft-refuse + no_matches diagnostics (parity with CLI replace).
/// Uses `!quiet`, not `show_status()`, so scripts/piped stderr still see them.
fn print_human_replace_honesty(result: &TxExecResult, cwd: &Path, quiet: bool) {
    if quiet {
        return;
    }
    // Full soft no-match: print engine hint (floor / exact_old_absent / did-you-mean).
    if result.replace_no_matches
        && let Some(hint) = result.replace_hint.as_deref().filter(|h| !h.is_empty())
    {
        eprintln!("{hint}");
    }
    // Partial multi-op: list soft-refused paths from meta.
    let mut refused: Vec<_> = result
        .replace_match_meta
        .iter()
        .filter(|(path, m)| {
            m.match_count == 0
                && m.matched_text.is_some()
                && !result.changes.iter().any(|(c, _, _)| c == *path)
                && !result.deletions.contains(*path)
        })
        .map(|(path, m)| {
            let rel = crate::files::relative_display(path, cwd)
                .to_string_lossy()
                .into_owned();
            let reason = m
                .refuse_reason
                .unwrap_or(if m.mode == crate::api::MatchMode::Fuzzy {
                    "exact_old_absent"
                } else {
                    "no_write"
                });
            (rel, reason)
        })
        .collect();
    refused.sort_by(|a, b| a.0.cmp(&b.0));
    for (path, reason) in refused {
        eprintln!(
            "refused {path}: {reason} (use allow_absent_old / --allow-absent-old for exact_old_absent)"
        );
    }
}

// ---------------------------------------------------------------------------
// Direct execution (MCP / in-process callers)
// ---------------------------------------------------------------------------

pub use crate::tx::{RestoreFailGuard, WriteFailGuard};

fn handle_commit_error(err: CommitError, structured: bool, compact: bool) -> anyhow::Result<u8> {
    let error_kind = if err.rollback_ok {
        "rollback"
    } else {
        "rollback_failed"
    };
    let exit_code = if err.rollback_ok {
        exit::ROLLBACK
    } else {
        exit::FAILURE
    };
    let backup_session = err.backup_session.as_deref();
    if structured {
        let ok = emit_error_json(error_kind, &err.message, backup_session, compact);
        return Ok(exit_after_emit(ok, exit_code));
    }
    let msg = format_error_with_backup_hint(&err.message, backup_session);
    eprintln!("tx: {msg}");
    Ok(exit_code)
}

/// Execute a parsed [`Plan`] directly and return the exit code and JSON
/// result string. Does **not** write to stdout or stderr.
///
/// This is the in-process equivalent of spawning
/// `patchloom --json tx <plan-file> --apply` and capturing its output.
/// The MCP server and library API call this to avoid subprocess overhead.
pub fn execute_plan_direct(
    plan: Plan,
    cwd: &Path,
    guard: Option<&crate::containment::PathGuard>,
) -> anyhow::Result<(u8, String)> {
    // Delegate to the extracted library tx module (enables "files" pure-library use without dup).
    // CLI run and formatting remain in this module for command surface.
    // For CLI we serialize the rich report (library users get the typed PlanReport directly via api).
    let report = crate::tx::execute_plan_direct(plan, cwd, guard)?;
    let code = crate::tx::exit_code_from_tx_output(&report);
    let json = serde_json::to_string_pretty(&report)?;
    Ok((code, json))
}

// ---------------------------------------------------------------------------
// Shared commit + lifecycle helper (used by --apply and --confirm paths)
// ---------------------------------------------------------------------------

/// Context for the commit + lifecycle phase, avoiding parameter bloat.
struct CommitContext<'a> {
    plan: &'a Plan,
    base_cwd: &'a Path,
    cwd: &'a Path,
    strict: bool,
    structured: bool,
    compact: bool,
}

/// Commit changes, run format command, optionally show diffs, run lifecycle
/// steps, and emit structured output. Returns the exit code.
fn commit_and_finalize(
    ctx: &CommitContext<'_>,
    result: &mut TxExecResult,
    global: &GlobalFlags,
    show_diffs: bool,
) -> anyhow::Result<u8> {
    crate::verbose!(
        "tx: committing {} changes, {} deletions, strict={}",
        result.changes.len(),
        result.deletions.len(),
        ctx.strict
    );
    crate::write::refuse_contained_format_cmds(global)?;
    let apply_backup_session = match crate::tx::commit_changes(
        &result.changes,
        &result.deletions,
        &result.existed_before,
        ctx.cwd,
        &result.renames,
        &std::collections::HashMap::new(),
    ) {
        Ok(session) => session,
        Err(err) => {
            return handle_commit_error(err, ctx.structured, ctx.compact);
        }
    };

    if let Err(e) = run_format_command(global, ctx.cwd) {
        // The commit already succeeded; files are written but unformatted.
        // Attach backup_session so --json agents can undo without listing
        // sessions (parity with non-strict lifecycle format_failed).
        let msg = e
            .chain()
            .find_map(|c| {
                c.downcast_ref::<exit::FormatFailedError>()
                    .map(|f| f.msg.clone())
            })
            .unwrap_or_else(|| e.to_string());
        return Err(exit::FormatFailedError::new(msg)
            .with_backup_session(apply_backup_session)
            .into());
    }

    if show_diffs && !result.changes.is_empty() {
        print_diffs(&result.changes, ctx.cwd, global.should_color());
    }

    // Snapshot non-tx files before lifecycle steps so we can restore
    // collateral changes on strict rollback (#1111.7).
    let collateral_snapshot = if ctx.strict && ctx.plan.has_lifecycle_steps() {
        let tx_paths =
            crate::tx::tx_paths_for_collateral(&result.changes, &result.deletions, &result.renames);
        crate::tx::snapshot_non_tx_files(ctx.cwd, &tx_paths)
    } else {
        std::collections::HashMap::new()
    };

    if let Some(err) = run_lifecycle(
        ctx.plan,
        ctx.base_cwd,
        ctx.cwd,
        global.quiet || global.json || global.jsonl,
    ) {
        if ctx.strict {
            match crate::tx::revert_strict_lifecycle(
                ctx.cwd,
                &result.changes,
                &result.pending,
                &result.deletions,
                &result.existed_before,
                apply_backup_session.as_deref(),
                &collateral_snapshot,
                &result.soft_non_text,
            ) {
                Ok(()) => {
                    let rollback_msg = format!(
                        "rollback: strict mode -- all changes reverted ({})",
                        err.message
                    );
                    // Kind is format_failed / validation_failed / verification_failed.
                    // Exit must match exit_code_from_tx_output (MCP/library), not
                    // ROLLBACK (that is error_kind: rollback only).
                    let code = match err.kind {
                        "format_failed" | "validation_failed" | "verification_failed" => {
                            exit::VALIDATION_FAILED
                        }
                        _ => exit::ROLLBACK,
                    };
                    if ctx.structured {
                        let ok = emit_error_json(
                            err.kind,
                            &rollback_msg,
                            apply_backup_session.as_deref(),
                            ctx.compact,
                        );
                        return Ok(exit_after_emit(ok, code));
                    }
                    eprintln!("tx: {rollback_msg}");
                    return Ok(code);
                }
                Err(detail) => {
                    let failed_msg = format!(
                        "rollback_failed: could not fully revert changes ({detail}; {})",
                        err.message
                    );
                    if ctx.structured {
                        let ok = emit_error_json(
                            "rollback_failed",
                            &failed_msg,
                            apply_backup_session.as_deref(),
                            ctx.compact,
                        );
                        return Ok(exit_after_emit(ok, exit::FAILURE));
                    }
                    eprintln!("tx: {failed_msg}");
                    return Ok(exit::FAILURE);
                }
            }
        }
        // Non-strict: writes kept. Report applied changes + backup for undo.
        if ctx.structured {
            let output = build_applied_with_error_output(
                err.kind,
                &err.message,
                result,
                ctx.cwd,
                apply_backup_session.as_deref(),
            );
            let ok = emit_output_json(&output, ctx.compact);
            return Ok(exit_after_emit(ok, exit::VALIDATION_FAILED));
        }
        return Ok(exit::VALIDATION_FAILED);
    }

    if result.replace_no_matches {
        if ctx.structured {
            let output = build_full_tx_output("no_matches", result, ctx.cwd);
            let ok = emit_output_json(&output, ctx.compact);
            return Ok(exit_after_emit(ok, exit::NO_MATCHES));
        }
        print_human_replace_honesty(result, ctx.cwd, global.quiet);
        return Ok(exit::NO_MATCHES);
    }
    if ctx.structured {
        let mut output = build_full_tx_output("success", result, ctx.cwd);
        // Surface backup session on success so agents can undo without
        // guessing newest session (#1802). plan_exec already did this;
        // CLI tx path was missing the assignment.
        if output.backup_session.is_none() {
            output.backup_session = apply_backup_session;
        }
        let ok = emit_output_json(&output, ctx.compact);
        return Ok(exit_after_emit(ok, exit_code_from_tx_output(&output)));
    }
    print_human_replace_honesty(result, ctx.cwd, global.quiet);
    if global.show_status() {
        let extra_deletions = result
            .deletions
            .iter()
            .filter(|p| !result.changes.iter().any(|(c, _, _)| c == *p))
            .count();
        let total = result.changes.len() + extra_deletions;
        eprintln!("applied: {total} file(s) affected");
    }
    let lint_issues: usize = result.tx_lints.iter().map(|l| l.issue_count).sum();
    if lint_issues > 0 {
        Ok(exit::CHANGES_DETECTED)
    } else {
        Ok(exit::SUCCESS)
    }
}

// ---------------------------------------------------------------------------
// Public entry point
// ---------------------------------------------------------------------------

pub fn run(args: TxArgs, global: &GlobalFlags) -> anyhow::Result<u8> {
    let structured = global.json || global.jsonl;
    let compact = global.jsonl;
    crate::verbose!(
        "tx: plan={}, apply={}, check={}",
        args.plan,
        global.apply,
        global.check
    );

    // 1. Read plan from file or stdin.
    let plan_path = if args.plan == "-" {
        None
    } else {
        Some(global.resolve_user_path(&args.plan)?)
    };
    let plan_text = if args.plan == "-" {
        std::io::read_to_string(std::io::stdin())?
    } else {
        let plan_path = plan_path
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("internal error: plan path missing"))?;
        // Strict sole-path plan load (#1894): binary / invalid UTF-8 → Binary / InvalidEncoding.
        // Name the path the user typed. The resolved path is only for IO.
        let display = args.plan.clone();
        // load_text_strict already prefixes "failed to read {display}"; do not
        // re-wrap (same class as #1916).
        crate::files::load_text_strict(plan_path, &display).map_err(|e| {
            let msg = crate::exit::agent_error_message(&e);
            if crate::exit::is_io_not_found(&e) {
                std::io::Error::new(std::io::ErrorKind::NotFound, msg).into()
            } else if crate::exit::is_load_text_strict_fail(&e) {
                e
            } else {
                anyhow::Error::new(crate::exit::InvalidInputError { msg })
            }
        })?
    };

    crate::verbose!("tx: plan text length={}", plan_text.len());

    // 2. Parse plan (JSON, YAML, or TOML).
    let plan_path_hint = if args.plan == "-" {
        None
    } else {
        Some(args.plan.as_str())
    };
    let plan = match plan::parse_plan_auto(&plan_text, plan_path_hint, args.plan_format.as_deref())
    {
        Ok(p) => {
            if !global.quiet {
                for w in plan::unknown_plan_key_warnings() {
                    eprintln!("tx: warning: {w}");
                }
            }
            p
        }
        Err(e) => {
            if let Some((kind, code)) = crate::exit::classify_typed_error(&e) {
                if structured {
                    let ok = emit_error_json(kind, &e.to_string(), None, compact);
                    return Ok(exit_after_emit(ok, code));
                }
                eprintln!("tx: plan parse error: {e}");
                return Ok(code);
            }
            if structured {
                let ok = emit_error_json("parse_error", &e.to_string(), None, compact);
                return Ok(exit_after_emit(ok, exit::PARSE_ERROR));
            }
            eprintln!("tx: plan parse error: {e}");
            return Ok(exit::PARSE_ERROR);
        }
    };

    run_parsed_plan(plan, args.no_strict, &args.verify, global)
}

/// Execute an already-parsed plan (shared by `tx` CLI and in-process `batch`).
///
/// Batch builds a `Plan` in memory and must not re-enter via a temp plan path:
/// under `--contain`, absolute temp paths outside the workspace are rejected by
/// [`GlobalFlags::resolve_user_path`].
pub(crate) fn run_parsed_plan(
    plan: Plan,
    no_strict: bool,
    verify: &[String],
    global: &GlobalFlags,
) -> anyhow::Result<u8> {
    let structured = global.json || global.jsonl;
    let compact = global.jsonl;

    // Expand for_each (glob-driven batch) before validation.
    let base_cwd = global.resolve_cwd()?;
    let mut plan = plan;
    if plan.for_each.is_some()
        && let Err(e) = crate::plan::expand_for_each(&mut plan, &base_cwd)
    {
        let msg = e.to_string();
        // Zero-match is no_matches (exit 3). cwd+for_each / bad glob / bad
        // templates are InvalidInputError (library peels invalid_input; do not
        // collapse those to parse_error). Remaining untyped expand errors stay
        // parse_error (fixrealloop R9).
        let (kind, code) = if crate::exit::is_no_match(&e) {
            ("no_matches", exit::NO_MATCHES)
        } else if let Some((k, c)) = exit::classify_typed_error(&e) {
            (k, c)
        } else {
            ("parse_error", exit::PARSE_ERROR)
        };
        if structured {
            let ok = emit_error_json(kind, &msg, None, compact);
            return Ok(exit_after_emit(ok, code));
        }
        eprintln!("tx: {msg}");
        return Ok(code);
    }

    // Symbol verify needs AST. Without the feature, reject so agents do not
    // believe --verify / plan.verify ran when it was compiled out.
    #[cfg(not(feature = "ast"))]
    {
        let plan_has_verify = plan.verify.as_ref().is_some_and(|v| !v.is_empty());
        if !verify.is_empty() || plan_has_verify {
            let msg = "symbol verification (`--verify` / plan `verify`) requires the `ast` feature (rebuild with default features or --features ast)";
            if structured {
                let ok = emit_error_json("invalid_input", msg, None, compact);
                return Ok(exit_after_emit(ok, exit::FAILURE));
            }
            eprintln!("tx: {msg}");
            return Ok(exit::FAILURE);
        }
    }

    crate::verbose!(
        "tx: parsed plan with {} operations, strict={:?}",
        plan.operations.len(),
        plan.strict
    );

    // 3. Validate plan and resolve working directory.
    let (cwd, strict, _resolved_global) =
        match crate::tx::validate_and_prepare_plan(&plan, &base_cwd, no_strict, Some(global)) {
            Ok(v) => v,
            Err(output) => {
                let kind = output
                    .error_kind
                    .clone()
                    .unwrap_or_else(|| "parse_error".into());
                let code = match kind.as_str() {
                    "parse_error" => exit::PARSE_ERROR,
                    "invalid_input" => exit::FAILURE,
                    _ => exit::FAILURE,
                };
                let msg = output.error.as_deref().unwrap_or("plan validation failed");
                let bs = output.backup_session.as_deref();
                if structured {
                    let ok = emit_error_json(&kind, msg, bs, compact);
                    return Ok(exit_after_emit(ok, code));
                }
                eprintln!("tx: {msg}");
                return Ok(code);
            }
        };

    if plan.cwd.is_some() && !cwd.is_dir() {
        let msg = format!(
            "plan cwd is not a directory: {}",
            plan.cwd.as_deref().expect("plan.cwd checked above")
        );
        if structured {
            let ok = emit_error_json("parse_error", &msg, None, compact);
            return Ok(exit_after_emit(ok, exit::PARSE_ERROR));
        }
        eprintln!("tx: {msg}");
        return Ok(exit::PARSE_ERROR);
    }

    // Merge --verify CLI args with plan's verify field (dedupe: CLI + plan often
    // both pass unique_names and would double-run the same check).
    #[cfg(feature = "ast")]
    let verify_checks = {
        use crate::plan::VerifyCheck;
        let mut checks: Vec<VerifyCheck> = plan.verify.clone().unwrap_or_default();
        for raw in verify {
            match VerifyCheck::parse(raw) {
                Ok(c) => {
                    if !checks.contains(&c) {
                        checks.push(c);
                    }
                }
                Err(e) => {
                    let (kind, code) = match exit::classify_typed_error(&e) {
                        Some((k, c)) => (k, c),
                        None => ("parse_error", exit::PARSE_ERROR),
                    };
                    let msg = format!("invalid --verify spec '{raw}': {e}");
                    if structured {
                        let ok = emit_error_json(kind, &msg, None, compact);
                        return Ok(exit_after_emit(ok, code));
                    }
                    eprintln!("tx: {msg}");
                    return Ok(code);
                }
            }
        }
        checks
    };

    // 3c. Take pre-execution symbol snapshot for verification.
    #[cfg(feature = "ast")]
    let verify_before = if !verify_checks.is_empty() {
        let affected = match crate::tx::verify::scan_paths_for_checks(&plan, &cwd, &verify_checks) {
            Ok(paths) => paths,
            Err(e) => {
                let msg = e.to_string();
                let (kind, code) = match exit::classify_typed_error(&e) {
                    Some((k, c)) => (k, c),
                    None => ("operation_failed", exit::OPERATION_FAILED),
                };
                if structured {
                    let suggested = exit::suggested_op_from_error(&e);
                    let ok =
                        emit_error_json_with_suggested_op(kind, &msg, None, suggested, compact);
                    return Ok(exit_after_emit(ok, code));
                }
                eprintln!("tx: {msg}");
                return Ok(code);
            }
        };
        let mut snaps = Vec::new();
        for check in &verify_checks {
            let snap = match crate::tx::verify::snapshot_symbols(&affected, check) {
                Ok(s) => s,
                Err(e) => {
                    let msg = e.to_string();
                    let (kind, code) = match exit::classify_typed_error(&e) {
                        Some((k, c)) => (k, c),
                        None => ("operation_failed", exit::OPERATION_FAILED),
                    };
                    if structured {
                        let suggested = exit::suggested_op_from_error(&e);
                        let ok =
                            emit_error_json_with_suggested_op(kind, &msg, None, suggested, compact);
                        return Ok(exit_after_emit(ok, code));
                    }
                    eprintln!("tx: {msg}");
                    return Ok(code);
                }
            };
            snaps.push((check.clone(), snap));
        }
        snaps
    } else {
        Vec::new()
    };

    crate::verbose!("tx: cwd={}, strict={}", cwd.display(), strict);

    // 4. Execute all operations, collecting changes in memory (no writes).
    let engine_ctx = crate::tx::context::EngineContext::from_global(global, cwd.clone());
    let guard = global.workspace_guard(&cwd)?;
    if let Err(e) = crate::plan::refuse_lifecycle_if_guarded(&plan, guard.as_ref()) {
        let msg = e.to_string();
        let (kind, code) = match exit::classify_typed_error(&e) {
            Some((k, c)) => (k, c),
            None => ("guard_rejected", exit::FAILURE),
        };
        if structured {
            let ok = emit_error_json(kind, &msg, None, compact);
            return Ok(exit_after_emit(ok, code));
        }
        if !global.quiet {
            eprintln!("tx: {msg}");
        }
        return Ok(code);
    }
    let mut result = match crate::tx::execute_and_collect(
        &plan,
        &engine_ctx,
        global.quiet,
        structured,
        guard.as_ref(),
    ) {
        Ok(r) => r,
        Err(e) => {
            let msg = e.to_string();
            // Shared typed-kind table (no_matches, ambiguous, format_failed, …).
            // Unknown engine failures stay operation_failed (exit 9) for tx.
            let (kind, code) = match exit::classify_typed_error(&e) {
                Some((k, c)) => (k, c),
                None => ("operation_failed", exit::OPERATION_FAILED),
            };
            if structured {
                let suggested = exit::suggested_op_from_error(&e);
                let ok = emit_error_json_with_suggested_op(kind, &msg, None, suggested, compact);
                return Ok(exit_after_emit(ok, code));
            }
            eprintln!("tx: {msg}");
            return Ok(code);
        }
    };

    // 4b. Post-execution verification against pending content.
    #[cfg(feature = "ast")]
    if !verify_before.is_empty() {
        let affected = match crate::tx::verify::scan_paths_for_checks(&plan, &cwd, &verify_checks) {
            Ok(paths) => paths,
            Err(e) => {
                let msg = e.to_string();
                let (kind, code) = match exit::classify_typed_error(&e) {
                    Some((k, c)) => (k, c),
                    None => ("operation_failed", exit::OPERATION_FAILED),
                };
                if structured {
                    let suggested = exit::suggested_op_from_error(&e);
                    let ok =
                        emit_error_json_with_suggested_op(kind, &msg, None, suggested, compact);
                    return Ok(exit_after_emit(ok, code));
                }
                eprintln!("tx: {msg}");
                return Ok(code);
            }
        };
        let mut any_failed = false;
        let mut messages = Vec::new();
        for (check, before_snap) in &verify_before {
            let after_snap = match crate::tx::verify::snapshot_symbols_from_pending(
                &affected,
                &result.pending,
                check,
            ) {
                Ok(s) => s,
                Err(e) => {
                    let msg = e.to_string();
                    let (kind, code) = match exit::classify_typed_error(&e) {
                        Some((k, c)) => (k, c),
                        None => ("operation_failed", exit::OPERATION_FAILED),
                    };
                    if structured {
                        let suggested = exit::suggested_op_from_error(&e);
                        let ok =
                            emit_error_json_with_suggested_op(kind, &msg, None, suggested, compact);
                        return Ok(exit_after_emit(ok, code));
                    }
                    eprintln!("tx: {msg}");
                    return Ok(code);
                }
            };
            let vr = crate::tx::verify::compare_snapshots(before_snap, &after_snap, check, &cwd);
            messages.push(vr.message.clone());
            if !vr.passed {
                any_failed = true;
            }
        }
        let summary = messages.join("\n");
        if any_failed {
            let msg = format!("verification failed, changes not applied:\n{summary}");
            if structured {
                let ok = emit_error_json("verification_failed", &msg, None, compact);
                return Ok(exit_after_emit(ok, exit::VALIDATION_FAILED));
            }
            eprintln!("tx: {msg}");
            return Ok(exit::VALIDATION_FAILED);
        }
        if !global.quiet && !global.json && !global.jsonl {
            for m in &messages {
                eprintln!("tx: {m}");
            }
        }
    }

    // Deletions of empty files won't appear in `changes` (original == final == ""),
    // but they still count as changes for --check reporting.
    let pending_deletions = result
        .deletions
        .iter()
        .filter(|p| !result.changes.iter().any(|(c, _, _)| c == *p))
        .count();
    // Path-only directory rename stages `renames` with no content snapshot.
    let pending_renames = result
        .renames
        .iter()
        .filter(|(_, to)| !result.changes.iter().any(|(c, _, _)| c == to))
        .count();
    let human_change_count = result.changes.len() + pending_deletions + pending_renames;

    // 5. Output based on mode.
    if global.check {
        if result.no_effective_changes {
            if result.replace_no_matches {
                if structured {
                    let output = build_full_tx_output("no_matches", &mut result, &cwd);
                    let ok = emit_output_json(&output, compact);
                    return Ok(exit_after_emit(ok, exit::NO_MATCHES));
                }
                print_human_replace_honesty(&result, &cwd, global.quiet);
                return Ok(exit::NO_MATCHES);
            }
            if structured {
                let output = build_full_tx_output("success", &mut result, &cwd);
                let ok = emit_output_json(&output, compact);
                return Ok(exit_after_emit(ok, exit_code_from_tx_output(&output)));
            }
            // Lint-only check still has no file changes but issues in lints[].
            let lint_issues: usize = result.tx_lints.iter().map(|l| l.issue_count).sum();
            if lint_issues > 0 {
                return Ok(exit::CHANGES_DETECTED);
            }
            return Ok(exit::SUCCESS);
        }
        if structured {
            let output = build_full_tx_output("changes_detected", &mut result, &cwd);
            let ok = emit_output_json(&output, compact);
            return Ok(exit_after_emit(ok, exit_code_from_tx_output(&output)));
        } else if !global.quiet {
            let line = format!("{human_change_count} file(s) would change");
            crate::json_emit::write_stdout_ignore_epipe(line.as_bytes(), true)?;
        }
        print_human_replace_honesty(&result, &cwd, global.quiet);
        return Ok(exit::CHANGES_DETECTED);
    }

    let ctx = CommitContext {
        plan: &plan,
        base_cwd: &base_cwd,
        cwd: &cwd,
        strict,
        structured,
        compact,
    };

    if global.apply {
        // Soft replace miss with no writes: report before commit + lifecycle.
        // Avoids format/validate rewriting collateral files when nothing was
        // staged (CLI was ordering lifecycle before the soft-miss return).
        // Lifecycle-only plans (empty ops + validate) still reach commit.
        if result.replace_no_matches {
            if structured {
                let output = build_full_tx_output("no_matches", &mut result, &cwd);
                let ok = emit_output_json(&output, compact);
                return Ok(exit_after_emit(ok, exit::NO_MATCHES));
            }
            print_human_replace_honesty(&result, &cwd, global.quiet);
            return Ok(exit::NO_MATCHES);
        }
        return commit_and_finalize(&ctx, &mut result, global, global.diff);
    }

    if result.replace_no_matches {
        if structured {
            let output = build_full_tx_output("no_matches", &mut result, &cwd);
            let ok = emit_output_json(&output, compact);
            return Ok(exit_after_emit(ok, exit::NO_MATCHES));
        }
        print_human_replace_honesty(&result, &cwd, global.quiet);
        return Ok(exit::NO_MATCHES);
    }

    // Default / --diff mode: show unified diffs.
    // When changes would apply (exit 2), JSON status must be changes_detected
    // (same as --check), not success. Agents branch on status as well as exit.
    let preview_status = if result.no_effective_changes {
        "success"
    } else {
        "changes_detected"
    };
    if structured {
        // `--json --confirm`: one envelope (accept or decline). Do not print
        // a preview and then a second applied document (#2476).
        // `--json --apply` is handled above and is unchanged.
        if global.confirm {
            if !result.no_effective_changes && global.should_apply() {
                return commit_and_finalize(&ctx, &mut result, global, false);
            }
            let output = build_full_tx_output(preview_status, &mut result, &cwd);
            let ok = emit_output_json(&output, compact);
            if !ok {
                return Ok(exit::FAILURE);
            }
            return Ok(exit_code_from_tx_output(&output));
        }
        let output = build_full_tx_output(preview_status, &mut result, &cwd);
        let ok = emit_output_json(&output, compact);
        let planned = exit_code_from_tx_output(&output);
        if !ok {
            return Ok(exit::FAILURE);
        }
        return Ok(planned);
    } else if !result.changes.is_empty() {
        print_diffs(&result.changes, &cwd, global.should_color());
    }
    print_human_replace_honesty(&result, &cwd, global.quiet);
    if !result.no_effective_changes && global.show_status() {
        let extra_deletions = result
            .deletions
            .iter()
            .filter(|p| !result.changes.iter().any(|(c, _, _)| c == *p))
            .count();
        let extra_renames = result
            .renames
            .iter()
            .filter(|(_, to)| !result.changes.iter().any(|(c, _, _)| c == to))
            .count();
        let n = result.changes.len() + extra_deletions + extra_renames;
        eprintln!("{n} file(s) changed");
    }

    // --confirm: prompt after showing diffs, then apply if confirmed.
    if !result.no_effective_changes && global.should_apply() {
        return commit_and_finalize(&ctx, &mut result, global, false);
    }

    if !result.no_effective_changes {
        Ok(exit::CHANGES_DETECTED)
    } else {
        let lint_issues: usize = result.tx_lints.iter().map(|l| l.issue_count).sum();
        if lint_issues > 0 {
            Ok(exit::CHANGES_DETECTED)
        } else {
            Ok(exit::SUCCESS)
        }
    }
}

#[path = "tx_tests.rs"]
#[cfg(test)]
mod tests;
