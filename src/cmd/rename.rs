//! size-waiver: CLI rename persist and Windows share-lock rollback (policy #1408).
use crate::cli::global::GlobalFlags;
use crate::cmd::output::execute_via_engine;
use crate::cmd::write_dispatch::{WriteMessages, execute_write};
use crate::exit;
use crate::plan::Operation;
use clap::Args;
use serde::Serialize;
use std::fs;

#[derive(Debug, Args)]
#[command(after_help = "\
EXAMPLES:
  patchloom rename old_config.json config.json --apply
  patchloom rename src/utils.rs src/helpers.rs --apply --force")]
pub struct RenameArgs {
    /// Source file path.
    pub from: String,
    /// Destination file path.
    pub to: String,
    /// Overwrite if destination already exists.
    #[arg(long)]
    pub force: bool,
    #[command(flatten)]
    pub write: crate::cli::global::WriteFlags,
}

#[derive(Debug, Serialize)]
struct RenameOutput {
    ok: bool,
    from: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    to: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    diff: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    applied: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    backup_session: Option<String>,
}

pub fn run(mut args: RenameArgs, global: &GlobalFlags) -> anyhow::Result<u8> {
    crate::verbose!(
        "rename: from={}, to={}, force={}",
        args.from,
        args.to,
        args.force
    );
    let cwd = global.resolve_cwd()?;
    // Empty-path + --contain, and rewrite absolute paths so case-only / backup
    // I/O never sees Windows \\?\ UNC forms (#1931 / platform path suite).
    args.from = global.rewrite_user_path_arg_entry(&cwd, &args.from)?;
    args.to = global.rewrite_user_path_arg_entry(&cwd, &args.to)?;
    // Collapse `..` after a directory symlink before classify and fs::rename.
    // The joined spelling is not the directory Windows opens.
    let src = cwd.join(&args.from);
    let dst = cwd.join(&args.to);
    let src = crate::containment::path_for_io_entry(&src)
        .map_err(|err| anyhow::anyhow!("failed to resolve path {}: {err}", args.from))?;
    let dst = crate::containment::path_for_io_entry(&dst)
        .map_err(|err| anyhow::anyhow!("failed to resolve path {}: {err}", args.to))?;

    // Pre-validation: one classify per path (dangling ok; no FIFO open) (#2087 / #2091).
    use crate::ops::file::{PathEntryKind, classify_path_entry};
    let src_kind = classify_path_entry(&src);
    if src_kind == PathEntryKind::Missing {
        let msg = format!("source file not found: {}", args.from);
        global.emit_error_json_kind(Some("not_found"), &msg)?;
        return Ok(crate::exit::FAILURE);
    }
    if let Err(e) = crate::ops::file::ensure_parent_components_are_directories(&dst) {
        global.emit_error_json_kind(Some("invalid_input"), &e.msg)?;
        return Ok(crate::exit::FAILURE);
    }
    let dst_kind = classify_path_entry(&dst);
    if src_kind == PathEntryKind::RealDirectory {
        if crate::ops::file::dest_is_inside_src(&src, &dst) {
            let msg = format!(
                "cannot rename directory into itself: {} -> {}",
                args.from, args.to
            );
            global.emit_error_json_kind(Some("invalid_input"), &msg)?;
            return Ok(crate::exit::FAILURE);
        }
        if dst_kind.exists() {
            let msg = format!(
                "destination already exists: {} (directory rename does not overwrite)",
                args.to
            );
            global.emit_error_json_kind(Some("already_exists"), &msg)?;
            return Ok(crate::exit::FAILURE);
        }
        return run_direct_rename(&args, global, &cwd, &src, &dst, DirectRenameKind::Directory);
    }
    if dst_kind == PathEntryKind::RealDirectory {
        let msg = format!("destination is not a file: {}", args.to);
        global.emit_error_json_kind(Some("invalid_input"), &msg)?;
        return Ok(crate::exit::FAILURE);
    }
    // Dest symlink / FIFO / socket: do not follow (EXDEV copy would
    // overwrite the target). Same invalid_input class as force-create.
    crate::ops::file::refuse_non_regular_destination(&dst, &args.to)?;

    // Same-file no-op check. On case-insensitive filesystems (macOS APFS),
    // canonicalize treats case differences as identical. Allow the rename
    // when only the case differs so users can change filename casing (#1167).
    // Use safe_canonicalize (dunce) so Windows UNC prefixes do not diverge.
    let is_case_only_change = crate::ops::file::is_case_only_rename(&src, &dst);
    if crate::ops::file::symlink_points_at_dest(&src, &dst) {
        let msg = format!(
            "cannot rename a symlink onto its own target: {} -> {}",
            args.from, args.to
        );
        global.emit_error_json_kind(Some("invalid_input"), &msg)?;
        return Ok(exit::FAILURE);
    }
    if !is_case_only_change
        && (src == dst
            || matches!(
                (
                    crate::containment::safe_canonicalize(&src),
                    crate::containment::safe_canonicalize(&dst)
                ),
                (Ok(ref s), Ok(ref d)) if s == d
            ))
    {
        let output = RenameOutput {
            ok: true,
            from: args.from.clone(),
            to: Some(args.to.clone()),
            diff: None,
            applied: Some(false),
            backup_session: None,
        };
        if !global.emit_json(&output)? && !global.quiet {
            let line = format!("source and destination are the same: {}", args.from);
            crate::json_emit::write_stdout_ignore_epipe(line.as_bytes(), true)?;
        }
        return Ok(exit::SUCCESS);
    }

    if !args.force && !is_case_only_change && dst_kind.exists() {
        let msg = format!(
            "destination already exists: {} (use --force to overwrite)",
            args.to
        );
        global.emit_error_json_kind(Some("already_exists"), &msg)?;
        return Ok(crate::exit::FAILURE);
    }

    // Special nodes (symlink / FIFO / socket / device): never open for binary
    // probe (FIFO hang) or text load (symlink target rewrite via atomic_write).
    // Path-only rename via fs::rename or engine empty soft-load (#2091).
    let is_special = !src_kind.is_regular_file();
    if is_special {
        if is_case_only_change {
            return run_direct_rename(&args, global, &cwd, &src, &dst, DirectRenameKind::CaseOnly);
        }
        let policy = crate::write::policy_from_flags(global, None);
        if (global.apply || global.confirm) && policy.is_noop() && !global.respect_editorconfig {
            return run_direct_rename(&args, global, &cwd, &src, &dst, DirectRenameKind::Plain);
        }
        // Preview / --check / write-policy: engine stages empty content +
        // records tx.renames so commit only renames the directory entry.
    } else {
        // Binary files can't go through the tx engine (it reads as UTF-8 text).
        // Use a direct fs::rename (or copy+delete) for binary renames.
        // Only read the first 8 KiB instead of the entire file to avoid
        // unnecessary memory allocation on large binaries.
        let is_binary = {
            let mut file = fs::File::open(&src)?;
            src_probe_is_binary(&mut file)?
        };
        if is_binary {
            return run_direct_rename(&args, global, &cwd, &src, &dst, DirectRenameKind::Binary);
        }
    }

    // Case-only renames on case-insensitive filesystems (e.g. macOS APFS)
    // cannot go through the tx engine because its write-then-delete approach
    // would delete the destination (same inode as source). Use fs::rename
    // directly, which handles case changes atomically (#1167).
    if is_case_only_change {
        return run_direct_rename(&args, global, &cwd, &src, &dst, DirectRenameKind::CaseOnly);
    }

    // Plain text renames with no write-policy transforms: on --apply/--confirm,
    // use fs::rename so multi-hardlinked files keep a shared inode (engine path
    // is create-dst + delete-src, which splits hardlinks). Default preview and
    // --check still use the engine so content-oriented rename diffs remain.
    // Found by fixrealloop dogfood.
    let policy = crate::write::policy_from_flags(global, None);
    if (global.apply || global.confirm) && policy.is_noop() && !global.respect_editorconfig {
        return run_direct_rename(&args, global, &cwd, &src, &dst, DirectRenameKind::Plain);
    }

    let op = Operation::FileRename {
        from: args.from.clone(),
        to: args.to.clone(),
        force: args.force,
    };

    let check_msg = format!("would rename {} -> {}", args.from, args.to);
    let apply_msg = format!("renamed {} -> {}", args.from, args.to);

    execute_via_engine(
        op,
        global,
        |phase, diff, _backup| RenameOutput {
            ok: true,
            from: args.from.clone(),
            to: Some(args.to.clone()),

            diff,
            applied: phase.applied_flag(),
            backup_session: _backup,
        },
        &check_msg,
        &apply_msg,
    )
}

