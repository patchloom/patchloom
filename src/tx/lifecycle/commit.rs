//! Commit staged changes with backup and restore-on-failure.

use crate::write::{
    Utf16Endian, WritePolicy, atomic_create_new, atomic_create_new_utf16, atomic_write_utf16,
};
use anyhow::Context;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

// ---------------------------------------------------------------------------
// Commit staged changes (backup + restore-on-failure)
// ---------------------------------------------------------------------------

/// Failure while committing staged changes to disk.
#[derive(Debug)]
pub struct CommitError {
    pub message: String,
    pub rollback_ok: bool,
    pub backup_session: Option<String>,
}

impl std::fmt::Display for CommitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for CommitError {}

pub(crate) fn commit_error(message: impl Into<String>) -> CommitError {
    CommitError {
        message: message.into(),
        rollback_ok: true,
        backup_session: None,
    }
}

thread_local! {
    /// Per-thread test hook; never set in production.
    pub(crate) static FORCE_RESTORE_FAIL: std::sync::atomic::AtomicBool =
        const { std::sync::atomic::AtomicBool::new(false) };
    /// When set, commit write fails for any path whose display string contains
    /// this fragment. Used by mid-commit rollback tests (parent-as-file can no
    /// longer reach commit: create/rename stage reject that case).
    pub(crate) static FORCE_WRITE_FAIL_CONTAINS: std::cell::RefCell<Option<String>> =
        const { std::cell::RefCell::new(None) };
    /// When set, `rollback_strict` treats `remove_file` as failed (#2502).
    pub(crate) static FORCE_REMOVE_FAIL: std::sync::atomic::AtomicBool =
        const { std::sync::atomic::AtomicBool::new(false) };
}

/// RAII guard that forces restore failure on the current thread only.
#[doc(hidden)]
pub struct RestoreFailGuard;

impl RestoreFailGuard {
    pub fn engage() -> Self {
        FORCE_RESTORE_FAIL.with(|flag| flag.store(true, std::sync::atomic::Ordering::SeqCst));
        Self
    }
}

impl Drop for RestoreFailGuard {
    fn drop(&mut self) {
        FORCE_RESTORE_FAIL.with(|flag| flag.store(false, std::sync::atomic::Ordering::SeqCst));
    }
}

/// RAII guard that forces `rollback_strict` remove_file failure (#2502).
#[cfg(test)]
#[doc(hidden)]
pub struct RemoveFailGuard;

#[cfg(test)]
impl RemoveFailGuard {
    pub fn engage() -> Self {
        FORCE_REMOVE_FAIL.with(|flag| flag.store(true, std::sync::atomic::Ordering::SeqCst));
        Self
    }
}

#[cfg(test)]
impl Drop for RemoveFailGuard {
    fn drop(&mut self) {
        FORCE_REMOVE_FAIL.with(|flag| flag.store(false, std::sync::atomic::Ordering::SeqCst));
    }
}

/// RAII guard that fails commit writes for paths containing `fragment`.
#[doc(hidden)]
pub struct WriteFailGuard;

impl WriteFailGuard {
    pub fn fail_paths_containing(fragment: &str) -> Self {
        FORCE_WRITE_FAIL_CONTAINS.with(|c| {
            *c.borrow_mut() = Some(fragment.to_string());
        });
        Self
    }
}

impl Drop for WriteFailGuard {
    fn drop(&mut self) {
        FORCE_WRITE_FAIL_CONTAINS.with(|c| {
            *c.borrow_mut() = None;
        });
    }
}

fn injected_write_failure(path: &Path) -> anyhow::Result<()> {
    FORCE_WRITE_FAIL_CONTAINS.with(|c| {
        if let Some(ref frag) = *c.borrow()
            && path.to_string_lossy().contains(frag.as_str())
        {
            return Err(anyhow::anyhow!(
                "injected write failure for {}",
                path.display()
            ));
        }
        Ok(())
    })
}

/// Restore files from a backup session after a failed commit. Returns `true`
/// when restore completed successfully.
pub(crate) fn restore_after_failed_commit(cwd: &Path, timestamp: &str) -> bool {
    if FORCE_RESTORE_FAIL.with(|flag| flag.load(std::sync::atomic::Ordering::SeqCst)) {
        return false;
    }
    crate::backup::restore_session(cwd, timestamp).is_ok()
}

