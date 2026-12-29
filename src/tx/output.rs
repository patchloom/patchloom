//! size-waiver: accepted single-domain bulk (policy #1408). Tx JSON output
//! assembly and match honesty aggregation for plan/CLI/MCP is one unit; do not
//! split for LOC alone.

use crate::exit;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// Structured report from `execute_plan` (and the `tx` command).
///
/// Library users can deserialize the JSON string returned by `execute_plan`
/// into this type for typed access instead of string parsing.
/// See #805 and the embedding docs.
///
/// Marked `non_exhaustive` so new honesty fields can land in minor releases
/// without breaking external struct literals. Serde deserialization is
/// unaffected (`#[serde(default)]` on optional fields).
#[derive(Serialize, Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct TxOutput {
    pub ok: bool,
    pub status: String,
    /// Whether bytes were written to disk for this report (#1808 parity for
    /// plan/batch/tx). True after successful apply or post-commit lifecycle
    /// errors; false for preview/check and pure failures.
    #[serde(default)]
    pub applied: bool,
    pub files_changed: usize,
    pub files_created: usize,
    pub files_deleted: usize,
    /// Number of `file.rename` pairs reported as a single `action: "renamed"`
    /// change (not double-counted as create+delete). Fixrealloop 2026-07-20.
    /// Omitted when zero so agents without renames keep the prior JSON shape.
    #[serde(default, skip_serializing_if = "is_zero_usize")]
    pub files_renamed: usize,
    pub changes: Vec<TxChange>,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub reads: Vec<TxReadResult>,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub searches: Vec<TxSearchResult>,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub lints: Vec<TxLintResult>,
    /// Per-op doc delete / delete-where summaries (#1439). Empty when the plan
    /// had no such ops. Prefer this for multi-op plans; top-level `changed` /
    /// `removed` are aggregates when present.
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub mutations: Vec<TxDocMutation>,
    /// Aggregate of [`TxDocMutation::changed`] when `mutations` is non-empty.
    /// Mirrors CLI doc write JSON so agents can treat exit 0 + `removed: 0`
    /// as an idempotent no-op without re-reading the file.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub changed: Option<bool>,
    /// Sum of [`TxDocMutation::removed`] when `mutations` is non-empty.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub removed: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub error_kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub error: Option<String>,
    /// Machine-stable alternate plan op (e.g. `"doc.update"`) on fail-closed
    /// write-nav predicate errors (#2133). Omitted when none applies.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub suggested_op: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub backup_session: Option<String>,
    /// Aggregate replace match honesty when every replace-backed change agrees
    /// (or worst-case: fuzzy > anchored > exact). See #1674.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub match_mode: Option<String>,
    /// Similarity score when aggregate [`Self::match_mode`] is fuzzy.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub match_score: Option<f64>,
    /// Sum of per-path replace match counts when any replace meta was recorded.
    /// Lets MCP/CLI agents read honesty without a second content pass.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub match_count: Option<usize>,
    /// Widest fuzzy/anchored matched span across replace paths (Unicode chars),
    /// same worst-case rollup as multi-op content_edits (#1736 / #2007).
    /// Aggregate [`Self::match_score`] is min and may come from a different path;
    /// use `changes[].matched_text` / plan `old` for refuse pairing.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub matched_text: Option<String>,
    /// Soft-refuse / soft-skip replace paths that did not write. Includes
    /// fuzzy fail-closed (`exact_old_absent`) and exact soft no-match
    /// (`no_matches`) so multi-op success does not hide a silent miss
    /// (fixrealloop 2026-07-16). Parity with CLI `replace` `refused[]`.
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub refused: Vec<TxRefused>,
    /// Unknown plan keys (warn-only; extra metadata still applies) (#2486).
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub warnings: Vec<String>,
}

/// One soft-refuse path in a plan/tx report (fuzzy fail-closed without a write).
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct TxRefused {
    pub path: String,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub match_mode: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub match_score: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub matched_text: Option<String>,
    /// Machine-readable reason (`exact_old_absent` or `no_write`).
    pub reason: String,
}

/// One doc delete / delete-where outcome inside a plan/tx report (#1439).
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct TxDocMutation {
    pub path: String,
    /// Plan op name, e.g. `doc.delete` or `doc.delete_where`.
    pub op: String,
    pub changed: bool,
    pub removed: usize,
}

/// A single file change in a plan/tx report.
///
/// Marked `non_exhaustive` so new honesty fields can land in minor releases
/// without breaking external struct literals.
#[derive(Serialize, Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct TxChange {
    pub path: String,
    pub action: String,
    /// Source path when [`Self::action`] is `renamed` (display-relative).
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub from: Option<String>,
    /// Destination path when [`Self::action`] is `renamed` (display-relative).
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub to: Option<String>,
    /// Replace match honesty for this path (`exact` / `fuzzy` / `anchored`).
    /// Omitted for non-replace changes. See #1674 / #1669.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub match_mode: Option<String>,
    /// Similarity score when [`Self::match_mode`] is fuzzy.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub match_score: Option<f64>,
    /// Number of replace matches for this path (from engine meta). Omitted for
    /// non-replace changes. Prefer this over re-deriving after Apply.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub match_count: Option<usize>,
    /// Text actually matched for fuzzy/anchored replace on this path (#1736).
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub matched_text: Option<String>,
    /// YAML presentation style shifted (e.g. block-sequence indent collapse)
    /// while values may still be correct (#2070). Omitted when false.
    #[serde(skip_serializing_if = "std::ops::Not::not", default)]
    pub style_changed: bool,
}

/// Presentation honesty for a path write (#2070 / single helper in ops::doc).
fn path_style_changed(path: &Path, original: &str, new_text: &str) -> bool {
    crate::ops::doc::style_changed_for_path(&path.to_string_lossy(), original, new_text)
}

/// A search match in the tx output.
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct TxSearchMatch {
    pub line: usize,
    pub column: usize,
    pub text: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub context_before: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub context_after: Vec<String>,
}

/// A search result in the tx output.
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct TxSearchResult {
    pub path: String,
    pub pattern: String,
    pub match_count: usize,
    pub matches: Vec<TxSearchMatch>,
    /// True when `matches` was capped by `max_results` while `match_count` is
    /// the full total (same honesty as CLI `search --json` truncated).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub truncated: bool,
}

/// A file read result in the tx output.
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct TxReadResult {
    pub path: String,
    pub content: String,
    pub start_line: usize,
    pub end_line: usize,
    pub total_lines: usize,
    /// SHA-256 of the whole file bytes, lowercase hex (#2617).
    pub sha256: String,
}

/// A lint result in the tx output.
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct TxLintResult {
    pub path: String,
    pub issue_count: usize,
    pub issues: Vec<crate::ops::md::LintIssue>,
}

