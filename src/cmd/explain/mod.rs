//! Human-readable transaction plan summaries (`patchloom explain`).
//!
//! Operation prose is built in [`describe`]: rich field formatting with a
//! schema-registry label from [`crate::schema::operation_description`].

use crate::cli::global::GlobalFlags;
use crate::exit;
use crate::plan::Plan;

mod describe;
use clap::Args;
use describe::describe_operation;

/// Parse, expand `for_each`, and compute effective strict for explain JSON.
pub(crate) fn prepare_explain_plan(
    input: &str,
    path: Option<&str>,
    format: Option<&str>,
    cwd: &std::path::Path,
) -> anyhow::Result<(Plan, bool)> {
    let mut plan = crate::plan::parse_plan_auto(input, path, format)?;
    if plan.for_each.is_some() {
        crate::plan::expand_for_each(&mut plan, cwd)?;
    }
    let config_strict =
        crate::config::find_and_load_strict(cwd)?.and_then(|(config, _)| config.tx.strict);
    let strict = crate::plan::effective_strict(plan.strict, config_strict, false);
    Ok((plan, strict))
}

#[derive(Debug, Args)]
#[command(after_help = "\
EXAMPLES:
  patchloom explain plan.json
  cat plan.json | patchloom explain --stdin
  cat plan.json | patchloom explain -
  patchloom explain plan.yaml --json")]
pub struct ExplainArgs {
    /// Path to a tx plan file (JSON, YAML, or TOML). Use `-` for stdin (same as `tx -` / `--stdin`).
    #[arg(required_unless_present = "stdin")]
    pub path: Option<String>,

    /// Read plan from stdin instead of a file.
    #[arg(long)]
    pub stdin: bool,

    /// Format hint: json, yaml, or toml (auto-detected from extension).
    #[arg(long)]
    pub format: Option<String>,
}

pub fn run(args: ExplainArgs, global: &GlobalFlags) -> anyhow::Result<u8> {
    crate::verbose!(
        "explain: path={:?}, stdin={}, format={:?}",
        args.path,
        args.stdin,
        args.format
    );
    // Path `-` means stdin (parity with `tx -` and `batch -`).
    let from_stdin = args.stdin || args.path.as_deref() == Some("-");
    let (input, path) = if from_stdin {
        let mut buf = String::new();
        std::io::Read::read_to_string(&mut std::io::stdin(), &mut buf)?;
        (buf, None)
    } else {
        let p = match args.path.as_deref() {
            Some(p) => p,
            None => {
                global.emit_error_json_kind(
                    Some("invalid_input"),
                    "path is required when --stdin is not set",
                )?;
                return Ok(exit::FAILURE);
            }
        };
        let full = global.resolve_user_path(p)?;
        // Strict sole-path plan load (#1894).
        let content = match crate::files::load_text_strict(&full, p) {
            Ok(c) => c,
            // load_text_strict already names the path + OS detail; do not
            // prefix "cannot read {path}:" again (double-wrap / missing OS
            // detail on Display; MPI 2026-07-23).
            Err(e) if crate::exit::is_io_not_found(&e) => {
                global.emit_error_json_kind(Some("not_found"), &e.to_string())?;
                return Ok(exit::FAILURE);
            }
            Err(e) if crate::exit::is_load_text_strict_fail(&e) => {
                let kind = crate::fallback::error_kind_str(&e).unwrap_or("invalid_input");
                let msg = crate::exit::agent_error_message(&e);
                global.emit_error_json_kind(Some(kind), &msg)?;
                return Ok(exit::FAILURE);
            }
            Err(e) => {
                global.emit_error_json_kind(Some("not_found"), &e.to_string())?;
                return Ok(exit::FAILURE);
            }
        };
        (content, Some(p.to_string()))
    };

    let cwd = global.resolve_cwd()?;
    let (plan, strict) =
        match prepare_explain_plan(&input, path.as_deref(), args.format.as_deref(), &cwd) {
            Ok(v) => v,
            Err(e) => {
                let label = path.as_deref().unwrap_or("stdin");
                let msg = format!("parsing {label}: {e}");
                if let Some((kind, code)) = crate::exit::classify_typed_error(&e) {
                    global.emit_error_json_kind(Some(kind), &msg)?;
                    return Ok(code);
                }
                global.emit_error_json_kind(Some("parse_error"), &msg)?;
                return Ok(exit::PARSE_ERROR);
            }
        };

    if !global.emit_json(&build_json_summary(&plan, strict))? && !global.quiet {
        print_human_summary(&plan, strict)?;
    }

    Ok(exit::SUCCESS)
}

