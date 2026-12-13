use crate::cli::global::GlobalFlags;
use crate::cmd::output::execute_via_engine_no_preview_diffs;
use crate::plan::Operation;
use clap::Args;
use serde::Serialize;

#[derive(Debug, Args)]
#[command(after_help = "\
EXAMPLES:
  patchloom delete old_config.json --apply
  patchloom delete temp.log --check")]
pub struct DeleteArgs {
    /// Path of the file to delete.
    pub file: String,
    #[command(flatten)]
    pub write: crate::cli::global::WriteFlags,
}

#[derive(Debug, Serialize)]
struct DeleteOutput {
    ok: bool,
    path: String,
    applied: bool,
    /// Backup session id after a successful apply (#1802).
    #[serde(skip_serializing_if = "Option::is_none")]
    backup_session: Option<String>,
}

pub fn run(mut args: DeleteArgs, global: &GlobalFlags) -> anyhow::Result<u8> {
    crate::verbose!("delete: file={}", args.file);
    let cwd = global.resolve_cwd()?;
    args.file = global.rewrite_user_path_arg_entry(&cwd, &args.file)?;
    // Collapse `..` after a directory symlink before the exists check.
    // The joined spelling is not the file Windows opens.
    let path = cwd.join(&args.file);
    let path = crate::containment::path_for_io_entry(&path)
        .map_err(|err| anyhow::anyhow!("failed to resolve path {}: {err}", args.file))?;

    // One classify: dangling ok; real directories refuse; no follow (#2087).
    use crate::ops::file::{PathEntryKind, classify_path_entry};
    match classify_path_entry(&path) {
        PathEntryKind::Missing => {
            let msg = format!("file not found: {}", args.file);
            global.emit_error_json_kind(Some("not_found"), &msg)?;
            return Ok(crate::exit::FAILURE);
        }
        PathEntryKind::RealDirectory => {
            let msg = format!("target is not a file: {}", args.file);
            global.emit_error_json_kind(Some("invalid_input"), &msg)?;
            return Ok(crate::exit::FAILURE);
        }
        PathEntryKind::RegularFile | PathEntryKind::Special => {}
    }

    let op = Operation::FileDelete {
        path: args.file.clone(),
        if_exists: false,
    };

    let check_msg = format!("would delete {}", args.file);
    let apply_msg = format!("deleted {}", args.file);

    execute_via_engine_no_preview_diffs(
        op,
        global,
        |phase, _diff, backup| DeleteOutput {
            ok: true,
            path: args.file.clone(),
            applied: phase.applied_flag().unwrap_or(false),
            backup_session: backup,
        },
        &check_msg,
        &apply_msg,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exit;
    use tempfile::TempDir;

    fn make_args(path: &str) -> DeleteArgs {
        DeleteArgs {
            file: path.to_string(),
            write: crate::cli::global::WriteFlags::default(),
        }
    }

    #[test]
    fn dry_run_does_not_remove_file() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("target.txt");
        std::fs::write(&file, "content").unwrap();

        let code = run(make_args(&file.to_string_lossy()), &GlobalFlags::default()).unwrap();
        assert_eq!(code, exit::CHANGES_DETECTED);
        assert!(file.exists(), "dry-run should not delete the file");
    }

    #[test]
    fn apply_removes_file() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("target.txt");
        std::fs::write(&file, "content").unwrap();

        let global = GlobalFlags::test_apply();
        let code = run(make_args(&file.to_string_lossy()), &global).unwrap();
        assert_eq!(code, exit::SUCCESS);
        assert!(!file.exists(), "--apply should delete the file");
    }

    /// `sub/../../..` after a directory symlink is the resolved file.
    /// Windows classifies the lexical spelling, which is not that file.
    #[test]
    fn delete_dotdot_through_dir_symlink_removes_resolved_file() {
        let sandbox = TempDir::new().unwrap();
        let mut proj = sandbox.path().to_path_buf();
        for name in ["d1", "d2", "d3", "d4", "d5", "d6"] {
            proj.push(name);
        }
        proj.push("proj");
        let nested = proj.join("a").join("b").join("c").join("d").join("e");
        std::fs::create_dir_all(&nested).unwrap();
        let inside = proj.join("inside.txt");
        std::fs::write(&inside, "payload").unwrap();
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
        rel.push("inside.txt");
        let rel = rel.to_string_lossy().replace('\\', "/");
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
        assert!(lexical.starts_with(sandbox.path()) && !lexical.starts_with(&proj));
        if let Some(parent) = lexical.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(&lexical, "decoy").unwrap();
        let mut global = GlobalFlags::test_apply();
        global.cwd = Some(proj.to_string_lossy().into_owned());
        let code = run(make_args(&rel), &global).unwrap();
        assert_eq!(code, exit::SUCCESS, "resolved file must be deleted");
        assert!(!inside.exists(), "resolved file must be removed");
        assert_eq!(std::fs::read(&lexical).unwrap(), b"decoy");
    }

    #[test]
    fn check_returns_changes_detected() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("target.txt");
        std::fs::write(&file, "content").unwrap();

        let mut global = GlobalFlags::test_default();
        global.check = true;
        let code = run(make_args(&file.to_string_lossy()), &global).unwrap();
        assert_eq!(code, exit::CHANGES_DETECTED);
        assert!(file.exists(), "--check should not delete the file");
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            "content",
            "--check must not modify file content"
        );
    }

    #[test]
    fn directory_target_returns_error() {
        let dir = TempDir::new().unwrap();
        let target = dir.path().join("folder");
        std::fs::create_dir(&target).unwrap();

        let code = run(
            make_args(&target.to_string_lossy()),
            &GlobalFlags::default(),
        )
        .unwrap();
        assert_eq!(code, exit::FAILURE);
    }

    #[test]
    fn apply_creates_backup_session() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("target.txt");
        std::fs::write(&file, "content").unwrap();

        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;
        let code = run(make_args(&file.to_string_lossy()), &global).unwrap();
        assert_eq!(code, exit::SUCCESS);
        assert!(!file.exists());

        // A backup session should exist.
        let backup_dir = dir.path().join(".patchloom/backups");
        assert!(backup_dir.exists(), "backup directory should be created");

        let sessions: Vec<_> = std::fs::read_dir(&backup_dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.path().is_dir())
            .collect();
        assert_eq!(sessions.len(), 1, "exactly one backup session expected");
    }

    #[test]
    fn nonexistent_file_returns_error() {
        // Unix `/tmp/...` is root-relative on Windows and peels
        // `invalid_input` (#2360). Use a unique missing dest under TempDir.
        let dir = tempfile::TempDir::new().unwrap();
        let missing = dir.path().join("nonexistent_patchloom_test_file_xyz.txt");
        let code = run(
            make_args(missing.to_str().unwrap()),
            &GlobalFlags::default(),
        )
        .unwrap();
        assert_eq!(code, exit::FAILURE);
    }
}
