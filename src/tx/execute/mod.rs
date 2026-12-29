//! Operation dispatcher and in-memory plan execution.
//!
//! size-waiver: single-domain op dispatch + PathGuard per-op matrix (#2219 / #1408).
//!
//! File mutations: [`file_ops`]. Write policy: [`policy`].
//! Other handlers: `tx/{ast,md,patch,replace,search,tidy}_op`.

use super::output::{TxDocMutation, TxExecResult, TxLintResult, TxReadResult, TxSearchResult};
use super::validate::op_label;
use crate::ops::doc::{
    FileFormat, MutationResult, apply_doc_mutation, detect_format, parse_doc,
    serialize_value_preserving,
};
use crate::plan::{Operation, Plan};
use crate::tx::context::EngineContext;
use crate::write::apply_policy;

use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

mod file_ops;
mod notebook;
mod policy;
#[cfg(test)]
mod tests;

pub(crate) use file_ops::execute_file_op;
pub(crate) use policy::{build_write_policy, build_write_policy_with_plan};

/// Upfront PathGuard for one plan op.
///
/// [`Operation::FileDelete`] / [`Operation::FileRename`] use entry mode
/// (no-follow last component, #2115). [`Operation::PatchApply`] is
/// per-file: git rename and empty-hunk delete use entry mode; content
/// hunks and leftover hunked-delete rewrites use follow mode so symlink
/// smuggling stays blocked (MPI 2026-08-02 / MCP `apply_patch`).
pub(crate) fn enforce_guard_for_op(
    g: &crate::containment::PathGuard,
    op: &Operation,
) -> anyhow::Result<()> {
    if let Operation::PatchApply { diff, .. } = op {
        if crate::ops::begin_patch::looks_like_begin_patch(diff) {
            if let Ok(ops) = crate::ops::begin_patch::parse_begin_patch(diff) {
                for (path, entry) in crate::ops::begin_patch::begin_patch_containment_checks(&ops) {
                    if entry {
                        g.check_path_entry(&path)
                            .map_err(crate::fallback::EditError::guard_rejected)?;
                    } else {
                        g.check_path(&path)
                            .map_err(crate::fallback::EditError::guard_rejected)?;
                    }
                }
            }
            return Ok(());
        }
        if crate::ops::search_replace::looks_like_search_replace(diff) {
            if let Ok(paths) = crate::ops::search_replace::search_replace_declared_paths(diff) {
                for path in paths {
                    g.check_path(&path)
                        .map_err(crate::fallback::EditError::guard_rejected)?;
                }
            }
            return Ok(());
        }
        // Parse failure deferred to apply time (same as declared_paths).
        if let Ok(files) = crate::ops::patch::parse_patch(diff) {
            for pf in files {
                if pf.uses_entry_containment() {
                    g.check_path_entry(&pf.path)
                        .map_err(crate::fallback::EditError::guard_rejected)?;
                    if let Some(from) = &pf.rename_from {
                        g.check_path_entry(from)
                            .map_err(crate::fallback::EditError::guard_rejected)?;
                    }
                } else {
                    g.check_path(&pf.path)
                        .map_err(crate::fallback::EditError::guard_rejected)?;
                }
                if let Some(from) = &pf.copy_from {
                    g.check_path(from)
                        .map_err(crate::fallback::EditError::guard_rejected)?;
                }
            }
        }
        return Ok(());
    }
    for p in op.declared_paths() {
        let r = if op.uses_entry_containment() {
            g.check_path_entry(&p)
        } else {
            g.check_path(&p)
        };
        r.map_err(crate::fallback::EditError::guard_rejected)?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Pending file changes
// ---------------------------------------------------------------------------

/// Pending key for `path`.
///
/// An exact hit wins, so two plain edits keep the `cwd.join` spelling
/// (#2632). When that key is missing, reuse a pending key with the same
/// resolved identity, even when the leaf does not exist yet. A `..`
/// spelling uses `path_for_io_entry`. A spelling without `..` canonicalizes
/// an existing parent and joins the file name. The scan is over the plan's
/// pending set (#2821). Do not canonicalize a new key that has no pending
/// match.
pub(crate) fn same_file_pending_key(
    pending: &HashMap<PathBuf, (String, String)>,
    path: &Path,
) -> PathBuf {
    if pending.contains_key(path) || pending.is_empty() {
        return path.to_path_buf();
    }
    let Some(want) = pending_path_identity(path) else {
        return path.to_path_buf();
    };
    for key in pending.keys() {
        if pending_path_identity(key).as_ref() == Some(&want) {
            return key.clone();
        }
    }
    path.to_path_buf()
}

/// Identity used only to alias pending keys.
///
/// The leaf does not need to exist. A path with `..` follows directory
/// symlinks via `path_for_io_entry`. Any other path keeps its file name and
/// canonicalizes the parent only when that parent exists.
fn pending_path_identity(path: &Path) -> Option<PathBuf> {
    if path
        .components()
        .any(|component| matches!(component, std::path::Component::ParentDir))
    {
        return crate::containment::path_for_io_entry(path).ok();
    }
    let name = path.file_name()?;
    let parent = path.parent()?;
    if parent.as_os_str().is_empty() || !parent.exists() {
        return Some(path.to_path_buf());
    }
    crate::containment::safe_canonicalize(parent)
        .ok()
        .map(|parent| parent.join(name))
}

/// True when `path` or another spelling of the same file is already pending.
pub(crate) fn pending_has(pending: &HashMap<PathBuf, (String, String)>, path: &Path) -> bool {
    pending.contains_key(&same_file_pending_key(pending, path))
}

/// Read file content from the pending map or from disk under **Strict** policy.
///
/// Disk loads use [`crate::files::load_text_strict`] so sole-path MCP/tx/api
/// cannot rewrite binary or invalid UTF-8 as text (#1894). Walks must use
/// [`read_and_probe`] (SoftSkip) instead.
///
/// When a file is first loaded from disk (Vacant entry), it is recorded in
/// `existed_before` so the commit/rollback phase knows it was pre-existing.
pub(crate) fn read_file_content<'a>(
    pending: &'a mut HashMap<PathBuf, (String, String)>,
    existed_before: &mut HashSet<PathBuf>,
    path: &Path,
) -> anyhow::Result<&'a str> {
    let path = same_file_pending_key(pending, path);
    match pending.entry(path) {
        Entry::Occupied(entry) => Ok(&entry.into_mut().1),
        Entry::Vacant(entry) => {
            // Callers pass already-resolved paths (cwd.join(rel_path)),
            // so read directly without double-joining (#385).
            let display = entry.key().display().to_string();
            let content = crate::files::load_text_strict(entry.key(), &display)?;
            existed_before.insert(entry.key().clone());
            Ok(&entry.insert((content.clone(), content)).1)
        }
    }
}

