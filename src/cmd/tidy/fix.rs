//! `tidy fix`: parallel dirty-file scan, stage via engine, finalize_report.

use crate::cli::global::GlobalFlags;
use crate::diff::render_diffs_colored;
use crate::exit;
use crate::tx::engine::{ExecuteOptions, ExecutionResult, WriteRequest, WriteSource};
use crate::write::{apply_policy, policy_from_flags};
use serde::Serialize;
use std::path::Path;

/// Per-file result for tidy fix structured output.
#[derive(Debug, Clone, Serialize)]
pub(super) struct TidyFixFileResult {
    pub path: String,
}

/// JSON wrapper for tidy fix output.
#[derive(Debug, Serialize)]
struct TidyFixOutput {
    ok: bool,
    files_changed: usize,
    files: Vec<TidyFixFileResult>,
    #[serde(skip_serializing_if = "Option::is_none")]
    diff: Option<String>,
    /// Whether bytes were written (#1812). `false` for preview/`--check`.
    #[serde(skip_serializing_if = "Option::is_none")]
    applied: Option<bool>,
    /// Backup session id after a successful apply (#1802).
    #[serde(skip_serializing_if = "Option::is_none")]
    backup_session: Option<String>,
    /// Paths from `--files-from` that were missing (agent honesty; #1756 class).
    #[serde(skip_serializing_if = "Option::is_none")]
    skipped: Option<Vec<String>>,
    /// Explicit multi-path co-targets soft-skipped (e.g. binary). Directory walks omit.
    #[serde(skip_serializing_if = "Option::is_none")]
    refused: Option<Vec<crate::ops::file::PathRefused>>,
}

/// Convert `EolMode` to the string format expected by `Operation::TidyFix`.
#[cfg(test)]
pub(super) fn eol_mode_to_str(mode: crate::cli::global::EolMode) -> &'static str {
    match mode {
        crate::cli::global::EolMode::Lf => "lf",
        crate::cli::global::EolMode::Crlf => "crlf",
        crate::cli::global::EolMode::Cr => "cr",
        crate::cli::global::EolMode::Keep => "keep",
    }
}

/// Handle output rendering and commit/check/preview for tidy fix via the engine.
///
/// Mode/exit owned by [`crate::cmd::write_mode::finalize_report`].
pub(super) fn tidy_fix_output(
    global: &GlobalFlags,
    result: ExecutionResult,
    dirty_rel_paths: &[String],
    cwd: &Path,
    skipped: Option<Vec<String>>,
    refused: Option<Vec<crate::ops::file::PathRefused>>,
) -> anyhow::Result<u8> {
    use crate::cmd::write_mode::{FinalizeCallbacks, finalize_report};

    let fix_files: Vec<TidyFixFileResult> = dirty_rel_paths
        .iter()
        .map(|p| TidyFixFileResult { path: p.clone() })
        .collect();
    let n_files = dirty_rel_paths.len();

    finalize_report(
        global,
        cwd,
        result,
        true,
        FinalizeCallbacks {
            on_check: |g: &GlobalFlags, _has: bool, _diffs: &[crate::diff::FileDiff]| {
                emit_tidy_fix_output(
                    g,
                    &fix_files,
                    None,
                    Some(false),
                    None,
                    skipped.clone(),
                    refused.clone(),
                )?;
                if !g.quiet && !g.json && !g.jsonl {
                    for p in dirty_rel_paths {
                        if !crate::json_emit::write_stdout_ignore_epipe(p.as_bytes(), true)? {
                            break;
                        }
                    }
                }
                Ok(())
            },
            on_apply: |g: &GlobalFlags,
                       has: bool,
                       _diffs: &[crate::diff::FileDiff],
                       diff_text: Option<String>,
                       backup: Option<String>| {
                emit_tidy_fix_output(
                    g,
                    &fix_files,
                    diff_text,
                    Some(has),
                    backup,
                    skipped.clone(),
                    refused.clone(),
                )?;
                Ok(())
            },
            on_preview: |g: &GlobalFlags,
                         _has: bool,
                         diffs: &[crate::diff::FileDiff],
                         diff_text: Option<String>| {
                emit_tidy_fix_output(
                    g,
                    &fix_files,
                    diff_text,
                    Some(false),
                    None,
                    skipped.clone(),
                    refused.clone(),
                )?;
                if !g.json && !g.jsonl && !g.quiet && !diffs.is_empty() {
                    print!("{}", render_diffs_colored(diffs, g.should_color()));
                }
                Ok(())
            },
            after_preview_emit: |g: &GlobalFlags| {
                if g.show_status() {
                    eprintln!("{n_files} file(s) changed");
                }
            },
            after_preview_apply: |_: &GlobalFlags| {},
        },
    )
}

