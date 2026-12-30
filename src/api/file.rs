//! File-level operations (create, delete, rename, append, prepend) for the library API.
//!
//! size-waiver: text file ops and the byte Apply door stay one module (policy #1408, #2890).
//!
//! Standard file operations delegate to the tx engine via `execute_as_edit_result`.
//! Byte edits are `ByteFileEdit`: they read and commit bytes, so a NUL or
//! non-UTF-8 file is not an encoding error.

use std::path::Path;

use anyhow::Context;
#[cfg(not(any(feature = "cli", feature = "files")))]
use anyhow::bail;

use crate::containment::PathGuard;
use crate::plan::Operation;

use super::{ApplyMode, EditResult, MatchMode};

/// Absolutize for engine handoff; map IO errors to OperationFailed.
#[cfg(any(feature = "cli", feature = "files"))]
fn abs_path(path: &Path, guard: Option<&PathGuard>) -> anyhow::Result<std::path::PathBuf> {
    super::library_abs_path(path, guard)
}

/// Unified write path for standard file operations.
#[cfg(any(feature = "cli", feature = "files"))]
fn file_write(
    op: Operation,
    path: &Path,
    mode: ApplyMode,
    guard: Option<&PathGuard>,
    action: &'static str,
) -> anyhow::Result<EditResult> {
    let display = path.to_string_lossy();
    super::execute_as_edit_result_with_path(
        op,
        mode,
        super::library_project_root(path, guard),
        guard,
        action,
        None,
        Some(display.as_ref()),
    )
}

#[cfg(not(any(feature = "cli", feature = "files")))]
fn file_write(
    op: Operation,
    path: &Path,
    mode: ApplyMode,
    guard: Option<&PathGuard>,
    action: &'static str,
) -> anyhow::Result<EditResult> {
    // Fallback for no-cli/files builds: delegate to the ops layer directly.
    let display = path.to_string_lossy();
    let abs = match &op {
        Operation::FileDelete { .. } | Operation::FileCreate { .. } => {
            super::library_abs_path_entry(path, guard)?
        }
        _ => super::library_abs_path(path, guard)?,
    };
    let path = abs.as_path();
    match op {
        Operation::FileCreate { content, force, .. } => {
            let path_str = display.as_ref();
            crate::ops::file::reject_whitespace_only_payload(&content, "create")?;
            use crate::ops::file::{PathEntryKind, classify_path_entry, path_entry_exists};
            // Match engine: entry presence (dangling is present) + real dirs refuse.
            match classify_path_entry(path) {
                PathEntryKind::RealDirectory => {
                    return Err(anyhow::Error::new(crate::exit::InvalidInputError {
                        msg: format!("target is not a file: {}", path.display()),
                    }));
                }
                PathEntryKind::Missing | PathEntryKind::RegularFile | PathEntryKind::Special => {}
            }
            crate::ops::file::ensure_parent_components_are_directories(path)?;
            let force = force.unwrap_or(false);
            if !force && path_entry_exists(path) {
                let shown = path.display().to_string();
                return Err(anyhow::Error::new(crate::exit::AlreadyExistsError {
                    msg: crate::ops::file::already_exists_overwrite_message(&shown, path, false),
                }));
            }
            crate::ops::file::refuse_symlink_destination(path, path_str)
                .map_err(anyhow::Error::new)?;
            // Force: soft-load prior (binary/encoding/unreadable → empty) (#1962).
            // Special nodes (dangling) → empty original; regular text strict load.
            let original = match classify_path_entry(path) {
                PathEntryKind::RegularFile => {
                    match crate::files::load_text_strict(path, &path_str) {
                        Ok(s) => s,
                        Err(e) if force && crate::exit::is_load_text_strict_fail(&e) => {
                            String::new()
                        }
                        Err(e) => return Err(e),
                    }
                }
                PathEntryKind::Missing | PathEntryKind::Special | PathEntryKind::RealDirectory => {
                    String::new()
                }
            };
            let policy = crate::write::WritePolicy::default();
            let (applied, backup_session) =
                super::write_if_apply(path, &content, mode, &policy, guard)?;
            {
                let mut __e =
                    super::build_edit_result(&path_str, original, content, applied, action, None);
                __e.backup_session = backup_session;
                Ok(__e)
            }
        }
        Operation::FileDelete { if_exists, .. } => {
            let path_str = display.clone();
            // path_entry_exists includes dangling symlinks (#2087).
            if !crate::ops::file::path_entry_exists(path) {
                if if_exists {
                    return Ok(super::build_edit_result(
                        &path_str,
                        String::new(),
                        String::new(),
                        false,
                        action,
                        None,
                    ));
                }
                return Err(std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    format!("file not found: {}", path.display()),
                )
                .into());
            }
            // Regular files, symlinks (unlink only), FIFO/socket/device ok;
            // real directories refuse (#2087).
            crate::ops::file::ensure_unlinkable_not_directory(path, display.as_ref())?;
            // UTF-8 keeps a text snapshot. Binary and invalid UTF-8 stay
            // empty so path-only unlink still works. Permission and other
            // read errors return here. An empty snapshot that fails in
            // save_before_delete drops the typed kind. Special nodes stay
            // empty and are not opened.
            let original = if crate::ops::file::is_regular_file_for_backup(path) {
                match crate::files::load_text_strict(path, &path_str) {
                    Ok(text) => text,
                    Err(e)
                        if crate::exit::is_binary(&e) || crate::exit::is_invalid_encoding(&e) =>
                    {
                        String::new()
                    }
                    Err(e) => return Err(e),
                }
            } else {
                String::new()
            };
            // Caller spelling was already checked by library_abs_path_entry.
            // Do not re-check the joined abs under Reject (#2405).
            // Preview/Check: report would-delete without unlinking (#2087 DryRun).
            let (applied, backup_session) = if mode == ApplyMode::Apply {
                super::apply_mutation_at(
                    path,
                    mode,
                    None, // already checked with entry semantics
                    super::library_project_root(path, guard),
                    |backup| backup.save_before_delete(path),
                    || {
                        crate::ops::file::unlink_path_entry(path)
                            .with_context(|| format!("failed to delete {}", path.display()))
                    },
                )?
            } else {
                (false, None)
            };
            {
                let mut __e = super::build_edit_result(
                    &path_str,
                    original,
                    String::new(),
                    applied,
                    action,
                    None,
                );
                __e.backup_session = backup_session;
                Ok(__e)
            }
        }
        Operation::FileAppend { ref content, .. } | Operation::FilePrepend { ref content, .. } => {
            let is_append = matches!(op, Operation::FileAppend { .. });
            let content = content.clone();
            let path_str = display.clone();
            // Match CLI/tx: entry presence (dangling symlink is present) and
            // require a followed file for content inject (#2087 dual-path).
            use crate::ops::file::{is_followed_content_file, path_entry_exists};
            if !path_entry_exists(path) {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    format!("file does not exist: {}", path.display()),
                )
                .into());
            }
            // Dangling/symlink-to-dir/FIFO/dir: content ops need a regular file.
            if !is_followed_content_file(path) {
                return Err(anyhow::Error::new(crate::exit::InvalidInputError {
                    msg: format!("target is not a file: {}", path.display()),
                }));
            }
            let original = crate::files::load_text_strict(path, &path_str)?;
            crate::ops::file::reject_whitespace_only_payload(
                &content,
                if is_append { "append" } else { "prepend" },
            )?;
            let combined = if is_append {
                crate::ops::file::append_content(&original, &content)
            } else {
                crate::ops::file::prepend_content(&original, &content)
            };
            let policy = crate::write::WritePolicy::default();
            let (applied, backup_session) =
                super::write_if_apply(path, &combined, mode, &policy, guard)?;
            {
                let mut __e =
                    super::build_edit_result(&path_str, original, combined, applied, action, None);
                __e.backup_session = backup_session;
                Ok(__e)
            }
        }
        _ => bail!("unsupported file operation"),
    }
}

