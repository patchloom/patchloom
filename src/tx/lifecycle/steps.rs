//! Format/validate lifecycle steps, collateral snapshot, and strict rollback.

use crate::exec;
use crate::plan::{self, Plan};
use crate::tx::output::{describe_exit_status, describe_lifecycle_cwd};
use crate::write::{Utf16Endian, WritePolicy, atomic_write, atomic_write_utf16};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

const DEFAULT_LIFECYCLE_TIMEOUT_SECS: u64 = 60;

// Lifecycle helpers (extracted from run() for testability)
// ---------------------------------------------------------------------------

pub(crate) struct LifecycleError {
    pub message: String,
    pub kind: &'static str,
}

/// Format a lifecycle step failure message, appending stderr output if available.
pub(crate) fn lifecycle_failure_msg(header: &str, stderr: &str) -> String {
    let trimmed = stderr.trim();
    if trimmed.is_empty() {
        header.to_string()
    } else {
        format!("{header}: {trimmed}")
    }
}

/// Shared runner for format and validation lifecycle steps.
///
/// `label` is used in error messages (e.g. "format step" or "required validation").
/// `error_label` is the shorter variant for the error branch (e.g. "format step" or "validation").
/// `kind` is the `LifecycleError::kind` string.
/// `fail_on_error` controls whether non-required failures are fatal.
fn run_lifecycle_steps(
    steps: impl Iterator<Item = (String, Option<u64>, bool)>,
    base_cwd: &Path,
    cwd: &Path,
    label: &str,
    error_label: &str,
    kind: &'static str,
    quiet: bool,
) -> Result<(), LifecycleError> {
    let lifecycle_cwd = describe_lifecycle_cwd(base_cwd, cwd);
    for (index, (cmd, timeout, required)) in steps.enumerate() {
        crate::verbose!(
            "tx: running {} step {}: {:?} (timeout={}s, required={})",
            label,
            index + 1,
            cmd,
            timeout.unwrap_or(DEFAULT_LIFECYCLE_TIMEOUT_SECS),
            required
        );
        let timeout_secs = timeout.unwrap_or(DEFAULT_LIFECYCLE_TIMEOUT_SECS);
        let result = exec::run_with_timeout(&cmd, timeout_secs, cwd);
        match result {
            Ok(exec::ShellResult {
                status,
                stderr_head,
            }) if !status.success() => {
                let step_label = if required { label } else { error_label };
                let header = format!(
                    "{step_label} failed (step {}, {}, cwd: {})",
                    index + 1,
                    describe_exit_status(status),
                    lifecycle_cwd
                );
                let msg = lifecycle_failure_msg(&header, &stderr_head);
                if !quiet {
                    eprintln!("tx: {msg}");
                }
                if required {
                    return Err(LifecycleError { message: msg, kind });
                }
            }
            Err(e) => {
                let msg = format!(
                    "{error_label} error (step {}, cwd: {}): {e}",
                    index + 1,
                    lifecycle_cwd
                );
                if !quiet {
                    eprintln!("tx: {msg}");
                }
                if required {
                    return Err(LifecycleError { message: msg, kind });
                }
            }
            _ => {}
        }
    }
    Ok(())
}

pub(crate) fn run_format_steps(
    steps: &[plan::FormatStep],
    base_cwd: &Path,
    cwd: &Path,
    quiet: bool,
) -> Result<(), LifecycleError> {
    run_lifecycle_steps(
        steps.iter().map(|s| (s.cmd.clone(), s.timeout, true)),
        base_cwd,
        cwd,
        "format step",
        "format step",
        "format_failed",
        quiet,
    )
}

pub(crate) fn run_validate_steps(
    steps: &[plan::ValidationStep],
    base_cwd: &Path,
    cwd: &Path,
    quiet: bool,
) -> Result<(), LifecycleError> {
    run_lifecycle_steps(
        steps
            .iter()
            .map(|s| (s.cmd.clone(), s.timeout, s.required.unwrap_or(false))),
        base_cwd,
        cwd,
        "required validation",
        "validation",
        "validation_failed",
        quiet,
    )
}

