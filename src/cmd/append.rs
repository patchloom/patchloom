use crate::cli::global::GlobalFlags;
use crate::cmd::output::execute_via_engine;
use crate::plan::Operation;
use clap::Args;
use serde::Serialize;

#[derive(Debug, Args)]
#[command(after_help = "\
EXAMPLES:
  patchloom append tests/integration.rs --content 'fn new_test() {}' --apply
  echo 'new content' | patchloom append tests/integration.rs --stdin --apply

NOTES:
  If the file does not already end with a newline, append inserts the file's
  line ending before --content so the new text starts on its own line.")]
pub struct AppendArgs {
    /// Path of the file to append to.
    pub file: String,
    /// Content to append (alternative to --stdin).
    /// If the file does not already end with a newline, the file's line ending
    /// is inserted first.
    #[arg(long)]
    pub content: Option<String>,
    /// Read content from stdin.
    #[arg(long)]
    pub stdin: bool,
    #[command(flatten)]
    pub write: crate::cli::global::WriteFlags,
}

pub fn run(args: AppendArgs, global: &GlobalFlags) -> anyhow::Result<u8> {
    run_content_inject(
        &args.file,
        args.content.as_deref(),
        args.stdin,
        ContentPosition::Append,
        global,
    )
}

// ---------------------------------------------------------------------------
// Shared append/prepend implementation
// ---------------------------------------------------------------------------

pub(crate) enum ContentPosition {
    Append,
    Prepend,
}

#[derive(Debug, Serialize)]
struct ContentInjectOutput {
    ok: bool,
    path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    diff: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    applied: Option<bool>,
    /// Backup session id after a successful apply (#1802).
    #[serde(skip_serializing_if = "Option::is_none")]
    backup_session: Option<String>,
}

