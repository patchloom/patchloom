//! `tidy check`: scan files for newline, EOL, and trailing-whitespace issues.

use crate::cli::global::GlobalFlags;
use serde::Serialize;
use std::path::Path;

/// A single tidy issue found in a file.
#[derive(Debug, Clone, Serialize)]
pub struct TidyIssue {
    pub path: String,
    pub issue: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
}

#[cfg_attr(not(test), allow(dead_code))]
pub(super) fn check_file(
    path: &Path,
    quiet: bool,
    eol_target: Option<crate::write::EolMode>,
    check_trailing_ws: bool,
    charset: crate::write::CharsetMode,
) -> Vec<TidyIssue> {
    let Some(text) = crate::files::read_text_file_logged(path, "tidy", quiet) else {
        return Vec::new();
    };
    issues_in_text(path, &text, eol_target, check_trailing_ws, charset)
}

pub(super) fn issues_in_text(
    path: &Path,
    text: &str,
    eol_target: Option<crate::write::EolMode>,
    check_trailing_ws: bool,
    charset: crate::write::CharsetMode,
) -> Vec<TidyIssue> {
    let data = text.as_bytes();

    let path_str = path.to_string_lossy().into_owned();
    let mut issues = Vec::new();

    match charset {
        crate::write::CharsetMode::Unsupported(name) => {
            issues.push(TidyIssue {
                path: path_str.clone(),
                issue: unsupported_charset_issue(name),
                line: None,
            });
        }
        crate::write::CharsetMode::Utf8Bom if !text.starts_with('\u{feff}') => {
            issues.push(TidyIssue {
                path: path_str.clone(),
                issue: "missing UTF-8 BOM",
                line: None,
            });
        }
        crate::write::CharsetMode::Utf8 if text.starts_with('\u{feff}') => {
            issues.push(TidyIssue {
                path: path_str.clone(),
                issue: "unexpected UTF-8 BOM",
                line: None,
            });
        }
        _ => {}
    }

    // Check missing final newline. A trailing CR counts when that is the file EOL.
    let eol = crate::write::detect_eol(text);
    let has_final_newline = data.ends_with(b"\n") || (eol == "\r" && data.ends_with(b"\r"));
    if !data.is_empty() && !has_final_newline {
        issues.push(TidyIssue {
            path: path_str.clone(),
            issue: "missing final newline",
            line: None,
        });
    }

    // Mixed endings are a default-check issue. Explicit `--normalize-eol keep`
    // opts out (matching default tidy fix, which unmixes only when keep is
    // not set).
    let has_crlf = memchr::memmem::find(data, b"\r\n").is_some();
    let has_bare_lf = memchr::memchr_iter(b'\n', data).any(|i| i == 0 || data[i - 1] != b'\r');
    if has_crlf && has_bare_lf && !matches!(eol_target, Some(crate::write::EolMode::Keep)) {
        issues.push(TidyIssue {
            path: path_str.clone(),
            issue: "mixed line endings",
            line: None,
        });
    }

    // Check EOL normalization target: if the user specified --normalize-eol,
    // flag files whose line endings don't match the target even when they are
    // internally consistent (i.e. not "mixed").
    if let Some(target) = eol_target {
        let has_cr_only =
            memchr::memchr_iter(b'\r', data).any(|i| i + 1 >= data.len() || data[i + 1] != b'\n');
        match target {
            crate::write::EolMode::Lf => {
                if has_crlf || has_cr_only {
                    issues.push(TidyIssue {
                        path: path_str.clone(),
                        issue: "line endings need normalization to LF",
                        line: None,
                    });
                }
            }
            crate::write::EolMode::Crlf => {
                if has_bare_lf || has_cr_only {
                    issues.push(TidyIssue {
                        path: path_str.clone(),
                        issue: "line endings need normalization to CRLF",
                        line: None,
                    });
                }
            }
            crate::write::EolMode::Cr => {
                if has_crlf || has_bare_lf {
                    issues.push(TidyIssue {
                        path: path_str.clone(),
                        issue: "line endings need normalization to CR",
                        line: None,
                    });
                }
            }
            crate::write::EolMode::Keep => {}
        }
    }

    // Check trailing whitespace per line (skip when editorconfig says
    // trim_trailing_whitespace = false for this file type).
    if !check_trailing_ws {
        return issues;
    }
    for (line_idx, line) in crate::ops::file::text_lines(text).enumerate() {
        if line.is_empty() {
            continue;
        }
        if matches!(line.as_bytes().last(), Some(b' ' | b'\t')) {
            issues.push(TidyIssue {
                path: path_str.clone(),
                issue: "trailing whitespace",
                line: Some(line_idx + 1), // 1-based
            });
        }
    }

    issues
}