/// Intermediate result from executing all operations in a plan and applying
/// write policy. Contains everything needed for callers to decide on output
/// mode, commit changes, and run lifecycle steps.
pub(crate) struct TxExecResult {
    pub(crate) changes: Vec<(PathBuf, String, String)>,
    pub(crate) deletions: HashSet<PathBuf>,
    pub(crate) existed_before: HashSet<PathBuf>,
    /// Original pending map, retained for `rollback_strict`.
    pub(crate) pending: HashMap<PathBuf, (String, String)>,
    pub(crate) tx_reads: Vec<TxReadResult>,
    pub(crate) tx_searches: Vec<TxSearchResult>,
    pub(crate) tx_lints: Vec<TxLintResult>,
    pub(crate) tx_mutations: Vec<TxDocMutation>,
    pub(crate) no_effective_changes: bool,
    pub(crate) replace_no_matches: bool,
    /// "Did you mean?" hints when a replace found zero matches.
    pub(crate) replace_hint: Option<String>,
    /// Per-path replace match honesty recorded during plan execution (#1674).
    pub(crate) replace_match_meta: HashMap<PathBuf, ReplaceMatchMeta>,
    /// One row per replace that matched nothing. A later hit on the same
    /// path must not drop these. `replace_match_meta.refuse_reason` is still
    /// merged for aggregates.
    pub(crate) replace_refusals: Vec<ReplaceRefusal>,
    /// Explicit `file.rename` pairs `(from, to)` for hardlink-preserving
    /// commit via `fs::rename` (including rename-then-edit in one plan).
    pub(crate) renames: Vec<(PathBuf, PathBuf)>,
    /// Paths whose pending snapshot is a path-only non-text load. Rollback
    /// must not recreate these as empty regular files (#2502).
    pub(crate) soft_non_text: HashSet<PathBuf>,
}

/// One replace that did not write, kept even when another replace edits the path.
#[derive(Debug, Clone)]
pub(crate) struct ReplaceRefusal {
    pub path: PathBuf,
    pub mode: crate::api::MatchMode,
    pub score: Option<f64>,
    pub matched_text: Option<String>,
    pub reason: &'static str,
}

/// Per-path replace match honesty recorded during plan execution.
#[derive(Debug, Clone)]
pub(crate) struct ReplaceMatchMeta {
    pub mode: crate::api::MatchMode,
    pub score: Option<f64>,
    pub match_count: usize,
    /// Fuzzy/anchored span text actually matched (may differ from plan `old`). #1736
    pub matched_text: Option<String>,
    /// Soft-no-write reason when `match_count` is 0 (`exact_old_absent`,
    /// `below_min_fuzzy_score`, `no_matches`). Used for CLI/tx `refused[]`
    /// honesty.
    pub refuse_reason: Option<&'static str>,
}

/// Apply mutation summaries onto a [`TxOutput`] (aggregates + list).
pub(crate) fn attach_mutations(output: &mut TxOutput, mutations: Vec<TxDocMutation>) {
    if mutations.is_empty() {
        return;
    }
    let changed = mutations.iter().any(|m| m.changed);
    let removed = mutations.iter().map(|m| m.removed).sum();
    output.changed = Some(changed);
    output.removed = Some(removed);
    output.mutations = mutations;
}

/// JSON label for [`crate::api::MatchMode`] (CLI/MCP parity: snake_case strings).
pub(crate) fn match_mode_label(mode: crate::api::MatchMode) -> &'static str {
    match mode {
        crate::api::MatchMode::Exact => "exact",
        crate::api::MatchMode::Fuzzy => "fuzzy",
        crate::api::MatchMode::Anchored => "anchored",
    }
}

/// Worst-case rollup: fuzzy > anchored > exact (#1674 / #1673).
///
/// Thin re-export of [`crate::api::merge_match_modes`] so `tx::replace_op`
/// and callers keep a stable import path.
pub(crate) use crate::api::merge_match_modes;

fn match_meta_for_path(
    path: &Path,
    meta: &HashMap<PathBuf, ReplaceMatchMeta>,
) -> (Option<String>, Option<f64>, Option<usize>, Option<String>) {
    match meta.get(path) {
        Some(m) => (
            Some(match_mode_label(m.mode).to_string()),
            m.score,
            Some(m.match_count),
            m.matched_text.clone(),
        ),
        None => (None, None, None, None),
    }
}

fn is_zero_usize(n: &usize) -> bool {
    *n == 0
}

/// Staged path/meta inputs for [`build_tx_output_with_meta`] (keeps arg count low).
pub(crate) struct TxOutputMetaInputs<'a> {
    pub changes: &'a [(PathBuf, String, String)],
    pub deletions: &'a HashSet<PathBuf>,
    pub existed_before: &'a HashSet<PathBuf>,
    pub replace_match_meta: &'a HashMap<PathBuf, ReplaceMatchMeta>,
    pub renames: &'a [(PathBuf, PathBuf)],
}