/// Like [`read_file_content`], but for **force create** overwrite: binary,
/// invalid UTF-8, or unreadable prior content becomes an empty original so the
/// write can proceed without a host-side remove+recreate loop (#1962).
///
/// Still marks `existed_before` when the path is on disk so commit backup /
/// hardlink-preserving overwrite applies. Permission failures that surface as
/// `invalid_input` are treated as empty prior; the subsequent write may still
/// fail if the OS blocks mutation.
pub(crate) fn read_file_content_for_force_create<'a>(
    pending: &'a mut HashMap<PathBuf, (String, String)>,
    existed_before: &mut HashSet<PathBuf>,
    path: &Path,
) -> anyhow::Result<&'a str> {
    use crate::ops::file::{PathEntryKind, classify_path_entry};

    let key = same_file_pending_key(pending, path);
    match pending.entry(key) {
        Entry::Occupied(entry) => Ok(&entry.into_mut().1),
        Entry::Vacant(entry) => {
            let display = path.display().to_string();
            let kind = classify_path_entry(path);
            // Special (including dangling symlink): empty snapshot; do not
            // follow/open. Regular text soft-loads; binary/encoding → empty.
            let content = match kind {
                PathEntryKind::Special => String::new(),
                PathEntryKind::RegularFile => {
                    match crate::files::load_text_strict(path, &display) {
                        Ok(s) => s,
                        Err(e) if crate::exit::is_load_text_strict_fail(&e) => String::new(),
                        Err(e) => return Err(e),
                    }
                }
                PathEntryKind::Missing | PathEntryKind::RealDirectory => {
                    // Caller only invokes when path_entry_exists; treat as empty.
                    String::new()
                }
            };
            // Mark present entries so commit uses atomic_write (replaces
            // dangling links) instead of atomic_create_new.
            if kind != PathEntryKind::Missing {
                existed_before.insert(path.to_path_buf());
            }
            Ok(&entry.insert((content.clone(), content)).1)
        }
    }
}

/// Soft-load for path-only ops (rename source / force dest) (#2031 / #2091).
///
/// Binary / invalid UTF-8 become an empty text snapshot so staging does not
/// fail; commit still uses `fs::rename` when `tx.renames` records the pair
/// (bytes on disk are never rewritten as empty).
///
/// **Special nodes** (symlinks, FIFOs, sockets, devices) also soft-load as
/// empty: never open/follow them (FIFO hang; symlink rewrite would mutate the
/// target via [`crate::write::atomic_write`] resolve). Missing paths and other
/// load failures still hard-fail.
///
/// Uses one [`classify_path_entry`](crate::ops::file::classify_path_entry) so
/// existence, directory refuse, and regular-vs-special do not re-stat thrice.
pub(crate) fn read_file_content_for_path_op<'a>(
    pending: &'a mut HashMap<PathBuf, (String, String)>,
    existed_before: &mut HashSet<PathBuf>,
    soft_non_text: &mut HashSet<PathBuf>,
    path: &Path,
) -> anyhow::Result<&'a str> {
    use crate::ops::file::{PathEntryKind, classify_path_entry};

    let key = same_file_pending_key(pending, path);
    match pending.entry(key) {
        Entry::Occupied(entry) => Ok(&entry.into_mut().1),
        Entry::Vacant(entry) => {
            let display = path.display().to_string();
            let kind = classify_path_entry(path);
            match kind {
                PathEntryKind::Missing => {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::NotFound,
                        format!("file not found: {display}"),
                    )
                    .into());
                }
                PathEntryKind::RealDirectory => {
                    return Err(crate::exit::InvalidInputError {
                        msg: format!("target is not a file: {display}"),
                    }
                    .into());
                }
                PathEntryKind::RegularFile | PathEntryKind::Special => {}
            }
            let mut soft = !kind.is_regular_file();
            let content = if kind.is_regular_file() {
                match crate::files::load_text_strict(path, &display) {
                    Ok(s) => s,
                    Err(e)
                        if crate::exit::is_binary(&e) || crate::exit::is_invalid_encoding(&e) =>
                    {
                        soft = true;
                        String::new()
                    }
                    Err(e) => return Err(e),
                }
            } else {
                // Symlink / FIFO / socket / device: empty path-only snapshot.
                String::new()
            };
            if soft {
                soft_non_text.insert(path.to_path_buf());
            }
            existed_before.insert(path.to_path_buf());
            Ok(&entry.insert((content.clone(), content)).1)
        }
    }
}

/// Soft content load for multi-path scans (#1894 / SoftTextSkip).
///
/// Returns `Ok(true)` if the file is text (content stored in pending),
/// `Ok(false)` if content SoftSkip (binary / invalid UTF-8 / not a regular file).
/// **Unreadable IO is hard `Err`** (plan ops name paths intentionally; do not
/// soft-mask permission failures as “no text”). Matches
/// [`crate::files::try_read_text_file`] content policy; directory CLI walks
/// that need empty-mask behavior use `try_read_text_file` directly (AST rename).
pub(crate) fn read_and_probe(
    pending: &mut HashMap<PathBuf, (String, String)>,
    existed_before: &mut HashSet<PathBuf>,
    path: &Path,
) -> anyhow::Result<bool> {
    let key = same_file_pending_key(pending, path);
    if pending.contains_key(&key) {
        // Exact key: keep the stored body. Do not re-read. A root-relative
        // missing path is NotRegularFile on Windows.
        // Another spelling may hold an empty soft snapshot. Probe this path
        // without replacing that body. Text, including "", stays true.
        // try_read_text_file reports a missing leaf and a real open failure
        // as the same Unreadable. NotFound keeps the staged body. Any other
        // read error is invalid_input and keeps the OS text.
        if key != path {
            return match crate::files::try_read_text_file(path) {
                Ok(_) => Ok(true),
                Err(
                    crate::files::SoftTextSkip::Binary
                    | crate::files::SoftTextSkip::InvalidUtf8
                    | crate::files::SoftTextSkip::NotRegularFile,
                ) => Ok(false),
                Err(crate::files::SoftTextSkip::Unreadable) => {
                    if let Err(e) = std::fs::read(path)
                        && e.kind() != std::io::ErrorKind::NotFound
                    {
                        return Err(crate::exit::InvalidInputError {
                            msg: format!("failed to read {}: {e}", path.display()),
                        }
                        .into());
                    }
                    Ok(true)
                }
            };
        }
        return Ok(true);
    }
    if path.exists() && !path.is_file() {
        return Err(crate::exit::InvalidInputError {
            msg: format!("target is not a file: {}", path.display()),
        }
        .into());
    }
    let content = match crate::files::try_read_text_file(path) {
        Ok(s) => s,
        Err(
            crate::files::SoftTextSkip::Binary
            | crate::files::SoftTextSkip::InvalidUtf8
            | crate::files::SoftTextSkip::NotRegularFile,
        ) => {
            return Ok(false);
        }
        Err(crate::files::SoftTextSkip::Unreadable) => {
            // Re-open so NotFound stays in the chain for is_io_not_found, and
            // permission/other IO become typed InvalidInput with a complete
            // Display message (fixrealloop 2026-07-23).
            return match std::fs::read(path) {
                Ok(_) => Err(anyhow::anyhow!("failed to read {}", path.display())),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    Err(anyhow::Error::new(e).context(format!("failed to read {}", path.display())))
                }
                Err(e) => Err(crate::exit::InvalidInputError {
                    msg: format!("failed to read {}: {e}", path.display()),
                }
                .into()),
            };
        }
    };
    existed_before.insert(path.to_path_buf());
    pending.insert(path.to_path_buf(), (content.clone(), content));
    Ok(true)
}

/// Update the current content for a file in the pending map and mark it
/// as a write target. If the file was previously marked for deletion,
/// unmark it (the latest intent is to write, not delete).
pub(crate) fn update_file_content(
    pending: &mut HashMap<PathBuf, (String, String)>,
    deletions: &mut HashSet<PathBuf>,
    write_targets: &mut HashSet<PathBuf>,
    path: &Path,
    new_content: String,
) -> PathBuf {
    let path = same_file_pending_key(pending, path);
    deletions.remove(&path);
    write_targets.insert(path.clone());
    if let Some((_, current)) = pending.get_mut(&path) {
        *current = new_content;
    } else {
        pending.insert(path.clone(), (String::new(), new_content));
    }
    path
}