/// Apply pending changes to disk: backup originals, write modified files,
/// delete removed files, finalize backup session.
///
/// Pure renames (`file.rename` staged as create-dest + delete-src with
/// identical content) are applied with `fs::rename` so multi-hardlinked
/// inodes stay shared (#1739). Other mutations keep the create/write +
/// delete path.
///
/// If any write fails, restores all already-written files from the backup
/// session before returning [`CommitError`].
/// Finalize backup then write. Returns the backup session timestamp when a
/// session was created (`None` if nothing was backed up).
pub(crate) fn commit_changes(
    changes: &[(PathBuf, String, String)],
    deletions: &HashSet<PathBuf>,
    existed_before: &HashSet<PathBuf>,
    cwd: &Path,
    renames: &[(PathBuf, PathBuf)],
    decoded_utf16: &HashMap<PathBuf, Utf16Endian>,
) -> Result<Option<String>, CommitError> {
    for (path, _, _) in changes {
        crate::backup::refuse_user_write_under_backup_dir(path)
            .map_err(|e| commit_error(e.to_string()))?;
    }
    for (_, to) in renames {
        crate::backup::refuse_user_write_under_backup_dir(to)
            .map_err(|e| commit_error(e.to_string()))?;
    }

    let mut backup = crate::backup::BackupSession::new(cwd)
        .map_err(|e| commit_error(format!("starting backup session: {e}")))?;
    for (path, _, _) in changes {
        if deletions.contains(path) {
            backup
                .save_before_delete(path)
                .map_err(|e| commit_error(format!("backing up {}: {e}", path.display())))?;
        } else {
            backup
                .save_before_write(path)
                .map_err(|e| commit_error(format!("backing up {}: {e}", path.display())))?;
        }
    }
    for path in deletions {
        // Skip files already backed up in the changes loop above (#1111).
        if changes.iter().any(|(p, _, _)| p == path) {
            continue;
        }
        backup
            .save_before_delete(path)
            .map_err(|e| commit_error(format!("backing up {}: {e}", path.display())))?;
    }
    // Force rename overwrite: dest may be soft-empty non-text and absent from
    // `changes` (original == final == ""), so it would not be backed up above.
    // `rename_or_copy` still overwrites dest; keep prior dest bytes for undo.
    for (from, to) in renames {
        // path_entry_exists: dangling dest / special nodes still need backup.
        if crate::ops::file::path_entry_exists(to) {
            backup.save_before_write(to).map_err(|e| {
                commit_error(format!("backing up rename dest {}: {e}", to.display()))
            })?;
        }
        if from.is_dir() {
            backup.save_before_dir_rename(from, to).map_err(|e| {
                commit_error(format!(
                    "backing up directory rename {} -> {}: {e}",
                    from.display(),
                    to.display()
                ))
            })?;
        }
    }

    // Record parent dirs that do not exist yet so rollback/undo can remove
    // the empty tree create_dir_all is about to add (#2501).
    let mut seen_dirs = HashSet::new();
    for (path, _, _) in changes {
        if deletions.contains(path) {
            continue;
        }
        for dir in missing_ancestor_dirs(path) {
            if seen_dirs.insert(dir.clone()) {
                backup.record_created_dir(&dir);
            }
        }
    }
    for (_, to) in renames {
        for dir in missing_ancestor_dirs(to) {
            if seen_dirs.insert(dir.clone()) {
                backup.record_created_dir(&dir);
            }
        }
    }

    // Finalize before writes so undo can recover from a mid-commit failure.
    let backup_session = backup
        .finalize()
        .map_err(|e| commit_error(format!("finalizing backup session: {e}")))?;

    // Prefer explicit file.rename records (covers rename-then-edit). Fall back
    // to content-based pure-rename detection for any remaining pairs.
    // Keep pairs whose source was later recreated (#2498): commit renames
    // first, then writes the resurrected source. Dest-delete drops the chain
    // at staging (#2500).
    let mut rename_pairs: Vec<(PathBuf, PathBuf)> = renames.to_vec();
    let mut covered_from: HashSet<PathBuf> = rename_pairs.iter().map(|(f, _)| f.clone()).collect();
    let mut covered_to: HashSet<PathBuf> = rename_pairs.iter().map(|(_, t)| t.clone()).collect();
    for (from, to) in detect_pure_renames(changes, deletions, existed_before) {
        if covered_from.contains(&from) || covered_to.contains(&to) {
            continue;
        }
        covered_from.insert(from.clone());
        covered_to.insert(to.clone());
        rename_pairs.push((from, to));
    }
    let renamed_from: HashSet<&Path> = rename_pairs.iter().map(|(f, _)| f.as_path()).collect();
    let renamed_to: HashSet<&Path> = rename_pairs.iter().map(|(_, t)| t.as_path()).collect();

    let noop_policy = WritePolicy::default();
    let write_result = (|| -> anyhow::Result<()> {
        // Apply renames first via fs::rename (preserves hardlinks #1739).
        for (from, to) in &rename_pairs {
            if let Some(parent) = to.parent()
                && !parent.as_os_str().is_empty()
                && !parent.exists()
            {
                std::fs::create_dir_all(parent)
                    .with_context(|| format!("creating directory {}", parent.display()))?;
            }
            crate::ops::file::rename_or_copy(from, to)?;
        }

        for (path, _, new_content) in changes {
            if renamed_from.contains(path.as_path()) {
                if deletions.contains(path) {
                    // Source already moved by rename_or_copy.
                    continue;
                }
                // Resurrected source: inode moved; write new content at the
                // old path after the rename (#2498).
                if let Some(parent) = path.parent()
                    && !parent.as_os_str().is_empty()
                    && !parent.exists()
                {
                    std::fs::create_dir_all(parent)
                        .with_context(|| format!("creating directory {}", parent.display()))?;
                }
                injected_write_failure(path)?;
                write_staged(
                    path,
                    new_content,
                    &noop_policy,
                    decoded_utf16.get(path).copied(),
                    true,
                )?;
                continue;
            }
            if deletions.contains(path) {
                injected_write_failure(path)?;
                crate::ops::file::unlink_path_entry(path)
                    .with_context(|| format!("deleting {}", path.display()))?;
            } else if renamed_to.contains(path.as_path()) {
                // Dest exists after rename; rewrite final content in place so
                // multi-hardlinked siblings stay in sync (nlink > 1 path).
                // Soft-loaded binary/invalid-UTF-8 renames stage empty text on
                // both ends (#2031). Skip rewrite only when every rename
                // source for this dest also had empty staged *original*
                // (path-only soft snapshot or empty file). If a source had
                // non-empty original and dest final is empty, still write
                // (rename-then-clear).
                if new_content.is_empty()
                    && rename_source_originals_empty(path, &rename_pairs, changes)
                {
                    continue;
                }
                injected_write_failure(path)?;
                write_staged(
                    path,
                    new_content,
                    &noop_policy,
                    decoded_utf16.get(path).copied(),
                    false,
                )?;
            } else {
                if let Some(parent) = path.parent()
                    && !parent.as_os_str().is_empty()
                    && !parent.exists()
                {
                    std::fs::create_dir_all(parent)
                        .with_context(|| format!("creating directory {}", parent.display()))?;
                }
                injected_write_failure(path)?;
                let endian = decoded_utf16.get(path).copied();
                if !existed_before.contains(path) {
                    write_staged(path, new_content, &noop_policy, endian, true)?;
                } else {
                    write_staged(path, new_content, &noop_policy, endian, false)?;
                }
            }
        }
        for path in deletions {
            if renamed_from.contains(path.as_path()) {
                continue;
            }
            // path_entry_exists includes dangling symlinks (#2087).
            if crate::ops::file::path_entry_exists(path) {
                crate::ops::file::unlink_path_entry(path)
                    .with_context(|| format!("deleting {}", path.display()))?;
            }
        }
        Ok(())
    })();

    if let Err(e) = write_result {
        let rollback_ok = if let Some(ref ts) = backup_session {
            restore_after_failed_commit(cwd, ts)
        } else {
            true
        };
        return Err(CommitError {
            message: e.to_string(),
            rollback_ok,
            backup_session,
        });
    }

    Ok(backup_session)
}