/// Maximum file size (in bytes) to include in the collateral snapshot.
/// Files above this threshold are extremely unlikely to be reformatted by
/// standard formatters and snapshotting them wastes memory.
pub(crate) const COLLATERAL_SNAPSHOT_MAX_SIZE: u64 = 1_048_576; // 1 MiB

/// Paths the transaction already owns: change targets, deletions, and
/// rename from/to. Used as the skip set for [`snapshot_non_tx_files`].
///
/// Rename dests are often also in `changes`, but force-overwrite dests
/// with identical content (and empty-file deletes historically) can be
/// absent from `changes`. Omitting them lets the post-commit dest be
/// snapshotted as collateral and written back after rollback.
pub(crate) fn tx_paths_for_collateral(
    changes: &[(PathBuf, String, String)],
    deletions: &HashSet<PathBuf>,
    renames: &[(PathBuf, PathBuf)],
) -> HashSet<PathBuf> {
    let mut tx_paths: HashSet<PathBuf> = changes.iter().map(|(p, _, _)| p.clone()).collect();
    tx_paths.extend(deletions.iter().cloned());
    for (from, to) in renames {
        tx_paths.insert(from.clone());
        tx_paths.insert(to.clone());
    }
    tx_paths
}

/// Snapshot the content of non-binary text files under `cwd` that are NOT
/// already tracked by the transaction. This captures the pre-format state of
/// files that a format step (e.g. `cargo fmt`) might modify as a side effect.
///
/// Only called when `strict` mode is active and the plan has format or
/// validate steps, so the cost is opt-in.
#[cfg(any(feature = "cli", feature = "files"))]
pub(crate) fn snapshot_non_tx_files(
    cwd: &Path,
    tx_paths: &HashSet<PathBuf>,
) -> HashMap<PathBuf, String> {
    let mut snapshot = HashMap::new();
    crate::verbose!(
        "tx: collateral snapshot: walking {} (tx_paths: {})",
        cwd.display(),
        tx_paths.len()
    );
    // include_hidden=true matches WalkBuilder.hidden(false); the collector
    // still prunes .git / .patchloom via attach_walk_entry_filter.
    // Walk errors stay soft (empty snapshot), matching flatten() swallow.
    let walked = match crate::files::collect_file_paths_with_ignores(cwd, &[], &[], true) {
        Ok(paths) => paths,
        Err(_) => return snapshot,
    };
    for path in walked {
        if tx_paths.contains(&path) {
            crate::verbose!(
                "tx: collateral snapshot: skipping tx file {}",
                path.display()
            );
            continue;
        }
        // Skip files above the size threshold.
        if let Ok(meta) = std::fs::metadata(&path)
            && meta.len() > COLLATERAL_SNAPSHOT_MAX_SIZE
        {
            crate::verbose!(
                "tx: collateral snapshot: skipping large file {} ({} bytes)",
                path.display(),
                meta.len()
            );
            continue;
        }
        // Read bytes and skip binary files.
        let bytes = match std::fs::read(&path) {
            Ok(b) => b,
            Err(_) => continue,
        };
        if crate::files::is_binary(&bytes) {
            continue;
        }
        if let Ok(content) = String::from_utf8(bytes) {
            crate::verbose!(
                "tx: collateral snapshot: captured {} ({} bytes)",
                path.display(),
                content.len()
            );
            snapshot.insert(path, content);
        }
    }
    crate::verbose!("tx: collateral snapshot: {} files captured", snapshot.len());
    snapshot
}