impl TxState<'_> {
    /// Write pending content and clear tidy policy-finalized state for the path
    /// so commit-time write_policy can re-apply after non-tidy writers (#1847).
    pub(crate) fn write_file(&mut self, path: &Path, new_content: String) {
        let prior = same_file_pending_key(self.pending, path);
        self.policy_finalized.remove(path);
        self.policy_finalized.remove(&prior);
        // Keep rename pairs when a later create resurrects the source
        // (#2498). Commit renames first, then writes the new source.
        // An empty write is the soft snapshot (delete / rename source).
        // Dropping the flag makes the next expected_sha256 hash "" (#2813).
        // The flag lives on the pending key, which may not be `path`.
        let keep_soft = new_content.is_empty()
            && (self.soft_non_text.contains(path) || self.soft_non_text.contains(&prior));
        let stored = update_file_content(
            self.pending,
            self.deletions,
            self.write_targets,
            path,
            new_content,
        );
        if keep_soft {
            self.soft_non_text.remove(path);
            if prior != stored {
                self.soft_non_text.remove(&prior);
            }
            self.soft_non_text.insert(stored);
        } else {
            self.soft_non_text.remove(path);
            self.soft_non_text.remove(&prior);
            self.soft_non_text.remove(&stored);
        }
    }

    /// Content ops must not treat a path-only soft-load as empty text (#2499).
    pub(crate) fn refuse_soft_non_text(&self, path: &Path, display: &str) -> anyhow::Result<()> {
        let key = same_file_pending_key(self.pending, path);
        if self.soft_non_text.contains(path) || self.soft_non_text.contains(&key) {
            return Err(crate::exit::BinaryError {
                msg: format!("target is a binary file: {display}"),
            }
            .into());
        }
        Ok(())
    }

    /// Path is still visible to `if_exists`: staged (and not deleted) or on disk.
    pub(crate) fn path_present_for_if_exists(&self, file_path: &Path) -> bool {
        let key = same_file_pending_key(self.pending, file_path);
        if self.deletions.contains(file_path) || self.deletions.contains(&key) {
            return false;
        }
        self.pending.contains_key(&key) || crate::ops::file::path_entry_exists(file_path)
    }
}

/// Mark a file as targeted by a write operation. Write policy is only
/// applied to files in this set, not to files loaded solely for reading
/// (#1108).
pub(crate) fn mark_write_target(write_targets: &mut HashSet<PathBuf>, path: &Path) {
    write_targets.insert(path.to_path_buf());
}

// ---------------------------------------------------------------------------
// Operation execution
// ---------------------------------------------------------------------------

/// Flush a single cached document back to the pending text map.
pub(crate) fn flush_doc_cache_entry(
    pending: &mut HashMap<PathBuf, (String, String)>,
    deletions: &mut HashSet<PathBuf>,
    write_targets: &mut HashSet<PathBuf>,
    policy_finalized: &mut HashSet<PathBuf>,
    path: PathBuf,
    cached: CachedDoc,
) -> anyhow::Result<()> {
    // path_err keeps InvalidInputError (and other typed kinds) on the chain.
    // anyhow::anyhow!("{path}: {e}") stringifies and drops error_kind.
    let display = path.display().to_string();
    let new_content = serialize_value_preserving(
        &cached.original_text,
        &cached.old_value,
        &cached.value,
        &cached.format,
    )
    .map_err(|e| path_err(&display)(e))?;
    let stored = update_file_content(pending, deletions, write_targets, &path, new_content);
    policy_finalized.remove(&path);
    policy_finalized.remove(&stored);
    Ok(())
}

/// Flush all cached documents back to the pending text map. Called before
/// the write phase or when a non-doc operation needs the current text.
pub(crate) fn flush_doc_cache(
    pending: &mut HashMap<PathBuf, (String, String)>,
    deletions: &mut HashSet<PathBuf>,
    write_targets: &mut HashSet<PathBuf>,
    policy_finalized: &mut HashSet<PathBuf>,
    doc_cache: &mut HashMap<PathBuf, CachedDoc>,
) -> anyhow::Result<()> {
    for (path, cached) in doc_cache.drain() {
        flush_doc_cache_entry(
            pending,
            deletions,
            write_targets,
            policy_finalized,
            path,
            cached,
        )?;
    }
    Ok(())
}

/// Wrap an error with the file path for context.
///
/// This replaces 27 identical `.map_err(path_err(path))` calls
/// throughout `execute_operation` and `get_doc_root`. Preserves the
/// source chain so typed kinds (IO NotFound, etc.) remain downcastable.
pub(crate) fn path_err(path: &str) -> impl FnOnce(anyhow::Error) -> anyhow::Error + '_ {
    // Include the prior Display text in the context so stderr stays informative,
    // while keeping the source chain for is_io_not_found / typed kinds.
    move |e| {
        let prior = e.to_string();
        e.context(format!("{path}: {prior}"))
    }
}

/// `path_for_io_entry` with the plan path still in the message.
///
/// The IO error stays in the chain so `not_found` matches file create, delete,
/// and rename. A fresh `anyhow::anyhow!` string would drop that kind.
pub(crate) fn resolve_io_entry(path: &Path, display: &str) -> anyhow::Result<PathBuf> {
    crate::containment::path_for_io_entry(path).map_err(|err| {
        path_err(&format!("failed to resolve path {display}"))(anyhow::Error::new(err))
    })
}

/// Load a structured document from the cache (or parse from pending buffer)
/// and return a mutable reference to the parsed JSON value. Serialization is
/// deferred until the cache is flushed.
///
/// Callers mutate the returned `&mut Value` directly using borrowed references
/// from the `Operation` match arm, eliminating the need to clone `String` and
/// `Value` fields into a closure.
pub(crate) fn get_doc_root<'a>(
    pending: &mut HashMap<PathBuf, (String, String)>,
    existed_before: &mut HashSet<PathBuf>,
    doc_cache: &'a mut HashMap<PathBuf, CachedDoc>,
    path: &str,
    cwd: &Path,
) -> anyhow::Result<&'a mut serde_json::Value> {
    let resolved = cwd.join(path);
    // Collapse `..` after a directory symlink before the read. A lexical
    // decoy must not be parsed and then written onto the resolved file.
    let resolved = resolve_io_entry(&resolved, path)?;
    // Plain cwd.join and a `..` spelling are different resolve results.
    // Pending text already aliases them. The cache must use that same key
    // or flush writes both bodies onto one pending entry and the second
    // body replaces the first.
    let store_key = same_file_pending_key(pending, &resolved);
    if let std::collections::hash_map::Entry::Vacant(slot) = doc_cache.entry(store_key) {
        let content = read_file_content(pending, existed_before, &resolved)
            .map_err(path_err(path))?
            .to_owned();
        let format = detect_format(path).map_err(path_err(path))?;
        let root = parse_doc(&content, &format).map_err(path_err(path))?;
        let old_value = root.clone();
        slot.insert(CachedDoc {
            value: root,
            format,
            original_text: content,
            old_value,
        });
    }
    let cache_key = same_file_pending_key(pending, &resolved);
    Ok(&mut doc_cache
        .get_mut(&cache_key)
        .expect("doc cache contains the pending key")
        .value)
}