pub(crate) fn build_tx_output_with_meta(
    status: &'static str,
    ok: bool,
    cwd: &Path,
    inputs: TxOutputMetaInputs<'_>,
) -> TxOutput {
    let TxOutputMetaInputs {
        changes,
        deletions,
        existed_before,
        replace_match_meta,
        renames,
    } = inputs;
    let mut tx_changes = Vec::new();
    let mut created = 0usize;
    let mut deleted_count = 0usize;
    let mut modified = 0usize;
    let mut renamed_count = 0usize;
    let mut agg_mode: Option<crate::api::MatchMode> = None;
    let mut agg_score: Option<f64> = None;
    let mut agg_count: usize = 0;
    let mut any_replace_meta = false;
    let mut top_matched_text: Option<String> = None;

    let display_path = |p: &Path| -> String {
        crate::files::relative_display(p, cwd)
            .to_string_lossy()
            .into_owned()
    };

    // Explicit file.rename pairs: one "renamed" row (not create+delete).
    let mut rename_from: HashSet<PathBuf> = HashSet::new();
    let mut rename_to: HashSet<PathBuf> = HashSet::new();
    for (from, to) in renames {
        rename_from.insert(from.clone());
        rename_to.insert(to.clone());
        let (match_mode, match_score, match_count, matched_text) =
            match_meta_for_path(to, replace_match_meta);
        if let Some(m) = replace_match_meta.get(to) {
            any_replace_meta = true;
            agg_mode = Some(merge_match_modes(agg_mode, m.mode));
            if matches!(m.mode, crate::api::MatchMode::Fuzzy)
                && let Some(s) = m.score
            {
                agg_score = Some(agg_score.map_or(s, |prev| prev.min(s)));
            }
            agg_count = agg_count.saturating_add(m.match_count);
            top_matched_text =
                crate::api::prefer_widest_matched_text(top_matched_text, m.matched_text.clone());
        }
        let from_str = display_path(from);
        let to_str = display_path(to);
        tx_changes.push(TxChange {
            // Destination is the surviving path agents care about.
            path: to_str.clone(),
            action: "renamed".to_string(),
            from: Some(from_str),
            to: Some(to_str),
            match_mode,
            match_score,
            match_count,
            matched_text,
            style_changed: false,
        });
        renamed_count += 1;
    }

    // O(1) membership for deletion/refuse loops (AI finding + large-tx scale).
    let change_paths: HashSet<&std::path::Path> =
        changes.iter().map(|(c, _, _)| c.as_path()).collect();

    for (path, original, new_content) in changes {
        // Covered by a renamed entry (source deleted / dest created).
        if rename_from.contains(path) || rename_to.contains(path) {
            continue;
        }
        let path_str = display_path(path);
        let (match_mode, match_score, match_count, matched_text) =
            match_meta_for_path(path, replace_match_meta);
        if let Some(m) = replace_match_meta.get(path) {
            any_replace_meta = true;
            agg_mode = Some(merge_match_modes(agg_mode, m.mode));
            if matches!(m.mode, crate::api::MatchMode::Fuzzy)
                && let Some(s) = m.score
            {
                // Worst-case confidence: keep the lowest fuzzy score across paths.
                agg_score = Some(agg_score.map_or(s, |prev| prev.min(s)));
            }
            agg_count = agg_count.saturating_add(m.match_count);
            top_matched_text =
                crate::api::prefer_widest_matched_text(top_matched_text, m.matched_text.clone());
        }
        let style_changed = path_style_changed(path, original, new_content);
        if deletions.contains(path) {
            tx_changes.push(TxChange {
                path: path_str,
                action: "deleted".to_string(),
                from: None,
                to: None,
                match_mode,
                match_score,
                match_count,
                matched_text,
                style_changed: false,
            });
            deleted_count += 1;
        } else if !existed_before.contains(path) {
            tx_changes.push(TxChange {
                path: path_str,
                action: "created".to_string(),
                from: None,
                to: None,
                match_mode,
                match_score,
                match_count,
                matched_text,
                style_changed: false,
            });
            created += 1;
        } else {
            tx_changes.push(TxChange {
                path: path_str,
                action: "modified".to_string(),
                from: None,
                to: None,
                match_mode,
                match_score,
                match_count,
                matched_text,
                style_changed,
            });
            modified += 1;
        }
    }
    // Deletions not captured in changes (empty files).
    for path in deletions {
        if rename_from.contains(path) {
            continue;
        }
        if !change_paths.contains(path.as_path()) {
            let (match_mode, match_score, match_count, matched_text) =
                match_meta_for_path(path, replace_match_meta);
            if let Some(m) = replace_match_meta.get(path) {
                any_replace_meta = true;
                agg_mode = Some(merge_match_modes(agg_mode, m.mode));
                if matches!(m.mode, crate::api::MatchMode::Fuzzy)
                    && let Some(s) = m.score
                {
                    agg_score = Some(agg_score.map_or(s, |prev| prev.min(s)));
                }
                agg_count = agg_count.saturating_add(m.match_count);
                top_matched_text = crate::api::prefer_widest_matched_text(
                    top_matched_text,
                    m.matched_text.clone(),
                );
            }
            tx_changes.push(TxChange {
                path: display_path(path),
                action: "deleted".to_string(),
                from: None,
                to: None,
                match_mode,
                match_score,
                match_count,
                matched_text,
                style_changed: false,
            });
            deleted_count += 1;
        }
    }

    // Soft full refuses (fuzzy fail-closed #1758) store honesty without a write.
    // Fold only when there is no write surface: otherwise refuse meta would poison
    // success aggregates (e.g. exact multi-file apply + one soft refuse → match_mode
    // "fuzzy"). Partial refuses are listed in `refused[]` instead.
    if changes.is_empty() && deletions.is_empty() {
        for m in replace_match_meta.values() {
            any_replace_meta = true;
            agg_mode = Some(merge_match_modes(agg_mode, m.mode));
            if matches!(m.mode, crate::api::MatchMode::Fuzzy)
                && let Some(s) = m.score
            {
                agg_score = Some(agg_score.map_or(s, |prev| prev.min(s)));
            }
            agg_count = agg_count.saturating_add(m.match_count);
            top_matched_text =
                crate::api::prefer_widest_matched_text(top_matched_text, m.matched_text.clone());
        }
    }

    // Paths with recorded meta but no write (fuzzy refuse / floor skip /
    // exact soft no-match). Multi-op success must still list these so agents
    // do not treat overall ok as "every replace applied".
    let mut refused = Vec::new();
    for (path, m) in replace_match_meta {
        // A path can be both written and refused: one replace hit, another
        // replace of a different needle missed. Drop only pure writes.
        let wrote = change_paths.contains(path.as_path()) || deletions.contains(path);
        if wrote && m.refuse_reason.is_none() {
            continue;
        }
        if m.match_count != 0 && m.refuse_reason.is_none() {
            continue;
        }
        // Fuzzy/anchored candidates carry matched_text; exact soft no-match
        // carries refuse_reason "no_matches" without a candidate span.
        if m.matched_text.is_none() && m.refuse_reason != Some("no_matches") {
            continue;
        }
        let reason = m
            .refuse_reason
            .unwrap_or(if m.mode == crate::api::MatchMode::Fuzzy {
                "exact_old_absent"
            } else {
                "no_write"
            });
        refused.push(TxRefused {
            path: display_path(path),
            match_mode: Some(match_mode_label(m.mode).to_string()),
            match_score: m.score,
            matched_text: m.matched_text.clone(),
            reason: reason.to_string(),
        });
    }
    refused.sort_by(|a, b| a.path.cmp(&b.path));

    let (top_mode, top_score) = match agg_mode {
        Some(m) => (
            Some(match_mode_label(m).to_string()),
            if matches!(m, crate::api::MatchMode::Fuzzy) {
                agg_score
            } else {
                None
            },
        ),
        None => (None, None),
    };

    TxOutput {
        ok,
        status: status.to_string(),
        // Only claim applied when a real commit mutated files. Status
        // "success" is also used for dry-run no-ops and lint-only clean
        // plans; agents branch on applied for undo.
        applied: status == "success" && (modified + created + deleted_count + renamed_count > 0),
        files_changed: modified,
        files_created: created,
        files_deleted: deleted_count,
        files_renamed: renamed_count,
        changes: tx_changes,
        reads: Vec::new(),
        searches: Vec::new(),
        lints: Vec::new(),
        mutations: Vec::new(),
        changed: None,
        removed: None,
        error_kind: None,
        error: None,
        suggested_op: None,
        backup_session: None,
        match_mode: top_mode,
        match_score: top_score,
        match_count: if any_replace_meta {
            Some(agg_count)
        } else {
            None
        },
        // Worst-case (widest) span across replace paths (#2007), same as
        // content_edits multi-op rollup. Hosts that need per-path pairing use
        // `changes[].matched_text` / `old` at the plan layer.
        matched_text: top_matched_text,
        refused,
        warnings: crate::plan::take_unknown_plan_key_warnings(),
    }
}

pub(crate) fn build_full_tx_output(
    status: &'static str,
    result: &mut TxExecResult,
    cwd: &Path,
) -> TxOutput {
    let mut output = build_tx_output_with_meta(
        status,
        true,
        cwd,
        TxOutputMetaInputs {
            changes: &result.changes,
            deletions: &result.deletions,
            existed_before: &result.existed_before,
            replace_match_meta: &result.replace_match_meta,
            renames: &result.renames,
        },
    );
    output.reads = std::mem::take(&mut result.tx_reads);
    output.searches = std::mem::take(&mut result.tx_searches);
    output.lints = std::mem::take(&mut result.tx_lints);
    attach_mutations(&mut output, std::mem::take(&mut result.tx_mutations));
    // Explicit refusals survive a later hit that clears the path's meta reason.
    for refusal in &result.replace_refusals {
        let path = crate::files::agent_json_path(None, &refusal.path, cwd);
        if output
            .refused
            .iter()
            .any(|row| row.path == path && row.reason == refusal.reason)
        {
            continue;
        }
        output.refused.push(TxRefused {
            path,
            match_mode: Some(match_mode_label(refusal.mode).to_string()),
            match_score: refusal.score,
            matched_text: refusal.matched_text.clone(),
            reason: refusal.reason.to_string(),
        });
    }
    output.refused.sort_by(|a, b| a.path.cmp(&b.path));
    // Soft no-match replaces: status=no_matches, exit 3. Agents and MCP hosts
    // branch on `ok` first (#1791); keep ok:false so MCP is_error and body agree
    // with CLI --json replace. Still surface error_kind + replace_hint (#1753).
    if status == "no_matches" {
        output.ok = false;
        output.error_kind = Some("no_matches".to_string());
        let detail = result
            .replace_hint
            .as_deref()
            .filter(|h| !h.is_empty())
            .unwrap_or("no matches");
        output.error = Some(detail.to_string());
    }
    // Lint-only (or any plan with lint issues): match CLI md lint-agents
    // exit 2 / ok:false so agents branching on ok/exit do not treat dirty
    // AGENTS.md as clean. Clear applied: lint never writes.
    if matches!(status, "success" | "changes_detected") {
        let lint_issues: usize = output.lints.iter().map(|l| l.issue_count).sum();
        if lint_issues > 0 {
            output.ok = false;
            output.status = "changes_detected".to_string();
            output.error_kind = Some("changes_detected".to_string());
            output.error = Some(format!(
                "lint found {lint_issues} issue(s); see lints[] for details"
            ));
            // Lint does not mutate files; never claim applied.
            if output.files_changed
                + output.files_created
                + output.files_deleted
                + output.files_renamed
                == 0
            {
                output.applied = false;
            }
        }
    }
    output
}

