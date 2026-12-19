//! size-waiver: accepted single-domain bulk (policy #1408). CLI replace scan,
//! context/fuzzy routing, and agent JSON honesty for matches/refuses is one unit.

use crate::cli::global::GlobalFlags;
use crate::diff::render_diffs_colored;
use crate::exit;
use crate::ops::replace::{
    compile_replace_regex, count_nth_candidates, replace_content, replace_whole_lines,
};
use crate::tx::engine::WriteSource;
use clap::Args;
use serde::Serialize;
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Args)]
#[command(after_help = "\
EXAMPLES:
  patchloom replace 'old_name' --new 'new_name' src/
  patchloom replace 'http://' --new 'https://' src/ --apply
  patchloom replace 'v1\\.0' --new 'v2.0' --regex README.md
  patchloom replace 'use std::io;' --insert-after 'use std::fs;' src/main.rs --apply
  patchloom replace 'fn main() {' --insert-before '// entry' src/main.rs --apply")]
pub struct ReplaceArgs {
    /// Pattern to find.
    pub old: String,
    /// Text to replace with.
    #[arg(long)]
    pub new: Option<String>,
    // ref:replace-mode:insert-before
    /// Insert text before each match instead of replacing.
    #[arg(long, conflicts_with = "insert_after")]
    pub insert_before: Option<String>,
    // ref:replace-mode:insert-after
    /// Insert text after each match instead of replacing.
    #[arg(long, conflicts_with = "insert_before")]
    pub insert_after: Option<String>,
    /// Paths to operate on.
    pub paths: Vec<String>,
    /// Treat pattern as a literal string (default).
    #[arg(long, short = 'F')]
    pub literal: bool,
    // ref:replace-mode:regex
    /// Treat pattern as a regex.
    #[arg(long)]
    pub regex: bool,
    // ref:replace-mode:if-exists
    /// Return success even if no matches found (idempotent mode).
    #[arg(long)]
    pub if_exists: bool,
    // ref:replace-mode:multiline
    /// Enable multiline matching (dot matches newlines in regex mode).
    #[arg(long, short = 'U')]
    pub multiline: bool,
    // ref:replace-mode:nth
    /// Replace only the Nth occurrence (1-based).
    #[arg(long)]
    pub nth: Option<usize>,
    // ref:replace-mode:case-insensitive
    /// Case-insensitive matching.
    #[arg(long, short = 'i')]
    pub case_insensitive: bool,
    // ref:replace-mode:whole-line
    /// Replace the entire line containing each match, not just the matched span.
    /// Useful for deleting lines (--whole-line --new '') or replacing full lines.
    #[arg(long, short = 'L')]
    pub whole_line: bool,
    // ref:replace-mode:word-boundary
    /// Match only at word boundaries. Prevents 'SetupFile' from matching
    /// inside 'BenchSetupFile'. The pattern is auto-escaped for regex
    /// metacharacters before wrapping with \\b anchors.
    #[arg(long, short = 'w')]
    pub word_boundary: bool,
    // ref:replace-mode:range
    /// Restrict matching to a line range (e.g. '10:50' or '10-50'). 1-based,
    /// inclusive. Requires `--whole-line` (substring replace within a range is
    /// not supported).
    #[arg(long, short = 'R')]
    pub range: Option<String>,
    // ref:replace-mode:before-context
    /// Context line(s) before the target for anchor-based disambiguation.
    /// When the pattern matches multiple times, the match nearest to this
    /// context is selected. Falls back to fuzzy anchor matching when the
    /// exact text is not found.
    #[arg(long)]
    pub before_context: Option<String>,
    // ref:replace-mode:after-context
    /// Context line(s) after the target for anchor-based disambiguation.
    /// When the pattern matches multiple times, the match nearest to this
    /// context is selected. Falls back to fuzzy anchor matching when the
    /// exact text is not found.
    #[arg(long)]
    pub after_context: Option<String>,
    // ref:replace-mode:unique
    /// Fail if the pattern matches more than once in any single file.
    /// Enforces unambiguous edits by returning exit code 5 (AMBIGUOUS)
    /// when multiple matches exist.
    #[arg(long, short = 'u')]
    pub unique: bool,
    // ref:replace-mode:require-change
    /// Fail when the pattern matches zero times (same as default CLI no-match
    /// exit, but explicit for plan/MCP parity and agents). Softened by
    /// `--if-exists`.
    #[arg(long)]
    pub require_change: bool,
    // ref:replace-mode:command-position
    /// Only replace tokens in shell command position (invocable names after
    /// `sudo`/`timeout`/`cmd /c`/`powershell -Command`/`chpst`/`envdir`/etc.;
    /// not arguments like `uv pip` or longer words like `pipenv`). Literal
    /// only; cannot combine with regex/word-boundary/multiline/nth/insert/context.
    #[arg(long)]
    pub command_position: bool,
    // ref:replace-mode:fuzzy
    /// When exact match fails, try fuzzy/similarity fallback (and when
    /// `--before-context` / `--after-context` is set). Literal only.
    /// Default is fail-closed (#1758): without `--allow-absent-old`, reports
    /// the best candidate (`matched_text` / `refused[]`) and does not write.
    /// With `--allow-absent-old`, always check JSON `matched_text`: a high
    /// score can still rewrite a different live span than `--old` (#1736).
    #[arg(long)]
    pub fuzzy: bool,
    // ref:replace-mode:min-fuzzy-score
    /// Reject fuzzy matches below this score (0.0..=1.0). Exact and anchored
    /// matches are unaffected. Does not prove the matched span is the intended
    /// target; inspect JSON `matched_text`. Plan/MCP field name: `min_fuzzy_score`
    /// (#1687, #1736).
    #[arg(long, value_name = "SCORE")]
    pub min_fuzzy_score: Option<f64>,
    // ref:replace-mode:allow-absent-old
    /// Allow fuzzy/similarity to rewrite a nearby live span when exact `--old`
    /// is not in the file. Default is fail-closed (#1758): report the best
    /// candidate without writing. Anchored context matches still apply.
    /// Plan/MCP field: `allow_absent_old`.
    #[arg(long)]
    pub allow_absent_old: bool,
    #[command(flatten)]
    pub write: crate::cli::global::WriteFlags,
}

#[derive(Debug, Clone, Serialize)]
struct ReplaceFileResult {
    path: String,
    match_count: usize,
    /// How the match was resolved (`exact` / `fuzzy` / `anchored`). #1669
    #[serde(skip_serializing_if = "Option::is_none")]
    match_mode: Option<&'static str>,
    /// Similarity score when match_mode is fuzzy.
    #[serde(skip_serializing_if = "Option::is_none")]
    match_score: Option<f64>,
    /// Text actually matched for fuzzy/anchored (may differ from `--old`). #1736
    #[serde(skip_serializing_if = "Option::is_none")]
    matched_text: Option<String>,
}