/// Cached parsed document for avoiding redundant parse-serialize cycles when
/// multiple doc.* operations target the same file in a single transaction.
pub(crate) struct CachedDoc {
    pub(crate) value: serde_json::Value,
    pub(crate) format: FileFormat,
    /// The text content at the time the document was first parsed.
    /// Used as `original_content` for comment-preserving serialization.
    pub(crate) original_text: String,
    /// Snapshot of the value at parse time; needed by YAML/TOML comment
    /// preservation. Null for JSON (#224).
    pub(crate) old_value: serde_json::Value,
}

/// Mutable transaction state passed through operation execution.
pub(crate) struct TxState<'a> {
    pub(crate) pending: &'a mut HashMap<PathBuf, (String, String)>,
    pub(crate) deletions: &'a mut HashSet<PathBuf>,
    pub(crate) existed_before: &'a mut HashSet<PathBuf>,
    pub(crate) doc_cache: &'a mut HashMap<PathBuf, CachedDoc>,
    pub(crate) tx_reads: &'a mut Vec<TxReadResult>,
    pub(crate) tx_searches: &'a mut Vec<TxSearchResult>,
    pub(crate) tx_lints: &'a mut Vec<TxLintResult>,
    /// Doc delete / delete-where summaries for plan/MCP JSON (#1439).
    pub(crate) tx_mutations: &'a mut Vec<TxDocMutation>,
    /// Files targeted by write operations (Replace, TidyFix, Doc mutations,
    /// Md mutations, Patch, AST transforms, etc.). Write policy is only
    /// applied to these files, not to files loaded solely for reading (#1108).
    pub(crate) write_targets: &'a mut HashSet<PathBuf>,
    pub(crate) replace_hint: Option<String>,
    /// Per-path replace match honesty (#1674). Accumulated across ops.
    pub(crate) replace_match_meta: &'a mut HashMap<PathBuf, super::output::ReplaceMatchMeta>,
    /// Append-only replace misses. Not cleared when another replace writes the path.
    pub(crate) replace_refusals: &'a mut Vec<super::output::ReplaceRefusal>,
    /// Explicit `file.rename` pairs `(from, to)` for hardlink-preserving commit.
    pub(crate) renames: &'a mut Vec<(PathBuf, PathBuf)>,
    /// Paths whose pending snapshot is a path-only soft-load (binary,
    /// invalid UTF-8, or special node). Content ops must refuse (#2499).
    pub(crate) soft_non_text: &'a mut HashSet<PathBuf>,
    pub(crate) cwd: &'a Path,
    pub(crate) quiet: bool,
    pub(crate) structured: bool,
    /// Optional PathGuard for defense-in-depth containment checks on
    /// dynamically-expanded paths (e.g. glob-matched files in replace). The
    /// upfront declared_paths check covers static paths; this catches paths
    /// discovered at runtime (#1361).
    pub(crate) guard: Option<&'a crate::containment::PathGuard>,
    /// Plan-level `write_policy` (if any). Used by `tidy.fix` so defaults
    /// honor plan overrides before op-level fields (#1840 honesty).
    pub(crate) plan_write_policy: Option<&'a crate::write::WritePolicyOverride>,
    /// `ReplaceOptions::for_agent` for every replace in this plan (#2614).
    pub(crate) agent_preset: bool,
    /// Relative path to expected sha256, checked before the file is used (#2617).
    pub(crate) expected_sha256: Option<&'a std::collections::BTreeMap<String, String>>,
    /// Paths whose pending content already has write-policy fully applied by
    /// `tidy.fix` (op fields win). Cleared when a later non-tidy write updates
    /// the path (#1847).
    pub(crate) policy_finalized: &'a mut HashSet<PathBuf>,
    /// Parsed trees keyed by path. Survives across ops in one plan (#2546).
    /// Hash is of the source that produced the stored tree; on write the tree
    /// is kept as `old_tree` for the next incremental parse.
    #[cfg(feature = "ast")]
    pub(crate) ast_trees: HashMap<PathBuf, (u64, tree_sitter_lib::Tree)>,
}

/// Test fixture that owns all the storage behind a `TxState`, avoiding
/// the need to declare 8+ `let mut` bindings in every test.
#[cfg(test)]
pub(crate) struct TxStateFixture {
    pub pending: HashMap<PathBuf, (String, String)>,
    pub deletions: HashSet<PathBuf>,
    pub existed_before: HashSet<PathBuf>,
    pub doc_cache: HashMap<PathBuf, CachedDoc>,
    pub reads: Vec<TxReadResult>,
    pub searches: Vec<TxSearchResult>,
    pub lints: Vec<TxLintResult>,
    pub mutations: Vec<TxDocMutation>,
    pub write_targets: HashSet<PathBuf>,
    pub replace_match_meta: HashMap<PathBuf, crate::tx::output::ReplaceMatchMeta>,
    pub replace_refusals: Vec<crate::tx::output::ReplaceRefusal>,
    pub renames: Vec<(PathBuf, PathBuf)>,
    pub policy_finalized: HashSet<PathBuf>,
    pub soft_non_text: HashSet<PathBuf>,
    #[cfg(feature = "ast")]
    pub ast_trees: HashMap<PathBuf, (u64, tree_sitter_lib::Tree)>,
}

#[cfg(test)]
impl TxStateFixture {
    pub fn new() -> Self {
        Self {
            pending: HashMap::new(),
            deletions: HashSet::new(),
            existed_before: HashSet::new(),
            doc_cache: HashMap::new(),
            reads: Vec::new(),
            searches: Vec::new(),
            lints: Vec::new(),
            mutations: Vec::new(),
            write_targets: HashSet::new(),
            replace_match_meta: HashMap::new(),
            replace_refusals: Vec::new(),
            renames: Vec::new(),
            policy_finalized: HashSet::new(),
            soft_non_text: HashSet::new(),
            #[cfg(feature = "ast")]
            ast_trees: HashMap::new(),
        }
    }

    pub fn state<'a>(&'a mut self, cwd: &'a Path) -> TxState<'a> {
        TxState {
            pending: &mut self.pending,
            deletions: &mut self.deletions,
            existed_before: &mut self.existed_before,
            doc_cache: &mut self.doc_cache,
            tx_reads: &mut self.reads,
            tx_searches: &mut self.searches,
            tx_lints: &mut self.lints,
            tx_mutations: &mut self.mutations,
            write_targets: &mut self.write_targets,
            replace_hint: None,
            replace_match_meta: &mut self.replace_match_meta,
            replace_refusals: &mut self.replace_refusals,
            renames: &mut self.renames,
            soft_non_text: &mut self.soft_non_text,
            cwd,
            quiet: true,
            structured: false,
            guard: None,
            plan_write_policy: None,
            agent_preset: false,
            expected_sha256: None,
            policy_finalized: &mut self.policy_finalized,
            #[cfg(feature = "ast")]
            ast_trees: std::mem::take(&mut self.ast_trees),
        }
    }
}

// execute_replace_op extracted to tx/replace_op.rs (#906).
pub(crate) use super::replace_op::execute_replace_op;