/// Unified cross-file write path (rename).
#[cfg(any(feature = "cli", feature = "files"))]
fn file_write_cross(
    op: Operation,
    src: &Path,
    mode: ApplyMode,
    guard: Option<&PathGuard>,
    action: &'static str,
    dest_path: Option<String>,
) -> anyhow::Result<EditResult> {
    let display = src.to_string_lossy();
    super::execute_as_edit_result_with_path(
        op,
        mode,
        super::library_project_root(src, guard),
        guard,
        action,
        dest_path,
        Some(display.as_ref()),
    )
}

#[cfg(not(any(feature = "cli", feature = "files")))]
fn file_write_cross(
    _op: Operation,
    src: &Path,
    mode: ApplyMode,
    guard: Option<&PathGuard>,
    action: &'static str,
    dest_path: Option<String>,
) -> anyhow::Result<EditResult> {
    // Fallback: rename directly.
    if let Operation::FileRename { to, force, .. } = _op {
        let src_abs = super::library_abs_path_entry(src, guard)?;
        let dst_abs = super::library_abs_path_entry(Path::new(&to), guard)?;
        let src = src_abs.as_path();
        let dst = dst_abs.as_path();
        crate::ops::file::refuse_non_regular_destination(dst, &to)?;
        if !force && crate::ops::file::path_entry_exists(dst) {
            return Err(anyhow::Error::new(crate::exit::AlreadyExistsError {
                msg: format!(
                    "destination already exists: {} (use force to overwrite)",
                    dst.display()
                ),
            }));
        }
        // Soft text load for EditResult body only; binary / unreadable still
        // renames the inode (this no-files fallback path).
        let original = crate::files::try_read_text_file(src).unwrap_or_default();
        let (applied, backup_session) = super::apply_cross_file_mutation(
            src,
            Some(dst),
            mode,
            guard,
            |backup| {
                backup.save_before_write(src)?;
                if crate::ops::file::path_entry_exists(dst) && force {
                    backup.save_before_write(dst)?;
                }
                Ok(())
            },
            || {
                std::fs::rename(src, dst).with_context(|| {
                    format!("failed to rename {} -> {}", src.display(), dst.display())
                })
            },
        )?;
        {
            let mut __e = super::build_edit_result(
                &src.to_string_lossy(),
                original.clone(),
                original,
                applied,
                action,
                dest_path,
            );
            __e.backup_session = backup_session;
            Ok(__e)
        }
    } else {
        bail!("unsupported cross-file operation")
    }
}