/// Emit structured JSON/JSONL output for tidy fix.
///
/// Propagates serialize failures (`?`) so agents never see empty stdout under
/// `--json`/`--jsonl` while the command still returns a soft success code
/// (same fail-closed class as #1651 / `json_emit`).
fn emit_tidy_fix_output(
    global: &GlobalFlags,
    fix_files: &[TidyFixFileResult],
    diff_text: Option<String>,
    applied: Option<bool>,
    backup_session: Option<String>,
    skipped: Option<Vec<String>>,
    refused: Option<Vec<crate::ops::file::PathRefused>>,
) -> anyhow::Result<()> {
    if global.json {
        let output = TidyFixOutput {
            ok: true,
            files_changed: fix_files.len(),
            files: fix_files.to_vec(),
            diff: diff_text,
            applied,
            backup_session,
            skipped,
            refused,
        };
        global.emit_json(&output)?;
    } else if global.jsonl {
        // Stream per-file rows, then a summary trailer so agents using --jsonl
        // still get applied / backup_session / skipped / refused (parity JSON).
        global.emit_json_items(fix_files)?;
        global.emit_json(&serde_json::json!({
            "type": "summary",
            "ok": true,
            "files_changed": fix_files.len(),
            "applied": applied,
            "backup_session": backup_session,
            "skipped": skipped,
            "refused": refused,
            "diff": diff_text,
        }))?;
    } else if !global.quiet && applied == Some(true) {
        for file in fix_files {
            eprintln!("fixed {}", file.path);
        }
    }
    Ok(())
}

/// Write-policy fields for `tidy fix` after applying check-parity defaults.
struct TidyFixPolicy {
    ensure_final_newline: bool,
    trim_trailing_whitespace: bool,
    normalize_eol: Option<crate::cli::global::EolMode>,
    collapse_blanks: bool,
}

/// When the user did not pass any write-policy flag and is not only
/// indenting/dedenting, enable the same normalizations that `tidy check`
/// always reports (final newline, trailing whitespace, mixed EOL).
/// Otherwise `tidy fix --apply` is a silent no-op while `tidy check`
/// still fails (fixrealloop feature gap).
fn effective_tidy_fix_policy(
    global: &GlobalFlags,
    dedent: Option<&str>,
    indent: Option<&str>,
) -> TidyFixPolicy {
    // EditorConfig opt-in is also "explicit policy": do not force check-parity
    // defaults on top of per-file EditorConfig rules.
    let any_explicit_policy = global.ensure_final_newline
        || global.trim_trailing_whitespace
        || global.normalize_eol.is_some()
        || global.collapse_blanks
        || global.respect_editorconfig
        || dedent.is_some()
        || indent.is_some();
    if any_explicit_policy {
        return TidyFixPolicy {
            ensure_final_newline: global.ensure_final_newline,
            trim_trailing_whitespace: global.trim_trailing_whitespace,
            normalize_eol: global.normalize_eol,
            collapse_blanks: global.collapse_blanks,
        };
    }
    TidyFixPolicy {
        ensure_final_newline: true,
        trim_trailing_whitespace: true,
        normalize_eol: None,
        collapse_blanks: false,
    }
}