pub(crate) fn run_content_inject(
    file: &str,
    content: Option<&str>,
    stdin: bool,
    position: ContentPosition,
    global: &GlobalFlags,
) -> anyhow::Result<u8> {
    let verb = match position {
        ContentPosition::Append => "append",
        ContentPosition::Prepend => "prepend",
    };

    crate::verbose!("{verb}: file={file}");
    if content.is_some() && stdin {
        let msg = "--content and --stdin cannot be combined";
        global.emit_error_json_kind(Some("invalid_input"), msg)?;
        return Ok(crate::exit::FAILURE);
    }

    let inject_content = if let Some(c) = content {
        c.to_string()
    } else if stdin {
        std::io::read_to_string(std::io::stdin())?
    } else {
        let msg = "either --content or --stdin must be provided";
        global.emit_error_json_kind(Some("invalid_input"), msg)?;
        return Ok(crate::exit::FAILURE);
    };

    let cwd = global.resolve_cwd()?;
    // Containment + absolute-path rewrite before existence checks (#1931).
    let file = global.rewrite_user_path_arg(&cwd, file)?;
    let file = file.as_str();
    // Collapse `..` after a directory symlink before the exists check.
    // The joined spelling is not the file Windows opens.
    let path = cwd.join(file);
    let path = crate::containment::path_for_io_entry(&path)
        .map_err(|err| anyhow::anyhow!("failed to resolve path {file}: {err}"))?;
    // Entry presence (not Path::exists follow): dangling symlink is present
    // like create/delete/rename (#2087 dual-path), not not_found.
    use crate::ops::file::{
        PathEntryKind, classify_path_entry, is_followed_content_file, path_entry_exists,
    };
    if !path_entry_exists(&path) {
        let msg = format!("file does not exist: {file}");
        global.emit_error_json_kind(Some("not_found"), &msg)?;
        return Ok(crate::exit::FAILURE);
    }
    match classify_path_entry(&path) {
        PathEntryKind::RegularFile => {}
        PathEntryKind::Missing => {
            let msg = format!("file does not exist: {file}");
            global.emit_error_json_kind(Some("not_found"), &msg)?;
            return Ok(crate::exit::FAILURE);
        }
        PathEntryKind::Special if is_followed_content_file(&path) => {}
        _ => {
            // Dangling/symlink-to-dir/FIFO/dir: content ops need a regular file.
            let msg = format!("target is not a file: {file}");
            global.emit_error_json_kind(Some("invalid_input"), &msg)?;
            return Ok(crate::exit::FAILURE);
        }
    }
    // Fail before the engine so --json gets error_kind and binaries are not
    // rewritten as text (NUL is valid UTF-8).
    if let Err(e) = crate::ops::file::ensure_not_binary_file(&path, file) {
        global.emit_error_json_kind(Some("binary"), &e.msg)?;
        return Ok(crate::exit::FAILURE);
    }

    let op = match position {
        ContentPosition::Append => Operation::FileAppend {
            path: file.to_string(),
            content: inject_content,
        },
        ContentPosition::Prepend => Operation::FilePrepend {
            path: file.to_string(),
            content: inject_content,
        },
    };

    let check_msg = format!("would {verb} to {file}");
    let apply_msg = format!("{verb}ed to {file}");
    let file_owned = file.to_string();

    execute_via_engine(
        op,
        global,
        |phase, diff, _backup| ContentInjectOutput {
            ok: true,
            path: file_owned.clone(),
            diff,
            applied: phase.applied_flag(),
            backup_session: _backup,
        },
        &check_msg,
        &apply_msg,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exit;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn append_adds_content_to_existing_file() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.txt");
        fs::write(&file, "line one\n").unwrap();

        let args = AppendArgs {
            file: file.to_string_lossy().into_owned(),
            content: Some("line two\n".to_string()),
            stdin: false,
            write: Default::default(),
        };
        let global = GlobalFlags::test_apply();

        let code = run(args, &global).unwrap();
        assert_eq!(code, exit::SUCCESS);

        let content = fs::read_to_string(&file).unwrap();
        assert_eq!(content, "line one\nline two\n");
    }

    /// Append must update the file a directory symlink plus `..` resolves to.
    #[test]
    fn append_dotdot_through_dir_symlink_updates_resolved_file() {
        let sandbox = TempDir::new().unwrap();
        let mut proj = sandbox.path().to_path_buf();
        for name in ["d1", "d2", "d3", "d4", "d5", "d6"] {
            proj.push(name);
        }
        proj.push("proj");
        let nested = proj.join("a").join("b").join("c").join("d").join("e");
        fs::create_dir_all(&nested).unwrap();
        let inside = proj.join("inside.txt");
        fs::write(&inside, "payload\n").unwrap();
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
        let mut global = GlobalFlags::test_apply();
        global.cwd = Some(proj.to_string_lossy().into_owned());
        let args = AppendArgs {
            file: rel.to_string_lossy().replace('\\', "/"),
            content: Some("more\n".to_string()),
            stdin: false,
            write: Default::default(),
        };
        let code = run(args, &global).unwrap();
        assert_eq!(code, exit::SUCCESS, "resolved file must be updated");
        assert_eq!(fs::read_to_string(&inside).unwrap(), "payload\nmore\n");
    }

    #[test]
    fn prepend_dotdot_through_dir_symlink_updates_resolved_file() {
        let sandbox = TempDir::new().unwrap();
        let mut proj = sandbox.path().to_path_buf();
        for name in ["d1", "d2", "d3", "d4", "d5", "d6"] {
            proj.push(name);
        }
        proj.push("proj");
        let nested = proj.join("a").join("b").join("c").join("d").join("e");
        fs::create_dir_all(&nested).unwrap();
        let inside = proj.join("inside.txt");
        fs::write(&inside, "payload\n").unwrap();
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
        let mut global = GlobalFlags::test_apply();
        global.cwd = Some(proj.to_string_lossy().into_owned());
        let code = crate::cmd::prepend::run(
            crate::cmd::prepend::PrependArgs {
                file: rel.to_string_lossy().replace('\\', "/"),
                content: Some("more\n".to_string()),
                stdin: false,
                write: Default::default(),
            },
            &global,
        )
        .unwrap();
        assert_eq!(code, exit::SUCCESS, "resolved file must be updated");
        assert_eq!(fs::read_to_string(&inside).unwrap(), "more\npayload\n");
    }

    #[test]
    fn append_help_mentions_separator_newline() {
        use clap::CommandFactory;
        let cmd = crate::cli::Cli::command();
        let append = cmd.find_subcommand("append").expect("append");
        let mut buf = Vec::new();
        append.clone().write_long_help(&mut buf).unwrap();
        let help = String::from_utf8(buf).unwrap();
        assert!(
            help.contains("line ending") && help.contains("newline"),
            "append --help must mention the separator newline (#2199):\n{help}"
        );
    }

    #[test]
    fn append_inserts_newline_if_file_lacks_trailing_newline() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.txt");
        fs::write(&file, "no trailing newline").unwrap();

        let args = AppendArgs {
            file: file.to_string_lossy().into_owned(),
            content: Some("appended\n".to_string()),
            stdin: false,
            write: Default::default(),
        };
        let global = GlobalFlags::test_apply();

        let code = run(args, &global).unwrap();
        assert_eq!(code, exit::SUCCESS);

        let content = fs::read_to_string(&file).unwrap();
        assert_eq!(content, "no trailing newline\nappended\n");
    }

    #[test]
    fn append_fails_if_file_does_not_exist() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("missing.txt");

        let args = AppendArgs {
            file: file.to_string_lossy().into_owned(),
            content: Some("content\n".to_string()),
            stdin: false,
            write: Default::default(),
        };

        let code = run(args, &GlobalFlags::default()).unwrap();
        assert_eq!(code, exit::FAILURE);
    }

    #[test]
    fn append_check_returns_exit_2() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.txt");
        fs::write(&file, "existing\n").unwrap();

        let args = AppendArgs {
            file: file.to_string_lossy().into_owned(),
            content: Some("new\n".to_string()),
            stdin: false,
            write: Default::default(),
        };
        let mut global = GlobalFlags::test_default();
        global.check = true;

        let code = run(args, &global).unwrap();
        assert_eq!(code, exit::CHANGES_DETECTED);

        // File should be unchanged.
        assert_eq!(fs::read_to_string(&file).unwrap(), "existing\n");
    }

    #[test]
    fn append_rejects_content_and_stdin_together() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.txt");
        fs::write(&file, "existing\n").unwrap();

        let args = AppendArgs {
            file: file.to_string_lossy().into_owned(),
            content: Some("inline\n".to_string()),
            stdin: true,
            write: Default::default(),
        };

        let code = run(args, &GlobalFlags::default()).unwrap();
        assert_eq!(code, exit::FAILURE);
    }

    #[test]
    fn append_requires_content_or_stdin() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.txt");
        fs::write(&file, "existing\n").unwrap();

        let args = AppendArgs {
            file: file.to_string_lossy().into_owned(),
            content: None,
            stdin: false,
            write: Default::default(),
        };

        let code = run(args, &GlobalFlags::default()).unwrap();
        assert_eq!(code, exit::FAILURE);
    }

    #[test]
    fn append_rejects_directory_target() {
        let dir = TempDir::new().unwrap();
        let target = dir.path().join("folder");
        fs::create_dir(&target).unwrap();

        let args = AppendArgs {
            file: target.to_string_lossy().into_owned(),
            content: Some("content\n".to_string()),
            stdin: false,
            write: Default::default(),
        };

        let code = run(args, &GlobalFlags::default()).unwrap();
        assert_eq!(code, exit::FAILURE);
    }

    #[cfg(unix)]
    #[test]
    fn append_rejects_dangling_symlink_as_invalid_input() {
        let dir = TempDir::new().unwrap();
        let link = dir.path().join("dangling.txt");
        std::os::unix::fs::symlink(dir.path().join("missing-target"), &link).unwrap();

        let args = AppendArgs {
            file: link.to_string_lossy().into_owned(),
            content: Some("content\n".to_string()),
            stdin: false,
            write: Default::default(),
        };
        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.json = true;

        let code = run(args, &global).unwrap();
        assert_eq!(code, exit::FAILURE);
        // Dangling is present: invalid_input, not not_found (matches create/delete).
        assert!(crate::ops::file::path_entry_exists(&link));
    }

    #[test]
    fn append_rejects_binary_file() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("data.bin");
        fs::write(&file, b"hello\x00world").unwrap();

        let args = AppendArgs {
            file: file.to_string_lossy().into_owned(),
            content: Some("evil\n".into()),
            stdin: false,
            write: Default::default(),
        };
        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;

        let code = run(args, &global).unwrap();
        assert_eq!(code, exit::FAILURE);
        assert_eq!(fs::read(&file).unwrap(), b"hello\x00world");
    }

    #[cfg(unix)]
    #[test]
    fn append_symlink_to_text_apply_writes_target() {
        let dir = TempDir::new().unwrap();
        let real = dir.path().join("real.txt");
        fs::write(&real, "hello\n").unwrap();
        let link = dir.path().join("link.txt");
        std::os::unix::fs::symlink(&real, &link).unwrap();

        let args = AppendArgs {
            file: link.to_string_lossy().into_owned(),
            content: Some("X\n".to_string()),
            stdin: false,
            write: Default::default(),
        };
        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;

        let code = run(args, &global).unwrap();
        assert_eq!(code, exit::SUCCESS);
        let text = fs::read_to_string(&real).unwrap();
        assert!(text.contains("hello"), "target must keep hello: {text}");
        assert!(text.contains('X'), "target must contain X: {text}");
        assert_eq!(text, "hello\nX\n");
        assert!(
            link.symlink_metadata().unwrap().file_type().is_symlink(),
            "link must still be a symlink"
        );
    }

    #[cfg(unix)]
    #[test]
    fn append_symlink_to_text_preview_leaves_target() {
        let dir = TempDir::new().unwrap();
        let real = dir.path().join("real.txt");
        fs::write(&real, "hello\n").unwrap();
        let link = dir.path().join("link.txt");
        std::os::unix::fs::symlink(&real, &link).unwrap();

        let args = AppendArgs {
            file: link.to_string_lossy().into_owned(),
            content: Some("X\n".to_string()),
            stdin: false,
            write: Default::default(),
        };
        let global = GlobalFlags::test_with_cwd(dir.path());

        let code = run(args, &global).unwrap();
        assert_eq!(code, exit::CHANGES_DETECTED);
        assert_eq!(fs::read(&real).unwrap(), b"hello\n");
        assert!(link.symlink_metadata().unwrap().file_type().is_symlink());
    }

    #[cfg(unix)]
    #[test]
    fn append_symlink_to_binary_apply_leaves_target() {
        let dir = TempDir::new().unwrap();
        let real = dir.path().join("real.bin");
        fs::write(&real, b"hello\x00world").unwrap();
        let link = dir.path().join("link.bin");
        std::os::unix::fs::symlink(&real, &link).unwrap();

        let args = AppendArgs {
            file: link.to_string_lossy().into_owned(),
            content: Some("Z\n".to_string()),
            stdin: false,
            write: Default::default(),
        };
        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;

        let code = run(args, &global).unwrap();
        assert_eq!(code, exit::FAILURE);
        assert_eq!(fs::read(&real).unwrap(), b"hello\x00world");
        assert!(link.symlink_metadata().unwrap().file_type().is_symlink());
    }

    #[test]
    fn prepend_rejects_binary_file() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("data.bin");
        fs::write(&file, b"hello\x00world").unwrap();

        let code = run_content_inject(
            &file.to_string_lossy(),
            Some("evil\n"),
            false,
            ContentPosition::Prepend,
            &GlobalFlags {
                apply: true,
                ..GlobalFlags::test_with_cwd(dir.path())
            },
        )
        .unwrap();
        assert_eq!(code, exit::FAILURE);
        assert_eq!(fs::read(&file).unwrap(), b"hello\x00world");
    }
}