/// Create a new file with the given content.
///
/// If `force` is false, fails when the file already exists
/// ([`EditErrorKind::AlreadyExists`]).
///
/// When `force` is true and the path already holds binary, invalid UTF-8, or
/// otherwise unreadable prior content, the create **overwrites** with empty
/// original for backup/diff (no host-side remove+recreate). PathGuard still
/// applies. Apply writes use the normal hardlink-preserving commit path (#1962).
pub fn file_create(
    path: &Path,
    content: &str,
    force: bool,
    mode: ApplyMode,
    guard: Option<&PathGuard>,
) -> anyhow::Result<EditResult> {
    #[cfg(any(feature = "cli", feature = "files"))]
    let abs = super::library_abs_path_entry(path, guard)?;
    #[cfg(any(feature = "cli", feature = "files"))]
    let op_path = super::library_op_path(path, &abs, guard);
    #[cfg(not(any(feature = "cli", feature = "files")))]
    let op_path = path.to_string_lossy().into_owned();
    let op = Operation::FileCreate {
        path: op_path.clone(),
        content: content.into(),
        force: Some(force),
    };
    file_write(op, path, mode, guard, "create")
        .map_err(|err| name_error_with_caller_path(err, &op_path, path))
}

/// Delete a file, symlink, FIFO, socket, or device node under PathGuard (#2087).
///
/// **Directories are refused** (use a host-side recursive delete if needed).
/// **Symlinks** are unlinked without following the target. Regular-file content
/// is backed up for undo; special nodes get an empty backup marker (restore
/// recreates an empty regular file, not the original node type).
///
/// **Guard:** uses entry containment ([`PathGuard::check_path_entry`]): the
/// directory entry must sit under the workspace; the symlink **target** is not
/// used for allow/deny (#2115). So `workspace/link → /etc/passwd` can be
/// deleted with a workspace guard without treating the op as touching
/// `/etc/passwd`.
///
/// DryRun / Preview / Check report would-delete without unlinking.
///
/// Always uses `if_exists: false`. For the plan/batch/MCP soft miss, call
/// [`file_delete_with_options`].
pub fn file_delete(
    path: &Path,
    mode: ApplyMode,
    guard: Option<&PathGuard>,
) -> anyhow::Result<EditResult> {
    file_delete_with_options(path, mode, guard, &FileDeleteOptions::default())
}

/// Options for [`file_delete_with_options`].
///
/// Default matches [`file_delete`]: missing dest is `not_found`.
#[derive(Debug, Clone, Default)]
pub struct FileDeleteOptions {
    /// Soft-skip (no unlink, no error) when the dest is missing. Same
    /// contract as plan `file.delete` `if_exists: true` and batch
    /// `file.delete --if-exists`.
    pub if_exists: bool,
}

/// [`file_delete`] with [`FileDeleteOptions`] (additive; keeps `file_delete`
/// source-compatible).
pub fn file_delete_with_options(
    path: &Path,
    mode: ApplyMode,
    guard: Option<&PathGuard>,
    opts: &FileDeleteOptions,
) -> anyhow::Result<EditResult> {
    #[cfg(any(feature = "cli", feature = "files"))]
    let abs = super::library_abs_path_entry(path, guard)?;
    #[cfg(any(feature = "cli", feature = "files"))]
    let op_path = super::library_op_path(path, &abs, guard);
    #[cfg(not(any(feature = "cli", feature = "files")))]
    let op_path = path.to_string_lossy().into_owned();
    let op = Operation::FileDelete {
        path: op_path.clone(),
        if_exists: opts.if_exists,
    };
    file_write(op, path, mode, guard, "delete")
        .map_err(|err| name_error_with_caller_path(err, &op_path, path))
}

/// Rename (move) a file, real directory, symlink, FIFO, socket, or device node
/// (#2091, #2538).
///
/// Files and real directories can be renamed. Destination exists without
/// `--force` is `already_exists`. Symlinks (including dangling and symlink-to-dir)
/// are moved as directory entries without following the target. Soft-loading
/// symlink text and rewriting would mutate the target via `atomic_write`;
/// special nodes use an empty path-only snapshot so write policies never
/// rewrite the link target. Regular-file content is soft-loaded for
/// preview/diff; binary / invalid UTF-8 still path-rename (#2031).
///
/// **Guard:** both `src` and `dst` use entry containment
/// ([`PathGuard::check_path_entry`]) so a link whose target is outside the
/// workspace can still be renamed when the **entry paths** stay inside
/// (#2115).
pub fn file_rename(
    src: &Path,
    dst: &Path,
    force: bool,
    mode: ApplyMode,
    guard: Option<&PathGuard>,
) -> anyhow::Result<EditResult> {
    #[cfg(any(feature = "cli", feature = "files"))]
    let src_abs = super::library_abs_path_entry(src, guard)?;
    #[cfg(any(feature = "cli", feature = "files"))]
    let dst_abs = super::library_abs_path_entry(dst, guard)?;
    #[cfg(any(feature = "cli", feature = "files"))]
    let from = super::library_op_path(src, &src_abs, guard);
    #[cfg(any(feature = "cli", feature = "files"))]
    let to = super::library_op_path(dst, &dst_abs, guard);
    #[cfg(not(any(feature = "cli", feature = "files")))]
    let from = src.to_string_lossy().into_owned();
    #[cfg(not(any(feature = "cli", feature = "files")))]
    let to = dst.to_string_lossy().into_owned();
    let dest_str = Some(dst.to_string_lossy().into_owned());
    let op = Operation::FileRename {
        from: from.clone(),
        to: to.clone(),
        force,
    };
    file_write_cross(op, src, mode, guard, "rename", dest_str)
        .map_err(|err| rename_error_with_caller_paths(err, &from, src, &to, dst))
}

