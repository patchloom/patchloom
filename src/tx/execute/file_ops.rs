//! File create/append/prepend/delete/rename for the tx engine.
use super::{
    TxState, read_file_content, read_file_content_for_force_create, read_file_content_for_path_op,
};
use crate::plan::Operation;
use std::path::{Path, PathBuf};

// op_to_doc_mutation moved to plan.rs as the single source of truth for
// Operation::Doc* -> DocMutation conversion (see #901).

pub(crate) fn execute_file_op(op: &Operation, tx: &mut TxState<'_>) -> anyhow::Result<usize> {
    match op {
        Operation::FileAppend { path, content } => {
            let file_path = tx.cwd.join(path);
            // Collapse `..` after directory symlinks before exists checks.
            // The joined spelling is not a safe open path on Windows.
            let file_path = crate::containment::path_for_io_entry(&file_path)?;
            use crate::ops::file::{is_followed_content_file, path_entry_exists};
            let pending_key = super::same_file_pending_key(tx.pending, &file_path);
            if tx.deletions.contains(&file_path) || tx.deletions.contains(&pending_key) {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    format!("file was deleted earlier in this transaction: {path}"),
                )
                .into());
            }
            if !tx.pending.contains_key(&pending_key) {
                if !path_entry_exists(&file_path) {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::NotFound,
                        format!("file does not exist: {path}"),
                    )
                    .into());
                }
                // Dangling symlink is present (not not_found) but not a followed file.
                if !is_followed_content_file(&file_path) {
                    return Err(crate::exit::InvalidInputError {
                        msg: format!("target is not a file: {path}"),
                    }
                    .into());
                }
                // On-disk binary only (in-tx text create then append is fine).
                crate::ops::file::ensure_not_binary_file(&file_path, path)?;
            }
            tx.refuse_soft_non_text(&file_path, path)?;
            crate::ops::file::reject_whitespace_only_payload(content, "append")?;
            let existing = read_file_content(tx.pending, tx.existed_before, &file_path)?;
            let combined = crate::ops::file::append_content(existing, content);
            tx.write_file(&file_path, combined);
        }

        Operation::FilePrepend { path, content } => {
            let file_path = tx.cwd.join(path);
            // Same resolved entry as append. The joined spelling is not a
            // safe open path on Windows.
            let file_path = crate::containment::path_for_io_entry(&file_path)?;
            use crate::ops::file::{is_followed_content_file, path_entry_exists};
            let pending_key = super::same_file_pending_key(tx.pending, &file_path);
            if tx.deletions.contains(&file_path) || tx.deletions.contains(&pending_key) {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    format!("file was deleted earlier in this transaction: {path}"),
                )
                .into());
            }
            if !tx.pending.contains_key(&pending_key) {
                if !path_entry_exists(&file_path) {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::NotFound,
                        format!("file does not exist: {path}"),
                    )
                    .into());
                }
                // Dangling symlink is present (not not_found) but not a followed file.
                if !is_followed_content_file(&file_path) {
                    return Err(crate::exit::InvalidInputError {
                        msg: format!("target is not a file: {path}"),
                    }
                    .into());
                }
                crate::ops::file::ensure_not_binary_file(&file_path, path)?;
            }
            tx.refuse_soft_non_text(&file_path, path)?;
            crate::ops::file::reject_whitespace_only_payload(content, "prepend")?;
            let existing = read_file_content(tx.pending, tx.existed_before, &file_path)?;
            let combined = crate::ops::file::prepend_content(existing, content);
            tx.write_file(&file_path, combined);
        }

        Operation::FileCreate {
            path,
            content,
            force,
        } => {
            crate::ops::file::ensure_not_windows_ads_path(std::path::Path::new(path), path)?;
            crate::ops::file::ensure_not_windows_illegal_dest(std::path::Path::new(path), path)?;
            crate::ops::file::reject_whitespace_only_payload(content, "create")?;
            let file_path = tx.cwd.join(path);
            // Collapse `..` after directory symlinks before exists checks.
            // A lexical decoy must not count as this file.
            let file_path = crate::containment::path_for_io_entry(&file_path)?;
            // Dangling symlinks are present entries (Path::exists is false).
            // Use classify/path_entry_exists so create matches delete/rename
            // and preview/apply already_exists stay dual-path honest.
            use crate::ops::file::{PathEntryKind, classify_path_entry, path_entry_exists};
            let entry = classify_path_entry(&file_path);
            if entry == PathEntryKind::RealDirectory {
                return Err(crate::exit::InvalidInputError {
                    msg: format!("target is not a file: {path}"),
                }
                .into());
            }
            // Reject ancestors that exist as files before staging so commit
            // does not leave a bare tempfile error or a backup for an unwritten path.
            crate::ops::file::ensure_parent_components_are_directories(&file_path)?;
            if force.unwrap_or(false) {
                // Do not follow a dest symlink (atomic_write would write the
                // target). Refuse before soft-load / commit.
                crate::ops::file::refuse_symlink_destination(&file_path, path)?;
                // Force overwrite: soft-load prior text for backup/diff. Binary,
                // invalid UTF-8, or unreadable prior → empty original so hosts
                // need no remove+recreate loop (#1962). PathGuard still applies
                // at plan entry; hardlink-preserving write stays on commit path.
                // path_entry_exists covers dangling symlink entries.
                if super::pending_has(tx.pending, &file_path) || path_entry_exists(&file_path) {
                    let _ = read_file_content_for_force_create(
                        tx.pending,
                        tx.existed_before,
                        &file_path,
                    )?;
                }
                tx.write_file(&file_path, content.clone());
            } else {
                let pending_key = super::same_file_pending_key(tx.pending, &file_path);
                let deleted =
                    tx.deletions.contains(&pending_key) || tx.deletions.contains(&file_path);
                if !deleted
                    && (tx.pending.contains_key(&pending_key) || path_entry_exists(&file_path))
                {
                    return Err(crate::exit::AlreadyExistsError {
                        msg: crate::ops::file::already_exists_overwrite_message(
                            path, &file_path, false,
                        ),
                    }
                    .into());
                }
                tx.write_file(&file_path, content.clone());
            }
        }

        Operation::FileDelete { path, if_exists } => {
            let file_path = tx.cwd.join(path);
            // Collapse `..` after directory symlinks before exists/unlink.
            // The joined spelling is not a safe open path on Windows.
            let file_path = crate::containment::path_for_io_entry(&file_path)?;
            // Allow regular files, symlinks (unlink only), FIFO/socket/device.
            // Refuse real directories only (#2087). Use path_entry_exists so
            // dangling symlinks are still unlinkable (Path::exists follows).
            if *if_exists && !tx.path_present_for_if_exists(&file_path) {
                // Missing on disk, never staged, or already deleted earlier
                // in this tx: soft-skip like replace if_exists (#2231).
                return Ok(0);
            }
            if crate::ops::file::path_entry_exists(&file_path) {
                crate::ops::file::ensure_unlinkable_not_directory(&file_path, path)?;
            }
            let pending_key = super::same_file_pending_key(tx.pending, &file_path);
            let created_in_tx = match tx.pending.get(&pending_key) {
                Some((original, _)) => {
                    original.is_empty() && !crate::ops::file::path_entry_exists(&file_path)
                }
                None => {
                    if !crate::ops::file::path_entry_exists(&file_path) {
                        return Err(std::io::Error::new(
                            std::io::ErrorKind::NotFound,
                            format!("file not found: {path}"),
                        )
                        .into());
                    }
                    // UTF-8 keeps a text snapshot. Binary and invalid UTF-8 keep
                    // an empty pair only after open succeeds, so a regular file
                    // that cannot be opened is not staged (commit backup would
                    // drop the OS error). Special nodes stay empty and are not
                    // opened (#1163 / #1894 / #2087).
                    let text_snapshot = if crate::ops::file::is_regular_file_for_backup(&file_path)
                    {
                        if let Some(content) = crate::files::read_text_file(&file_path) {
                            Some(content)
                        } else {
                            match std::fs::File::open(&file_path) {
                                Ok(file) => {
                                    drop(file);
                                    None
                                }
                                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                                    return Err(std::io::Error::new(
                                        std::io::ErrorKind::NotFound,
                                        format!("file not found: {path}"),
                                    )
                                    .into());
                                }
                                Err(e) => {
                                    return Err(crate::exit::InvalidInputError {
                                        msg: format!("failed to read {path}: {e}"),
                                    }
                                    .into());
                                }
                            }
                        }
                    } else {
                        None
                    };
                    tx.existed_before.insert(file_path.clone());
                    if let Some(content) = text_snapshot {
                        tx.pending
                            .insert(file_path.clone(), (content.clone(), content));
                    } else {
                        tx.pending
                            .insert(file_path.clone(), (String::new(), String::new()));
                        tx.soft_non_text.insert(file_path.clone());
                    }
                    false
                }
            };

            if created_in_tx {
                tx.pending.remove(&pending_key);
                tx.deletions.remove(&pending_key);
            } else {
                tx.write_file(&file_path, String::new());
                let stored = super::same_file_pending_key(tx.pending, &file_path);
                tx.deletions.insert(stored);
            }
            // Deleting a rename dest must drop the full chain back to the
            // root and keep the root as a deletion so commit does not
            // fs::rename an intermediate into existence (#2500).
            drop_rename_chain_ending_at(tx.renames, &file_path);
        }

        Operation::FileRename { from, to, force } => {
            crate::ops::file::ensure_not_windows_ads_path(std::path::Path::new(from), from)?;
            crate::ops::file::ensure_not_windows_illegal_dest(std::path::Path::new(from), from)?;
            crate::ops::file::ensure_not_windows_ads_path(std::path::Path::new(to), to)?;
            crate::ops::file::ensure_not_windows_illegal_dest(std::path::Path::new(to), to)?;
            let src_path = crate::containment::path_for_io_entry(&tx.cwd.join(from))?;
            let dst_path = crate::containment::path_for_io_entry(&tx.cwd.join(to))?;

            let src_deleted_key = super::same_file_pending_key(tx.pending, &src_path);
            if tx.deletions.contains(&src_path) || tx.deletions.contains(&src_deleted_key) {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    format!("source file was deleted earlier in this transaction: {from}"),
                )
                .into());
            }
            // Special nodes (symlinks, FIFO, …) are renameable; only real
            // directories are refused. One classify per path (#2087 / #2091).
            // Keep "source"/"destination" wording (not generic "target") for
            // agent/CLI error matching.
            use crate::ops::file::{PathEntryKind, classify_path_entry};
            let src_kind = classify_path_entry(&src_path);
            let dst_kind = classify_path_entry(&dst_path);
            if src_kind == PathEntryKind::RealDirectory {
                if crate::ops::file::dest_is_inside_src(&src_path, &dst_path) {
                    return Err(crate::exit::InvalidInputError {
                        msg: format!("cannot rename directory into itself: {from} -> {to}"),
                    }
                    .into());
                }
                if dst_kind.exists() {
                    return Err(crate::exit::AlreadyExistsError {
                        msg: format!(
                            "destination already exists: {to} (directory rename does not overwrite)"
                        ),
                    }
                    .into());
                }
                crate::ops::file::ensure_parent_components_are_directories(&dst_path)?;
                tx.renames.push((src_path.clone(), dst_path.clone()));
                return Ok(0);
            }
            if dst_kind == PathEntryKind::RealDirectory {
                return Err(crate::exit::InvalidInputError {
                    msg: format!("destination is not a file: {to}"),
                }
                .into());
            }
            // Dest symlink / non-regular: refuse before force overwrite or
            // EXDEV copy so we never follow the dest and clobber its target.
            crate::ops::file::refuse_non_regular_destination(&dst_path, to)?;
            crate::ops::file::ensure_parent_components_are_directories(&dst_path)?;

            // If source and destination resolve to the same file, no-op.
            // Allow case-only renames on case-insensitive filesystems (#1167).
            // Same-parent + case-fold is not enough: on a case-sensitive
            // volume Keep.txt and keep.txt are two files (#2473).
            let case_only = crate::ops::file::is_case_only_rename(&src_path, &dst_path);
            if crate::ops::file::symlink_points_at_dest(&src_path, &dst_path) {
                return Err(crate::exit::InvalidInputError {
                    msg: format!("cannot rename a symlink onto its own target: {from} -> {to}"),
                }
                .into());
            }
            if !case_only
                && (src_path == dst_path
                    || matches!(
                        (
                            crate::containment::safe_canonicalize(&src_path),
                            crate::containment::safe_canonicalize(&dst_path)
                        ),
                        (Ok(ref s), Ok(ref d)) if s == d
                    ))
            {
                return Ok(0);
            }

            // Read source into pending (validates it exists). Soft-load binary /
            // invalid UTF-8 as empty text snapshot (#2031): path rename is
            // recorded in `tx.renames` so commit uses `fs::rename` (bytes stay
            // intact). Hard fail only for missing / not-a-file (above) and
            // unreadable IO that is not a content SoftSkip.
            let content = read_file_content_for_path_op(
                tx.pending,
                tx.existed_before,
                tx.soft_non_text,
                &src_path,
            )?
            .to_string();

            // Check destination does not already exist (unless force or
            // case-only rename on case-insensitive FS).
            if !force && !case_only {
                let dst_key = super::same_file_pending_key(tx.pending, &dst_path);
                let dst_deleted =
                    tx.deletions.contains(&dst_path) || tx.deletions.contains(&dst_key);
                let dst_exists =
                    !dst_deleted && (tx.pending.contains_key(&dst_key) || dst_kind.exists());
                if dst_exists {
                    return Err(crate::exit::AlreadyExistsError {
                        msg: format!("destination already exists: {to} (use force to overwrite)"),
                    }
                    .into());
                }
            }

            // If destination exists on disk, load it into pending first so
            // existed_before is populated and commit uses atomic_write (not
            // atomic_create_new which would fail on existing files). Soft-load
            // non-text / special-node dest the same way as source (#2031 / #2091).
            if (*force || case_only)
                && !super::pending_has(tx.pending, &dst_path)
                && dst_kind.exists()
            {
                let _ = read_file_content_for_path_op(
                    tx.pending,
                    tx.existed_before,
                    tx.soft_non_text,
                    &dst_path,
                )?;
            }

            // Record renames so commit can use fs::rename and preserve hardlinks
            // even when a later op edits the dest (#1739 follow-up:
            // rename-then-replace). Also chain renames where the source is only
            // a prior rename dest in this plan (a->c then c->d; c is not on disk
            // yet during staging). file.create-then-rename stays content-staged
            // (source neither on disk nor a rename dest).
            //
            // Force overwrite (dest already exists) must also record the pair:
            // commit's rename_or_copy replaces the dest entry while keeping the
            // source inode (and its hardlink siblings). Skipping the record falls
            // back to create-dest + delete-src and splits hardlinks (#1746).
            //
            // Case-only renames (readme.md → README.md) must also record the
            // pair. On case-insensitive FS, write-dest + delete-src removes the
            // only inode. CLI bypasses the engine (#1167); plan/MCP must not.
            // Dangling / special sources need the fs::rename record so commit
            // does not materialize empty files.
            let src_on_disk = src_kind.exists();
            let src_is_rename_dest = tx.renames.iter().any(|(_, to)| to == &src_path);
            // Treat a dest deleted earlier in this plan as not on disk so
            // the fs::rename pair is recorded (#2497).
            let dst_deleted_key = super::same_file_pending_key(tx.pending, &dst_path);
            let dst_on_disk = dst_kind.exists()
                && !tx.deletions.contains(&dst_path)
                && !tx.deletions.contains(&dst_deleted_key);
            if case_only {
                if src_on_disk || src_is_rename_dest {
                    tx.renames.push((src_path.clone(), dst_path.clone()));
                }
            } else if (src_on_disk || src_is_rename_dest) && (*force || !dst_on_disk) {
                // Non-force with an on-disk dest is rejected earlier. Force may
                // overwrite; non-force only records when dest is not on disk.
                tx.renames.push((src_path.clone(), dst_path.clone()));
            }

            let src_key = super::same_file_pending_key(tx.pending, &src_path);
            let src_soft =
                tx.soft_non_text.contains(&src_key) || tx.soft_non_text.contains(&src_path);
            // Write content to destination.
            tx.write_file(&dst_path, content);
            if src_soft {
                let dst_key = super::same_file_pending_key(tx.pending, &dst_path);
                tx.soft_non_text.insert(dst_key);
            }

            // Delete source (same logic as file.delete for tx-created files).
            let src_key = super::same_file_pending_key(tx.pending, &src_path);
            let created_in_tx = match tx.pending.get(&src_key) {
                Some((original, _)) => original.is_empty() && !src_kind.exists(),
                None => false,
            };
            if created_in_tx {
                tx.pending.remove(&src_key);
                tx.deletions.remove(&src_key);
            } else {
                tx.write_file(&src_path, String::new());
                tx.deletions.insert(src_key);
            }
        }

        _ => anyhow::bail!("execute_file_op called with non-file operation"),
    }
    Ok(0)
}

/// Drop every rename pair in the chain that ends at `dest`, walking back
/// to the original source. After `a->b`, `b->c`, delete `c` this removes
/// both pairs so commit does not `fs::rename a -> b` (#2500).
fn drop_rename_chain_ending_at(renames: &mut Vec<(PathBuf, PathBuf)>, dest: &Path) {
    let mut current = dest.to_path_buf();
    while let Some(idx) = renames.iter().position(|(_, to)| to == &current) {
        let (from, _) = renames.remove(idx);
        current = from;
    }
}