#[derive(Debug, Serialize)]
struct ReplaceOutput {
    ok: bool,
    match_count: usize,
    file_count: usize,
    files: Vec<ReplaceFileResult>,
    #[serde(skip_serializing_if = "Option::is_none")]
    diff: Option<String>,
    /// Set when the pattern matched but every replacement was identical (no writes).
    #[serde(skip_serializing_if = "Option::is_none")]
    identity: Option<bool>,
    /// Whether bytes were written (#1808). `false` for `--check`/preview.
    #[serde(skip_serializing_if = "Option::is_none")]
    applied: Option<bool>,
    /// Backup session id after a successful apply (#1802).
    #[serde(skip_serializing_if = "Option::is_none")]
    backup_session: Option<String>,
    /// Machine-readable failure kind for agents (`no_matches`, `ambiguous`),
    /// aligned with tx JSON `error_kind`. Omitted on success.
    #[serde(skip_serializing_if = "Option::is_none")]
    error_kind: Option<&'static str>,
    /// Human/agent diagnostic on failure (floor reject, did-you-mean prose).
    /// Mirrors tx JSON `error` for soft no-matches (#1754).
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
    /// Aggregate match strategy when all files share one mode (#1669).
    #[serde(skip_serializing_if = "Option::is_none")]
    match_mode: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    match_score: Option<f64>,
    /// First-file fuzzy/anchored matched span when `file_count == 1` (#1736).
    #[serde(skip_serializing_if = "Option::is_none")]
    matched_text: Option<String>,
    /// Did-you-mean candidates on soft no-match (literal patterns only).
    /// Agents should prefer this over scraping the English error string.
    #[serde(skip_serializing_if = "Option::is_none")]
    similar_targets: Option<Vec<String>>,
    /// Paths from `--files-from` that were missing or unreadable and soft-skipped.
    /// Present under `--json` even when `--quiet` suppresses stderr (#1756).
    #[serde(skip_serializing_if = "Option::is_none")]
    skipped: Option<Vec<String>>,
    /// Files where fuzzy/similarity found a candidate but did not write
    /// (exact old absent without `allow_absent_old`). Present on partial multi-file
    /// success so agents do not treat overall ok as full coverage.
    #[serde(skip_serializing_if = "Option::is_none")]
    refused: Option<Vec<RefuseFileResult>>,
}

/// Per-file soft refuse honesty (fuzzy fail-closed without a write).
#[derive(Debug, Clone, Serialize)]
struct RefuseFileResult {
    path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    match_mode: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    match_score: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    matched_text: Option<String>,
    /// Machine-readable reason (`exact_old_absent`).
    reason: &'static str,
}

/// Human line for one refused path. The fuzzy flag applies only when a
/// candidate was found and not written (`exact_old_absent`).
fn format_refused_line(path: &str, reason: &str) -> String {
    if reason == "exact_old_absent" {
        format!("refused {path}: {reason} (use --allow-absent-old to apply fuzzy candidate)")
    } else {
        format!("refused {path}: {reason}")
    }
}

/// Result of processing a single file.
struct FileReplacement {
    path: String,
    /// Relative path for display in diffs and JSON output.
    display_path: String,
    original: String,
    replaced: String,
    match_count: usize,
    match_mode: Option<&'static str>,
    match_score: Option<f64>,
    matched_text: Option<String>,
}

fn match_mode_str(mode: crate::api::MatchMode) -> &'static str {
    crate::tx::match_mode_label(mode)
}

/// Best-effort "did you mean?" candidates for a soft no-match (literal only).
///
/// Samples up to five files from the **first** replace scan so the miss path
/// does not walk the tree again. Agents branch on structured `similar_targets`
/// without scraping English.
fn similar_targets_for_no_match(
    args: &ReplaceArgs,
    scanned: &[std::path::PathBuf],
) -> Option<Vec<String>> {
    if args.regex {
        return None;
    }
    for f in scanned.iter().take(5) {
        // SoftSkip multi-path scan (#1894); binary/invalid UTF-8 skipped.
        let Some(content) = crate::files::read_text_file(f) else {
            continue;
        };
        let similar = crate::fallback::find_similar_targets(&content, &args.old, 3);
        if !similar.is_empty() {
            return Some(similar);
        }
    }
    None
}

/// Parse `--range` argument into (start, optional_end). Reuses the line-range
/// parser from the read command.
fn parse_range_arg(spec: Option<&str>) -> anyhow::Result<Option<(usize, Option<usize>)>> {
    match spec {
        None => Ok(None),
        Some(s) => {
            let (start, end) = crate::cmd::read::parse_line_range(s)?;
            Ok(Some((start, end)))
        }
    }
}

/// Per-file `--nth` candidate total from the first content read (#2549).
struct NthCandidateCount {
    display_path: String,
    total: usize,
}

/// One replace scan: matches, explicit-list refuses, and the walked paths.
///
/// `file_paths` is the first walk. Miss-path unreadable masking and similar
/// target sampling reuse it instead of calling `collect_file_paths` again.
struct ReplacementScan {
    replacements: Vec<FileReplacement>,
    zero_match_refused: Option<Vec<RefuseFileResult>>,
    file_paths: Vec<std::path::PathBuf>,
    nth_candidates: Vec<NthCandidateCount>,
}

/// Explicit file list: `--files-from`, or no directory roots among positionals.
fn replace_scan_is_explicit_files(
    args: &ReplaceArgs,
    global: &GlobalFlags,
    cwd: &std::path::Path,
) -> bool {
    if global.files_from.is_some() {
        true
    } else if args.paths.is_empty() {
        false
    } else {
        args.paths.iter().all(|p| !cwd.join(p).is_dir())
    }
}

/// Walk files and collect replacements using parallel file processing.
///
/// Includes identity matches (`new == old`) so callers can enforce `--unique`
/// and distinguish "pattern found" from "pattern absent" before filtering.
///
/// Second return value is exact zero-match `refused[]` for explicit file lists
/// (#1792), built from the same path walk so `--files-from -` is not re-read.
#[cfg_attr(not(test), allow(dead_code))]
fn collect_replacements(
    args: &ReplaceArgs,
    global: &GlobalFlags,
) -> anyhow::Result<(Vec<FileReplacement>, Option<Vec<RefuseFileResult>>)> {
    let scan = collect_replacements_with_list(args, global, None)?;
    Ok((scan.replacements, scan.zero_match_refused))
}

/// Walk root when an explicit `..` spelling names a file.
///
/// The walker drops a lexical-absent root, so `path_for_io_entry` never
/// sees it. `None` leaves the spelling alone (glob, no `..`, or not a file).
fn resolved_file_walk_root(cwd: &Path, spelling: &str) -> anyhow::Result<Option<String>> {
    if crate::files::looks_like_glob_dest(spelling) {
        return Ok(None);
    }
    let spelling_path = Path::new(spelling);
    if !spelling_path
        .components()
        .any(|component| matches!(component, Component::ParentDir))
    {
        return Ok(None);
    }
    let joined = if spelling_path.is_absolute() {
        spelling_path.to_path_buf()
    } else {
        cwd.join(spelling_path)
    };
    let resolved = crate::containment::path_for_io_entry(&joined)
        .map_err(|err| anyhow::anyhow!("failed to resolve path {spelling}: {err}"))?;
    if !resolved.is_file() {
        return Ok(None);
    }
    // Stage the resolved file. A lexical pop would edit the outside decoy.
    match resolved.strip_prefix(cwd) {
        Ok(rel) if !rel.as_os_str().is_empty() => Ok(Some(rel.to_string_lossy().into_owned())),
        _ => Ok(Some(resolved.to_string_lossy().into_owned())),
    }
}

fn rewrite_dotdot_file_roots(cwd: &Path, spellings: &[String]) -> anyhow::Result<Vec<String>> {
    let mut out = Vec::with_capacity(spellings.len());
    for spelling in spellings {
        if let Some(root) = resolved_file_walk_root(cwd, spelling)? {
            out.push(root);
        } else {
            out.push(spelling.clone());
        }
    }
    Ok(out)
}