/// Plan ops store an absolute path when no guard is set so `cwd.join`
/// does not double a nested relative dest (#2385). Refusals echo that
/// op path. Put the caller spelling back (#2720).
pub(crate) fn name_error_with_caller_path(
    err: anyhow::Error,
    engine_path: &str,
    caller: &Path,
) -> anyhow::Error {
    let caller_s = caller.to_string_lossy();
    // Only absolute plan paths are the library expansion. A relative token
    // such as the patch dest `b/foo.rs` is a suffix of `notb/foo.rs`.
    if engine_path.is_empty()
        || engine_path == caller_s.as_ref()
        || !Path::new(engine_path).is_absolute()
    {
        return err;
    }
    let shown = err.to_string();
    let msg = if let Some(rewritten) = replace_whole_path(&shown, engine_path, caller_s.as_ref()) {
        rewritten
    } else if let Some(rewritten) = rewrite_engine_parent(&shown, engine_path, caller) {
        rewritten
    } else {
        return err;
    };
    rewrap_named_path_error(err, msg)
}

/// Replace `from` only when it is a whole path, not a suffix of a longer one.
fn replace_whole_path(shown: &str, from: &str, to: &str) -> Option<String> {
    if from.is_empty() || !shown.contains(from) {
        return None;
    }
    let mut out = String::with_capacity(shown.len());
    let mut rest = shown;
    let mut replaced = false;
    while let Some(idx) = rest.find(from) {
        let end = idx + from.len();
        let before_ok = idx == 0 || !is_path_byte(rest.as_bytes()[idx - 1]);
        let after_ok = end >= rest.len() || !is_path_byte(rest.as_bytes()[end]);
        out.push_str(&rest[..idx]);
        if before_ok && after_ok {
            out.push_str(to);
            replaced = true;
        } else {
            out.push_str(from);
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    if replaced { Some(out) } else { None }
}

fn is_path_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'/' | b'\\' | b'.' | b'_' | b'-')
}

/// `parent path is not a directory` names the absolute parent, not the
/// plan path. Swap that parent for the caller parent.
fn rewrite_engine_parent(shown: &str, engine_path: &str, caller: &Path) -> Option<String> {
    let engine_parent = Path::new(engine_path)
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())?;
    let caller_parent = caller
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())?;
    let engine_parent_s = engine_parent.to_string_lossy();
    let caller_parent_s = caller_parent.to_string_lossy();
    if engine_parent_s.is_empty()
        || engine_parent_s == caller_parent_s
        || !engine_parent.is_absolute()
    {
        return None;
    }
    replace_whole_path(shown, engine_parent_s.as_ref(), caller_parent_s.as_ref())
}

fn rewrap_named_path_error(err: anyhow::Error, msg: String) -> anyhow::Error {
    if crate::exit::is_binary(&err) {
        return crate::exit::BinaryError { msg }.into();
    }
    if crate::exit::is_invalid_encoding(&err) {
        return crate::exit::InvalidEncodingError { msg }.into();
    }
    if crate::exit::is_io_not_found(&err) {
        return std::io::Error::new(std::io::ErrorKind::NotFound, msg).into();
    }
    // Hint errors are a different type. Do not flatten them into InvalidInputError.
    if err.chain().any(|cause| {
        cause
            .downcast_ref::<crate::exit::InvalidInputError>()
            .is_some()
    }) {
        return crate::exit::InvalidInputError { msg }.into();
    }
    if crate::exit::is_already_exists(&err) {
        return crate::exit::AlreadyExistsError { msg }.into();
    }
    err
}

/// Put caller `src` and `dst` back on a rename error. The longer engine
/// path is replaced first so a prefix does not corrupt the other. Equal
/// engine strings are one replacement.
fn rename_error_with_caller_paths(
    err: anyhow::Error,
    from_engine: &str,
    src: &Path,
    to_engine: &str,
    dst: &Path,
) -> anyhow::Error {
    let (first_engine, first_caller, second_engine, second_caller) =
        if to_engine.len() > from_engine.len() {
            (to_engine, dst, from_engine, src)
        } else {
            (from_engine, src, to_engine, dst)
        };
    let err = name_error_with_caller_path(err, first_engine, first_caller);
    if first_engine == second_engine {
        err
    } else {
        name_error_with_caller_path(err, second_engine, second_caller)
    }
}