/// Execute a read operation within a transaction.
pub(crate) fn execute_read_op(
    path: &str,
    lines: &Option<String>,
    tx: &mut TxState<'_>,
) -> anyhow::Result<()> {
    let file_path = tx.cwd.join(path);
    // Collapse `..` after a directory symlink before the read.
    let file_path = resolve_io_entry(&file_path, path)?;
    // Own the string. The pending key may be another spelling of this file,
    // so indexing `file_path` panics after a `..` edit (#2821).
    let content = read_file_content(tx.pending, tx.existed_before, &file_path)?.to_string();
    // Fast path: no line range requested, preserve raw content exactly and avoid
    // rebuilding lines. This matches the standalone `read` command contract.
    let sha256 = crate::ops::read::sha256_hex(content.as_bytes());
    if lines.is_none() {
        let total_lines = crate::ops::file::text_lines(&content).count();
        let start_line = if total_lines == 0 { 0 } else { 1 };
        tx.tx_reads.push(TxReadResult {
            path: path.to_string(),
            content: content.clone(),
            start_line,
            end_line: total_lines,
            total_lines,
            sha256,
        });
        return Ok(());
    }

    let selected = {
        let spec = lines.as_ref().expect("checked is_none above");
        let range = crate::ops::read::parse_line_range(spec)?;
        crate::ops::read::select_lines(&content, range)
    };
    if selected.start_line == 0 {
        let n = selected.total_lines;
        let msg = format!(
            "{path}: line range outside file ({n} line{})",
            if n == 1 { "" } else { "s" }
        );
        return Err(crate::exit::NoMatchError { msg }.into());
    }

    tx.tx_reads.push(TxReadResult {
        path: path.to_string(),
        content: selected.content,
        start_line: selected.start_line,
        end_line: selected.end_line,
        total_lines: selected.total_lines,
        sha256,
    });
    Ok(())
}

// execute_search_op extracted to tx/search_op.rs (#906).
pub(crate) use super::search_op::execute_search_op;

/// Returns true if the operation works on raw text and needs any cached
/// doc values flushed (serialized) back to the pending text map first.
/// Delegates to [`Operation::needs_doc_flush()`].
fn op_needs_doc_flush(op: &Operation) -> bool {
    op.needs_doc_flush()
}

pub(crate) fn execute_doc_op(op: &Operation, tx: &mut TxState<'_>) -> anyhow::Result<()> {
    let if_exists_set = matches!(
        op,
        Operation::DocSet {
            if_exists: true,
            ..
        }
    );
    if if_exists_set {
        let path = match op {
            Operation::DocSet { path, .. } => path.as_str(),
            _ => "",
        };
        let file_path = tx.cwd.join(path);
        // Collapse `..` after a directory symlink before the exists check.
        // The joined spelling is not the file Windows opens. A failed resolve
        // is hard even when if_exists would skip a missing leaf.
        let file_path = resolve_io_entry(&file_path, path)?;
        if !tx.path_present_for_if_exists(&file_path) {
            return Ok(());
        }
    }

    let (path, mutation) = crate::plan::op_to_doc_mutation(op)
        .ok_or_else(|| anyhow::anyhow!("execute_doc_op called with non-doc operation"))?;
    let root = match get_doc_root(tx.pending, tx.existed_before, tx.doc_cache, path, tx.cwd) {
        Ok(root) => root,
        // Soft-skip a missing leaf after resolve. A resolver NotFound stays
        // hard: get_doc_root's message says `failed to resolve path`.
        Err(e)
            if if_exists_set
                && crate::exit::is_io_not_found(&e)
                && !e.to_string().contains("failed to resolve path") =>
        {
            return Ok(());
        }
        // get_doc_root already prefixes the path. A second path_err repeats it.
        Err(e) => return Err(e),
    };
    if if_exists_set {
        let selector = match op {
            Operation::DocSet { selector, .. } => selector.as_str(),
            _ => "",
        };
        let selector = match crate::ops::doc::detect_format(path) {
            Ok(fmt) => crate::ops::doc::selector_for_loaded_value(fmt, root, selector).into_owned(),
            Err(_) => selector.to_string(),
        };
        match crate::ops::doc::query::query_has(root, &selector) {
            Ok(true) => {}
            Ok(false) => return Ok(()),
            Err(e) => return Err(path_err(path)(e)),
        }
    }

    // Delete and DeleteWhere are idempotent: a no-match is not an error
    // (the old code silently discarded the bool/count return value).
    // Update is strict: no-match means the selector was wrong.
    let strict_no_match = matches!(op, Operation::DocUpdate { .. });
    let is_delete = matches!(
        op,
        Operation::DocDelete { .. } | Operation::DocDeleteWhere { .. }
    );
    let op_name = match op {
        Operation::DocDelete { .. } => "doc.delete",
        Operation::DocDeleteWhere { .. } => "doc.delete_where",
        _ => "",
    };

    let mutation = match crate::ops::doc::detect_format(path) {
        Ok(fmt) => match crate::ops::doc::prepare_loaded_mutation(fmt, root, mutation) {
            Some(mutation) => mutation,
            None => {
                return Err(anyhow::Error::new(crate::exit::NoMatchError {
                    msg: format!("{path}: selector matched nothing"),
                }));
            }
        },
        Err(_) => mutation,
    };

    match apply_doc_mutation(root, mutation).map_err(path_err(path))? {
        MutationResult::Applied | MutationResult::AlreadyExists => Ok(()),
        MutationResult::Removed(count) => {
            if is_delete {
                tx.tx_mutations.push(TxDocMutation {
                    path: path.to_string(),
                    op: op_name.to_string(),
                    changed: true,
                    removed: count,
                });
            }
            Ok(())
        }
        MutationResult::NoMatch if strict_no_match => {
            let label = op_label(op);
            let selector = match op {
                Operation::DocUpdate { selector, .. } => selector.as_str(),
                _ => "",
            };
            Err(crate::exit::NoMatchError {
                msg: crate::ops::doc::query::with_similar_object_key_hint(
                    format!("{path}: {label} matched nothing for selector '{selector}'"),
                    root,
                    selector,
                ),
            })?
        }
        MutationResult::NoMatch => {
            // Idempotent delete/delete-where: still report removed:0 so MCP/tx
            // JSON can distinguish no-op from real deletes (#1439).
            if is_delete {
                tx.tx_mutations.push(TxDocMutation {
                    path: path.to_string(),
                    op: op_name.to_string(),
                    changed: false,
                    removed: 0,
                });
            }
            Ok(())
        }
        MutationResult::TypeError(msg) => Err(crate::exit::TypeErrorError {
            msg: format!("{path}: {msg}"),
        }
        .into()),
    }
}

/// True when this declared path is hashed as a directory entry.
///
/// Delete and rename never follow the last component. Patch rename and
/// empty-hunk delete match [`enforce_guard_for_op`]. Content edits follow.
fn path_hash_uses_entry(op: &Operation, rel: &str) -> bool {
    if op.uses_entry_containment() {
        return true;
    }
    let Operation::PatchApply { diff, .. } = op else {
        return false;
    };
    if crate::ops::begin_patch::looks_like_begin_patch(diff) {
        let Ok(ops) = crate::ops::begin_patch::parse_begin_patch(diff) else {
            return false;
        };
        return crate::ops::begin_patch::begin_patch_containment_checks(&ops)
            .into_iter()
            .any(|(path, entry)| entry && path == rel);
    }
    if crate::ops::search_replace::looks_like_search_replace(diff) {
        return false;
    }
    let Ok(files) = crate::ops::patch::parse_patch(diff) else {
        return false;
    };
    files.iter().any(|pf| {
        pf.uses_entry_containment() && (pf.path == rel || pf.rename_from.as_deref() == Some(rel))
    })
}