fn write_staged(
    path: &Path,
    content: &str,
    policy: &WritePolicy,
    utf16: Option<Utf16Endian>,
    create: bool,
) -> anyhow::Result<()> {
    if create {
        match utf16 {
            Some(endian) => atomic_create_new_utf16(path, content, policy, Some(endian)),
            None => atomic_create_new(path, content, policy),
        }
    } else {
        atomic_write_utf16(path, content, policy, utf16)
    }
}

/// Ancestors of `path` that do not exist yet (outermost first).
fn missing_ancestor_dirs(path: &Path) -> Vec<PathBuf> {
    let mut missing = Vec::new();
    let Some(parent) = path.parent() else {
        return missing;
    };
    if parent.as_os_str().is_empty() {
        return missing;
    }
    let mut cur = parent.to_path_buf();
    loop {
        if cur.exists() {
            break;
        }
        missing.push(cur.clone());
        match cur.parent() {
            Some(p) if p != cur && !p.as_os_str().is_empty() => cur = p.to_path_buf(),
            _ => break,
        }
    }
    missing.reverse();
    missing
}

/// True when every rename source of `dest` has empty staged original content
/// (or is missing from `changes`, treated as empty). Used to skip empty
/// rewrite after path-only non-text rename (#2031) without dropping
/// rename-then-clear of non-empty text.
fn rename_source_originals_empty(
    dest: &Path,
    rename_pairs: &[(PathBuf, PathBuf)],
    changes: &[(PathBuf, String, String)],
) -> bool {
    let mut saw_source = false;
    for (from, to) in rename_pairs {
        if to.as_path() != dest {
            continue;
        }
        saw_source = true;
        let orig = changes
            .iter()
            .find(|(p, _, _)| p == from)
            .map(|(_, o, _)| o.as_str())
            .unwrap_or("");
        if !orig.is_empty() {
            return false;
        }
    }
    // No matching rename source → do not skip (safe default: write).
    saw_source
}