/// Append content to an existing file.
///
/// The file must exist (use file_create for new files). A trailing newline
/// is ensured between existing content and the appended content when needed.
pub fn file_append(
    path: &Path,
    content: &str,
    mode: ApplyMode,
    guard: Option<&PathGuard>,
) -> anyhow::Result<EditResult> {
    #[cfg(any(feature = "cli", feature = "files"))]
    let abs = abs_path(path, guard)?;
    #[cfg(any(feature = "cli", feature = "files"))]
    let op_path = super::library_op_path(path, &abs, guard);
    #[cfg(not(any(feature = "cli", feature = "files")))]
    let op_path = path.to_string_lossy().into_owned();
    let op = Operation::FileAppend {
        path: op_path.clone(),
        content: content.into(),
    };
    file_write(op, path, mode, guard, "append")
        .map_err(|err| name_error_with_caller_path(err, &op_path, path))
}

/// Prepend content to an existing file.
///
/// The file must exist. Content is inserted at the beginning.
pub fn file_prepend(
    path: &Path,
    content: &str,
    mode: ApplyMode,
    guard: Option<&PathGuard>,
) -> anyhow::Result<EditResult> {
    #[cfg(any(feature = "cli", feature = "files"))]
    let abs = abs_path(path, guard)?;
    #[cfg(any(feature = "cli", feature = "files"))]
    let op_path = super::library_op_path(path, &abs, guard);
    #[cfg(not(any(feature = "cli", feature = "files")))]
    let op_path = path.to_string_lossy().into_owned();
    let op = Operation::FilePrepend {
        path: op_path.clone(),
        content: content.into(),
    };
    file_write(op, path, mode, guard, "prepend")
        .map_err(|err| name_error_with_caller_path(err, &op_path, path))
}

/// Create a file from raw bytes, including a payload that is not UTF-8.
///
/// Same Apply path as [`file_create`]: PathGuard (entry check and follow
/// check), one backup session on [`EditResult::backup_session`], and the
/// hardlink-preserving commit. `force` overwrites a binary or invalid UTF-8
/// file. A symlink destination is refused, including `..` (#2830). A spelling the guard
/// accepts is written at the resolved path, including `..` after a directory
/// symlink. Permission and sharing errors match [`file_append_bytes`].
pub fn file_create_bytes(
    path: &Path,
    content: &[u8],
    force: bool,
    mode: ApplyMode,
    guard: Option<&PathGuard>,
) -> anyhow::Result<EditResult> {
    file_write_bytes(path, ByteFileEdit::Create { content, force }, mode, guard)
}

/// Append raw bytes to an existing file.
///
/// The bytes are added as they are. A non-UTF-8 slice is not an encoding
/// error. The file must exist (#2790). A permission or sharing error is
/// `invalid_input` and includes the OS error. NotFound stays an IO error.
pub fn file_append_bytes(
    path: &Path,
    content: &[u8],
    mode: ApplyMode,
    guard: Option<&PathGuard>,
) -> anyhow::Result<EditResult> {
    file_write_bytes(path, ByteFileEdit::Append { content }, mode, guard)
}

/// Prepend raw bytes to an existing file.
///
/// The bytes are inserted at the start as they are. The file must exist (#2790).
/// A permission or sharing error is `invalid_input` and includes the OS error.
pub fn file_prepend_bytes(
    path: &Path,
    content: &[u8],
    mode: ApplyMode,
    guard: Option<&PathGuard>,
) -> anyhow::Result<EditResult> {
    file_write_bytes(path, ByteFileEdit::Prepend { content }, mode, guard)
}

/// Replace a literal byte span in an existing file.
///
/// The file is not decoded. A NUL or a non-UTF-8 byte is not an encoding
/// error (#2890). Matches are non-overlapping. `unique` refuses more than
/// one match. Zero matches is [`crate::exit::NoMatchError`] and does not
/// write. An identical replacement does not write and does not create a
/// backup. `word_boundary` and `command_position` stay on [`super::replace_text`].
pub fn file_replace_bytes(
    path: &Path,
    from: &[u8],
    to: &[u8],
    unique: bool,
    mode: ApplyMode,
    guard: Option<&PathGuard>,
) -> anyhow::Result<EditResult> {
    file_write_bytes(
        path,
        ByteFileEdit::ReplaceLiteral { from, to, unique },
        mode,
        guard,
    )
}

/// Byte edits that do not decode the file.
///
/// A new variant fails [`file_write_bytes`] until it has an arm, and needs a
/// `byte_file_edit_*_on_nul_restores_and_keeps_hardlink` test.
#[derive(Clone, Copy)]
enum ByteFileEdit<'a> {
    Create {
        content: &'a [u8],
        force: bool,
    },
    Append {
        content: &'a [u8],
    },
    Prepend {
        content: &'a [u8],
    },
    ReplaceLiteral {
        from: &'a [u8],
        to: &'a [u8],
        unique: bool,
    },
}