enum EntryHash {
    /// Regular file. Use the pending original, or read this path.
    FileText,
    /// Symlink. Hash the link text. Do not open the target.
    Link(Vec<u8>),
    /// Missing, directory, or a special file that must not be opened.
    Missing,
}

fn entry_hash_source(path: &Path) -> anyhow::Result<EntryHash> {
    use crate::ops::file::{PathEntryKind, classify_path_entry};
    match classify_path_entry(path) {
        PathEntryKind::Missing | PathEntryKind::RealDirectory => Ok(EntryHash::Missing),
        PathEntryKind::RegularFile => Ok(EntryHash::FileText),
        PathEntryKind::Special => {
            let meta = std::fs::symlink_metadata(path)?;
            if meta.file_type().is_symlink() {
                Ok(EntryHash::Link(crate::ops::read::symlink_target_bytes(
                    path,
                )?))
            } else {
                Ok(EntryHash::Missing)
            }
        }
    }
}

/// A directory or other non-file is not a missing file. Hash checks must
/// say `invalid_input` so agents do not treat the path as absent.
fn existing_non_file_error(abs: &Path, rel: &str) -> Option<anyhow::Error> {
    use crate::ops::file::{PathEntryKind, classify_path_entry};
    match classify_path_entry(abs) {
        PathEntryKind::RealDirectory => Some(
            crate::exit::InvalidInputError {
                msg: format!("target is not a file: {rel}"),
            }
            .into(),
        ),
        PathEntryKind::Special => {
            let meta = std::fs::symlink_metadata(abs).ok()?;
            if meta.file_type().is_symlink() {
                None
            } else {
                Some(
                    crate::exit::InvalidInputError {
                        msg: format!("target is not a file: {rel}"),
                    }
                    .into(),
                )
            }
        }
        PathEntryKind::Missing | PathEntryKind::RegularFile => None,
    }
}

fn staged_original_bytes(tx: &TxState<'_>, abs: &Path) -> Option<Vec<u8>> {
    let key = same_file_pending_key(tx.pending, abs);
    let (original, _) = tx.pending.get(&key)?;
    if tx.existed_before.contains(&key) || tx.existed_before.contains(abs) {
        Some(original.as_bytes().to_vec())
    } else {
        None
    }
}

fn read_text_bytes(abs: &Path, rel: &str) -> anyhow::Result<Option<Vec<u8>>> {
    match crate::files::load_text_strict(abs, rel) {
        Ok(text) => Ok(Some(text.into_bytes())),
        Err(err) if crate::exit::is_io_not_found(&err) => Ok(None),
        Err(err) => Err(err),
    }
}

/// On-disk bytes for `expected_sha256`.
///
/// Text uses [`crate::ops::read::delete_rename_hash_bytes`]. Binary and
/// invalid UTF-8 are the raw file. Entry mode uses link text for a symlink.
fn on_disk_hash_bytes(abs: &Path, rel: &str, entry: bool) -> anyhow::Result<Option<Vec<u8>>> {
    if entry {
        match entry_hash_source(abs)? {
            EntryHash::Link(bytes) => return Ok(Some(bytes)),
            EntryHash::Missing => {
                if let Some(err) = existing_non_file_error(abs, rel) {
                    return Err(err);
                }
                return Ok(None);
            }
            EntryHash::FileText => {}
        }
    }
    match crate::ops::read::delete_rename_hash_bytes(abs) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(err) if crate::exit::is_binary(&err) || crate::exit::is_invalid_encoding(&err) => {
            match std::fs::read(abs) {
                Ok(bytes) => Ok(Some(bytes)),
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
                Err(err) => Err(crate::exit::InvalidInputError {
                    msg: format!("failed to read {rel}: {err}"),
                }
                .into()),
            }
        }
        Err(err) if crate::exit::is_io_not_found(&err) => Ok(None),
        Err(err) => Err(err),
    }
}

/// Hash-check one relative path against its pre-plan text.
///
/// No map, or no entry for `rel`, is a skip. `abs` is
/// `path_for_io_entry(cwd.join(rel))`. A `..` spelling hashes that file and
/// looks up pending under it. A spelling with no `..` stays the joined path
/// so a second plain-name edit still hits the original slot (#2632). The map
/// key remains `rel`.
///
/// `entry` is the delete/rename containment mode. A symlink is hashed as
/// the link text. The target is not opened, and a mismatch reports that
/// entry hash.
pub(crate) fn enforce_expected_sha256(
    rel: &str,
    tx: &TxState<'_>,
    entry: bool,
) -> anyhow::Result<()> {
    let Some(expected) = tx.expected_sha256 else {
        return Ok(());
    };
    let Some(want) = expected.get(rel) else {
        return Ok(());
    };
    let want = want.trim();
    if want.len() != 64 || !want.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(crate::exit::InvalidInputError {
            msg: format!("expected_sha256 for {rel} must be 64 hex characters"),
        }
        .into());
    }
    let abs = resolve_io_entry(&tx.cwd.join(rel), rel)?;
    let pending_key = same_file_pending_key(tx.pending, &abs);
    // Binary, invalid UTF-8, and special nodes keep an empty pending
    // snapshot. Hash the on-disk bytes, not that snapshot (#2813).
    // A real empty text file is not soft_non_text and still hashes "".
    // The flag is stored on the pending key, which may differ from `abs`.
    let soft = tx.soft_non_text.contains(&pending_key);
    let got = if soft {
        on_disk_hash_bytes(&abs, rel, entry)?
    } else if entry {
        match entry_hash_source(&abs)? {
            EntryHash::Link(bytes) => Some(bytes),
            EntryHash::Missing => {
                if let Some(err) = existing_non_file_error(&abs, rel) {
                    return Err(err);
                }
                staged_original_bytes(tx, &abs)
            }
            EntryHash::FileText => {
                if tx.pending.contains_key(&pending_key) {
                    staged_original_bytes(tx, &abs)
                } else {
                    // Same bytes as `sha256_hex_for_delete_rename` (#2792).
                    // Binary and invalid UTF-8 fall back to the raw file.
                    // A race to missing stays the stale "file is missing" report.
                    // A directory is `EntryHash::Missing`, not this arm.
                    on_disk_hash_bytes(&abs, rel, true)?
                }
            }
        }
    } else if tx.pending.contains_key(&pending_key) {
        staged_original_bytes(tx, &abs)
    } else if abs.is_file() {
        read_text_bytes(&abs, rel)?
    } else if let Some(err) = existing_non_file_error(&abs, rel) {
        return Err(err);
    } else {
        None
    };
    let Some(got) = got else {
        return Err(crate::exit::StaleContentError {
            msg: format!("{rel}: expected sha256 {want} but the file is missing"),
        }
        .into());
    };
    let actual = crate::ops::read::sha256_hex(&got);
    if !crate::ops::read::hashes_match(&got, want) {
        return Err(crate::exit::StaleContentError {
            msg: format!("{rel}: sha256 {actual} does not match expected {want}"),
        }
        .into());
    }
    Ok(())
}