/// Restore any files that were modified by format/validate steps but were
/// not part of the transaction. Compares current content against the
/// snapshot and writes back the original content for any files that changed.
///
/// Returns `Ok(())` when every needed write succeeded. Returns `Err` with
/// the paths that failed so callers can emit `rollback_failed` instead of
/// claiming a full revert.
#[cfg(any(feature = "cli", feature = "files"))]
pub(crate) fn restore_collateral_files(
    snapshot: &HashMap<PathBuf, String>,
) -> Result<(), Vec<PathBuf>> {
    let noop_policy = WritePolicy::default();
    let mut restored = 0usize;
    let mut failed = Vec::new();
    for (path, original) in snapshot {
        // Soft content load: skip binary / unreadable collateral (do not
        // rewrite non-text via atomic_write as UTF-8).
        let current = match crate::files::try_read_text_file(path) {
            Ok(c) => c,
            Err(_) => continue,
        };
        if current != *original {
            crate::verbose!(
                "tx: collateral restore: reverting {} (changed by formatter)",
                path.display()
            );
            if atomic_write(path, original, &noop_policy).is_err() {
                failed.push(path.clone());
            } else {
                restored += 1;
            }
        }
    }
    if restored > 0 {
        crate::verbose!("tx: collateral restore: reverted {} file(s)", restored);
    }
    if failed.is_empty() {
        Ok(())
    } else {
        Err(failed)
    }
}