impl<'a> ByteFileEdit<'a> {
    fn action(self) -> &'static str {
        match self {
            Self::Create { .. } => "create",
            Self::Append { .. } => "append",
            Self::Prepend { .. } => "prepend",
            Self::ReplaceLiteral { .. } => "replace",
        }
    }

    fn glue_payload(self) -> Option<&'a [u8]> {
        match self {
            Self::Create { content, .. } | Self::Append { content } | Self::Prepend { content } => {
                Some(content)
            }
            Self::ReplaceLiteral { .. } => None,
        }
    }
}

fn file_write_bytes(
    path: &Path,
    edit: ByteFileEdit<'_>,
    mode: ApplyMode,
    guard: Option<&PathGuard>,
) -> anyhow::Result<EditResult> {
    if let ByteFileEdit::ReplaceLiteral { from, .. } = edit
        && from.is_empty()
    {
        return Err(anyhow::Error::new(crate::exit::InvalidInputError {
            msg: "empty search pattern".into(),
        }));
    }
    let action = edit.action();
    let is_create = matches!(edit, ByteFileEdit::Create { .. });
    let force = match edit {
        ByteFileEdit::Create { force, .. } => force,
        _ => false,
    };
    if let Some(content) = edit.glue_payload()
        && let Ok(text) = std::str::from_utf8(content)
    {
        crate::ops::file::reject_whitespace_only_payload(text, action)?;
    }
    crate::ops::file::ensure_not_windows_ads_path(path, &path.to_string_lossy())?;
    crate::ops::file::ensure_not_windows_illegal_dest(path, &path.to_string_lossy())?;
    super::ensure_contained_entry(guard, path)?;
    let abs = if is_create {
        super::library_abs_path_entry(path, guard)?
    } else {
        super::library_abs_path(path, guard)?
    };
    let abs = abs.as_path();
    let display = path.to_string_lossy();

    use crate::ops::file::{PathEntryKind, classify_path_entry, path_entry_exists};
    if is_create {
        if classify_path_entry(abs) == PathEntryKind::RealDirectory {
            return Err(anyhow::Error::new(crate::exit::InvalidInputError {
                msg: format!("target is not a file: {display}"),
            }));
        }
        crate::ops::file::ensure_parent_components_are_directories(abs)
            .map_err(anyhow::Error::new)?;
        if !force && path_entry_exists(abs) {
            return Err(anyhow::Error::new(crate::exit::AlreadyExistsError {
                msg: crate::ops::file::already_exists_overwrite_message(&display, abs, false),
            }));
        }
        if force {
            crate::ops::file::refuse_symlink_destination(abs, &display)
                .map_err(anyhow::Error::new)?;
        }
    } else {
        if !path_entry_exists(abs) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("file does not exist: {display}"),
            )
            .into());
        }
        if !crate::ops::file::is_followed_content_file(abs) {
            return Err(anyhow::Error::new(crate::exit::InvalidInputError {
                msg: format!("target is not a file: {display}"),
            }));
        }
        if let Some(content) = edit.glue_payload()
            && content.is_empty()
        {
            let original = crate::files::read_existing_bytes(abs, &display)?;
            return Ok(super::build_edit_result(
                &display,
                String::from_utf8_lossy(&original).into_owned(),
                String::from_utf8_lossy(&original).into_owned(),
                false,
                action,
                None,
            ));
        }
    }

    let original = if is_create {
        if path_entry_exists(abs) && crate::ops::file::is_regular_file_for_backup(abs) {
            crate::files::read_existing_bytes(abs, &display)?
        } else {
            Vec::new()
        }
    } else {
        crate::files::read_existing_bytes(abs, &display)?
    };
    let (new_bytes, match_count) = match edit {
        ByteFileEdit::Create { content, .. } => (content.to_vec(), 0),
        ByteFileEdit::Append { content } => {
            let mut out = Vec::with_capacity(original.len() + content.len());
            out.extend_from_slice(&original);
            out.extend_from_slice(content);
            (out, 0)
        }
        ByteFileEdit::Prepend { content } => {
            let mut out = Vec::with_capacity(original.len() + content.len());
            out.extend_from_slice(content);
            out.extend_from_slice(&original);
            (out, 0)
        }
        ByteFileEdit::ReplaceLiteral { from, to, unique } => {
            splice_literal(&original, from, to, unique)?
        }
    };
    if matches!(edit, ByteFileEdit::ReplaceLiteral { .. }) && new_bytes == original {
        let mut result = super::build_edit_result(
            &display,
            String::from_utf8_lossy(&original).into_owned(),
            String::from_utf8_lossy(&new_bytes).into_owned(),
            false,
            action,
            None,
        );
        result.match_count = match_count;
        result.match_mode = Some(MatchMode::Exact);
        result.changed = false;
        return Ok(result);
    }

    let backup_root = super::library_project_root(path, guard);
    let (applied, backup_session) = super::apply_mutation_at(
        abs,
        mode,
        None,
        backup_root,
        |backup| {
            if is_create {
                record_missing_parents(backup, abs);
            }
            backup.save_before_write(abs)?;
            Ok(())
        },
        || {
            if is_create
                && let Some(parent) = abs.parent()
                && !parent.as_os_str().is_empty()
                && !parent.exists()
            {
                std::fs::create_dir_all(parent).with_context(|| {
                    format!("failed to create parent directory {}", parent.display())
                })?;
            }
            crate::write::atomic_write_bytes(abs, &new_bytes)
        },
    )
    .map_err(|err| name_error_with_caller_path(err, &abs.to_string_lossy(), path))?;

    let mut result = super::build_edit_result(
        &display,
        String::from_utf8_lossy(&original).into_owned(),
        String::from_utf8_lossy(&new_bytes).into_owned(),
        applied,
        action,
        None,
    );
    result.changed = original != new_bytes;
    result.backup_session = backup_session;
    if matches!(edit, ByteFileEdit::ReplaceLiteral { .. }) {
        result.match_count = match_count;
        result.match_mode = Some(MatchMode::Exact);
    }
    Ok(result)
}