pub(crate) fn execute_operation(op: &Operation, tx: &mut TxState<'_>) -> anyhow::Result<usize> {
    for rel in op.declared_paths() {
        let entry = path_hash_uses_entry(op, &rel);
        enforce_expected_sha256(&rel, tx, entry)?;
    }
    // Guard is enforced upfront in execute_plan_direct (for library plans) and via MCP pre-checks.
    // Single-op api::* uses ensure_contained inside write paths.
    // Per-op enforcement inside tx collect can be expanded later if needed.
    match op {
        Operation::Replace { .. } => {
            return execute_replace_op(op, tx);
        }
        Operation::ApplyFragment {
            path,
            fragment,
            instruction,
            after,
            before,
            old,
            unique,
        } => {
            // Desugar to Replace: Morph marker strip + required anchor (#2018).
            let replace_op = crate::ops::apply_fragment::plan_apply_fragment_to_replace(
                path,
                fragment,
                instruction.as_deref(),
                after.as_deref(),
                before.as_deref(),
                old.as_deref(),
                *unique,
            )
            .map_err(anyhow::Error::new)?;
            return execute_replace_op(&replace_op, tx);
        }

        Operation::DocSet { .. }
        | Operation::DocDelete { .. }
        | Operation::DocMerge { .. }
        | Operation::DocAppend { .. }
        | Operation::DocPrepend { .. }
        | Operation::DocUpdate { .. }
        | Operation::DocMove { .. }
        | Operation::DocEnsure { .. }
        | Operation::DocDeleteWhere { .. } => {
            execute_doc_op(op, tx)?;
        }

        // execute_md_op extracted to tx/md_op.rs (#1359).
        Operation::MdReplaceSection { .. }
        | Operation::MdInsertAfterHeading { .. }
        | Operation::MdInsertAfterSection { .. }
        | Operation::MdInsertBeforeHeading { .. }
        | Operation::MdUpsertBullet { .. }
        | Operation::MdTableAppend { .. }
        | Operation::MdMoveSection { .. }
        | Operation::MdDedupeHeadings { .. }
        | Operation::MdLintAgents { .. } => {
            return super::md_op::execute_md_op(op, tx);
        }

        // execute_tidy_op extracted to tx/tidy_op.rs (#1359).
        Operation::TidyFix { .. } => {
            return super::tidy_op::execute_tidy_op(op, tx);
        }

        Operation::NotebookEdit {
            path,
            cell_id,
            source,
        } => {
            return notebook::execute(path, cell_id, source, tx);
        }

        Operation::FileAppend { .. }
        | Operation::FilePrepend { .. }
        | Operation::FileCreate { .. }
        | Operation::FileDelete { .. }
        | Operation::FileRename { .. } => {
            return execute_file_op(op, tx);
        }

        // execute_patch_op extracted to tx/patch_op.rs (#1359).
        Operation::PatchApply { .. } => {
            return super::patch_op::execute_patch_op(op, tx);
        }

        Operation::Read {
            path,
            lines,
            offset,
            limit,
            start_line,
            end_line,
        } => {
            let lines = crate::ops::read::resolve_read_lines(
                lines.as_deref(),
                *offset,
                *limit,
                *start_line,
                *end_line,
            )?;
            execute_read_op(path, &lines, tx)?;
        }

        Operation::Search { .. } => {
            execute_search_op(op, tx)?;
        }

        #[cfg(feature = "ast")]
        Operation::AstRename { .. }
        | Operation::AstReplace { .. }
        | Operation::AstReplaceSymbol { .. }
        | Operation::AstDeleteSymbol { .. }
        | Operation::AstRewriteSignature { .. }
        | Operation::AstInsert { .. }
        | Operation::AstWrap { .. }
        | Operation::AstImports { .. }
        | Operation::AstReorder { .. }
        | Operation::AstGroup { .. }
        | Operation::AstMove { .. }
        | Operation::AstExtractToFile { .. }
        | Operation::AstSplit { .. } => {
            return super::ast_op::execute_ast_op(op, tx);
        }
    }

    Ok(0)
}

// ---------------------------------------------------------------------------
// Shared execution core
// ---------------------------------------------------------------------------