fn write_summary_line(line: &str) -> anyhow::Result<bool> {
    crate::json_emit::write_stdout_ignore_epipe(line.as_bytes(), true)
}

pub(super) fn print_human_summary(plan: &Plan, strict: bool) -> anyhow::Result<()> {
    let n = plan.operations.len();
    let mode = if strict { "strict" } else { "normal" };
    if !write_summary_line(&format!("Plan: {n} operation(s) ({mode} mode)\n"))? {
        return Ok(());
    }

    for (i, op) in plan.operations.iter().enumerate() {
        if !write_summary_line(&format!("  {}. {}", i + 1, describe_operation(op)))? {
            return Ok(());
        }
    }

    if let Some(ref wp) = plan.write_policy {
        let mut parts = Vec::new();
        if wp.ensure_final_newline == Some(true) {
            parts.push("ensure final newline");
        }
        if wp.trim_trailing_whitespace == Some(true) {
            parts.push("trim trailing whitespace");
        }
        if let Some(ref eol) = wp.normalize_eol {
            parts.push(match eol.as_str() {
                "lf" => "normalize EOL to LF",
                "crlf" => "normalize EOL to CRLF",
                "cr" => "normalize EOL to CR",
                _ => "normalize EOL",
            });
        }
        if wp.collapse_blanks == Some(true) {
            parts.push("collapse blank lines");
        }
        if wp.respect_editorconfig == Some(true) {
            parts.push("respect editorconfig");
        }
        if !parts.is_empty()
            && !write_summary_line(&format!("\nWrite policy: {}", parts.join(", ")))?
        {
            return Ok(());
        }
    }

    if let Some(ref steps) = plan.format {
        for step in steps {
            if !write_summary_line(&format!(
                "Format: {}{}",
                step.cmd,
                format_timeout(step.timeout)
            ))? {
                return Ok(());
            }
        }
    }

    if let Some(ref steps) = plan.validate {
        for step in steps {
            let req = if step.required == Some(true) {
                "required"
            } else {
                "advisory"
            };
            if !write_summary_line(&format!(
                "Validate: {} ({req}){}",
                step.cmd,
                format_timeout(step.timeout)
            ))? {
                return Ok(());
            }
        }
    }

    if let Some(ref checks) = plan.verify {
        for check in checks {
            let line = match check {
                crate::plan::VerifyCheck::SymbolCount { kind, attr } => {
                    if let Some(a) = attr {
                        format!("Verify: count {kind} symbols with attr={a}")
                    } else {
                        format!("Verify: count {kind} symbols")
                    }
                }
                crate::plan::VerifyCheck::Named { check } => {
                    format!("Verify: {check}")
                }
            };
            if !write_summary_line(&line)? {
                return Ok(());
            }
        }
    }
    Ok(())
}

pub(super) fn format_timeout(timeout: Option<u64>) -> String {
    match timeout {
        Some(t) => format!(" (timeout: {t}s)"),
        None => String::new(),
    }
}

/// JSON summary for `--json` / `--jsonl` explain output.
///
/// Each operation includes the serde `op` name, the schema-registry catalog
/// blurb (aligned with `patchloom schema` / MCP), and the rich field summary.
pub(crate) fn build_json_summary(plan: &Plan, strict: bool) -> serde_json::Value {
    let ops: Vec<serde_json::Value> = plan
        .operations
        .iter()
        .enumerate()
        .map(|(i, op)| {
            let op_name = describe::operation_op_name(op);
            let catalog = crate::schema::operation_description(&op_name);
            serde_json::json!({
                "index": i + 1,
                "op": op_name,
                "catalog": catalog,
                "description": describe_operation(op),
            })
        })
        .collect();

    serde_json::json!({
        "ok": true,
        "operation_count": plan.operations.len(),
        "strict": strict,
        "operations": ops,
        "has_write_policy": plan.write_policy.is_some(),
        "format_steps": plan.format.as_ref().map(|f| f.len()).unwrap_or(0),
        "validate_steps": plan.validate.as_ref().map(|v| v.len()).unwrap_or(0),
        "verify_checks": plan.verify.as_ref().map(|v| v.len()).unwrap_or(0),
    })
}