fn splice_literal(
    haystack: &[u8],
    from: &[u8],
    to: &[u8],
    unique: bool,
) -> anyhow::Result<(Vec<u8>, usize)> {
    if from.is_empty() {
        return Err(anyhow::Error::new(crate::exit::InvalidInputError {
            msg: "empty search pattern".into(),
        }));
    }
    let count = count_nonoverlapping(haystack, from);
    if count == 0 {
        return Err(anyhow::Error::new(crate::exit::NoMatchError {
            msg: format!("no matches for {}", needle_label(from)),
        }));
    }
    if unique && count > 1 {
        return Err(anyhow::Error::new(crate::exit::AmbiguousError {
            msg: format!(
                "ambiguous match: pattern {} matches {count} times; pass unique: false to file_replace_bytes to replace every match",
                needle_label(from)
            ),
        }));
    }
    let mut out = Vec::with_capacity(haystack.len() + count * to.len().saturating_sub(from.len()));
    let mut index = 0;
    while index < haystack.len() {
        if index + from.len() <= haystack.len() && &haystack[index..index + from.len()] == from {
            out.extend_from_slice(to);
            index += from.len();
        } else {
            out.push(haystack[index]);
            index += 1;
        }
    }
    Ok((out, count))
}

fn count_nonoverlapping(haystack: &[u8], needle: &[u8]) -> usize {
    let mut count = 0;
    let mut index = 0;
    while index + needle.len() <= haystack.len() {
        if &haystack[index..index + needle.len()] == needle {
            count += 1;
            index += needle.len();
        } else {
            index += 1;
        }
    }
    count
}

fn needle_label(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(text) => format!("{:?}", crate::fallback::truncate_str(text, 60)),
        Err(_) => {
            let shown = if bytes.len() > 60 {
                &bytes[..60]
            } else {
                bytes
            };
            format!("{shown:?}")
        }
    }
}