/// Execute all plan operations in memory, apply write policy, and return
/// the collected results without touching the filesystem.
///
/// On operation failure the error message is pre-formatted as
/// `"operation N (label) failed: ..."` so callers can emit it directly.
pub(crate) fn execute_and_collect(
    plan: &Plan,
    ctx: &EngineContext,
    quiet: bool,
    structured: bool,
    guard: Option<&crate::containment::PathGuard>,
) -> anyhow::Result<TxExecResult> {
    let cwd = ctx.cwd();
    let mut pending: HashMap<PathBuf, (String, String)> = HashMap::new();
    let mut deletions: HashSet<PathBuf> = HashSet::new();
    let mut existed_before: HashSet<PathBuf> = HashSet::new();
    let mut write_targets: HashSet<PathBuf> = HashSet::new();
    let mut has_non_idempotent_replace = false;
    let mut total_replace_matches = 0usize;
    let mut tx_reads: Vec<TxReadResult> = Vec::new();
    let mut tx_searches: Vec<TxSearchResult> = Vec::new();
    let mut tx_lints: Vec<TxLintResult> = Vec::new();
    let mut tx_mutations: Vec<TxDocMutation> = Vec::new();
    let mut doc_cache: HashMap<PathBuf, CachedDoc> = HashMap::new();
    let mut replace_hint: Option<String> = None;
    let mut replace_match_meta: HashMap<PathBuf, super::output::ReplaceMatchMeta> = HashMap::new();
    let mut replace_refusals: Vec<super::output::ReplaceRefusal> = Vec::new();
    let mut renames: Vec<(PathBuf, PathBuf)> = Vec::new();
    let mut policy_finalized: HashSet<PathBuf> = HashSet::new();
    let mut soft_non_text: HashSet<PathBuf> = HashSet::new();
    #[cfg(feature = "ast")]
    let mut ast_trees: HashMap<PathBuf, (u64, tree_sitter_lib::Tree)> = HashMap::new();

    // Upfront PathGuard (same contract as execute_plan_inner /
    // execute_plan_direct). CLI `tx` and `batch` call this function directly.
    // PatchApply rename / empty-hunk delete use entry mode; content
    // paths and leftover hunked-delete rewrites follow (see
    // enforce_guard_for_op).
    if let Some(g) = guard {
        for op in &plan.operations {
            enforce_guard_for_op(g, op)?;
        }
    }

    crate::verbose!(
        "tx: executing plan with {} operations",
        plan.operations.len()
    );
    for (i, op) in plan.operations.iter().enumerate() {
        crate::verbose!(
            "tx: operation {}/{}: {}",
            i + 1,
            plan.operations.len(),
            op_label(op)
        );
        if let Operation::Replace { if_exists, .. } = op
            && !if_exists
        {
            has_non_idempotent_replace = true;
        }
        if op_needs_doc_flush(op) {
            flush_doc_cache(
                &mut pending,
                &mut deletions,
                &mut write_targets,
                &mut policy_finalized,
                &mut doc_cache,
            )?;
        }
        let mut tx = TxState {
            pending: &mut pending,
            deletions: &mut deletions,
            existed_before: &mut existed_before,
            doc_cache: &mut doc_cache,
            tx_reads: &mut tx_reads,
            tx_searches: &mut tx_searches,
            tx_lints: &mut tx_lints,
            tx_mutations: &mut tx_mutations,
            write_targets: &mut write_targets,
            replace_hint: None,
            replace_match_meta: &mut replace_match_meta,
            replace_refusals: &mut replace_refusals,
            renames: &mut renames,
            soft_non_text: &mut soft_non_text,
            cwd,
            quiet,
            structured,
            guard,
            plan_write_policy: plan.write_policy.as_ref(),
            agent_preset: plan.agent_preset,
            expected_sha256: plan.expected_sha256.as_ref(),
            policy_finalized: &mut policy_finalized,
            #[cfg(feature = "ast")]
            ast_trees,
        };
        match execute_operation(op, &mut tx) {
            Ok(count) => {
                #[cfg(feature = "ast")]
                {
                    ast_trees = tx.ast_trees;
                }
                crate::verbose!(
                    "tx: operation {} succeeded (replace_matches: {count})",
                    i + 1
                );
                // Only accumulate Replace matches; other operation types
                // may return non-zero counts (e.g. AST symbol counts) that
                // would mask a genuine Replace no-match condition (#1105).
                if matches!(op, Operation::Replace { .. }) {
                    total_replace_matches += count;
                }
                if replace_hint.is_none() {
                    replace_hint = tx.replace_hint.take();
                }
            }
            Err(e) => {
                crate::verbose!("tx: operation {} failed: {e}", i + 1);
                // Preserve NoMatchError type (exit 3) and include the detail in
                // the message so agents see "function X not found", not just
                // "operation N failed" (#1459 rewrite_signature + all AST ops).
                // Walk the full chain: intermediate .context() must not drop
                // the NoMatch classification.
                if let Some(detail) = e.chain().find_map(|c| {
                    c.downcast_ref::<crate::exit::NoMatchError>()
                        .map(|n| n.msg.clone())
                }) {
                    return Err(crate::exit::NoMatchError {
                        msg: format!("operation {} ({}) failed: {detail}", i + 1, op_label(op)),
                    }
                    .into());
                }
                // Preserve AmbiguousError (exit 5) for replace --unique multi-match.
                if let Some(detail) = e.chain().find_map(|c| {
                    c.downcast_ref::<crate::exit::AmbiguousError>()
                        .map(|n| n.msg.clone())
                }) {
                    return Err(crate::exit::AmbiguousError {
                        msg: format!("operation {} ({}) failed: {detail}", i + 1, op_label(op)),
                    }
                    .into());
                }
                // Keep a readable Display string for stderr/tests, and re-emit
                // typed kinds so CLI/tx --json can map error_kind without
                // scraping English. Use Display (not `{:#}`): `path_err`
                // already embeds the prior Display text into its context, so
                // `{:#}` would double the message (fixrealloop 2026-07-23).
                // OS detail comes from load_text_strict InvalidInput Display.
                let msg = format!("operation {} ({}) failed: {e}", i + 1, op_label(op));
                if crate::exit::is_io_not_found(&e) {
                    return Err(std::io::Error::new(std::io::ErrorKind::NotFound, msg).into());
                }
                if crate::exit::is_already_exists(&e) {
                    return Err(crate::exit::AlreadyExistsError { msg }.into());
                }
                if crate::exit::is_binary(&e) {
                    return Err(crate::exit::BinaryError { msg }.into());
                }
                if crate::exit::is_invalid_encoding(&e) {
                    return Err(crate::exit::InvalidEncodingError { msg }.into());
                }
                // Preserve suggested_op when re-wrapping InvalidInputHintError (#2133).
                if let Some(op) = crate::exit::suggested_op_from_error(&e) {
                    return Err(crate::exit::InvalidInputHintError {
                        msg,
                        suggested_op: op,
                    }
                    .into());
                }
                if crate::exit::is_stale(&e) {
                    return Err(crate::exit::StaleContentError { msg }.into());
                }
                if crate::exit::is_invalid_input(&e) {
                    return Err(crate::exit::InvalidInputError { msg }.into());
                }
                if crate::exit::is_type_error(&e) {
                    return Err(crate::exit::TypeErrorError { msg }.into());
                }
                if crate::exit::is_conflicts(&e) {
                    return Err(crate::exit::ConflictsError { msg }.into());
                }
                if crate::exit::is_parse_timeout(&e) {
                    return Err(crate::exit::ParseTimeoutError { msg }.into());
                }
                if crate::exit::is_parse_error(&e) {
                    return Err(crate::exit::ParseErrorError { msg }.into());
                }
                if crate::exit::is_changes_detected(&e) {
                    return Err(crate::exit::ChangesDetectedError { msg }.into());
                }
                if crate::exit::is_format_failed(&e) {
                    let backup = crate::exit::format_failed_backup_session(&e).map(str::to_string);
                    return Err(crate::exit::FormatFailedError::new(msg)
                        .with_backup_session(backup)
                        .into());
                }
                // Re-emit EditError so guard_rejected / fuzzy_span_suspicious
                // keep structured kinds after the op wrapper (not operation_failed).
                if let Some(edit) = e.chain().find_map(|c| {
                    c.downcast_ref::<crate::fallback::EditError>()
                        .map(|ed| ed.kind)
                }) {
                    return Err(crate::fallback::EditError::new(edit, msg).into());
                }
                anyhow::bail!("{msg}");
            }
        }
    }

    flush_doc_cache(
        &mut pending,
        &mut deletions,
        &mut write_targets,
        &mut policy_finalized,
        &mut doc_cache,
    )?;

    let mut changes: Vec<(PathBuf, String, String)> = Vec::new();
    for (path, (original, current)) in &pending {
        // Skip write policy for files that were only loaded for reading
        // (Read/Search operations). Write policy is only applied to files
        // targeted by at least one write operation (#1108).
        if !write_targets.contains(path) {
            continue;
        }
        // #1847: tidy.fix staged with defaults→plan→op. Re-applying plan
        // write_policy here would undo op fields. Still run CLI/EditorConfig
        // policy (apply_plan_fields=false) so `tidy fix --respect-editorconfig`
        // is not a no-op.
        let write_policy = if policy_finalized.contains(path) {
            build_write_policy_with_plan(plan, ctx, path, false)?
        } else {
            build_write_policy(plan, ctx, path)?
        };
        write_policy.refuse_unsupported_charset()?;
        let final_content = apply_policy(current, &write_policy);
        // A file creation with empty content still has original == final == "",
        // but must be treated as an effective change because the file does not
        // exist on disk yet (#create-empty-file).
        // A file *deletion* of an empty file likewise has original == final ==
        // "" and must stay in `changes` so commit/backup/strict restore use
        // the same path as non-empty deletes (macOS CI flake on
        // deletions-only empty restore).
        let is_new_file = !existed_before.contains(path);
        let is_deleted = deletions.contains(path);
        if *original != *final_content || is_new_file || is_deleted {
            changes.push((path.clone(), original.clone(), final_content.into_owned()));
        }
    }
    changes.sort_by(|a, b| a.0.cmp(&b.0));

    let pending_deletions = deletions
        .iter()
        .filter(|p| !changes.iter().any(|(c, _, _)| c == *p))
        .count();
    // Path-only directory rename stages `tx.renames` with no content snapshot.
    let no_effective_changes = changes.is_empty() && pending_deletions == 0 && renames.is_empty();
    let replace_no_matches =
        has_non_idempotent_replace && total_replace_matches == 0 && no_effective_changes;

    Ok(TxExecResult {
        changes,
        deletions,
        existed_before,
        pending,
        tx_reads,
        tx_searches,
        tx_lints,
        tx_mutations,
        no_effective_changes,
        replace_no_matches,
        replace_hint,
        replace_match_meta,
        replace_refusals,
        renames,
        soft_non_text,
    })
}