fn any_dotdot_spelling_names_file(cwd: &Path, spellings: &[String]) -> anyhow::Result<bool> {
    for spelling in spellings {
        if resolved_file_walk_root(cwd, spelling)?.is_some() {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Drop `..` spellings that already name a file so JSON `skipped` does not
/// claim the resolved file is missing.
fn retain_skipped_without_resolved_files(
    cwd: &Path,
    skipped: Option<Vec<String>>,
) -> anyhow::Result<Option<Vec<String>>> {
    let Some(entries) = skipped else {
        return Ok(None);
    };
    let mut kept = Vec::new();
    for entry in entries {
        if resolved_file_walk_root(cwd, &entry)?.is_some() {
            continue;
        }
        kept.push(entry);
    }
    if kept.is_empty() {
        Ok(None)
    } else {
        Ok(Some(kept))
    }
}

fn collect_replacements_with_list(
    args: &ReplaceArgs,
    global: &GlobalFlags,
    files_from_preload: Option<&[String]>,
) -> anyhow::Result<ReplacementScan> {
    let cwd = global.resolve_cwd()?;
    let glob_matcher = crate::build_glob_matcher_from_global(global)?;
    // Files-from replaces positionals. Do not rewrite `args.paths` in that case.
    let rewritten_positionals;
    let rewritten_preload;
    let (walk_paths, walk_preload) = if let Some(list) = files_from_preload {
        rewritten_preload = rewrite_dotdot_file_roots(&cwd, list)?;
        (&args.paths, Some(rewritten_preload.as_slice()))
    } else {
        rewritten_positionals = rewrite_dotdot_file_roots(&cwd, &args.paths)?;
        (&rewritten_positionals, None)
    };
    let file_paths = crate::files::collect_file_paths_opts_with_list(
        walk_paths,
        global,
        false,
        Some(&cwd),
        walk_preload,
        None,
    )?;
    // Collapse `..` after a directory symlink before the read. The joined
    // spelling is not the file Windows opens, and the later write follows
    // that spelling onto the resolved file.
    let file_paths = file_paths
        .iter()
        .map(|path| {
            crate::containment::path_for_io_entry(path)
                .map_err(|err| anyhow::anyhow!("failed to resolve path {}: {err}", path.display()))
        })
        .collect::<anyhow::Result<Vec<_>>>()?;
    // Empty --files-from is an input error, not a pattern miss (#1796).
    // Detected here (single read of stdin) before soft no_matches handling.
    crate::files::ensure_files_from_nonempty(global, &file_paths)?;
    let glob_roots = crate::collect_glob_roots_from_global(&args.paths, global, Some(&cwd))?;
    let quiet = global.quiet || global.json || global.jsonl;

    let compiled_re = compile_replace_regex(
        &args.old,
        args.regex,
        args.case_insensitive,
        args.multiline,
        args.word_boundary,
    )?;

    let from = &args.old;
    let nth = args.nth;
    let whole_line = args.whole_line;
    let command_position = args.command_position;
    let to = args.new.as_deref().unwrap_or("");
    let range = parse_range_arg(args.range.as_deref())?;
    // Capture for per-file line-oriented insert normalize (#1885).
    let insert_before = args.insert_before.clone();
    let insert_after = args.insert_after.clone();
    let new_opt = args.new.clone();
    let use_match_anchor = args.regex || args.case_insensitive || args.word_boundary;
    let regex_mode = args.regex;
    let case_insensitive = args.case_insensitive;
    // Insert and command-position do not expand `$` groups. Whole-line does,
    // via `caps.expand`, on the same replacement string as `replace_content`.
    if !command_position
        && insert_before.is_none()
        && insert_after.is_none()
        && let Some(re) = compiled_re.as_ref()
    {
        let replacement = crate::ops::replace::build_replacement_text(
            &crate::ops::replace::ReplacementTextParams {
                from,
                to: &new_opt,
                insert_before: &insert_before,
                insert_after: &insert_after,
                use_match_anchor,
                regex_mode,
                file_content: "",
                case_insensitive,
            },
        );
        crate::ops::replace::reject_unknown_regex_group(re, &replacement)?;
    }

    let cwd_ref = &cwd;
    let explicit_files = replace_scan_is_explicit_files(args, global, &cwd);
    let need_nth = nth.is_some();
    struct ScanRow {
        replacement: Option<FileReplacement>,
        nth_total: Option<usize>,
        display_path: String,
        refuse: Option<RefuseFileResult>,
    }
    // Visit every walked path once. Glob still gates writes; nth/refuse use
    // this same read so glob-skipped explicit files keep prior kinds (#2549).
    let rows: Vec<ScanRow> = crate::par_process_files(&file_paths, None, &[], |path| {
        let display_path = crate::files::relative_display(path, cwd_ref)
            .to_string_lossy()
            .into_owned();
        let content = match crate::files::try_read_text_file_logged(path, "replace", quiet) {
            Ok(c) => c,
            Err(skip) => {
                let refuse = explicit_files.then_some(RefuseFileResult {
                    path: display_path.clone(),
                    match_mode: None,
                    match_score: None,
                    matched_text: None,
                    reason: skip.as_reason(),
                });
                return Some(ScanRow {
                    replacement: None,
                    nth_total: None,
                    display_path,
                    refuse,
                });
            }
        };
        let nth_total = need_nth
            .then(|| count_nth_candidates(&content, from, compiled_re.as_ref(), whole_line, range));
        let glob_ok =
            crate::files::matches_glob_with_roots(path, glob_matcher.as_ref(), &glob_roots);
        if !glob_ok {
            let refuse = explicit_files.then_some(RefuseFileResult {
                path: display_path.clone(),
                match_mode: Some("exact"),
                match_score: None,
                matched_text: None,
                reason: "no_matches",
            });
            return Some(ScanRow {
                replacement: None,
                nth_total,
                display_path,
                refuse,
            });
        }
        let replacement = crate::ops::replace::build_replacement_text(
            &crate::ops::replace::ReplacementTextParams {
                from,
                to: &new_opt,
                insert_before: &insert_before,
                insert_after: &insert_after,
                use_match_anchor,
                regex_mode,
                file_content: &content,
                case_insensitive,
            },
        );
        let (replaced, count) = if command_position {
            let (out, n) = crate::ops::shell_token::replace_command_position(&content, from, to);
            (std::borrow::Cow::Owned(out), n)
        } else if let Some(ib) = insert_before.as_deref() {
            crate::ops::replace::replace_insert_before(
                &content,
                from,
                ib,
                compiled_re.as_ref(),
                nth,
                case_insensitive,
            )
        } else if let Some(ia) = insert_after.as_deref() {
            crate::ops::replace::replace_insert_after(
                &content,
                from,
                ia,
                compiled_re.as_ref(),
                nth,
                case_insensitive,
            )
        } else if whole_line {
            replace_whole_lines(
                &content,
                from,
                &replacement,
                compiled_re.as_ref(),
                nth,
                range,
            )
        } else {
            replace_content(&content, from, &replacement, compiled_re.as_ref(), nth)
        };
        if count > 0 {
            let replaced = replaced.into_owned();
            Some(ScanRow {
                replacement: Some(FileReplacement {
                    path: path.to_string_lossy().into_owned(),
                    display_path: display_path.clone(),
                    original: content,
                    replaced,
                    match_count: count,
                    match_mode: Some("exact"),
                    match_score: None,
                    matched_text: None,
                }),
                nth_total,
                display_path,
                refuse: None,
            })
        } else {
            let refuse = explicit_files.then_some(RefuseFileResult {
                path: display_path.clone(),
                match_mode: Some("exact"),
                match_score: None,
                matched_text: None,
                reason: "no_matches",
            });
            Some(ScanRow {
                replacement: None,
                nth_total,
                display_path,
                refuse,
            })
        }
    });

    let mut replacements = Vec::new();
    let mut nth_candidates = Vec::new();
    let mut refused = Vec::new();
    for row in rows {
        if let Some(total) = row.nth_total {
            nth_candidates.push(NthCandidateCount {
                display_path: row.display_path,
                total,
            });
        }
        if let Some(r) = row.replacement {
            replacements.push(r);
        } else if let Some(f) = row.refuse {
            refused.push(f);
        }
    }

    replacements.sort_unstable_by(|a, b| a.path.cmp(&b.path));
    let zero_match_refused = if explicit_files && !refused.is_empty() {
        refused.sort_by(|a, b| a.path.cmp(&b.path));
        Some(refused)
    } else {
        None
    };
    // Caller runs unique against this list (including identity matches), then
    // filters identity so writes/diffs only cover real content changes.
    Ok(ReplacementScan {
        replacements,
        zero_match_refused,
        file_paths,
        nth_candidates,
    })
}

fn make_file_results(replacements: &[FileReplacement]) -> Vec<ReplaceFileResult> {
    replacements
        .iter()
        .map(|r| ReplaceFileResult {
            path: r.display_path.clone(),
            match_count: r.match_count,
            match_mode: r.match_mode,
            match_score: r.match_score,
            matched_text: r.matched_text.clone(),
        })
        .collect()
}

/// Files with recorded match meta but no write (fuzzy refuse / floor skip).
fn collect_refused_files(
    cwd: &std::path::Path,
    changes: &[(std::path::PathBuf, String, String)],
    meta: &std::collections::HashMap<std::path::PathBuf, crate::tx::ReplaceMatchMeta>,
) -> Option<Vec<RefuseFileResult>> {
    let mut out = Vec::new();
    for (path, m) in meta {
        if changes.iter().any(|(c, _, _)| c == path) {
            continue;
        }
        // Soft refuse: zero writes. Include exact no-match meta (no span) when
        // refuse_reason is set (#1792); fuzzy candidates keep matched_text.
        if m.match_count != 0 {
            continue;
        }
        if m.matched_text.is_none() && m.refuse_reason.is_none() {
            continue;
        }
        let reason = m
            .refuse_reason
            .unwrap_or(if m.mode == crate::api::MatchMode::Fuzzy {
                "exact_old_absent"
            } else {
                "no_write"
            });
        out.push(RefuseFileResult {
            path: crate::files::relative_display(path, cwd)
                .to_string_lossy()
                .into_owned(),
            match_mode: Some(match_mode_str(m.mode)),
            match_score: m.score,
            matched_text: m.matched_text.clone(),
            reason,
        });
    }
    if out.is_empty() { None } else { Some(out) }
}

/// Zero-match existing paths for explicit file lists (#1792). Directory walks
/// are not expanded into mass `refused[]` (would be huge and noisy).
///
/// Uses the already-collected `file_paths` so `--files-from -` is not re-read.
fn exact_zero_match_refused_from_paths(
    args: &ReplaceArgs,
    global: &GlobalFlags,
    cwd: &std::path::Path,
    file_paths: &[std::path::PathBuf],
    replacements: &[FileReplacement],
) -> Option<Vec<RefuseFileResult>> {
    // Explicit path list: --files-from, or no directory roots among positionals.
    // Missing paths are not dirs (soft-skip via skipped[]); do not disable
    // refused[] for co-listed zero-match files (#1792 + #1793).
    if !replace_scan_is_explicit_files(args, global, cwd) {
        return None;
    }
    let matched: std::collections::HashSet<&str> =
        replacements.iter().map(|r| r.path.as_str()).collect();
    // Engine `changes` store the resolved path. A collected `..` spelling is
    // the same file when both sides resolve to one PathBuf (#2798).
    let matched_io: std::collections::HashSet<PathBuf> = replacements
        .iter()
        .filter_map(|replacement| {
            crate::containment::path_for_io_entry(Path::new(&replacement.path)).ok()
        })
        .collect();
    let mut refused = Vec::new();
    for path in file_paths {
        let path_s = path.to_string_lossy();
        if matched.contains(path_s.as_ref()) {
            continue;
        }
        if let Ok(resolved) = crate::containment::path_for_io_entry(path)
            && matched_io.contains(&resolved)
        {
            continue;
        }
        let display = crate::files::relative_display(path, cwd)
            .to_string_lossy()
            .into_owned();
        // Content SoftSkip + unreadable on explicit lists (#1813 / SoftTextSkip).
        match crate::files::try_read_text_file(path) {
            Ok(_) => {
                refused.push(RefuseFileResult {
                    path: display,
                    match_mode: Some("exact"),
                    match_score: None,
                    matched_text: None,
                    reason: "no_matches",
                });
            }
            Err(skip) => {
                refused.push(RefuseFileResult {
                    path: display,
                    match_mode: None,
                    match_score: None,
                    matched_text: None,
                    reason: skip.as_reason(),
                });
            }
        }
    }
    if refused.is_empty() {
        None
    } else {
        refused.sort_by(|a, b| a.path.cmp(&b.path));
        Some(refused)
    }
}

fn merge_refused(
    a: Option<Vec<RefuseFileResult>>,
    b: Option<Vec<RefuseFileResult>>,
) -> Option<Vec<RefuseFileResult>> {
    match (a, b) {
        (None, None) => None,
        (Some(x), None) | (None, Some(x)) => Some(x),
        (Some(mut x), Some(y)) => {
            let mut seen: std::collections::HashSet<String> =
                x.iter().map(|r| r.path.clone()).collect();
            for r in y {
                if seen.insert(r.path.clone()) {
                    x.push(r);
                }
            }
            x.sort_by(|a, b| a.path.cmp(&b.path));
            Some(x)
        }
    }
}

/// Candidate honesty from soft refuses (no write): fuzzy fail-closed (#1758)
/// or floor reject with recorded meta. Single-path meta surfaces mode/score/span.
fn aggregate_refuse_match_meta(
    meta: &std::collections::HashMap<std::path::PathBuf, crate::tx::ReplaceMatchMeta>,
) -> (Option<&'static str>, Option<f64>, Option<String>) {
    use crate::api::{MatchMode, merge_match_modes};

    if meta.is_empty() {
        return (None, None, None);
    }
    let mut agg: Option<MatchMode> = None;
    let mut score: Option<f64> = None;
    let mut matched: Option<String> = None;
    for m in meta.values() {
        agg = Some(merge_match_modes(agg, m.mode));
        if m.mode == MatchMode::Fuzzy
            && let Some(s) = m.score
        {
            score = Some(score.map_or(s, |prev| prev.min(s)));
        }
        if matched.is_none() {
            matched = m.matched_text.clone();
        }
    }
    let mode = match agg {
        Some(MatchMode::Fuzzy) => Some("fuzzy"),
        Some(MatchMode::Anchored) => Some("anchored"),
        Some(MatchMode::Exact) => Some("exact"),
        None => None,
    };
    let score = if matches!(agg, Some(MatchMode::Fuzzy)) {
        score
    } else {
        None
    };
    let matched = if meta.len() == 1 { matched } else { None };
    (mode, score, matched)
}

/// Top-level match honesty for multi-file CLI replace (#1669 / #1674).
///
/// Uses the same worst-case rollup as plan/tx and content_edits
/// (`fuzzy` > `anchored` > `exact`) so agents see a single conservative
/// confidence when files disagree.
fn aggregate_match_meta(files: &[ReplaceFileResult]) -> (Option<&'static str>, Option<f64>) {
    use crate::api::{MatchMode, merge_match_modes};

    let mut agg: Option<MatchMode> = None;
    let mut score: Option<f64> = None;
    for f in files {
        let Some(label) = f.match_mode else {
            continue;
        };
        let mode = match label {
            "fuzzy" => MatchMode::Fuzzy,
            "anchored" => MatchMode::Anchored,
            "exact" => MatchMode::Exact,
            _ => continue,
        };
        agg = Some(merge_match_modes(agg, mode));
        // Worst-case confidence: lowest fuzzy score across files (parity with
        // plan/tx aggregate and content_edits).
        if mode == MatchMode::Fuzzy
            && let Some(s) = f.match_score
        {
            score = Some(score.map_or(s, |prev| prev.min(s)));
        }
    }
    match agg {
        Some(MatchMode::Fuzzy) => (Some("fuzzy"), score),
        Some(MatchMode::Anchored) => (Some("anchored"), None),
        Some(MatchMode::Exact) => (Some("exact"), None),
        None => (None, None),
    }
}

pub fn run(mut args: ReplaceArgs, global: &GlobalFlags) -> anyhow::Result<u8> {
    crate::verbose!(
        "replace: old={:?} regex={} paths={:?}",
        args.old,
        args.regex,
        args.paths
    );
    if args.command_position
        && let Some(msg) = crate::ops::shell_token::command_position_combo_error(
            crate::ops::shell_token::CommandPositionIncompat {
                regex: args.regex,
                case_insensitive: args.case_insensitive,
                word_boundary: args.word_boundary,
                whole_line: args.whole_line,
                multiline: args.multiline,
                nth: args.nth.is_some(),
                insert_before: args.insert_before.is_some(),
                insert_after: args.insert_after.is_some(),
                before_context: args.before_context.is_some(),
                after_context: args.after_context.is_some(),
                fuzzy: args.fuzzy,
            },
        )
    {
        global.emit_error_json_kind(Some("invalid_input"), msg)?;
        return Ok(exit::FAILURE);
    }
    use crate::ops::replace::{ReplaceValidationParams, validate_replace_args};
    if let Err(e) = validate_replace_args(&ReplaceValidationParams {
        pattern: &args.old,
        has_to: args.new.is_some(),
        has_insert_before: args.insert_before.is_some(),
        has_insert_after: args.insert_after.is_some(),
        nth: args.nth,
        whole_line: args.whole_line,
        multiline: args.multiline,
        has_range: args.range.is_some(),
    }) {
        global.emit_error_json_kind(Some("invalid_input"), &e.to_string())?;
        return Ok(exit::FAILURE);
    }

    let cwd = global.resolve_cwd()?;
    // Fail closed before the parallel scan so --contain does not read
    // outside the workspace while computing matches (precomputed write-path
    // guard remains defense-in-depth).
    // Absolute paths: dunce/guard rewrite so backup never sees \\?\ UNC (#1931).
    // Relative paths keep agent-facing spelling in skipped/refused JSON.
    let mut normalized_paths = Vec::with_capacity(args.paths.len());
    for p in &args.paths {
        // Scan dests like `*.txt` are globs (Unix shells expand them). Do not
        // peel `*` as an illegal Windows dest name.
        if crate::files::looks_like_glob_dest(p) {
            normalized_paths.push(p.clone());
        } else {
            normalized_paths.push(global.rewrite_user_path_arg(&cwd, p)?);
        }
    }
    args.paths = normalized_paths;
    // Read --files-from once (including stdin `-`); sole/refused/scan must not
    // re-read empty stdin (same class as search #2040).
    let files_from_list = global.read_files_from()?;
    if let Some(err) = crate::ops::file::sole_explicit_non_text_for_scan(
        &args.paths,
        files_from_list.as_deref(),
        &cwd,
    ) {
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
        crate::files::scan_missing_entries(global, &cwd, &args.paths)?
    };
    let skipped = retain_skipped_without_resolved_files(&cwd, skipped)?;

    // Context / pure fuzzy: route through the tx engine where the
    // context_filtered_offset and fallback chain live (#1668).
    // Pass files_from_list so --files-from - is not re-read empty.
    if args.fuzzy || args.before_context.is_some() || args.after_context.is_some() {
        return run_context_replace(args, global, &cwd, skipped, files_from_list.as_deref());
    }

    // Phase 1: Parallel file scan to identify files with matches (includes identity).
    // Also builds exact zero-match refused for explicit path lists (#1792) from
    // the same path walk so --files-from - is only read once (#1796).
    let scan = match collect_replacements_with_list(&args, global, files_from_list.as_deref()) {
        Ok(r) => r,
        Err(e) if crate::exit::is_load_text_strict_fail(&e) => {
            let kind = crate::fallback::error_kind_str(&e).unwrap_or("invalid_input");
            let msg = crate::exit::agent_error_message(&e);
            global.emit_error_json_kind(Some(kind), &msg)?;
            return Ok(exit::FAILURE);
        }
        Err(e) => return Err(e),
    };
    let ReplacementScan {
        mut replacements,
        zero_match_refused,
        file_paths,
        nth_candidates,
    } = scan;
    let raw_match_count: usize = replacements.iter().map(|r| r.match_count).sum();

    // Unique check: fail if any file has more than one match (before identity
    // filter so `--unique` is honest when new == old).
    if args.unique {
        for r in &replacements {
            if r.match_count > 1 {
                let output = ReplaceOutput {
                    ok: false,
                    match_count: r.match_count,
                    file_count: 1,
                    files: vec![ReplaceFileResult {
                        path: r.display_path.clone(),
                        match_count: r.match_count,
                        match_mode: r.match_mode,
                        match_score: r.match_score,
                        matched_text: r.matched_text.clone(),
                    }],
                    diff: None,
                    identity: None,
                    // No write on ambiguous (#1835); keep field present for agents.
                    applied: Some(false),
                    backup_session: None,
                    error_kind: Some("ambiguous"),
                    error: None,
                    match_mode: None,
                    match_score: None,
                    matched_text: None,
                    similar_targets: None,
                    skipped: skipped.clone(),
                    refused: None,
                };
                global.emit_json(&output)?;
                if !global.quiet && !global.json && !global.jsonl {
                    eprintln!(
                        "ambiguous match: pattern {:?} matches {} times in {}; tighten the pattern/anchor, use --nth (replace), unique: false (plan/MCP), replace_all: true (MCP apply_patch), or --allow-non-unique (apply-fragment CLI)",
                        crate::fallback::truncate_str(&args.old, 60),
                        r.match_count,
                        r.display_path,
                    );
                }
                return Ok(exit::AMBIGUOUS);
            }
        }
    }

    // --nth past the last match in ANY scanned file is fail-closed, even when
    // another file can apply nth successfully. Silent skip of under-matched
    // files hid agent mistakes in multi-path replaces (fixrealloop 2026-07-15).
    // Totals come from the first read; do not re-open those files (#2549).
    if let Some(n) = args.nth {
        for row in &nth_candidates {
            if row.total > 0 && n > row.total {
                let msg = format!(
                    "nth {n} is out of range in {}: pattern matches {} time{}",
                    row.display_path,
                    row.total,
                    if row.total == 1 { "" } else { "s" }
                );
                global.emit_error_json_kind(Some("invalid_input"), &msg)?;
                return Ok(exit::FAILURE);
            }
        }
    }

    // Drop files where the replacement produces identical content (e.g.
    // replacing "X" with "X"). Match count was non-zero, but there is no
    // actual change to write, diff, or report.
    replacements.retain(|r| r.original != r.replaced);

    if replacements.is_empty() {
        // Identity-only matches (pattern found, new == old): not a soft no-match.
        // require_change is satisfied; exit success with the raw match count.
        if raw_match_count > 0 {
            let output = ReplaceOutput {
                ok: true,
                match_count: raw_match_count,
                file_count: 0,
                files: vec![],
                diff: None,
                identity: Some(true),
                // No bytes written even under --apply (#1808 consistency).
                applied: Some(false),
                backup_session: None,
                error_kind: None,
                error: None,
                match_mode: Some("exact"),
                match_score: None,
                matched_text: None,
                similar_targets: None,
                skipped: skipped.clone(),
                refused: None,
            };
            global.emit_json(&output)?;
            if !global.quiet && !global.json && !global.jsonl {
                eprintln!(
                    "matched {raw_match_count} occurrence(s) of '{}' but replacement is identical (no file changes)",
                    args.old
                );
            }
            return Ok(exit::SUCCESS);
        }
        if args.if_exists {
            let output = ReplaceOutput {
                ok: true,
                match_count: 0,
                file_count: 0,
                files: vec![],
                diff: None,
                identity: None,
                applied: Some(false),
                backup_session: None,
                error_kind: None,
                error: None,
                match_mode: None,
                match_score: None,
                matched_text: None,
                similar_targets: None,
                skipped: skipped.clone(),
                refused: None,
            };
            global.emit_json(&output)?;
            return Ok(exit::SUCCESS);
        }
        let all_missing = if let Some(ref files) = files_from_list {
            crate::files::all_explicit_paths_missing(files, Some(&cwd))
        } else {
            crate::files::all_scan_targets_missing(global, &args.paths, Some(&cwd))?
        };
        let spellings: &[String] = files_from_list.as_deref().unwrap_or(&args.paths);
        // A `..` spelling whose resolved file exists is a pattern miss, not
        // not_found. all_scan_targets_missing only sees the lexical path.
        if all_missing && !any_dotdot_spelling_names_file(&cwd, spellings)? {
            let msg = format!(
                "no such file or directory: {}",
                global.path_scope_description(&args.paths)
            );
            global.emit_error_json_kind(Some("not_found"), &msg)?;
            return Ok(exit::FAILURE);
        }
        // Sole explicit non-text (incl. sole --files-from); not no_matches.
        if let Some(err) = crate::ops::file::sole_explicit_non_text_for_scan(
            &args.paths,
            files_from_list.as_deref(),
            &cwd,
        ) {
            {
                let kind = crate::fallback::error_kind_str(&err).unwrap_or("invalid_input");
                let msg = crate::exit::agent_error_message(&err);
                global.emit_error_json_kind(Some(kind), &msg)?;
            }
            return Ok(exit::FAILURE);
        }
        // Multi-path / dir walk: unreadable may have masked the scan (#1894).
        // Reuse the first walk; do not collect_file_paths again on miss.
        if let Some(err) = crate::ops::file::empty_scan_masked_by_unreadable(&file_paths, &cwd) {
            global.emit_error_json_kind(Some("invalid_input"), &err.msg)?;
            return Ok(exit::FAILURE);
        }
        let similar = similar_targets_for_no_match(&args, &file_paths);
        let path_desc = global.path_scope_description(&args.paths);
        // Agents reading `error` (tx parity) should not need to scrape stderr.
        // Always set a message (even without similar_targets) so pure misses are
        // not error_kind-only empty bodies.
        let error_msg = match &similar {
            Some(s) if !s.is_empty() => format!(
                "no matches for '{}' (did you mean: {}?)",
                crate::fallback::truncate_str(&args.old, 60),
                s.join(", ")
            ),
            _ => format!(
                "no matches for '{}' in {path_desc}",
                crate::fallback::truncate_str(&args.old, 60)
            ),
        };
        let error_msg = crate::files::with_dest_glob_cwd_only_rule(&error_msg, &args.paths);
        let output = ReplaceOutput {
            ok: false,
            match_count: 0,
            file_count: 0,
            files: vec![],
            diff: None,
            identity: None,
            // No write on hard no_matches (#1835); keep field present for agents.
            applied: Some(false),
            backup_session: None,
            error_kind: Some("no_matches"),
            error: Some(error_msg),
            match_mode: None,
            match_score: None,
            matched_text: None,
            similar_targets: similar.clone(),
            skipped: skipped.clone(),
            refused: None,
        };
        global.emit_json(&output)?;
        if !global.quiet && !global.json && !global.jsonl {
            eprintln!("no matches for '{}' in {path_desc}", args.old);
            if let Some(rule) = crate::files::dest_glob_cwd_only_rule(&args.paths) {
                eprintln!("{rule}");
            }
            if let Some(ref s) = similar {
                eprintln!("did you mean: {}?", s.join(", "));
            }
            if !args.regex && crate::files::has_regex_metacharacters(&args.old) {
                eprintln!("hint: pattern contains regex characters, try --regex");
            }
            if !args.case_insensitive
                && !crate::files::dest_glob_skip_case_tip(&args.paths, file_paths.is_empty())
            {
                eprintln!("hint: try -i for case-insensitive matching");
            }
        }
        return Ok(exit::NO_MATCHES);
    }

    let total_matches: usize = replacements.iter().map(|r| r.match_count).sum();
    let file_count = replacements.len();
    let files = make_file_results(&replacements);

    // Phase 2: Feed pre-computed results to the engine for commit/diff/backup.
    // The scan phase already read files and computed replacements; we pass
    // (display_path, original, replaced) directly to avoid re-reading files.
    let precomputed = replacements
        .iter()
        .map(|r| {
            (
                r.display_path.clone(),
                r.original.clone(),
                r.replaced.clone(),
            )
        })
        .collect();

    let (cwd, result) =
        crate::cmd::output::stage_for_write(WriteSource::Precomputed(precomputed), global)?;

    // Phase 3: Render output based on mode (check/apply/diff/confirm).
    // Custom JSON schema (match counts); mode/exit via write_mode helpers.
    replace_output(
        global,
        result,
        ReplaceOutputArgs {
            files: &files,
            total_matches,
            file_count,
            cwd: &cwd,
            skipped,
            zero_match_refused,
        },
    )
}

/// Inputs for multi-file replace `--jsonl` emission (#1799, #1855).
struct ReplaceJsonlArgs<'a> {
    files: &'a [ReplaceFileResult],
    refused: Option<&'a Vec<RefuseFileResult>>,
    skipped: Option<&'a Vec<String>>,
    match_count: usize,
    file_count: usize,
    applied: Option<bool>,
    backup_session: Option<String>,
}

/// Emit multi-file replace outcomes under `--jsonl` (#1799): one line per
/// success path, refused soft-miss, skipped missing path, then a summary.
fn emit_replace_jsonl(args: ReplaceJsonlArgs<'_>) -> anyhow::Result<()> {
    let emit_line = |v: &serde_json::Value| -> anyhow::Result<bool> {
        crate::json_emit::write_stdout_ignore_epipe(serde_json::to_string(v)?.as_bytes(), true)
    };
    for f in args.files {
        if !emit_line(&serde_json::json!({
            "path": f.path,
            "match_count": f.match_count,
            "match_mode": f.match_mode,
            "status": "ok",
        }))? {
            return Ok(());
        }
    }
    if let Some(refused) = args.refused {
        for r in refused {
            if !emit_line(&serde_json::json!({
                "path": r.path,
                "status": "refused",
                "reason": r.reason,
                "match_mode": r.match_mode,
                "matched_text": r.matched_text,
            }))? {
                return Ok(());
            }
        }
    }
    if let Some(skipped) = args.skipped {
        for path in skipped {
            if !emit_line(&serde_json::json!({
                "path": path,
                "status": "skipped",
                "reason": "not_found",
            }))? {
                return Ok(());
            }
        }
    }
    let refused_n = args.refused.map_or(0, |r| r.len());
    let skipped_n = args.skipped.map_or(0, |s| s.len());
    // Always emit a summary when multi-path honesty fields exist so line
    // parsers see totals without re-reading the stream (#1799). Also emit
    // when applied/backup is known so single-file jsonl can undo (#1802).
    if refused_n > 0 || skipped_n > 0 || args.files.len() > 1 || args.applied.is_some() {
        let mut summary = serde_json::json!({
            "type": "summary",
            "ok": true,
            "match_count": args.match_count,
            "file_count": args.file_count,
            "files_ok": args.files.len(),
            "refused": refused_n,
            "skipped": skipped_n,
            "applied": args.applied,
        });
        if let Some(bs) = args.backup_session {
            summary["backup_session"] = serde_json::Value::String(bs);
        }
        emit_line(&summary)?;
    }
    Ok(())
}

/// Inputs for replace mode/exit finalization (#1855).
struct ReplaceOutputArgs<'a> {
    files: &'a [ReplaceFileResult],
    total_matches: usize,
    file_count: usize,
    cwd: &'a std::path::Path,
    skipped: Option<Vec<String>>,
    /// Exact multi-path soft-miss list (#1792).
    zero_match_refused: Option<Vec<RefuseFileResult>>,
}

/// Handle output rendering and commit/check/preview for replace via the engine.
///
/// Mode/exit owned by [`crate::cmd::write_mode::finalize_report`].
fn replace_output(
    global: &GlobalFlags,
    result: crate::tx::engine::ExecutionResult,
    args: ReplaceOutputArgs<'_>,
) -> anyhow::Result<u8> {
    use crate::cmd::write_mode::{FinalizeCallbacks, finalize_report};

    let files = args.files;
    let total_matches = args.total_matches;
    let file_count = args.file_count;
    let cwd = args.cwd;
    let skipped = args.skipped;
    let zero_match_refused = args.zero_match_refused;

    let refused_meta = collect_refused_files(
        cwd,
        &result.exec_result.changes,
        &result.exec_result.replace_match_meta,
    );
    let refused = merge_refused(refused_meta, zero_match_refused);
    let (agg_mode, agg_score) = aggregate_match_meta(files);
    let build_output =
        |diff: Option<String>, applied: Option<bool>, backup: Option<String>| ReplaceOutput {
            ok: true,
            match_count: total_matches,
            file_count,
            files: files.to_vec(),
            diff,
            identity: None,
            applied,
            backup_session: backup,
            error_kind: None,
            error: None,
            match_mode: agg_mode,
            match_score: agg_score,
            matched_text: if files.len() == 1 {
                files[0].matched_text.clone()
            } else {
                None
            },
            similar_targets: None,
            skipped: skipped.clone(),
            refused: refused.clone(),
        };

    finalize_report(
        global,
        cwd,
        result,
        true,
        FinalizeCallbacks {
            on_check: |g: &GlobalFlags, _has: bool, _diffs: &[crate::diff::FileDiff]| {
                if g.json {
                    g.emit_json(&build_output(None, Some(false), None))?;
                } else if g.jsonl {
                    emit_replace_jsonl(ReplaceJsonlArgs {
                        files,
                        refused: refused.as_ref(),
                        skipped: skipped.as_ref(),
                        match_count: total_matches,
                        file_count,
                        applied: Some(false),
                        backup_session: None,
                    })?;
                } else if !g.quiet {
                    let header = format!("{total_matches} match(es) in {file_count} file(s)");
                    if crate::json_emit::write_stdout_ignore_epipe(header.as_bytes(), true)? {
                        for f in files {
                            let line = format!("  {}: {} match(es)", f.path, f.match_count);
                            if !crate::json_emit::write_stdout_ignore_epipe(line.as_bytes(), true)?
                            {
                                break;
                            }
                        }
                    }
                }
                if !g.quiet
                    && !g.json
                    && !g.jsonl
                    && let Some(ref refused) = refused
                {
                    for r in refused {
                        eprintln!("{}", format_refused_line(&r.path, r.reason));
                    }
                }
                Ok(())
            },
            on_apply: |g: &GlobalFlags,
                       has: bool,
                       diffs: &[crate::diff::FileDiff],
                       diff_text: Option<String>,
                       backup: Option<String>| {
                // has == bytes written (false for identity-only / no-op apply).
                if g.json {
                    g.emit_json(&build_output(diff_text, Some(has), backup))?;
                } else if g.jsonl {
                    emit_replace_jsonl(ReplaceJsonlArgs {
                        files,
                        refused: refused.as_ref(),
                        skipped: skipped.as_ref(),
                        match_count: total_matches,
                        file_count,
                        applied: Some(has),
                        backup_session: backup,
                    })?;
                } else if g.diff {
                    print!("{}", render_diffs_colored(diffs, g.should_color()));
                } else if !g.quiet {
                    let header =
                        format!("replaced {total_matches} match(es) in {file_count} file(s)");
                    if crate::json_emit::write_stdout_ignore_epipe(header.as_bytes(), true)? {
                        for f in files {
                            let line = format!("  {}: {} match(es)", f.path, f.match_count);
                            if !crate::json_emit::write_stdout_ignore_epipe(line.as_bytes(), true)?
                            {
                                break;
                            }
                        }
                    }
                }
                if !g.quiet
                    && !g.json
                    && !g.jsonl
                    && let Some(ref refused) = refused
                {
                    for r in refused {
                        eprintln!("{}", format_refused_line(&r.path, r.reason));
                    }
                }
                Ok(())
            },
            on_preview: |g: &GlobalFlags,
                         _has: bool,
                         diffs: &[crate::diff::FileDiff],
                         diff_text: Option<String>| {
                if g.json {
                    g.emit_json(&build_output(diff_text, Some(false), None))?;
                } else if g.jsonl {
                    emit_replace_jsonl(ReplaceJsonlArgs {
                        files,
                        refused: refused.as_ref(),
                        skipped: skipped.as_ref(),
                        match_count: total_matches,
                        file_count,
                        applied: Some(false),
                        backup_session: None,
                    })?;
                } else if !diffs.is_empty() {
                    print!("{}", render_diffs_colored(diffs, g.should_color()));
                }
                if !g.quiet
                    && !g.json
                    && !g.jsonl
                    && let Some(ref refused) = refused
                {
                    for r in refused {
                        eprintln!("{}", format_refused_line(&r.path, r.reason));
                    }
                }
                Ok(())
            },
            after_preview_emit: |g: &GlobalFlags| {
                if g.show_status() {
                    eprintln!("{file_count} file(s) changed, {total_matches} replacement(s)");
                }
            },
            after_preview_apply: |g: &GlobalFlags| {
                if g.show_status() {
                    eprintln!("replaced {total_matches} match(es) in {file_count} file(s)");
                }
            },
        },
    )
}

/// Context / pure-fuzzy replace: routes through the tx engine where
/// `context_filtered_offset` and the fallback chain live.
fn run_context_replace(
    args: ReplaceArgs,
    global: &GlobalFlags,
    cwd: &std::path::Path,
    skipped: Option<Vec<String>>,
    files_from_list: Option<&[String]>,
) -> anyhow::Result<u8> {
    use crate::plan::Operation;

    // Expand directories the same way as the default replace scan so
    // `patchloom replace --fuzzy OLD --new NEW src/` works (not only
    // single-file paths). Empty roots default to `.` via collect.
    // Use preloaded files_from_list so --files-from - works (exact path
    // already read stdin once).
    let paths = if args.paths.is_empty() {
        vec![".".to_string()]
    } else {
        args.paths.clone()
    };
    // Same pre-walk resolve as exact replace, so a lexical-absent `..`
    // file is not an empty walk. Op paths come from the walked file.
    let rewritten_positionals;
    let rewritten_preload;
    let (walk_paths, walk_preload) = if let Some(list) = files_from_list {
        rewritten_preload = rewrite_dotdot_file_roots(cwd, list)?;
        (&paths, Some(rewritten_preload.as_slice()))
    } else {
        rewritten_positionals = rewrite_dotdot_file_roots(cwd, &paths)?;
        (&rewritten_positionals, None)
    };
    let file_paths = crate::collect_file_paths_opts_with_list(
        walk_paths,
        global,
        false,
        Some(cwd),
        walk_preload,
        None,
    )?;
    // Empty --files-from is input error on fuzzy/context path too (#1796).
    crate::files::ensure_files_from_nonempty(global, &file_paths)?;
    if file_paths.is_empty() {
        if crate::files::all_scan_targets_missing(global, &paths, Some(cwd))? {
            let msg = format!(
                "no such file or directory: {}",
                global.path_scope_description(&paths)
            );
            global.emit_error_json_kind(Some("not_found"), &msg)?;
            return Ok(exit::FAILURE);
        }
        let path_desc = global.path_scope_description(&paths);
        let empty_msg = crate::files::with_dest_glob_cwd_only_rule(
            &format!(
                "no matches for '{}' in {path_desc}",
                crate::fallback::truncate_str(&args.old, 60)
            ),
            &paths,
        );
        let empty = ReplaceOutput {
            ok: args.if_exists,
            match_count: 0,
            file_count: 0,
            files: vec![],
            diff: None,
            identity: None,
            // No write on empty scan (including soft if_exists success).
            applied: Some(false),
            backup_session: None,
            error_kind: if args.if_exists {
                None
            } else {
                Some("no_matches")
            },
            error: if args.if_exists {
                None
            } else {
                Some(empty_msg)
            },
            match_mode: None,
            match_score: None,
            matched_text: None,
            similar_targets: None,
            skipped: skipped.clone(),
            refused: None,
        };
        global.emit_json(&empty)?;
        if args.if_exists {
            return Ok(exit::SUCCESS);
        }
        if !global.quiet && !global.json && !global.jsonl {
            eprintln!(
                "no matches for '{}' in fuzzy/context replace ({})",
                args.old,
                global.path_scope_description(&paths)
            );
        }
        return Ok(exit::NO_MATCHES);
    }

    let ops: Vec<Operation> = file_paths
        .iter()
        .map(|p| {
            let rel = crate::files::relative_display(p, cwd)
                .to_string_lossy()
                .into_owned();
            Operation::Replace {
                glob: None,
                path: Some(rel),
                regex: args.regex,
                old: args.old.clone(),
                new_text: args.new.clone(),
                nth: args.nth,
                insert_before: args.insert_before.clone(),
                insert_after: args.insert_after.clone(),
                case_insensitive: args.case_insensitive,
                multiline: args.multiline,
                if_exists: args.if_exists || file_paths.len() > 1,
                // Multi-file fuzzy: soft-miss per file so one miss does not
                // abort the batch; overall require_change checked via has_changes.
                whole_line: args.whole_line,
                range: args.range.clone(),
                word_boundary: args.word_boundary,
                before_context: args.before_context.clone(),
                after_context: args.after_context.clone(),
                unique: args.unique,
                require_change: args.require_change && file_paths.len() == 1,
                command_position: args.command_position,
                fuzzy: args.fuzzy,
                min_fuzzy_score: args.min_fuzzy_score,
                allow_absent_old: args.allow_absent_old,
            }
        })
        .collect();

    let (cwd, result) = crate::cmd::output::stage_for_write(WriteSource::Operations(ops), global)?;

    if !result.has_changes {
        // Engine already computed floor / resolve / did-you-mean into replace_hint.
        let hint = result
            .exec_result
            .replace_hint
            .as_deref()
            .filter(|h| !h.is_empty())
            .map(str::to_string);
        // Soft refuse (#1758) records candidate honesty without a write.
        let (refuse_mode, refuse_score, refuse_matched) =
            aggregate_refuse_match_meta(&result.exec_result.replace_match_meta);
        let refused = collect_refused_files(
            &cwd,
            &result.exec_result.changes,
            &result.exec_result.replace_match_meta,
        );
        let empty = ReplaceOutput {
            ok: args.if_exists,
            match_count: 0,
            file_count: 0,
            files: vec![],
            diff: None,
            identity: None,
            // Engine found no effective write (if_exists soft success or refuse).
            applied: Some(false),
            backup_session: None,
            error_kind: if args.if_exists {
                None
            } else {
                Some("no_matches")
            },
            error: if args.if_exists { None } else { hint.clone() },
            match_mode: refuse_mode,
            match_score: refuse_score,
            matched_text: refuse_matched,
            similar_targets: None,
            skipped: skipped.clone(),
            refused,
        };
        global.emit_json(&empty)?;
        if args.if_exists {
            return Ok(exit::SUCCESS);
        }
        if !global.quiet && !global.json && !global.jsonl {
            eprintln!("no matches for '{}' in context-based replace", args.old);
            // Engine floor / did-you-mean prose (also in JSON `error`).
            if let Some(ref h) = hint {
                eprintln!("{h}");
            }
        }
        return Ok(exit::NO_MATCHES);
    }

    // Prefer match honesty recorded during tx replace_op (#1674). Fall back to
    // re-running the library content path only when meta is missing (should not
    // happen for fuzzy/context ops that changed the file).
    let lib_opts = crate::api::ReplaceOptions {
        regex: args.regex,
        nth: args.nth,
        case_insensitive: args.case_insensitive,
        multiline: args.multiline,
        insert_before: args.insert_before.clone(),
        insert_after: args.insert_after.clone(),
        whole_line: args.whole_line,
        range: None,
        if_exists: true,
        word_boundary: args.word_boundary,
        unique: args.unique,
        fuzzy: args.fuzzy,
        before_context: args.before_context.clone(),
        after_context: args.after_context.clone(),
        require_change: false,
        command_position: args.command_position,
        min_fuzzy_score: args.min_fuzzy_score,
        allow_absent_old: args.allow_absent_old,
        refuse_suspicious_fuzzy: false,
        post_write: None,
        post_write_cwd: None,
    };
    let to = args.new.as_deref().unwrap_or("");
    let files: Vec<ReplaceFileResult> = result
        .exec_result
        .changes
        .iter()
        .map(|(p, original, _new)| {
            let (mode, score, count, matched_text) =
                if let Some(m) = result.exec_result.replace_match_meta.get(p) {
                    (
                        Some(match_mode_str(m.mode)),
                        m.score,
                        m.match_count.max(1),
                        m.matched_text.clone(),
                    )
                } else {
                    match crate::api::replace_in_content(original, &args.old, to, &lib_opts) {
                        Ok(r) => (
                            r.match_mode.map(match_mode_str),
                            r.match_score,
                            r.match_count.max(1),
                            r.matched_text,
                        ),
                        // Do not invent "exact" when re-derive fails (#1674 honesty).
                        Err(_) => (None, None, 1, None),
                    }
                };
            ReplaceFileResult {
                path: crate::files::relative_display(p, &cwd)
                    .to_string_lossy()
                    .into_owned(),
                match_count: count,
                match_mode: mode,
                match_score: score,
                matched_text,
            }
        })
        .collect();
    // Sum per-file match counts (not file count). Fuzzy/context can replace
    // multiple matches in one file; agents branch on match_count honesty.
    let total_matches: usize = files.iter().map(|f| f.match_count).sum();
    let file_count = files.len();
    // Multi-file soft-miss: report total misses (no write) so agents see
    // partial-apply honesty (parity with exact multi-path #1792).
    let matched: Vec<FileReplacement> = result
        .exec_result
        .changes
        .iter()
        .map(|(abs, original, replaced)| FileReplacement {
            path: abs.to_string_lossy().into_owned(),
            display_path: crate::files::relative_display(abs, &cwd)
                .to_string_lossy()
                .into_owned(),
            original: original.clone(),
            replaced: replaced.clone(),
            match_count: 1,
            match_mode: None,
            match_score: None,
            matched_text: None,
        })
        .collect();
    let zero_match_refused =
        exact_zero_match_refused_from_paths(&args, global, &cwd, &file_paths, &matched);
    // Same mode/exit owner as default replace path (no hand-rolled matrix).
    replace_output(
        global,
        result,
        ReplaceOutputArgs {
            files: &files,
            total_matches,
            file_count,
            cwd: &cwd,
            skipped,
            zero_match_refused,
        },
    )
}

#[path = "replace_tests.rs"]
#[cfg(test)]
mod tests;