fn unsupported_charset_issue(name: &'static str) -> &'static str {
    match name {
        "utf-16le" => "editorconfig charset 'utf-16le' is not supported; use utf-8 or utf-8-bom",
        "utf-16be" => "editorconfig charset 'utf-16be' is not supported; use utf-8 or utf-8-bom",
        _ => "editorconfig charset is not supported; use utf-8 or utf-8-bom",
    }
}

/// First walk plus issues. Remask reuses `scanned`; keep this off the
/// public [`TidyIssue`] surface (crate-private, not a library type).
pub(crate) struct CollectedIssues {
    pub issues: Vec<TidyIssue>,
    pub scanned: Vec<std::path::PathBuf>,
    pub fatal: Option<super::charset::TidyFatal>,
    pub decoded: std::collections::HashSet<std::path::PathBuf>,
}

/// Collect all issues from the given paths, honouring .gitignore and optional
/// glob filtering.  Uses `collect_file_paths_opts` with `include_hidden=true`
/// so dotfiles are also checked.  File scanning is parallelized.
#[cfg_attr(not(test), allow(dead_code))]
pub(super) fn collect_issues(
    paths: &[String],
    global: &GlobalFlags,
) -> anyhow::Result<Vec<TidyIssue>> {
    Ok(collect_issues_with_list(paths, global, None)?.issues)
}

/// Like [`collect_issues`], with a pre-read `--files-from` list (stdin once).
/// Returns the first walk so empty-scan remask can reuse it.
pub(crate) fn collect_issues_with_list(
    paths: &[String],
    global: &GlobalFlags,
    files_from_preload: Option<&[String]>,
) -> anyhow::Result<CollectedIssues> {
    let cwd = global.resolve_cwd()?;
    global.check_paths_contained(&cwd, paths)?;
    let glob_matcher = crate::build_glob_matcher_from_global(global)?;
    let file_paths = crate::files::collect_file_paths_opts_with_list(
        paths,
        global,
        true,
        Some(&cwd),
        files_from_preload,
        None,
    )?;
    // Same entry resolve as tidy fix, so check does not report the lexical file.
    let file_paths = file_paths
        .iter()
        .map(|path| {
            crate::containment::path_for_io_entry(path)
                .map_err(|err| anyhow::anyhow!("failed to resolve path {}: {err}", path.display()))
        })
        .collect::<anyhow::Result<Vec<_>>>()?;
    // Empty --files-from must not report ok:true / zero issues (#1796).
    crate::files::ensure_files_from_nonempty(global, &file_paths)?;
    let glob_roots = crate::collect_glob_roots_from_global(paths, global, Some(&cwd))?;

    let quiet = global.quiet || global.json || global.jsonl;
    let eol_target = global.normalize_eol;
    let respect_ec = global.respect_editorconfig;
    let fatal_slot = std::sync::Mutex::new(None);
    let decoded_slot = std::sync::Mutex::new(std::collections::HashSet::new());
    let file_issues: Vec<Vec<TidyIssue>> =
        crate::par_process_files(&file_paths, glob_matcher.as_ref(), &glob_roots, |path| {
            let declared = match super::charset::declared_for(path, respect_ec) {
                Ok(declared) => declared,
                Err(fatal) => {
                    super::charset::record_fatal(&fatal_slot, fatal);
                    return None;
                }
            };
            let loaded = match super::charset::read_for_tidy(path, &declared, quiet) {
                Ok(Some(loaded)) => loaded,
                Ok(None) => return None,
                Err(fatal) => {
                    super::charset::record_fatal(&fatal_slot, fatal);
                    return None;
                }
            };
            if loaded.utf16.is_some() {
                decoded_slot
                    .lock()
                    .unwrap_or_else(|err| err.into_inner())
                    .insert(path.to_path_buf());
            }
            let (file_eol_target, check_trailing_ws, charset) = if respect_ec {
                if eol_target.is_none() {
                    (declared.eol, declared.trim, declared.mode)
                } else {
                    (eol_target, true, declared.mode)
                }
            } else {
                (eol_target, true, crate::write::CharsetMode::Keep)
            };
            let charset = if loaded.utf16.is_some() {
                crate::write::CharsetMode::Keep
            } else {
                charset
            };
            let issues = issues_in_text(
                path,
                &loaded.text,
                file_eol_target,
                check_trailing_ws,
                charset,
            );
            if issues.is_empty() {
                None
            } else {
                Some(issues)
            }
        });

    let mut issues: Vec<TidyIssue> = file_issues.into_iter().flatten().collect();
    // IO uses the resolved path. JSON and text name the path under cwd,
    // matching tidy fix (`note.txt`, not the absolute temp path).
    for issue in &mut issues {
        let as_path = Path::new(&issue.path);
        if let Ok(rel) = as_path.strip_prefix(&cwd) {
            issue.path = rel.to_string_lossy().into_owned();
        }
    }

    Ok(CollectedIssues {
        issues,
        scanned: file_paths,
        fatal: fatal_slot
            .into_inner()
            .unwrap_or_else(|err| err.into_inner()),
        decoded: decoded_slot
            .into_inner()
            .unwrap_or_else(|err| err.into_inner()),
    })
}

/// JSON wrapper for tidy check output.
#[derive(Debug, Serialize)]
struct TidyCheckOutput {
    ok: bool,
    issue_count: usize,
    issues: Vec<TidyIssue>,
    /// When issues exist: `changes_detected` so agents can branch without
    /// scraping `issue_count` (parity with search `--assert-count` JSON).
    #[serde(skip_serializing_if = "Option::is_none")]
    status: Option<&'static str>,
    /// Set with [`Self::status`] when `ok` is false due to tidy issues.
    #[serde(skip_serializing_if = "Option::is_none")]
    error_kind: Option<&'static str>,
    /// Paths from `--files-from` that were missing (agent honesty).
    #[serde(skip_serializing_if = "Option::is_none")]
    skipped: Option<Vec<String>>,
    /// Explicit multi-path co-targets soft-skipped (e.g. binary).
    #[serde(skip_serializing_if = "Option::is_none")]
    refused: Option<Vec<crate::ops::file::PathRefused>>,
}

/// Render issues to stdout.
///
/// Structured modes propagate serialize errors (`?`) instead of discarding
/// them (`let _ =` / `if let Ok`), so `--json`/`--jsonl` never looks empty
/// while the exit code still reports issues (#1651 class).
pub(super) fn render_issues(
    issues: &[TidyIssue],
    global: &GlobalFlags,
    skipped: Option<Vec<String>>,
    refused: Option<Vec<crate::ops::file::PathRefused>>,
) -> anyhow::Result<()> {
    if global.json {
        let dirty = !issues.is_empty();
        let output = TidyCheckOutput {
            ok: !dirty,
            issue_count: issues.len(),
            issues: issues.to_vec(),
            status: dirty.then_some("changes_detected"),
            error_kind: dirty.then_some("changes_detected"),
            skipped,
            refused,
        };
        global.emit_json(&output)?;
    } else if global.jsonl {
        // Stream issues, then dirty summary so agents that only parse stdout
        // still see error_kind / skipped / refused (parity with --json).
        global.emit_json_items(issues)?;
        let dirty = !issues.is_empty();
        global.emit_json(&serde_json::json!({
            "type": "summary",
            "ok": !dirty,
            "issue_count": issues.len(),
            "status": if dirty { Some("changes_detected") } else { None::<&str> },
            "error_kind": if dirty { Some("changes_detected") } else { None::<&str> },
            "skipped": skipped,
            "refused": refused,
        }))?;
    } else {
        for issue in issues {
            let line = if let Some(line) = issue.line {
                format!("{}:{}: {}", issue.path, line, issue.issue)
            } else {
                format!("{}: {}", issue.path, issue.issue)
            };
            if !crate::json_emit::write_stdout_ignore_epipe(line.as_bytes(), true)? {
                break;
            }
        }
    }
    Ok(())
}

/// Run `tidy check` for the given paths.
pub(super) fn run_check(paths: &[String], global: &GlobalFlags) -> anyhow::Result<u8> {
    use crate::exit;
    crate::verbose!("tidy: checking {} path(s)", paths.len());
    let cwd = global.resolve_cwd()?;
    if crate::files::all_scan_targets_missing(global, paths, Some(&cwd))? {
        let msg = format!(
            "no such file or directory: {}",
            global.path_scope_description(paths)
        );
        global.emit_error_json_kind(Some("not_found"), &msg)?;
        return Ok(exit::FAILURE);
    }
    // Read --files-from once (including stdin `-`); do not re-read empty stdin.
    let files_from_list = global.read_files_from()?;
    let charset_paths = files_from_list.as_deref().unwrap_or(paths);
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
            paths,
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
    let skipped = if files_from_list.is_some() {
        files_from_list
            .as_ref()
            .and_then(|files| crate::files::explicit_paths_missing_entries(&cwd, files))
    } else {
        crate::files::scan_missing_entries(global, &cwd, paths)?
    };
    let refuse_paths: &[String] = files_from_list.as_deref().unwrap_or(paths);
    let refused = crate::ops::file::explicit_multi_path_non_text_refused(refuse_paths, &cwd);
    let CollectedIssues {
        issues,
        scanned,
        fatal,
        decoded,
    } = collect_issues_with_list(paths, global, files_from_list.as_deref())?;
    if let Some(fatal) = fatal {
        global.emit_error_json_kind(Some(fatal.kind), &fatal.msg)?;
        return Ok(exit::FAILURE);
    }
    let mut decoded = decoded;
    decoded.extend(preflight);
    let refused = super::charset::without_decoded_refusals(refused, &decoded, &cwd);
    if let Some(issue) = issues.iter().find(|i| {
        i.issue.starts_with("editorconfig charset") && i.issue.contains("is not supported")
    }) {
        global.emit_error_json_kind(Some("invalid_input"), issue.issue)?;
        return Ok(exit::FAILURE);
    }
    if issues.is_empty() {
        // Unreadable paths soft-skipped as "clean" would mask permission failures.
        // Reuse the first walk; do not collect_file_paths again on a clean tree.
        if let Some(err) = crate::ops::file::empty_scan_masked_by_unreadable(&scanned, &cwd) {
            global.emit_error_json_kind(Some("invalid_input"), &err.msg)?;
            return Ok(exit::FAILURE);
        }
    }
    if !global.quiet || global.json || global.jsonl {
        render_issues(&issues, global, skipped, refused)?;
    }
    if issues.is_empty() {
        Ok(exit::SUCCESS)
    } else {
        Ok(exit::CHANGES_DETECTED)
    }
}