/// Undo a committed transaction after a strict format/validate failure.
///
/// Prefers [`crate::backup::restore_session`]. Falls back to
/// [`rollback_strict`] only when no backup session exists. A failed
/// `restore_session` (or the test [`super::commit::RestoreFailGuard`])
/// does **not** run string rollback: a partial backup restore must not be
/// overwritten.
///
/// Returns `Ok(())` only when backup restore (when attempted) and
/// collateral restore both succeed. Callers must emit `rollback_failed`
/// on `Err` and must not claim that all changes were reverted.
#[cfg(any(feature = "cli", feature = "files"))]
#[allow(clippy::too_many_arguments)] // rollback sets plus backup session + cwd
pub(crate) fn revert_strict_lifecycle(
    cwd: &Path,
    changes: &[(PathBuf, String, String)],
    pending: &HashMap<PathBuf, (String, String)>,
    deletions: &HashSet<PathBuf>,
    existed_before: &HashSet<PathBuf>,
    backup_session: Option<&str>,
    collateral: &HashMap<PathBuf, String>,
    soft_non_text: &HashSet<PathBuf>,
) -> Result<(), String> {
    let mut errors: Vec<String> = Vec::new();
    if let Some(ts) = backup_session {
        let force_fail =
            super::commit::FORCE_RESTORE_FAIL.with(|f| f.load(std::sync::atomic::Ordering::SeqCst));
        if force_fail {
            errors.push(format!("backup restore failed for session {ts}"));
        } else if let Err(e) = crate::backup::restore_session(cwd, ts) {
            errors.push(format!("backup restore failed for session {ts}: {e}"));
        }
    } else {
        errors.extend(rollback_strict(
            changes,
            pending,
            deletions,
            existed_before,
            true,
            soft_non_text,
            Some(cwd),
            &HashMap::new(),
        ));
    }
    if let Err(failed) = restore_collateral_files(collateral) {
        for path in failed {
            errors.push(format!(
                "failed to restore collateral file {}",
                path.display()
            ));
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("; "))
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn rollback_strict(
    changes: &[(PathBuf, String, String)],
    pending: &HashMap<PathBuf, (String, String)>,
    deletions: &HashSet<PathBuf>,
    existed_before: &HashSet<PathBuf>,
    quiet: bool,
    soft_non_text: &HashSet<PathBuf>,
    cwd: Option<&Path>,
    decoded_utf16: &HashMap<PathBuf, Utf16Endian>,
) -> Vec<String> {
    let noop_policy = WritePolicy::default();
    let mut errors = Vec::new();
    let mut created_files = Vec::new();
    for (path, original, _) in changes {
        if !existed_before.contains(path) {
            // File was created during this tx. Whether it was also deleted
            // does not matter: it should not exist after rollback.
            let remove_err = if super::commit::FORCE_REMOVE_FAIL
                .with(|f| f.load(std::sync::atomic::Ordering::SeqCst))
            {
                Some(std::io::Error::other(format!(
                    "injected remove_file failure for {}",
                    path.display()
                )))
            } else {
                std::fs::remove_file(path).err()
            };
            if let Some(e) = remove_err {
                let msg = format!("failed to remove created file {}: {e}", path.display());
                if !quiet {
                    eprintln!("tx: rollback: {msg}");
                }
                errors.push(msg);
            } else {
                created_files.push(path.clone());
            }
        } else if !deletions.contains(path) {
            // File existed before and was modified (not deleted): restore.
            if let Err(e) = atomic_write_utf16(
                path,
                original,
                &noop_policy,
                decoded_utf16.get(path).copied(),
            ) {
                let msg = format!("failed to restore {}: {e}", path.display());
                if !quiet {
                    eprintln!("tx: rollback: {msg}");
                }
                errors.push(msg);
            }
        }
        // If existed_before AND in deletions: handled by the deletions loop below.
    }
    for path in deletions {
        if let Some((orig, _)) = pending.get(path)
            && existed_before.contains(path)
        {
            // Soft-empty snapshots are binary / special-node deletes. Do not
            // recreate them as 0-byte regular files (#2502). An empty text
            // file delete is not in soft_non_text and must be restored.
            if orig.is_empty() && soft_non_text.contains(path) {
                continue;
            }
            // Ensure parent directory exists before restoring; the directory
            // may have been removed if the deletion was the last file in it.
            if let Some(parent) = path.parent()
                && !parent.as_os_str().is_empty()
                && !parent.exists()
                && let Err(e) = std::fs::create_dir_all(parent)
            {
                let msg = format!("failed to create dir {}: {e}", parent.display());
                if !quiet {
                    eprintln!("tx: rollback: {msg}");
                }
                errors.push(msg);
                continue;
            }
            if let Err(e) =
                atomic_write_utf16(path, orig, &noop_policy, decoded_utf16.get(path).copied())
            {
                let msg = format!("failed to restore deleted {}: {e}", path.display());
                if !quiet {
                    eprintln!("tx: rollback: {msg}");
                }
                errors.push(msg);
            }
        }
    }
    // Best-effort: drop empty parents of tx-created files (no-backup path).
    // Never remove cwd or anything outside it (#2501 reviewer).
    if let Some(root) = cwd {
        for path in created_files {
            let mut parent = path.parent().map(Path::to_path_buf);
            while let Some(dir) = parent {
                if dir == root || !dir.starts_with(root) {
                    break;
                }
                if dir.as_os_str().is_empty() || !dir.is_dir() {
                    break;
                }
                if std::fs::remove_dir(&dir).is_err() {
                    break;
                }
                parent = dir.parent().map(Path::to_path_buf);
            }
        }
    }
    errors
}

/// Run format and validation lifecycle steps. Returns `None` on success.
pub(crate) fn run_lifecycle(
    plan: &Plan,
    base_cwd: &Path,
    cwd: &Path,
    quiet: bool,
) -> Option<LifecycleError> {
    plan.format
        .as_deref()
        .map(|steps| run_format_steps(steps, base_cwd, cwd, quiet))
        .unwrap_or(Ok(()))
        .err()
        .or_else(|| {
            plan.validate
                .as_deref()
                .and_then(|steps| run_validate_steps(steps, base_cwd, cwd, quiet).err())
        })
}

pub(crate) fn resolve_plan_cwd(base_cwd: &Path, plan_cwd: Option<&str>) -> PathBuf {
    match plan_cwd {
        Some(plan_cwd) => {
            let path = Path::new(plan_cwd);
            if path.is_absolute() {
                path.to_path_buf()
            } else {
                base_cwd.join(path)
            }
        }
        None => base_cwd.to_path_buf(),
    }
}