pub(crate) fn describe_exit_status(status: std::process::ExitStatus) -> String {
    match status.code() {
        Some(code) => format!("exit code {code}"),
        None => "terminated by signal".to_string(),
    }
}

pub(crate) fn describe_lifecycle_cwd(base_cwd: &Path, cwd: &Path) -> String {
    if cwd == base_cwd {
        ".".to_string()
    } else {
        crate::files::relative_display(cwd, base_cwd)
            .display()
            .to_string()
    }
}

pub(crate) fn format_error_with_backup_hint(error: &str, backup_session: Option<&str>) -> String {
    match backup_session {
        Some(ts) => format!("{error} (backup session {ts}; run `patchloom undo` to restore)"),
        None => error.to_string(),
    }
}

/// Prefix `error` with `error_kind:` unless it already starts with that kind
/// (EditError Display is already `{kind}: {message}`).
fn format_error_with_kind(error_kind: &str, error: &str) -> String {
    let prefix = format!("{error_kind}: ");
    if error.starts_with(&prefix) || error.starts_with(&format!("{error_kind}:")) {
        error.to_string()
    } else {
        format!("{prefix}{error}")
    }
}

pub(crate) fn build_error_output(
    error_kind: &str,
    error: &str,
    backup_session: Option<&str>,
) -> TxOutput {
    build_error_output_with_suggested_op(error_kind, error, backup_session, None)
}

/// Like [`build_error_output`], with optional machine-stable `suggested_op` (#2133).
pub(crate) fn build_error_output_with_suggested_op(
    error_kind: &str,
    error: &str,
    backup_session: Option<&str>,
    suggested_op: Option<&str>,
) -> TxOutput {
    let body = format_error_with_backup_hint(error, backup_session);
    TxOutput {
        ok: false,
        status: "error".to_string(),
        applied: false,
        files_changed: 0,
        files_created: 0,
        files_deleted: 0,
        files_renamed: 0,
        changes: Vec::new(),
        reads: Vec::new(),
        searches: Vec::new(),
        lints: Vec::new(),
        mutations: Vec::new(),
        changed: None,
        removed: None,
        error_kind: Some(error_kind.to_string()),
        error: Some(format_error_with_kind(error_kind, &body)),
        suggested_op: suggested_op.map(str::to_string),
        backup_session: backup_session.map(str::to_string),
        match_mode: None,
        match_score: None,
        match_count: None,
        matched_text: None,
        refused: Vec::new(),
        warnings: crate::plan::take_unknown_plan_key_warnings(),
    }
}

/// Non-strict lifecycle failure after commit: files are already on disk.
///
/// Agents must see `files_changed` / `changes` / `backup_session` so they do
/// not treat `ok: false` as "nothing wrote" (fixrealloop 2026-07-16).
pub(crate) fn build_applied_with_error_output(
    error_kind: &str,
    error: &str,
    result: &mut TxExecResult,
    cwd: &Path,
    backup_session: Option<&str>,
) -> TxOutput {
    let mut output = build_full_tx_output("error", result, cwd);
    output.ok = false;
    // Writes already committed before this error path.
    output.applied = true;
    output.error_kind = Some(error_kind.to_string());
    let body = format_error_with_backup_hint(error, backup_session);
    output.error = Some(format_error_with_kind(error_kind, &body));
    if output.backup_session.is_none() {
        output.backup_session = backup_session.map(str::to_string);
    }
    output
}