fn record_missing_parents(backup: &mut crate::backup::BackupSession, path: &Path) {
    let mut missing = Vec::new();
    let mut current = path.parent();
    while let Some(dir) = current {
        if dir.as_os_str().is_empty() || dir.exists() {
            break;
        }
        missing.push(dir.to_path_buf());
        current = dir.parent();
    }
    for dir in missing.iter().rev() {
        backup.record_created_dir(dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::ApplyMode;
    use crate::containment::PathGuard;
    use std::fs;

    fn guard_for(dir: &Path) -> PathGuard {
        PathGuard::builder(dir.to_path_buf())
            .allow_temp_directory()
            .build()
            .unwrap()
    }

    fn same_inode(left: &Path, right: &Path) -> bool {
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let left_meta = fs::metadata(left).unwrap();
            let right_meta = fs::metadata(right).unwrap();
            left_meta.nlink() >= 2
                && left_meta.ino() == right_meta.ino()
                && left_meta.dev() == right_meta.dev()
        }
        #[cfg(windows)]
        {
            let links = |path: &Path| {
                std::fs::File::open(path)
                    .and_then(winapi_util::file::information)
                    .map(|info| info.number_of_links())
                    .unwrap_or(1)
            };
            links(left) >= 2
                && links(right) >= 2
                && fs::read(left).unwrap() == fs::read(right).unwrap()
        }
        #[cfg(not(any(unix, windows)))]
        {
            let _ = (left, right);
            true
        }
    }

    #[test]
    fn file_create_bytes_force_nul_restores_and_keeps_hardlink() {
        let dir = tempfile::TempDir::new().unwrap();
        let file = dir.path().join("blob.bin");
        let link = dir.path().join("blob-link.bin");
        let original = b"old\0bytes";
        fs::write(&file, original).unwrap();
        fs::hard_link(&file, &link).unwrap();
        let guard = guard_for(dir.path());
        let result =
            file_create_bytes(&file, b"new\0bytes", true, ApplyMode::Apply, Some(&guard)).unwrap();
        assert!(result.applied, "{result:?}");
        let ts = result.backup_session.expect("backup session");
        assert_eq!(fs::read(&file).unwrap(), b"new\0bytes");
        assert_eq!(fs::read(&link).unwrap(), b"new\0bytes");
        assert!(
            same_inode(&file, &link),
            "hardlink sibling must keep the same inode"
        );
        crate::backup::restore_session(dir.path(), &ts).unwrap();
        assert_eq!(fs::read(&file).unwrap(), original);
        assert_eq!(fs::read(&link).unwrap(), original);
    }

    #[test]
    fn file_create_bytes_writes_invalid_utf8() {
        let dir = tempfile::TempDir::new().unwrap();
        let file = dir.path().join("raw.bin");
        let result = file_create_bytes(&file, b"\xff\xfe", false, ApplyMode::Apply, None).unwrap();
        assert!(result.applied);
        assert!(result.backup_session.is_some());
        assert_eq!(fs::read(&file).unwrap(), b"\xff\xfe");
    }

    #[test]
    fn file_append_bytes_invalid_utf8_appends() {
        let dir = tempfile::TempDir::new().unwrap();
        let file = dir.path().join("note.txt");
        fs::write(&file, b"hello\n").unwrap();
        let guard = guard_for(dir.path());
        let result = file_append_bytes(&file, b"\xff\xfe", ApplyMode::Apply, Some(&guard)).unwrap();
        assert!(result.applied, "{result:?}");
        assert_eq!(fs::read(&file).unwrap(), b"hello\n\xff\xfe");
    }

    #[test]
    fn file_prepend_bytes_invalid_utf8_prepends() {
        let dir = tempfile::TempDir::new().unwrap();
        let file = dir.path().join("note.txt");
        fs::write(&file, b"hello\n").unwrap();
        let result = file_prepend_bytes(&file, b"\xff", ApplyMode::Apply, None).unwrap();
        assert!(result.applied);
        assert_eq!(fs::read(&file).unwrap(), b"\xffhello\n");
    }

    #[test]
    fn file_create_bytes_without_force_is_already_exists() {
        let dir = tempfile::TempDir::new().unwrap();
        let file = dir.path().join("blob.bin");
        fs::write(&file, b"a\0b").unwrap();
        let err = file_create_bytes(&file, b"\xff", false, ApplyMode::Apply, None).unwrap_err();
        assert!(crate::fallback::is_already_exists(&err), "{err}");
        assert_eq!(fs::read(&file).unwrap(), b"a\0b");
    }

    #[test]
    fn file_append_bytes_missing_is_not_found() {
        let dir = tempfile::TempDir::new().unwrap();
        let file = dir.path().join("missing.txt");
        let err = file_append_bytes(&file, b"\xff", ApplyMode::Apply, None).unwrap_err();
        assert!(crate::fallback::is_not_found(&err), "{err}");
    }

    fn try_symlink_file(target: &Path, link: &Path) -> bool {
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(target, link).is_ok()
        }
        #[cfg(windows)]
        {
            std::os::windows::fs::symlink_file(target, link).is_ok()
        }
        #[cfg(not(any(unix, windows)))]
        {
            let _ = (target, link);
            false
        }
    }

    #[test]
    fn file_append_bytes_symlink_inside_writes_target() {
        let dir = tempfile::TempDir::new().unwrap();
        let target = dir.path().join("target.txt");
        fs::write(&target, b"hello\n").unwrap();
        let link = dir.path().join("link.txt");
        if !try_symlink_file(&target, &link) {
            return;
        }
        let guard = guard_for(dir.path());
        let result = file_append_bytes(&link, b"\xff", ApplyMode::Apply, Some(&guard)).unwrap();
        assert!(result.applied, "{result:?}");
        assert_eq!(fs::read(&target).unwrap(), b"hello\n\xff");
        assert!(link.symlink_metadata().unwrap().file_type().is_symlink());
    }

    #[test]
    fn file_append_bytes_symlink_outside_target_is_guard_rejected() {
        let dir = tempfile::TempDir::new().unwrap();
        let outside = dir
            .path()
            .parent()
            .unwrap()
            .join(format!("patchloom-bytes-target-{}", std::process::id()));
        fs::write(&outside, b"secret").unwrap();
        let link = dir.path().join("link.txt");
        if !try_symlink_file(&outside, &link) {
            let _ = fs::remove_file(&outside);
            return;
        }
        let guard = PathGuard::new(
            dir.path().to_path_buf(),
            crate::containment::AbsolutePathPolicy::AllowIfContained,
        )
        .unwrap();
        let err = file_append_bytes(&link, b"\xff", ApplyMode::Apply, Some(&guard)).unwrap_err();
        assert!(crate::fallback::is_guard_rejected(&err), "{err}");
        assert_eq!(fs::read(&outside).unwrap(), b"secret");
        assert!(link.symlink_metadata().unwrap().file_type().is_symlink());
        let _ = fs::remove_file(&outside);
    }

    #[test]
    fn file_create_bytes_outside_guard_is_guard_rejected() {
        let dir = tempfile::TempDir::new().unwrap();
        let outside = dir
            .path()
            .parent()
            .unwrap()
            .join(format!("patchloom-bytes-escape-{}", std::process::id()));
        let guard = PathGuard::new(
            dir.path().to_path_buf(),
            crate::containment::AbsolutePathPolicy::AllowIfContained,
        )
        .unwrap();
        let err = file_create_bytes(&outside, b"\xff", false, ApplyMode::Apply, Some(&guard))
            .unwrap_err();
        assert!(crate::fallback::is_guard_rejected(&err), "{err}");
        assert!(!outside.exists());
    }
}

#[cfg(test)]
#[path = "file_host_tests.rs"]
mod file_host_tests;