/// Detect pure renames staged as create-dest + delete-src with identical
/// content (how `file.rename` is represented in pending). Pairing is
/// deterministic by path order so identical-content concurrent renames
/// remain stable.
fn detect_pure_renames(
    changes: &[(PathBuf, String, String)],
    deletions: &HashSet<PathBuf>,
    existed_before: &HashSet<PathBuf>,
) -> Vec<(PathBuf, PathBuf)> {
    use std::collections::HashMap;

    // Sources: deleted paths whose staged final content is empty (or which
    // appear only as deletions) with a known original body.
    let mut sources_by_content: HashMap<&str, Vec<&PathBuf>> = HashMap::new();
    for (path, original, new_content) in changes {
        if !deletions.contains(path) {
            continue;
        }
        // Empty final content is the FileRename / delete staging shape.
        if !new_content.is_empty() {
            continue;
        }
        // Empty original is indistinguishable from a binary / FIFO /
        // dangling-symlink soft-load. Pairing it with an empty create
        // would rename those bytes onto the new dest (#2469).
        if original.is_empty() {
            continue;
        }
        sources_by_content
            .entry(original.as_str())
            .or_default()
            .push(path);
    }
    for paths in sources_by_content.values_mut() {
        paths.sort();
    }

    let mut pairs = Vec::new();
    let mut used_from: HashSet<&Path> = HashSet::new();

    // Destinations: new paths (not existed_before) not themselves deleted.
    let mut dests: Vec<(&PathBuf, &str)> = changes
        .iter()
        .filter(|(path, _, _)| !deletions.contains(path) && !existed_before.contains(path))
        .map(|(path, _, new_content)| (path, new_content.as_str()))
        .collect();
    dests.sort_by(|a, b| a.0.cmp(b.0));

    for (to, content) in dests {
        let Some(sources) = sources_by_content.get_mut(content) else {
            continue;
        };
        while let Some(from) = sources.pop() {
            if used_from.contains(from.as_path()) {
                continue;
            }
            // Avoid renaming a path onto itself.
            if from == to {
                continue;
            }
            used_from.insert(from.as_path());
            pairs.push((from.clone(), to.clone()));
            break;
        }
    }
    pairs
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn detect_pure_renames_pairs_create_and_delete() {
        let from = PathBuf::from("/tmp/ws/a.txt");
        let to = PathBuf::from("/tmp/ws/c.txt");
        let changes = vec![
            (to.clone(), String::new(), "shared\n".to_string()),
            (from.clone(), "shared\n".to_string(), String::new()),
        ];
        let mut deletions = HashSet::new();
        deletions.insert(from.clone());
        let existed = HashSet::new();
        let pairs = detect_pure_renames(&changes, &deletions, &existed);
        assert_eq!(pairs, vec![(from, to)]);
    }

    #[test]
    fn detect_pure_renames_skips_modified_dest() {
        let from = PathBuf::from("/tmp/ws/a.txt");
        let to = PathBuf::from("/tmp/ws/c.txt");
        let changes = vec![
            (to.clone(), "old\n".to_string(), "shared\n".to_string()),
            (from.clone(), "shared\n".to_string(), String::new()),
        ];
        let mut deletions = HashSet::new();
        deletions.insert(from);
        let mut existed = HashSet::new();
        existed.insert(to);
        let pairs = detect_pure_renames(&changes, &deletions, &existed);
        assert!(
            pairs.is_empty(),
            "force-overwrite dest is not a pure rename"
        );
    }

    /// Binary / FIFO / dangling-symlink deletes soft-load as empty original.
    /// Pairing that empty body with an empty `file.create` would
    /// `rename_or_copy` the binary onto the new path (#2469).
    #[test]
    fn detect_pure_renames_skips_empty_original_source() {
        let from = PathBuf::from("/tmp/ws/image.png");
        let to = PathBuf::from("/tmp/ws/notes.txt");
        let changes = vec![
            (to.clone(), String::new(), String::new()),
            (from.clone(), String::new(), String::new()),
        ];
        let mut deletions = HashSet::new();
        deletions.insert(from);
        let existed = HashSet::new();
        let pairs = detect_pure_renames(&changes, &deletions, &existed);
        assert!(
            pairs.is_empty(),
            "empty original (binary/soft-load) must not pair with empty create"
        );
    }
}