/// Map a `TxOutput` (PlanReport) to the traditional exit code for CLI/MCP compat.
pub fn exit_code_from_tx_output(report: &TxOutput) -> u8 {
    if report.ok {
        // Preview/check with mutations keeps ok:true (not an error) but exit 2.
        // Lint issues force ok:false + error_kind=changes_detected (handled below).
        match report.status.as_str() {
            "no_matches" => exit::NO_MATCHES,
            "changes_detected" => exit::CHANGES_DETECTED,
            _ => exit::SUCCESS,
        }
    } else {
        match report.error_kind.as_deref() {
            Some("no_matches") => exit::NO_MATCHES,
            Some("parse_error") | Some("parse_timeout") => exit::PARSE_ERROR,
            Some("ambiguous") => exit::AMBIGUOUS,
            Some("rollback") => exit::ROLLBACK,
            Some("rollback_failed") => exit::FAILURE,
            Some("validation_failed") | Some("format_failed") | Some("verification_failed") => {
                exit::VALIDATION_FAILED
            }
            Some("operation_failed") => exit::OPERATION_FAILED,
            Some("conflicts") => exit::CONFLICTS,
            Some("changes_detected") => exit::CHANGES_DETECTED,
            // parse_error already handled above; keep exhaustive for clarity
            _ => exit::FAILURE,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    // ---- describe_exit_status ----

    /// Spawn a process that exits with the given code on both Unix and Windows.
    fn command_for_exit_code(code: i32) -> std::process::Command {
        #[cfg(windows)]
        {
            let mut cmd = std::process::Command::new("cmd");
            cmd.args(["/C", &format!("exit {code}")]);
            cmd
        }
        #[cfg(not(windows))]
        {
            if code == 0 {
                std::process::Command::new("true")
            } else {
                std::process::Command::new("false")
            }
        }
    }

    #[test]
    fn describe_exit_status_code_zero() {
        let status = command_for_exit_code(0).status().unwrap();
        assert_eq!(describe_exit_status(status), "exit code 0");
    }

    #[test]
    fn describe_exit_status_code_nonzero() {
        let status = command_for_exit_code(1).status().unwrap();
        assert_eq!(describe_exit_status(status), "exit code 1");
    }

    // ---- describe_lifecycle_cwd ----

    #[test]
    fn describe_lifecycle_cwd_same() {
        let cwd = Path::new("/tmp/project");
        assert_eq!(describe_lifecycle_cwd(cwd, cwd), ".");
    }

    #[test]
    fn describe_lifecycle_cwd_subdir() {
        let base = Path::new("/tmp/project");
        let sub = Path::new("/tmp/project/src/lib");
        assert_eq!(describe_lifecycle_cwd(base, sub), "src/lib");
    }

    // ---- format_error_with_backup_hint ----

    #[test]
    fn format_error_without_backup() {
        assert_eq!(format_error_with_backup_hint("oops", None), "oops");
    }

    #[test]
    fn format_error_with_backup() {
        let msg = format_error_with_backup_hint("oops", Some("20260101T120000"));
        assert!(msg.contains("backup session 20260101T120000"));
        assert!(msg.contains("patchloom undo"));
    }

    // ---- build_error_output ----

    #[test]
    fn build_error_output_fields() {
        let out = build_error_output("parse_error", "bad plan", None);
        assert!(!out.ok);
        assert_eq!(out.status, "error");
        assert_eq!(out.error_kind.as_deref(), Some("parse_error"));
        assert!(out.error.as_ref().unwrap().contains("bad plan"));
        assert_eq!(out.files_changed, 0);
        assert!(out.backup_session.is_none());
    }

    #[test]
    fn format_error_with_kind_skips_duplicate_prefix() {
        let already = "guard_rejected: path rejected by workspace guard: escapes";
        assert_eq!(
            format_error_with_kind("guard_rejected", already),
            already,
            "must not double-prefix EditError Display"
        );
        assert_eq!(
            format_error_with_kind("parse_error", "bad plan"),
            "parse_error: bad plan"
        );
    }

    #[test]
    fn build_error_output_with_backup() {
        let out = build_error_output("rollback", "fail", Some("ts123"));
        assert_eq!(out.backup_session.as_deref(), Some("ts123"));
        assert!(out.error.as_ref().unwrap().contains("patchloom undo"));
    }

    /// Building a report must take the thread-local unknown-key warning so
    /// the next call on this worker does not copy it (#2486 still warns).
    #[test]
    fn build_output_consumes_unknown_plan_warnings() {
        let bogus = || {
            serde_json::json!({
                "operations": [{
                    "op": "replace",
                    "path": "a.txt",
                    "old": "a",
                    "new": "b",
                    "bogus_key": true
                }]
            })
        };
        crate::plan::plan_from_json_value(bogus()).expect("unknown key must still parse");
        let dir = tempfile::TempDir::new().unwrap();
        let out = build_tx_output_with_meta(
            "success",
            true,
            dir.path(),
            TxOutputMetaInputs {
                changes: &[],
                deletions: &HashSet::new(),
                existed_before: &HashSet::new(),
                replace_match_meta: &HashMap::new(),
                renames: &[],
            },
        );
        assert!(
            out.warnings.iter().any(|w| w.contains("bogus_key")),
            "success report must include the unknown key: {:?}",
            out.warnings
        );
        assert!(
            crate::plan::unknown_plan_key_warnings().is_empty(),
            "success report must consume the thread-local warning"
        );

        crate::plan::plan_from_json_value(bogus()).expect("unknown key must still parse");
        let err = build_error_output("not_found", "missing", None);
        assert!(
            err.warnings.iter().any(|w| w.contains("bogus_key")),
            "error report must include the unknown key: {:?}",
            err.warnings
        );
        assert!(
            crate::plan::unknown_plan_key_warnings().is_empty(),
            "error report must consume the thread-local warning"
        );
    }

    // ---- exit_code_from_tx_output ----

    fn ok_output(status: &str) -> TxOutput {
        TxOutput {
            ok: true,
            status: status.to_string(),
            applied: status == "success",
            files_changed: 0,
            files_created: 0,
            files_deleted: 0,
            files_renamed: 0,
            changes: Vec::new(),
            reads: Vec::new(),
            searches: Vec::new(),
            lints: Vec::new(),
            mutations: Vec::new(),
            changed: None,
            removed: None,
            error_kind: None,
            error: None,
            suggested_op: None,
            backup_session: None,
            match_mode: None,
            match_score: None,
            match_count: None,
            matched_text: None,
            refused: Vec::new(),
            warnings: Vec::new(),
        }
    }

    fn err_output(kind: &str) -> TxOutput {
        TxOutput {
            ok: false,
            status: "error".to_string(),
            applied: false,
            files_changed: 0,
            files_created: 0,
            files_deleted: 0,
            files_renamed: 0,
            changes: Vec::new(),
            reads: Vec::new(),
            searches: Vec::new(),
            lints: Vec::new(),
            mutations: Vec::new(),
            changed: None,
            removed: None,
            error_kind: Some(kind.to_string()),
            error: Some("test error".to_string()),
            suggested_op: None,
            backup_session: None,
            match_mode: None,
            match_score: None,
            match_count: None,
            matched_text: None,
            refused: Vec::new(),
            warnings: Vec::new(),
        }
    }

    #[test]
    fn attach_mutations_sets_aggregates() {
        let mut out = ok_output("success");
        attach_mutations(
            &mut out,
            vec![
                TxDocMutation {
                    path: "a.json".into(),
                    op: "doc.delete_where".into(),
                    changed: true,
                    removed: 2,
                },
                TxDocMutation {
                    path: "b.json".into(),
                    op: "doc.delete".into(),
                    changed: false,
                    removed: 0,
                },
            ],
        );
        assert_eq!(out.changed, Some(true));
        assert_eq!(out.removed, Some(2));
        assert_eq!(out.mutations.len(), 2);
        assert_eq!(out.mutations[0].removed, 2);
    }

    #[test]
    fn attach_mutations_empty_is_noop() {
        let mut out = ok_output("success");
        attach_mutations(&mut out, Vec::new());
        assert_eq!(out.changed, None);
        assert_eq!(out.removed, None);
        assert!(out.mutations.is_empty());
    }

    #[test]
    fn exit_code_success() {
        assert_eq!(
            exit_code_from_tx_output(&ok_output("success")),
            exit::SUCCESS
        );
    }

    #[test]
    fn exit_code_ok_changes_detected() {
        // Dry-run/check with file changes: ok:true, status changes_detected, exit 2.
        assert_eq!(
            exit_code_from_tx_output(&ok_output("changes_detected")),
            exit::CHANGES_DETECTED
        );
    }

    #[test]
    fn exit_code_ok_no_matches() {
        assert_eq!(
            exit_code_from_tx_output(&ok_output("no_matches")),
            exit::NO_MATCHES
        );
    }

    #[test]
    fn exit_code_error_kinds() {
        assert_eq!(
            exit_code_from_tx_output(&err_output("no_matches")),
            exit::NO_MATCHES
        );
        assert_eq!(
            exit_code_from_tx_output(&err_output("parse_error")),
            exit::PARSE_ERROR
        );
        assert_eq!(
            exit_code_from_tx_output(&err_output("parse_timeout")),
            exit::PARSE_ERROR
        );
        assert_eq!(
            exit_code_from_tx_output(&err_output("rollback")),
            exit::ROLLBACK
        );
        assert_eq!(
            exit_code_from_tx_output(&err_output("rollback_failed")),
            exit::FAILURE
        );
        assert_eq!(
            exit_code_from_tx_output(&err_output("validation_failed")),
            exit::VALIDATION_FAILED
        );
        assert_eq!(
            exit_code_from_tx_output(&err_output("format_failed")),
            exit::VALIDATION_FAILED
        );
        assert_eq!(
            exit_code_from_tx_output(&err_output("verification_failed")),
            exit::VALIDATION_FAILED
        );
        assert_eq!(
            exit_code_from_tx_output(&err_output("operation_failed")),
            exit::OPERATION_FAILED
        );
        assert_eq!(
            exit_code_from_tx_output(&err_output("ambiguous")),
            exit::AMBIGUOUS
        );
        assert_eq!(
            exit_code_from_tx_output(&err_output("unknown_kind")),
            exit::FAILURE
        );
    }

    #[test]
    fn exit_code_from_tx_output_parse_timeout_is_parse_error() {
        let out = err_output("parse_timeout");
        assert!(!out.ok);
        assert_eq!(out.error_kind.as_deref(), Some("parse_timeout"));
        assert_eq!(exit_code_from_tx_output(&out), exit::PARSE_ERROR);
        assert_ne!(exit_code_from_tx_output(&out), exit::FAILURE);
    }

    // ---- build_tx_output ----

    #[test]
    fn build_tx_output_classifies_changes() {
        let cwd = Path::new("/project");
        let existed = HashSet::from([PathBuf::from("/project/existing.txt")]);
        let deletions = HashSet::from([PathBuf::from("/project/removed.txt")]);
        let changes = vec![
            (
                PathBuf::from("/project/existing.txt"),
                "old".to_string(),
                "new".to_string(),
            ),
            (
                PathBuf::from("/project/brand_new.txt"),
                String::new(),
                "content".to_string(),
            ),
            (
                PathBuf::from("/project/removed.txt"),
                "was here".to_string(),
                String::new(),
            ),
        ];

        let out = build_tx_output_with_meta(
            "success",
            true,
            cwd,
            TxOutputMetaInputs {
                changes: &changes,
                deletions: &deletions,
                existed_before: &existed,
                replace_match_meta: &HashMap::new(),
                renames: &[],
            },
        );
        assert!(out.ok);
        assert_eq!(out.files_changed, 1); // existing.txt modified
        assert_eq!(out.files_created, 1); // brand_new.txt
        assert_eq!(out.files_deleted, 1); // removed.txt
        assert_eq!(out.changes.len(), 3);

        let actions: Vec<&str> = out.changes.iter().map(|c| c.action.as_str()).collect();
        assert!(actions.contains(&"modified"));
        assert!(actions.contains(&"created"));
        assert!(actions.contains(&"deleted"));
    }

    /// Explicit file.rename must surface as one `renamed` change, not create+delete.
    #[test]
    fn build_tx_output_classifies_file_rename() {
        let cwd = Path::new("/project");
        let from = PathBuf::from("/project/old.txt");
        let to = PathBuf::from("/project/new.txt");
        let changes = vec![
            (to.clone(), String::new(), "body\n".to_string()),
            (from.clone(), "body\n".to_string(), String::new()),
        ];
        let deletions = HashSet::from([from.clone()]);
        let renames = vec![(from, to)];
        let out = build_tx_output_with_meta(
            "success",
            true,
            cwd,
            TxOutputMetaInputs {
                changes: &changes,
                deletions: &deletions,
                existed_before: &HashSet::new(),
                replace_match_meta: &HashMap::new(),
                renames: &renames,
            },
        );
        assert_eq!(out.files_renamed, 1);
        assert_eq!(out.files_created, 0);
        assert_eq!(out.files_deleted, 0);
        assert_eq!(out.files_changed, 0);
        assert_eq!(out.changes.len(), 1);
        assert_eq!(out.changes[0].action, "renamed");
        assert_eq!(out.changes[0].path, "new.txt");
        assert_eq!(out.changes[0].from.as_deref(), Some("old.txt"));
        assert_eq!(out.changes[0].to.as_deref(), Some("new.txt"));
    }

    #[test]
    fn build_tx_output_empty_changes() {
        let cwd = Path::new("/project");
        let out = build_tx_output_with_meta(
            "success",
            true,
            cwd,
            TxOutputMetaInputs {
                changes: &[],
                deletions: &HashSet::new(),
                existed_before: &HashSet::new(),
                replace_match_meta: &HashMap::new(),
                renames: &[],
            },
        );
        assert_eq!(out.files_changed, 0);
        assert_eq!(out.files_created, 0);
        assert_eq!(out.files_deleted, 0);
        assert!(out.changes.is_empty());
    }

    #[test]
    fn build_tx_output_includes_replace_match_mode() {
        let cwd = Path::new("/project");
        let path = PathBuf::from("/project/a.txt");
        let existed = HashSet::from([path.clone()]);
        let changes = vec![(path.clone(), "old".into(), "new".into())];
        let mut meta = HashMap::new();
        meta.insert(
            path,
            ReplaceMatchMeta {
                mode: crate::api::MatchMode::Fuzzy,
                score: Some(0.91),
                match_count: 1,
                matched_text: Some("proccess".into()),
                refuse_reason: None,
            },
        );
        let out = build_tx_output_with_meta(
            "success",
            true,
            cwd,
            TxOutputMetaInputs {
                changes: &changes,
                deletions: &HashSet::new(),
                existed_before: &existed,
                replace_match_meta: &meta,
                renames: &[],
            },
        );
        assert_eq!(out.match_mode.as_deref(), Some("fuzzy"));
        assert_eq!(out.match_score, Some(0.91));
        assert_eq!(out.match_count, Some(1));
        assert_eq!(out.changes.len(), 1);
        assert_eq!(out.changes[0].match_mode.as_deref(), Some("fuzzy"));
        assert_eq!(out.changes[0].match_score, Some(0.91));
        assert_eq!(out.changes[0].match_count, Some(1));
        assert_eq!(out.matched_text.as_deref(), Some("proccess"));
        assert_eq!(out.changes[0].matched_text.as_deref(), Some("proccess"));
        let json = serde_json::to_string(&out).unwrap();
        assert!(json.contains("\"match_mode\":\"fuzzy\""), "{json}");
        assert!(json.contains("\"match_count\":1"), "{json}");
        assert!(json.contains("\"matched_text\":\"proccess\""), "{json}");
    }

    /// Multi-path fuzzy aggregate must report the minimum score (worst case).
    #[test]
    fn build_tx_output_fuzzy_agg_score_is_minimum() {
        let cwd = Path::new("/project");
        let a = PathBuf::from("/project/a.txt");
        let b = PathBuf::from("/project/b.txt");
        let existed = HashSet::from([a.clone(), b.clone()]);
        let changes = vec![
            (a.clone(), "old".into(), "new".into()),
            (b.clone(), "old".into(), "new".into()),
        ];
        let mut meta = HashMap::new();
        meta.insert(
            a,
            ReplaceMatchMeta {
                mode: crate::api::MatchMode::Fuzzy,
                score: Some(0.95),
                match_count: 1,
                matched_text: Some("short".into()),
                refuse_reason: None,
            },
        );
        meta.insert(
            b,
            ReplaceMatchMeta {
                mode: crate::api::MatchMode::Fuzzy,
                score: Some(0.80),
                match_count: 1,
                matched_text: Some("much_wider_matched_span".into()),
                refuse_reason: None,
            },
        );
        let out = build_tx_output_with_meta(
            "success",
            true,
            cwd,
            TxOutputMetaInputs {
                changes: &changes,
                deletions: &HashSet::new(),
                existed_before: &existed,
                replace_match_meta: &meta,
                renames: &[],
            },
        );
        assert_eq!(out.match_mode.as_deref(), Some("fuzzy"));
        assert_eq!(
            out.match_score,
            Some(0.80),
            "worst-case aggregate score must be the min fuzzy score"
        );
        assert_eq!(
            out.matched_text.as_deref(),
            Some("much_wider_matched_span"),
            "multi-path top-level matched_text must be widest span (#2007)"
        );
        assert_eq!(out.match_count, Some(2));
    }

    /// Single replace path still surfaces top-level matched_text among other
    /// non-replace changes (#2007 multi-path widest still covers the lone span).
    #[test]
    fn build_tx_output_matched_text_when_single_replace_among_other_changes() {
        let cwd = Path::new("/project");
        let replaced = PathBuf::from("/project/a.txt");
        let other = PathBuf::from("/project/b.txt");
        let existed = HashSet::from([replaced.clone(), other.clone()]);
        let changes = vec![
            (replaced.clone(), "old".into(), "new".into()),
            (other, "x".into(), "y".into()),
        ];
        let mut meta = HashMap::new();
        meta.insert(
            replaced,
            ReplaceMatchMeta {
                mode: crate::api::MatchMode::Fuzzy,
                score: Some(0.88),
                match_count: 1,
                matched_text: Some("live_span".into()),
                refuse_reason: None,
            },
        );
        let out = build_tx_output_with_meta(
            "success",
            true,
            cwd,
            TxOutputMetaInputs {
                changes: &changes,
                deletions: &HashSet::new(),
                existed_before: &existed,
                replace_match_meta: &meta,
                renames: &[],
            },
        );
        assert_eq!(
            out.matched_text.as_deref(),
            Some("live_span"),
            "single replace path must surface matched_text even when other files changed"
        );
        assert_eq!(out.match_score, Some(0.88));
    }

    #[test]
    fn applied_true_on_success_status_false_on_preview() {
        let preview = build_tx_output_with_meta(
            "changes_detected",
            true,
            Path::new("/tmp"),
            TxOutputMetaInputs {
                changes: &[],
                deletions: &Default::default(),
                existed_before: &Default::default(),
                replace_match_meta: &Default::default(),
                renames: &[],
            },
        );
        assert!(!preview.applied, "preview must set applied=false");
        // success with zero mutations is a no-op / dry-run identity: applied=false
        let noop = build_tx_output_with_meta(
            "success",
            true,
            Path::new("/tmp"),
            TxOutputMetaInputs {
                changes: &[],
                deletions: &Default::default(),
                existed_before: &Default::default(),
                replace_match_meta: &Default::default(),
                renames: &[],
            },
        );
        assert!(
            !noop.applied,
            "success with no file mutations must set applied=false"
        );
        let mut existed = HashSet::new();
        existed.insert(PathBuf::from("/tmp/a.txt"));
        let changes = vec![(
            PathBuf::from("/tmp/a.txt"),
            "old".to_string(),
            "new".to_string(),
        )];
        let applied = build_tx_output_with_meta(
            "success",
            true,
            Path::new("/tmp"),
            TxOutputMetaInputs {
                changes: &changes,
                deletions: &Default::default(),
                existed_before: &existed,
                replace_match_meta: &Default::default(),
                renames: &[],
            },
        );
        assert!(
            applied.applied,
            "success with real file mutations must set applied=true"
        );
        let err = build_error_output("invalid_input", "nope", None);
        assert!(!err.applied, "pure error must set applied=false");
    }

    // ---- TxOutput serde round-trip ----

    #[test]
    fn tx_output_serde_round_trip() {
        let out = ok_output("success");
        assert!(out.applied, "success fixture must set applied");
        let json = serde_json::to_string(&out).expect("serialize TxOutput");
        assert!(
            json.contains("\"applied\":true"),
            "applied must be on the wire, not only the default: {json}"
        );
        let parsed: TxOutput = serde_json::from_str(&json).expect("deserialize TxOutput");
        assert_eq!(parsed.ok, out.ok);
        assert_eq!(parsed.status, out.status);
        assert_eq!(parsed.applied, out.applied);
    }

    #[test]
    fn tx_output_skips_empty_optional_fields() {
        let out = ok_output("success");
        let json = serde_json::to_string(&out).unwrap();
        // Empty reads/searches/lints should be omitted
        assert!(!json.contains("\"reads\""));
        assert!(!json.contains("\"searches\""));
        assert!(!json.contains("\"lints\""));
        assert!(!json.contains("\"error\""));
    }

    /// Soft no_matches reports must carry error_kind + replace_hint for agents.
    #[test]
    fn build_full_tx_output_no_matches_includes_hint() {
        use std::collections::HashMap;
        let cwd = Path::new("/project");
        let mut result = TxExecResult {
            changes: vec![],
            deletions: HashSet::new(),
            existed_before: HashSet::new(),
            pending: HashMap::new(),
            tx_reads: vec![],
            tx_searches: vec![],
            tx_lints: vec![],
            tx_mutations: vec![],
            no_effective_changes: true,
            replace_no_matches: true,
            replace_hint: Some(
                "fuzzy match score 0.900 below min_fuzzy_score 1 for \"proccess\"".into(),
            ),
            replace_match_meta: HashMap::new(),
            replace_refusals: Vec::new(),
            renames: vec![],
            soft_non_text: HashSet::new(),
        };
        let out = build_full_tx_output("no_matches", &mut result, cwd);
        assert_eq!(out.status, "no_matches");
        assert!(
            !out.ok,
            "no_matches must set ok:false so MCP/CLI agents agree (#1791)"
        );
        assert_eq!(out.error_kind.as_deref(), Some("no_matches"));
        assert!(
            out.error
                .as_deref()
                .is_some_and(|e| e.contains("min_fuzzy_score")),
            "hint must appear in error: {:?}",
            out.error
        );
        assert_eq!(exit_code_from_tx_output(&out), exit::NO_MATCHES);
    }

    /// Soft refuse (#1758) records replace_match_meta without a write; no_matches
    /// JSON must still expose match_mode / match_score / matched_text.
    #[test]
    fn build_full_tx_output_no_matches_includes_refuse_match_meta() {
        use std::collections::HashMap;
        let cwd = Path::new("/project");
        let mut meta = HashMap::new();
        meta.insert(
            PathBuf::from("/project/app.py"),
            ReplaceMatchMeta {
                mode: crate::api::MatchMode::Fuzzy,
                score: Some(0.987),
                match_count: 0,
                matched_text: Some("compute_checksum".into()),
                refuse_reason: None,
            },
        );
        let mut result = TxExecResult {
            changes: vec![],
            deletions: HashSet::new(),
            existed_before: HashSet::new(),
            pending: HashMap::new(),
            tx_reads: vec![],
            tx_searches: vec![],
            tx_lints: vec![],
            tx_mutations: vec![],
            no_effective_changes: true,
            replace_no_matches: true,
            replace_hint: Some("exact old absent; best fuzzy candidate".into()),
            replace_match_meta: meta,
            replace_refusals: Vec::new(),
            renames: vec![],
            soft_non_text: HashSet::new(),
        };
        let out = build_full_tx_output("no_matches", &mut result, cwd);
        assert_eq!(out.status, "no_matches");
        assert_eq!(out.match_mode.as_deref(), Some("fuzzy"));
        assert_eq!(out.match_score, Some(0.987));
        assert_eq!(out.matched_text.as_deref(), Some("compute_checksum"));
        assert_eq!(out.match_count, Some(0));
    }

    /// Partial apply + soft refuse must not report aggregate match_mode=fuzzy.
    #[test]
    fn build_full_tx_output_partial_success_ignores_refuse_meta_in_aggregate() {
        use std::collections::HashMap;
        let cwd = Path::new("/project");
        let changed = PathBuf::from("/project/a.txt");
        let refused = PathBuf::from("/project/b.txt");
        let mut meta = HashMap::new();
        meta.insert(
            changed.clone(),
            ReplaceMatchMeta {
                mode: crate::api::MatchMode::Exact,
                score: None,
                match_count: 1,
                matched_text: None,
                refuse_reason: None,
            },
        );
        meta.insert(
            refused,
            ReplaceMatchMeta {
                mode: crate::api::MatchMode::Fuzzy,
                score: Some(0.97),
                match_count: 0,
                matched_text: Some("helo world".into()),
                refuse_reason: Some("exact_old_absent"),
            },
        );
        let mut result = TxExecResult {
            changes: vec![(changed, "hello world\n".into(), "hi\n".into())],
            deletions: HashSet::new(),
            existed_before: {
                let mut s = HashSet::new();
                s.insert(PathBuf::from("/project/a.txt"));
                s
            },
            pending: HashMap::new(),
            tx_reads: vec![],
            tx_searches: vec![],
            tx_lints: vec![],
            tx_mutations: vec![],
            no_effective_changes: false,
            replace_no_matches: false,
            replace_hint: Some("exact old absent".into()),
            replace_match_meta: meta,
            replace_refusals: Vec::new(),
            renames: vec![],
            soft_non_text: HashSet::new(),
        };
        let out = build_full_tx_output("success", &mut result, cwd);
        assert_eq!(out.status, "success");
        assert_eq!(out.match_mode.as_deref(), Some("exact"));
        assert!(out.match_score.is_none());
        assert_eq!(out.match_count, Some(1));
        assert_eq!(out.refused.len(), 1);
        assert_eq!(out.refused[0].path, "b.txt");
        assert_eq!(out.refused[0].match_mode.as_deref(), Some("fuzzy"));
        assert_eq!(out.refused[0].reason, "exact_old_absent");
        assert_eq!(out.refused[0].matched_text.as_deref(), Some("helo world"));
    }

    /// Non-strict format/validation failure after commit must list applied
    /// changes (not empty files_changed=0).
    #[test]
    fn build_applied_with_error_output_includes_changes_and_backup() {
        use std::collections::HashMap;
        let cwd = Path::new("/project");
        let path = PathBuf::from("/project/a.txt");
        let mut meta = HashMap::new();
        meta.insert(
            path.clone(),
            ReplaceMatchMeta {
                mode: crate::api::MatchMode::Exact,
                score: None,
                match_count: 1,
                matched_text: None,
                refuse_reason: None,
            },
        );
        let mut result = TxExecResult {
            changes: vec![(path, "hello\n".into(), "world\n".into())],
            deletions: HashSet::new(),
            existed_before: {
                let mut s = HashSet::new();
                s.insert(PathBuf::from("/project/a.txt"));
                s
            },
            pending: HashMap::new(),
            tx_reads: vec![],
            tx_searches: vec![],
            tx_lints: vec![],
            tx_mutations: vec![],
            no_effective_changes: false,
            replace_no_matches: false,
            replace_hint: None,
            replace_match_meta: meta,
            replace_refusals: Vec::new(),
            renames: vec![],
            soft_non_text: HashSet::new(),
        };
        let out = build_applied_with_error_output(
            "format_failed",
            "format step failed (step 1, exit code 1, cwd: .)",
            &mut result,
            cwd,
            Some("123_0"),
        );
        assert!(!out.ok);
        assert_eq!(out.error_kind.as_deref(), Some("format_failed"));
        assert_eq!(out.files_changed, 1);
        assert_eq!(out.changes.len(), 1);
        assert_eq!(out.backup_session.as_deref(), Some("123_0"));
        assert!(
            out.error
                .as_deref()
                .is_some_and(|e| e.contains("backup session") && e.contains("undo")),
            "{:?}",
            out.error
        );
    }

    /// Multi-op success with an exact soft no-match must list refused[] so
    /// agents do not treat overall ok as every replace having applied
    /// (fixrealloop 2026-07-16).
    #[test]
    fn build_full_tx_output_partial_success_surfaces_exact_soft_no_match() {
        use std::collections::HashMap;
        let cwd = Path::new("/project");
        let created = PathBuf::from("/project/g.txt");
        let missed = PathBuf::from("/project/f.txt");
        let mut meta = HashMap::new();
        meta.insert(
            missed,
            ReplaceMatchMeta {
                mode: crate::api::MatchMode::Exact,
                score: None,
                match_count: 0,
                matched_text: None,
                refuse_reason: Some("no_matches"),
            },
        );
        let mut result = TxExecResult {
            changes: vec![(created, String::new(), "hi\n".into())],
            deletions: HashSet::new(),
            existed_before: HashSet::new(),
            pending: HashMap::new(),
            tx_reads: vec![],
            tx_searches: vec![],
            tx_lints: vec![],
            tx_mutations: vec![],
            no_effective_changes: false,
            replace_no_matches: false,
            replace_hint: Some("no matches for 'missing' in f.txt".into()),
            replace_match_meta: meta,
            replace_refusals: Vec::new(),
            renames: vec![],
            soft_non_text: HashSet::new(),
        };
        let out = build_full_tx_output("success", &mut result, cwd);
        assert_eq!(out.status, "success");
        assert_eq!(out.files_created, 1);
        assert_eq!(
            out.refused.len(),
            1,
            "exact soft miss must surface: {out:?}"
        );
        assert_eq!(out.refused[0].path, "f.txt");
        assert_eq!(out.refused[0].reason, "no_matches");
        assert_eq!(out.refused[0].match_mode.as_deref(), Some("exact"));
        assert!(out.refused[0].matched_text.is_none());
    }

    /// A hit and a miss on the same path must still list refused[].
    /// The successful write used to clear the soft-miss reason.
    #[test]
    fn build_full_tx_output_same_path_hit_and_miss_lists_refused() {
        use std::collections::HashMap;
        let cwd = Path::new("/project");
        let path = PathBuf::from("/project/note.txt");
        let mut meta = HashMap::new();
        meta.insert(
            path.clone(),
            ReplaceMatchMeta {
                mode: crate::api::MatchMode::Exact,
                score: None,
                match_count: 1,
                matched_text: None,
                refuse_reason: Some("no_matches"),
            },
        );
        let mut existed = HashSet::new();
        existed.insert(path.clone());
        let mut result = TxExecResult {
            changes: vec![(path, "hello\n".into(), "hi\n".into())],
            deletions: HashSet::new(),
            existed_before: existed,
            pending: HashMap::new(),
            tx_reads: vec![],
            tx_searches: vec![],
            tx_lints: vec![],
            tx_mutations: vec![],
            no_effective_changes: false,
            replace_no_matches: false,
            replace_hint: Some("no matches for 'missing' in note.txt".into()),
            replace_match_meta: meta,
            replace_refusals: Vec::new(),
            renames: vec![],
            soft_non_text: HashSet::new(),
        };
        let out = build_full_tx_output("success", &mut result, cwd);
        assert_eq!(out.files_changed, 1);
        assert_eq!(out.refused.len(), 1, "{out:?}");
        assert_eq!(out.refused[0].path, "note.txt");
        assert_eq!(out.refused[0].reason, "no_matches");
    }

    /// A cleared path-meta reason must not drop a refusal that was recorded
    /// on the append-only list.
    #[test]
    fn refusal_list_survives_when_path_meta_reason_is_cleared() {
        use std::collections::HashMap;
        let cwd = Path::new("/project");
        let path = PathBuf::from("/project/note.txt");
        let mut meta = HashMap::new();
        meta.insert(
            path.clone(),
            ReplaceMatchMeta {
                mode: crate::api::MatchMode::Exact,
                score: None,
                match_count: 1,
                matched_text: None,
                refuse_reason: None,
            },
        );
        let mut existed = HashSet::new();
        existed.insert(path.clone());
        let mut result = TxExecResult {
            changes: vec![(path.clone(), "hello\n".into(), "hi\n".into())],
            deletions: HashSet::new(),
            existed_before: existed,
            pending: HashMap::new(),
            tx_reads: vec![],
            tx_searches: vec![],
            tx_lints: vec![],
            tx_mutations: vec![],
            no_effective_changes: false,
            replace_no_matches: false,
            replace_hint: None,
            replace_match_meta: meta,
            replace_refusals: vec![ReplaceRefusal {
                path,
                mode: crate::api::MatchMode::Exact,
                score: None,
                matched_text: None,
                reason: "no_matches",
            }],
            renames: vec![],
            soft_non_text: HashSet::new(),
        };
        let out = build_full_tx_output("success", &mut result, cwd);
        assert_eq!(out.refused.len(), 1, "{out:?}");
        assert_eq!(out.refused[0].path, "note.txt");
        assert_eq!(out.refused[0].reason, "no_matches");
    }

    /// Hosts may deserialize older plan/tx JSON that never had match honesty
    /// fields. Missing keys must default to None (parity with TxChange).
    #[test]
    fn tx_output_deserializes_minimal_json_without_match_fields() {
        let json = r#"{"ok":true,"status":"success","files_changed":0,"files_created":0,"files_deleted":0,"changes":[]}"#;
        let parsed: TxOutput = serde_json::from_str(json).expect("minimal TxOutput JSON");
        assert!(parsed.ok);
        assert!(parsed.match_mode.is_none());
        assert!(parsed.match_score.is_none());
        assert!(parsed.match_count.is_none());
        assert!(parsed.matched_text.is_none());
        assert!(parsed.backup_session.is_none());
        assert!(parsed.error_kind.is_none());
    }
}