/// Run `tidy fix` for the given paths and optional dedent/indent/lines.
pub(super) fn run_fix(
    paths: Vec<String>,
    dedent: Option<String>,
    indent: Option<String>,
    lines: Option<String>,
    global: &GlobalFlags,
) -> anyhow::Result<u8> {
    crate::verbose!("tidy: fixing {} path(s)", paths.len());
    if dedent.is_some() && indent.is_some() {
        let msg = "--dedent and --indent cannot both be set";
        global.emit_error_json_kind(Some("invalid_input"), msg)?;
        return Ok(crate::exit::FAILURE);
    }
    // Reject an unusable spec before reading any file: an unparseable value
    // used to be silently ignored, reporting success on an unchanged file
    // (#2378).
    if let Some(ref spec) = dedent
        && let Err(e) = crate::write::parse_dedent_spec(spec)
    {
        global.emit_error_json_kind(Some("invalid_input"), &e.to_string())?;
        return Ok(crate::exit::FAILURE);
    }
    if let Some(ref spec) = indent
        && let Err(e) = crate::write::parse_indent_spec(spec)
    {
        global.emit_error_json_kind(Some("invalid_input"), &e.to_string())?;
        return Ok(crate::exit::FAILURE);
    }

    let policy_flags = effective_tidy_fix_policy(global, dedent.as_deref(), indent.as_deref());

    let cwd = global.resolve_cwd()?;
    global.check_paths_contained(&cwd, &paths)?;
    // Read --files-from once (including stdin `-`); do not re-read empty stdin.
    let files_from_list = global.read_files_from()?;
    let charset_paths = files_from_list.as_deref().unwrap_or(&paths);
    let preflight = match super::charset::preflight_declared(
        charset_paths,
        &cwd,
        global.respect_editorconfig,
    ) {
        Ok(decoded) => decoded,
        Err(fatal) => {
            global.emit_error_json_kind(Some(fatal.kind), &fatal.msg)?;
            return Ok(exit::FAILURE);
        }
    };
    if preflight.is_empty()
        && let Some(err) = crate::ops::file::sole_explicit_non_text_for_scan(
            &paths,
            files_from_list.as_deref(),
            &cwd,
        )
    {
        {
            let kind = crate::fallback::error_kind_str(&err).unwrap_or("invalid_input");
            let msg = crate::exit::agent_error_message(&err);
            global.emit_error_json_kind(Some(kind), &msg)?;
        }
        return Ok(crate::exit::FAILURE);
    }
    let skipped = if files_from_list.is_some() {
        files_from_list
            .as_ref()
            .and_then(|files| crate::files::explicit_paths_missing_entries(&cwd, files))
    } else {
        crate::files::scan_missing_entries(global, &cwd, &paths)?
    };
    let glob_matcher = crate::build_glob_matcher_from_global(global)?;
    let fix_file_paths = crate::files::collect_file_paths_opts_with_list(
        &paths,
        global,
        true,
        Some(&cwd),
        files_from_list.as_deref(),
        None,
    )?;
    // Collapse `..` after a directory symlink before the read. The joined
    // spelling is not the file Windows opens, and the later write follows
    // that spelling onto the resolved file.
    let fix_file_paths = fix_file_paths
        .iter()
        .map(|path| {
            crate::containment::path_for_io_entry(path)
                .map_err(|err| anyhow::anyhow!("failed to resolve path {}: {err}", path.display()))
        })
        .collect::<anyhow::Result<Vec<_>>>()?;
    // Empty --files-from is invalid_input, not a successful no-op (#1796).
    crate::files::ensure_files_from_nonempty(global, &fix_file_paths)?;
    let glob_roots = crate::collect_glob_roots_from_global(&paths, global, Some(&cwd))?;

    let line_range = lines
        .as_deref()
        .map(crate::ops::read::parse_line_range)
        .transpose()?;

    let quiet = global.quiet || global.json || global.jsonl;
    let dedent_ref = dedent.as_deref();
    let indent_ref = indent.as_deref();
    // policy_from_flags reads ensure/trim/eol from GlobalFlags. Overlay the
    // effective tidy defaults (and keep editorconfig opt-in from the caller).
    let policy_global = GlobalFlags {
        ensure_final_newline: policy_flags.ensure_final_newline,
        trim_trailing_whitespace: policy_flags.trim_trailing_whitespace,
        normalize_eol: policy_flags.normalize_eol,
        collapse_blanks: policy_flags.collapse_blanks,
        respect_editorconfig: global.respect_editorconfig,
        quiet: global.quiet,
        ..GlobalFlags::default()
    };

    let fatal_slot = std::sync::Mutex::new(None);
    let decoded_slot = std::sync::Mutex::new(std::collections::HashMap::<
        String,
        crate::write::Utf16Endian,
    >::new());
    let dirty: Vec<(String, String, String)> = crate::par_process_files(
        &fix_file_paths,
        glob_matcher.as_ref(),
        &glob_roots,
        |file_path| {
            let declared =
                match super::charset::declared_for(file_path, policy_global.respect_editorconfig) {
                    Ok(declared) => declared,
                    Err(fatal) => {
                        super::charset::record_fatal(&fatal_slot, fatal);
                        return None;
                    }
                };
            let loaded = match super::charset::read_for_tidy(file_path, &declared, quiet) {
                Ok(Some(loaded)) => loaded,
                Ok(None) => return None,
                Err(fatal) => {
                    super::charset::record_fatal(&fatal_slot, fatal);
                    return None;
                }
            };
            let mut policy = policy_from_flags(&policy_global, Some(file_path));
            let original = loaded.text;
            let charset = if loaded.utf16.is_some() {
                crate::write::CharsetMode::Keep
            } else {
                policy.charset
            };
            policy.charset = crate::write::CharsetMode::Keep;
            let mut fixed = apply_policy(&original, &policy).into_owned();
            // Default tidy (no --normalize-eol) unmixes so tidy check is clean.
            // Explicit keep / lf / crlf / cr leaves this to normalize_eol.
            if policy_flags.normalize_eol.is_none() {
                fixed = crate::write::unmix_eol(&fixed).into_owned();
            }
            if let Some(spec) = dedent_ref {
                fixed = crate::write::dedent_content(&fixed, spec, line_range);
            }
            if let Some(spec) = indent_ref {
                fixed = crate::write::indent_content(&fixed, spec, line_range);
            }
            fixed = crate::write::apply_charset(&fixed, charset).into_owned();
            // Charset on an empty file is only a BOM; apply efn after so
            // utf-8-bom + insert_final_newline is BOM then EOL (#2373 / #2494).
            if policy.ensure_final_newline {
                fixed =
                    crate::write::ensure_final_newline(&fixed, policy.normalize_eol).into_owned();
            }
            if fixed == *original {
                return None;
            }
            let rel_path = file_path
                .strip_prefix(&cwd)
                .unwrap_or(file_path)
                .to_string_lossy()
                .to_string();
            if let Some(endian) = loaded.utf16 {
                decoded_slot
                    .lock()
                    .unwrap_or_else(|err| err.into_inner())
                    .insert(rel_path.clone(), endian);
            }
            Some((rel_path, original, fixed))
        },
    );

    crate::verbose!("tidy: {} file(s) need fixing", dirty.len());
    if let Some(fatal) = fatal_slot
        .into_inner()
        .unwrap_or_else(|err| err.into_inner())
    {
        global.emit_error_json_kind(Some(fatal.kind), &fatal.msg)?;
        return Ok(crate::exit::FAILURE);
    }
    let decoded_rel = decoded_slot
        .into_inner()
        .unwrap_or_else(|err| err.into_inner());
    if dirty.is_empty() {
        let all_missing = if let Some(ref files) = files_from_list {
            crate::files::all_explicit_paths_missing(files, Some(&cwd))
        } else {
            crate::files::all_scan_targets_missing(global, &paths, Some(&cwd))?
        };
        if all_missing {
            let msg = format!(
                "no such file or directory: {}",
                global.path_scope_description(&paths)
            );
            global.emit_error_json_kind(Some("not_found"), &msg)?;
            return Ok(exit::FAILURE);
        }
        // Sole re-check after scan (covers rare races); files_from already above.
        // A decoded UTF-16 file must not fall through to the NUL probe.
        if preflight.is_empty()
            && let Some(err) = crate::ops::file::sole_explicit_non_text_for_scan(
                &paths,
                files_from_list.as_deref(),
                &cwd,
            )
        {
            {
                let kind = crate::fallback::error_kind_str(&err).unwrap_or("invalid_input");
                let msg = crate::exit::agent_error_message(&err);
                global.emit_error_json_kind(Some(kind), &msg)?;
            }
            return Ok(exit::FAILURE);
        }
        // Dir walk: unreadable must not look like "already tidy".
        if let Some(err) = crate::ops::file::empty_scan_masked_by_unreadable(&fix_file_paths, &cwd)
        {
            global.emit_error_json_kind(Some("invalid_input"), &err.msg)?;
            return Ok(exit::FAILURE);
        }
        let refuse_paths: &[String] = files_from_list.as_deref().unwrap_or(&paths);
        let refused = super::charset::without_decoded_refusals(
            crate::ops::file::explicit_multi_path_non_text_refused(refuse_paths, &cwd),
            &preflight,
            &cwd,
        );
        emit_tidy_fix_output(global, &[], None, Some(false), None, skipped, refused)?;
        return Ok(exit::SUCCESS);
    }

    let dirty_rel_paths: Vec<String> = dirty.iter().map(|(p, _, _)| p.clone()).collect();
    let precomputed = dirty;
    let guard = global.workspace_guard(&cwd)?;
    let mut decoded_utf16 = std::collections::HashMap::new();
    for (rel, endian) in decoded_rel {
        decoded_utf16.insert(cwd.join(rel), endian);
    }
    let options = ExecuteOptions::from_global(&cwd, global, guard.as_ref())
        .skip_write_policy()
        .with_decoded_utf16(decoded_utf16);
    let result = crate::tx::engine::stage(WriteRequest {
        source: WriteSource::Precomputed(precomputed),
        options,
    })?;

    let refuse_paths: &[String] = files_from_list.as_deref().unwrap_or(&paths);
    let refused = super::charset::without_decoded_refusals(
        crate::ops::file::explicit_multi_path_non_text_refused(refuse_paths, &cwd),
        &preflight,
        &cwd,
    );
    tidy_fix_output(global, result, &dirty_rel_paths, &cwd, skipped, refused)
}