/// Why a rename bypasses the UTF-8 tx engine and uses `fs::rename` directly.
#[derive(Debug, Clone, Copy)]
enum DirectRenameKind {
    /// Non-UTF-8 content; engine cannot stage text.
    Binary,
    /// Case-only name change on a case-insensitive FS (#1167).
    CaseOnly,
    /// UTF-8 text with no write-policy transforms; keeps hardlink inodes.
    Plain,
    /// Directory tree move via `fs::rename` (#2538).
    Directory,
}

impl DirectRenameKind {
    fn label(self) -> &'static str {
        match self {
            DirectRenameKind::Binary => "binary",
            DirectRenameKind::CaseOnly => "case-only",
            DirectRenameKind::Plain => "plain",
            DirectRenameKind::Directory => "directory",
        }
    }
}

/// First 8 KiB NUL probe for regular-file rename preflight.
/// Isolated so tests can wrap the source in [`crate::files::ShortRead`].
fn src_probe_is_binary<R: std::io::Read>(reader: &mut R) -> std::io::Result<bool> {
    let mut buf = Vec::with_capacity(crate::files::BINARY_PROBE_LEN);
    crate::files::read_binary_probe_into(reader, &mut buf)?;
    Ok(crate::files::is_binary(&buf))
}

/// Handle renames that must use direct `fs::rename` (binary content,
/// case-only renames, or plain text with no write-policy transforms).
fn run_direct_rename(
    args: &RenameArgs,
    global: &GlobalFlags,
    cwd: &std::path::Path,
    src: &std::path::Path,
    dst: &std::path::Path,
    kind: DirectRenameKind,
) -> anyhow::Result<u8> {
    // Write policies require reading the file as UTF-8 text, which binary
    // files don't support. Case-only / plain renames do not rewrite content,
    // so policies are also rejected (nothing to normalize). Fail early.
    // Plain is only selected when policy is already a no-op, so this guard is
    // defensive if call sites change.
    if global.trim_trailing_whitespace
        || global.ensure_final_newline
        || global.normalize_eol.is_some()
        || global.collapse_blanks
    {
        let msg = match kind {
            DirectRenameKind::Binary => {
                format!(
                    "cannot apply write policy to binary file: {}",
                    src.display()
                )
            }
            DirectRenameKind::CaseOnly => format!(
                "cannot apply write policy on case-only rename (content is unchanged): {}",
                src.display()
            ),
            DirectRenameKind::Plain => format!(
                "cannot apply write policy on plain rename (content is unchanged): {}",
                src.display()
            ),
            DirectRenameKind::Directory => format!(
                "cannot apply write policy on directory rename (content is unchanged): {}",
                src.display()
            ),
        };
        global.emit_error_json_kind(Some("invalid_input"), &msg)?;
        return Ok(exit::FAILURE);
    }

    let label = kind.label();
    let check_msg = format!("would rename {} -> {} ({label})", args.from, args.to);
    let apply_msg = format!("renamed {} -> {} ({label})", args.from, args.to);
    let post_msg = format!("renamed {} -> {}", args.from, args.to);

    // Synthetic rename diff for JSON/--diff so agents see the path move even
    // when content is byte-identical (matches engine-backed text rename UX).
    // Never open special nodes: `read_to_string` on a FIFO blocks forever
    // (fixrealloop / MPI dogfood after #2091 path-only rename).
    let from_disp = args.from.clone();
    let to_disp = args.to.clone();
    let content_for_diff = if matches!(kind, DirectRenameKind::Binary)
        || !crate::ops::file::is_regular_file_for_backup(src)
    {
        None
    } else {
        fs::read_to_string(src).ok()
    };

    execute_write(
        global,
        cwd,
        |phase, diff, _backup| RenameOutput {
            ok: true,
            from: args.from.clone(),
            to: Some(args.to.clone()),

            diff,
            applied: phase.applied_flag(),
            backup_session: _backup,
        },
        Some(&|_| {
            if let Some(ref body) = content_for_diff {
                // Match engine-backed rename preview: create dest + delete src.
                let create = crate::diff::unified_diff(&to_disp, "", body);
                let delete = crate::diff::unified_diff(&from_disp, body, "");
                let mut diffs = Vec::new();
                if create.has_changes {
                    diffs.push(create);
                }
                if delete.has_changes {
                    diffs.push(delete);
                }
                crate::diff::format_diff_result(&crate::diff::DiffResult { diffs })
            } else {
                String::new()
            }
        }),
        || {
            let mut backup = crate::backup::BackupSession::new(cwd)?;
            if matches!(kind, DirectRenameKind::Directory) {
                backup.save_before_dir_rename(src, dst)?;
            } else {
                backup.save_before_delete(src)?;
                backup.save_before_write(dst)?;
            }
            if let Some(parent) = dst.parent()
                && !parent.as_os_str().is_empty()
                && !parent.exists()
            {
                fs::create_dir_all(parent)?;
            }
            let session = backup.finalize()?;
            if let Err(e) = crate::ops::file::rename_or_copy(src, dst) {
                return Err(crate::api::mutation_err_after_backup(
                    cwd,
                    session.as_deref(),
                    e,
                ));
            }
            Ok(session)
        },
        WriteMessages {
            check: &check_msg,
            apply: &apply_msg,
            post_confirm: Some(&post_msg),
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn rename_moves_file() {
        let dir = TempDir::new().unwrap();
        let src = dir.path().join("old.txt");
        let dst = dir.path().join("new.txt");
        fs::write(&src, "hello\n").unwrap();

        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;

        let args = RenameArgs {
            from: src.to_string_lossy().into_owned(),
            to: dst.to_string_lossy().into_owned(),
            force: false,
            write: Default::default(),
        };

        let code = run(args, &global).unwrap();
        assert_eq!(code, exit::SUCCESS);
        assert!(!src.exists());
        assert!(dst.exists());
        assert_eq!(fs::read_to_string(&dst).unwrap(), "hello\n");
    }

    /// Text rename must use fs::rename so multi-hardlinked inodes stay linked
    /// (engine create-dst + delete-src splits hardlinks). fixrealloop dogfood.
    #[cfg(unix)]
    #[test]
    fn rename_preserves_hardlinks() {
        use std::os::unix::fs::MetadataExt;
        let dir = TempDir::new().unwrap();
        let a = dir.path().join("a.txt");
        let b = dir.path().join("b.txt");
        let c = dir.path().join("c.txt");
        fs::write(&a, "shared\n").unwrap();
        fs::hard_link(&a, &b).unwrap();
        let before_ino = fs::metadata(&a).unwrap().ino();
        assert_eq!(fs::metadata(&a).unwrap().nlink(), 2);

        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;
        let args = RenameArgs {
            from: a.to_string_lossy().into_owned(),
            to: c.to_string_lossy().into_owned(),
            force: false,
            write: Default::default(),
        };
        let code = run(args, &global).unwrap();
        assert_eq!(code, exit::SUCCESS);
        assert!(!a.exists());
        assert!(b.exists());
        assert!(c.exists());
        assert_eq!(fs::read_to_string(&c).unwrap(), "shared\n");
        assert_eq!(fs::read_to_string(&b).unwrap(), "shared\n");
        assert_eq!(
            fs::metadata(&c).unwrap().ino(),
            before_ino,
            "renamed path must keep the multi-linked inode"
        );
        assert_eq!(
            fs::metadata(&b).unwrap().ino(),
            before_ino,
            "sibling hardlink must still share the inode"
        );
        assert!(
            fs::metadata(&c).unwrap().nlink() > 1,
            "nlink must stay > 1 after rename"
        );
    }

    /// `--force` overwrite must also keep multi-hardlinked source inodes
    /// (CLI direct rename uses fs::rename which replaces dest).
    #[cfg(unix)]
    #[test]
    fn rename_force_preserves_hardlinks() {
        use std::os::unix::fs::MetadataExt;
        let dir = TempDir::new().unwrap();
        let a = dir.path().join("a.txt");
        let b = dir.path().join("b.txt");
        let dest = dir.path().join("existing.txt");
        fs::write(&a, "source body\n").unwrap();
        fs::hard_link(&a, &b).unwrap();
        fs::write(&dest, "old dest\n").unwrap();
        let before_ino = fs::metadata(&a).unwrap().ino();
        assert_eq!(fs::metadata(&a).unwrap().nlink(), 2);

        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;
        let args = RenameArgs {
            from: a.to_string_lossy().into_owned(),
            to: dest.to_string_lossy().into_owned(),
            force: true,
            write: Default::default(),
        };
        let code = run(args, &global).unwrap();
        assert_eq!(code, exit::SUCCESS);
        assert!(!a.exists());
        assert_eq!(fs::read_to_string(&dest).unwrap(), "source body\n");
        assert_eq!(
            fs::read_to_string(&b).unwrap(),
            "source body\n",
            "sibling hardlink must still share the moved inode"
        );
        assert_eq!(fs::metadata(&dest).unwrap().ino(), before_ino);
        assert_eq!(fs::metadata(&b).unwrap().ino(), before_ino);
        assert!(
            fs::metadata(&dest).unwrap().nlink() > 1,
            "nlink must stay > 1 after force rename"
        );
    }

    #[test]
    fn rename_fails_if_dst_exists() {
        let dir = TempDir::new().unwrap();
        let src = dir.path().join("old.txt");
        let dst = dir.path().join("new.txt");
        fs::write(&src, "hello\n").unwrap();
        fs::write(&dst, "existing\n").unwrap();

        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;

        let args = RenameArgs {
            from: src.to_string_lossy().into_owned(),
            to: dst.to_string_lossy().into_owned(),
            force: false,
            write: Default::default(),
        };

        let code = run(args, &global).unwrap();
        assert_eq!(code, exit::FAILURE);
    }

    #[cfg(unix)]
    #[test]
    fn rename_refuses_dest_symlink() {
        let dir = TempDir::new().unwrap();
        let src = dir.path().join("src.txt");
        let dest = dir.path().join("app.toml");
        let outside = TempDir::new().unwrap();
        let outside_file = outside.path().join("secret");
        fs::write(&src, "payload\n").unwrap();
        fs::write(&outside_file, "do not overwrite").unwrap();
        std::os::unix::fs::symlink(&outside_file, &dest).unwrap();

        for force in [false, true] {
            let mut global = GlobalFlags::test_with_cwd(dir.path());
            global.apply = true;
            let args = RenameArgs {
                from: src.to_string_lossy().into_owned(),
                to: dest.to_string_lossy().into_owned(),
                force,
                write: Default::default(),
            };
            let err = run(args, &global).unwrap_err();
            assert!(
                crate::exit::is_invalid_input(&err),
                "CLI rename dest symlink force={force} must be invalid_input, got: {err:#}"
            );
            assert_eq!(
                fs::read_to_string(&outside_file).unwrap(),
                "do not overwrite"
            );
            assert!(src.exists(), "source must remain when dest is a symlink");
            assert!(
                dest.symlink_metadata().unwrap().file_type().is_symlink(),
                "dest must remain a symlink"
            );
        }
    }

    #[test]
    fn rename_force_rejects_directory_destination() {
        let dir = TempDir::new().unwrap();
        let src = dir.path().join("old.txt");
        let dst = dir.path().join("folder");
        fs::write(&src, "hello\n").unwrap();
        fs::create_dir(&dst).unwrap();

        let args = RenameArgs {
            from: src.to_string_lossy().into_owned(),
            to: dst.to_string_lossy().into_owned(),
            force: true,
            write: Default::default(),
        };

        let code = run(args, &GlobalFlags::test_with_cwd(dir.path())).unwrap();
        assert_eq!(code, exit::FAILURE);
    }

    #[test]
    fn rename_force_overwrites_dst() {
        let dir = TempDir::new().unwrap();
        let src = dir.path().join("old.txt");
        let dst = dir.path().join("new.txt");
        fs::write(&src, "new content\n").unwrap();
        fs::write(&dst, "old content\n").unwrap();

        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;

        let args = RenameArgs {
            from: src.to_string_lossy().into_owned(),
            to: dst.to_string_lossy().into_owned(),
            force: true,
            write: Default::default(),
        };

        let code = run(args, &global).unwrap();
        assert_eq!(code, exit::SUCCESS);
        assert!(!src.exists());
        assert_eq!(fs::read_to_string(&dst).unwrap(), "new content\n");
    }

    #[test]
    fn rename_check_reports_changes() {
        let dir = TempDir::new().unwrap();
        let src = dir.path().join("old.txt");
        let dst = dir.path().join("new.txt");
        fs::write(&src, "hello\n").unwrap();

        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.check = true;

        let args = RenameArgs {
            from: src.to_string_lossy().into_owned(),
            to: dst.to_string_lossy().into_owned(),
            force: false,
            write: Default::default(),
        };

        let code = run(args, &global).unwrap();
        assert_eq!(code, exit::CHANGES_DETECTED);
        // Source should still exist in --check mode.
        assert!(src.exists());
        assert_eq!(
            fs::read_to_string(&src).unwrap(),
            "hello\n",
            "--check must not modify source content"
        );
        // Destination must NOT be created in --check mode.
        assert!(!dst.exists(), "--check must not create destination file");
    }

    #[test]
    fn rename_fails_if_src_missing() {
        let dir = TempDir::new().unwrap();
        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;

        let args = RenameArgs {
            from: dir.path().join("nope.txt").to_string_lossy().into_owned(),
            to: dir.path().join("dst.txt").to_string_lossy().into_owned(),
            force: false,
            write: Default::default(),
        };

        let code = run(args, &global).unwrap();
        assert_eq!(code, exit::FAILURE);
    }

    #[test]
    fn rename_same_path_is_noop() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("same.txt");
        fs::write(&file, "hello\n").unwrap();

        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;

        let args = RenameArgs {
            from: file.to_string_lossy().into_owned(),
            to: file.to_string_lossy().into_owned(),
            force: true,
            write: Default::default(),
        };

        let code = run(args, &global).unwrap();
        assert_eq!(code, exit::SUCCESS);
        assert!(file.exists(), "file should still exist");
        assert_eq!(fs::read_to_string(&file).unwrap(), "hello\n");
    }

    #[test]
    fn rename_same_file_via_different_path_is_noop() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("same.txt");
        fs::write(&file, "hello\n").unwrap();

        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;

        // Use "./same.txt" as destination - different string, same file.
        let args = RenameArgs {
            from: file.to_string_lossy().into_owned(),
            to: dir.path().join("./same.txt").to_string_lossy().into_owned(),
            force: true,
            write: Default::default(),
        };

        let code = run(args, &global).unwrap();
        assert_eq!(code, exit::SUCCESS);
        assert!(file.exists(), "file must not be deleted");
        assert_eq!(fs::read_to_string(&file).unwrap(), "hello\n");
    }

    #[test]
    fn src_probe_short_reads_still_see_nul_in_probe_window() {
        let mut data = vec![b'a'; 10_000];
        data[6000] = 0;
        let mut reader = crate::files::ShortRead {
            inner: std::io::Cursor::new(data),
            max_chunk: 100,
        };
        assert!(
            src_probe_is_binary(&mut reader).unwrap(),
            "NUL at offset 6000 must stay binary under 100-byte reads"
        );
    }

    #[test]
    fn rename_binary_file() {
        let dir = TempDir::new().unwrap();
        let src = dir.path().join("image.bin");
        let dst = dir.path().join("moved.bin");
        // Write non-UTF-8 content.
        fs::write(&src, b"\x00\x01\x02\xff\xfe").unwrap();

        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;

        let args = RenameArgs {
            from: src.to_string_lossy().into_owned(),
            to: dst.to_string_lossy().into_owned(),
            force: false,
            write: Default::default(),
        };

        let code = run(args, &global).unwrap();
        assert_eq!(code, exit::SUCCESS);
        assert!(!src.exists());
        assert_eq!(fs::read(&dst).unwrap(), b"\x00\x01\x02\xff\xfe");
    }

    /// FIFO rename must not open the pipe for a text probe (hangs forever).
    #[cfg(unix)]
    #[test]
    fn rename_fifo_apply_path_only_no_hang() {
        use std::process::Command as StdCommand;
        use std::time::{Duration, Instant};

        let dir = TempDir::new().unwrap();
        let src = dir.path().join("pipe.fifo");
        let dst = dir.path().join("moved.fifo");
        let status = StdCommand::new("mkfifo")
            .arg(&src)
            .status()
            .expect("mkfifo available on unix CI");
        assert!(status.success(), "mkfifo must create {src:?}");

        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;
        let args = RenameArgs {
            from: "pipe.fifo".into(),
            to: "moved.fifo".into(),
            force: false,
            write: Default::default(),
        };

        let start = Instant::now();
        let code = run(args, &global).expect("FIFO rename must not hang or error");
        assert!(
            start.elapsed() < Duration::from_secs(2),
            "FIFO rename took {:?}; likely opened the pipe",
            start.elapsed()
        );
        assert_eq!(code, exit::SUCCESS);
        assert!(!src.exists(), "source FIFO unlinked");
        assert!(dst.exists(), "dest FIFO path exists");
        #[cfg(unix)]
        {
            use std::os::unix::fs::FileTypeExt;
            let ft = fs::symlink_metadata(&dst).unwrap().file_type();
            assert!(ft.is_fifo(), "dest must remain a FIFO, not a regular file");
        }
    }

    #[test]
    fn rename_with_contain_rejects_parent_escape_on_to() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("inside.txt"), "keep\n").unwrap();

        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;
        global.contain = true;

        let args = RenameArgs {
            from: "inside.txt".into(),
            to: "../escape-renamed.txt".into(),
            force: false,
            write: Default::default(),
        };

        let err = run(args, &global).unwrap_err();
        let msg = err.to_string();
        assert!(
            msg.contains("escapes") || msg.contains("rejected"),
            "expected containment error, got: {msg}"
        );
        assert!(
            dir.path().join("inside.txt").exists(),
            "source must remain when containment rejects destination"
        );
        assert!(!dir.path().join("../escape-renamed.txt").exists());
    }

    #[test]
    fn rename_with_contain_rejects_parent_escape_on_from() {
        let dir = TempDir::new().unwrap();
        let outside = dir.path().parent().unwrap().join(format!(
            "patchloom-rename-from-escape-{}.txt",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis()
        ));
        fs::write(&outside, "outside\n").unwrap();

        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;
        global.contain = true;

        let args = RenameArgs {
            from: format!("../{}", outside.file_name().unwrap().to_string_lossy()),
            to: "pulled-in.txt".into(),
            force: false,
            write: Default::default(),
        };

        let err = run(args, &global).unwrap_err();
        let msg = err.to_string();
        assert!(
            msg.contains("escapes") || msg.contains("rejected"),
            "expected containment error, got: {msg}"
        );
        assert!(outside.exists(), "outside source must not be moved");
        assert!(!dir.path().join("pulled-in.txt").exists());
        let _ = fs::remove_file(&outside);
    }

    #[test]
    fn rename_binary_with_contain_rejects_parent_escape() {
        // Binary rename uses write_dispatch (not the tx engine). Containment
        // must still apply (#1409).
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("image.bin"), b"\x00\x01\x02\xff\xfe").unwrap();

        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;
        global.contain = true;

        let args = RenameArgs {
            from: "image.bin".into(),
            to: "../escaped.bin".into(),
            force: false,
            write: Default::default(),
        };

        let err = run(args, &global).unwrap_err();
        let msg = err.to_string();
        assert!(
            msg.contains("escapes") || msg.contains("rejected"),
            "expected containment error on binary rename escape, got: {msg}"
        );
        assert!(dir.path().join("image.bin").exists());
        assert!(!dir.path().join("../escaped.bin").exists());
    }

    #[test]
    fn rename_with_contain_allows_in_workspace_relative_path() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("old.txt"), "hello\n").unwrap();

        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;
        global.contain = true;

        let args = RenameArgs {
            from: "old.txt".into(),
            to: "new.txt".into(),
            force: false,
            write: Default::default(),
        };

        let code = run(args, &global).unwrap();
        assert_eq!(code, exit::SUCCESS);
        assert!(!dir.path().join("old.txt").exists());
        assert_eq!(
            fs::read_to_string(dir.path().join("new.txt")).unwrap(),
            "hello\n"
        );
    }

    #[test]
    fn rename_without_contain_allows_parent_escape() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("inside.txt"), "move me\n").unwrap();
        let name = format!(
            "patchloom-rename-escape-{}.txt",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis()
        );

        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;
        // contain defaults to false

        let args = RenameArgs {
            from: "inside.txt".into(),
            to: format!("../{name}"),
            force: false,
            write: Default::default(),
        };

        let code = run(args, &global).unwrap();
        assert_eq!(code, exit::SUCCESS);
        let outside = dir.path().parent().unwrap().join(&name);
        assert_eq!(fs::read_to_string(&outside).unwrap(), "move me\n");
        let _ = fs::remove_file(&outside);
    }

    #[test]
    fn rename_creates_parent_dirs() {
        let dir = TempDir::new().unwrap();
        let src = dir.path().join("old.txt");
        let dst = dir.path().join("sub").join("dir").join("new.txt");
        fs::write(&src, "hello\n").unwrap();

        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;

        let args = RenameArgs {
            from: src.to_string_lossy().into_owned(),
            to: dst.to_string_lossy().into_owned(),
            force: false,
            write: Default::default(),
        };

        let code = run(args, &global).unwrap();
        assert_eq!(code, exit::SUCCESS);
        assert!(!src.exists());
        assert_eq!(fs::read_to_string(&dst).unwrap(), "hello\n");
    }

    #[test]
    fn rename_moves_directory() {
        let dir = TempDir::new().unwrap();
        let src = dir.path().join("folder");
        let dst = dir.path().join("moved");
        fs::create_dir(&src).unwrap();
        fs::write(src.join("a.txt"), "hi\n").unwrap();

        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;
        let args = RenameArgs {
            from: src.to_string_lossy().into_owned(),
            to: dst.to_string_lossy().into_owned(),
            force: false,
            write: Default::default(),
        };
        let code = run(args, &global).unwrap();
        assert_eq!(code, exit::SUCCESS);
        assert!(!src.exists());
        assert_eq!(fs::read_to_string(dst.join("a.txt")).unwrap(), "hi\n");
    }

    /// Directory rename must move the directory the guard would resolve,
    /// not the lexical `..` path Windows opens.
    #[test]
    fn rename_directory_dotdot_through_dir_symlink_moves_resolved_dir() {
        let sandbox = TempDir::new().unwrap();
        let mut proj = sandbox.path().to_path_buf();
        for name in ["d1", "d2", "d3", "d4", "d5", "d6"] {
            proj.push(name);
        }
        proj.push("proj");
        let nested = proj.join("a").join("b").join("c").join("d").join("e");
        fs::create_dir_all(&nested).unwrap();
        let inside = proj.join("KeepDir");
        fs::create_dir(&inside).unwrap();
        fs::write(inside.join("f.txt"), "keep\n").unwrap();
        let link = proj.join("sub");
        #[cfg(unix)]
        let linked = std::os::unix::fs::symlink(&nested, &link).is_ok();
        #[cfg(windows)]
        let linked = std::os::windows::fs::symlink_dir(&nested, &link).is_ok();
        #[cfg(not(any(unix, windows)))]
        let linked = false;
        if !linked {
            return;
        }
        let mut rel = std::path::PathBuf::from("sub");
        for _ in 0..5 {
            rel.push("..");
        }
        rel.push("KeepDir");
        let lexical = {
            let mut out = std::path::PathBuf::new();
            for component in proj.join(&rel).components() {
                match component {
                    std::path::Component::ParentDir => {
                        out.pop();
                    }
                    std::path::Component::CurDir => {}
                    other => out.push(other),
                }
            }
            out
        };
        assert!(
            lexical.starts_with(sandbox.path()) && !lexical.starts_with(&proj),
            "fixture must leave the project and stay in the sandbox: {}",
            lexical.display()
        );
        if let Some(parent) = lexical.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::create_dir(&lexical).unwrap();
        fs::write(lexical.join("f.txt"), "decoy\n").unwrap();

        let mut global = GlobalFlags::test_with_cwd(&proj);
        global.apply = true;
        let args = RenameArgs {
            from: rel.to_string_lossy().replace('\\', "/"),
            to: "MovedDir".to_string(),
            force: false,
            write: Default::default(),
        };
        let code = run(args, &global).unwrap();
        assert_eq!(code, exit::SUCCESS, "resolved directory must be renamed");
        assert!(!inside.exists(), "resolved directory must be moved");
        assert_eq!(
            fs::read_to_string(proj.join("MovedDir").join("f.txt")).unwrap(),
            "keep\n"
        );
        assert_eq!(
            fs::read_to_string(lexical.join("f.txt")).unwrap(),
            "decoy\n"
        );
    }

    #[test]
    fn rename_directory_refuses_existing_dest() {
        let dir = TempDir::new().unwrap();
        let src = dir.path().join("folder");
        let dst = dir.path().join("moved");
        fs::create_dir(&src).unwrap();
        fs::create_dir(&dst).unwrap();
        let args = RenameArgs {
            from: src.to_string_lossy().into_owned(),
            to: dst.to_string_lossy().into_owned(),
            force: false,
            write: Default::default(),
        };
        let code = run(args, &GlobalFlags::test_with_cwd(dir.path())).unwrap();
        assert_eq!(code, exit::FAILURE);
        assert!(src.exists());
    }

    #[test]
    fn rename_directory_refuses_dest_inside_src() {
        let dir = TempDir::new().unwrap();
        let src = dir.path().join("folder");
        fs::create_dir(&src).unwrap();
        let args = RenameArgs {
            from: src.to_string_lossy().into_owned(),
            to: src.join("nested").to_string_lossy().into_owned(),
            force: false,
            write: Default::default(),
        };
        let code = run(args, &GlobalFlags::test_with_cwd(dir.path())).unwrap();
        assert_eq!(code, exit::FAILURE);
        assert!(src.exists());
    }

    #[test]
    fn rename_creates_backup_before_mutation() {
        // R4 fix: backup.finalize() must be called before rename_or_copy()
        // so the backup is committed even if the rename itself fails.
        // We verify this by checking that a backup session is created
        // after a successful rename.
        let dir = TempDir::new().unwrap();
        let src = dir.path().join("original.txt");
        let dst = dir.path().join("moved.txt");
        fs::write(&src, "backup me\n").unwrap();

        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;

        let args = RenameArgs {
            from: src.to_string_lossy().into_owned(),
            to: dst.to_string_lossy().into_owned(),
            force: false,
            write: Default::default(),
        };

        let code = run(args, &global).unwrap();
        assert_eq!(code, exit::SUCCESS);
        assert!(!src.exists(), "source should be gone after rename");
        assert_eq!(fs::read_to_string(&dst).unwrap(), "backup me\n");

        // Verify backup session was created (finalize() was called).
        let backup_dir = dir.path().join(".patchloom/backups");
        assert!(
            backup_dir.exists(),
            "backup directory should exist after rename --apply"
        );
        let sessions: Vec<_> = fs::read_dir(&backup_dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.path().is_dir())
            .collect();
        assert!(
            !sessions.is_empty(),
            "at least one backup session should be created"
        );
    }

    #[cfg(windows)]
    #[test]
    fn rename_share_lock_after_backup_is_rollback_kind() {
        let dir = TempDir::new().unwrap();
        let src = dir.path().join("src.txt");
        let dst = dir.path().join("dst.txt");
        fs::write(&src, "x\n").unwrap();
        // Rust's default share includes FILE_SHARE_DELETE, which still
        // allows rename. Deny delete-share so persist hits ERROR_SHARING_VIOLATION
        // (same class as Python open() / an editor lock).
        use std::os::windows::fs::OpenOptionsExt;
        let _hold = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .share_mode(3) // FILE_SHARE_READ | FILE_SHARE_WRITE, no DELETE
            .open(&src)
            .unwrap();

        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;
        let args = RenameArgs {
            from: src.to_string_lossy().into_owned(),
            to: dst.to_string_lossy().into_owned(),
            force: false,
            write: Default::default(),
        };
        let err = run(args, &global).expect_err("share lock must fail persist");
        let classified = crate::exit::classify_typed_error(&err)
            .expect("MutationAfterBackupError must classify");
        assert_eq!(classified, ("rollback", exit::ROLLBACK), "{err:#}");
        assert!(src.exists(), "source must stay");
        assert!(!dst.exists(), "dest must not appear");
    }

    #[cfg(unix)]
    #[test]
    fn rename_unreadable_file_propagates_io_error() {
        use std::os::unix::fs::PermissionsExt;
        let dir = TempDir::new().unwrap();
        let src = dir.path().join("unreadable.txt");
        let dst = dir.path().join("dest.txt");
        fs::write(&src, "hello\n").unwrap();
        fs::set_permissions(&src, fs::Permissions::from_mode(0o000)).unwrap();

        // Root (common in Docker) can still read mode-000 files. Skip when
        // permissions do not actually block reading (#1276).
        if fs::read_to_string(&src).is_ok() {
            fs::set_permissions(&src, fs::Permissions::from_mode(0o644)).unwrap();
            return;
        }

        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;
        let args = RenameArgs {
            from: src.to_string_lossy().into_owned(),
            to: dst.to_string_lossy().into_owned(),
            force: false,
            write: Default::default(),
        };
        // Should propagate the I/O error, not misclassify as binary
        let result = run(args, &global);
        assert!(result.is_err(), "expected error, got Ok: {result:?}");
        let err_msg = result.unwrap_err().to_string();
        assert!(
            !err_msg.contains("binary"),
            "should not misclassify permission error as binary: {err_msg}"
        );
        // Cleanup: restore permissions so TempDir can clean up
        fs::set_permissions(&src, fs::Permissions::from_mode(0o644)).unwrap();
    }
}
