use crate::cli::global::GlobalFlags;
use crate::exit;
use clap::Args;
use serde::Serialize;
#[cfg(test)]
use std::fs;

#[derive(Debug, Args)]
#[command(after_help = "\
EXAMPLES:
  patchloom read src/main.rs
  patchloom read src/main.rs --lines 1-10
  patchloom read src/main.rs src/lib.rs --json")]
pub struct ReadArgs {
    /// Paths to the files to read.
    #[arg(required = true, num_args = 1..)]
    pub files: Vec<String>,
    /// Line range to display (1-based inclusive, e.g. "50:120" or "50-120").
    #[arg(long)]
    pub lines: Option<String>,
}

#[derive(Debug, Serialize)]
struct ReadOutput {
    ok: bool,
    path: String,
    start_line: usize,
    end_line: usize,
    total_lines: usize,
    content: String,
    /// SHA-256 of the whole file, lowercase hex. Unchanged when `lines` slices.
    sha256: String,
}

pub(crate) use crate::ops::read::{LineRange, parse_line_range, select_lines};

/// Per-path read failure with a stable agent `error_kind`.
#[derive(Debug, Clone)]
struct ReadFail {
    kind: &'static str,
    msg: String,
}

impl std::fmt::Display for ReadFail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.msg)
    }
}

#[cfg(test)]
fn read_one_file(path: &str, lines: Option<LineRange>) -> Result<ReadOutput, ReadFail> {
    read_one_file_at(std::path::Path::new(path), path, lines)
}

fn read_one_file_at(
    io: &std::path::Path,
    display: &str,
    lines: Option<LineRange>,
) -> Result<ReadOutput, ReadFail> {
    let p = io;
    let path = display;
    // Classify the directory entry, not Path::exists() follow. Dangling
    // symlinks fail exists() and used to look like not_found; create would
    // then treat the same name as already_exists / invalid_input.
    use crate::ops::file::{PathEntryKind, classify_path_entry};
    match classify_path_entry(p) {
        PathEntryKind::RealDirectory => {
            return Err(ReadFail {
                kind: "invalid_input",
                msg: format!("{path}: target is not a file"),
            });
        }
        PathEntryKind::Special if !p.exists() => {
            return Err(ReadFail {
                kind: "invalid_input",
                msg: format!("{path}: path exists as a symlink or special entry"),
            });
        }
        // RegularFile, live Special (symlink to a file), and Missing:
        // follow-and-read via load_text_strict. Live file symlinks must
        // still read through (atomic_write follow is locked #1230).
        _ => {}
    }
    // Strict text load (#1894 / #1963): binary / invalid_encoding / invalid_input.
    let content = match crate::files::load_text_strict(p, path) {
        Ok(s) => s,
        Err(e) => {
            if crate::exit::is_load_text_strict_fail(&e) {
                return Err(ReadFail {
                    kind: crate::fallback::error_kind_str(&e).unwrap_or("invalid_input"),
                    msg: crate::exit::agent_error_message(&e),
                });
            }
            // Missing path and other IO. Prefer agent_error_message so embedded
            // OS detail is kept once (Display alone drops chains; `{:#}` can
            // double when load_text_strict already embeds the cause).
            let full = crate::exit::agent_error_message(&e);
            let kind = if full.contains("No such file")
                || full.contains("not found")
                || full.contains("failed to read")
            {
                // Prefer not_found when the path is missing.
                if !p.exists() {
                    "not_found"
                } else {
                    "invalid_input"
                }
            } else {
                "not_found"
            };
            return Err(ReadFail {
                kind,
                // Avoid `{path}: failed to read {path}` when the load error
                // already names the display path.
                msg: if full.contains(path) {
                    full
                } else {
                    format!("{path}: {full}")
                },
            });
        }
    };

    // Fast path: no line range requested, skip split/join (#169).
    let sha256 = crate::ops::read::sha256_hex(content.as_bytes());
    if lines.is_none() {
        let total_lines = crate::ops::file::text_lines(&content).count();
        let start_line = if total_lines == 0 { 0 } else { 1 };
        return Ok(ReadOutput {
            ok: true,
            path: path.to_string(),
            start_line,
            end_line: total_lines,
            total_lines,
            content,
            sha256,
        });
    }

    let selected = select_lines(&content, lines.expect("checked is_none above"));
    // Empty selection for an explicit --lines range is not success: agents treat
    // ok:true + empty content as "file is empty", not "range past EOF"
    // (fixrealloop 2026-07-15).
    if selected.start_line == 0 {
        let n = selected.total_lines;
        return Err(ReadFail {
            kind: "no_matches",
            msg: format!(
                "{path}: line range outside file ({n} line{})",
                if n == 1 { "" } else { "s" }
            ),
        });
    }

    Ok(ReadOutput {
        ok: true,
        path: path.to_string(),
        start_line: selected.start_line,
        end_line: selected.end_line,
        total_lines: selected.total_lines,
        content: selected.content,
        sha256,
    })
}

/// Pick a single envelope kind when every path failed (or for partial skipped).
fn classify_read_failures(errors: &[ReadFail]) -> (&'static str, u8) {
    if errors.is_empty() {
        return ("not_found", exit::FAILURE);
    }
    if errors.iter().all(|e| e.kind == "no_matches") {
        return ("no_matches", exit::NO_MATCHES);
    }
    if errors.iter().all(|e| e.kind == "binary") {
        return ("binary", exit::FAILURE);
    }
    if errors.iter().all(|e| e.kind == "invalid_encoding") {
        return ("invalid_encoding", exit::FAILURE);
    }
    if errors.iter().all(|e| e.kind == "invalid_input") {
        return ("invalid_input", exit::FAILURE);
    }
    if errors.iter().all(|e| e.kind == "not_found") {
        return ("not_found", exit::FAILURE);
    }
    // Content SoftSkip mixed with other failures: prefer binary / encoding.
    if errors.iter().any(|e| e.kind == "binary") {
        return ("binary", exit::FAILURE);
    }
    if errors.iter().any(|e| e.kind == "invalid_encoding") {
        return ("invalid_encoding", exit::FAILURE);
    }
    // Mixed failures (e.g. missing + directory): prefer invalid_input so agents
    // do not treat a directory path as create-missing.
    if errors.iter().any(|e| e.kind == "invalid_input") {
        return ("invalid_input", exit::FAILURE);
    }
    ("not_found", exit::FAILURE)
}

pub fn run(args: ReadArgs, global: &GlobalFlags) -> anyhow::Result<u8> {
    crate::verbose!("read: files={:?}, lines={:?}", args.files, args.lines);
    let cwd = global.resolve_cwd()?;
    // --contain applies to read paths (agent sandbox; MPI cycle 18).
    global.check_paths_contained(&cwd, &args.files)?;
    let structured = global.json || global.jsonl;

    let parsed_lines = if let Some(spec) = &args.lines {
        match parse_line_range(spec) {
            Ok(range) => Some(range),
            Err(err) => {
                let msg = format!("invalid --lines value '{spec}': {err}");
                global.emit_error_json_kind(Some("invalid_input"), &msg)?;
                return Ok(exit::FAILURE);
            }
        }
    } else {
        None
    };

    let multi = args.files.len() > 1;
    let mut outputs: Vec<ReadOutput> = Vec::new();
    let mut errors: Vec<(String, ReadFail)> = Vec::new();

    for (i, path) in args.files.iter().enumerate() {
        let resolved = cwd.join(path);
        // Collapse `..` after a directory symlink before the read. The joined
        // spelling is not the file Windows opens.
        let resolved = crate::containment::path_for_io_entry(&resolved)
            .map_err(|err| anyhow::anyhow!("failed to resolve path {path}: {err}"))?;
        match read_one_file_at(&resolved, path, parsed_lines) {
            Ok(output) => {
                if global.jsonl {
                    global.emit_json(&output)?;
                } else if global.json {
                    outputs.push(output);
                } else if !global.quiet {
                    if multi && i > 0 && !crate::json_emit::write_stdout_ignore_epipe(b"", true)? {
                        break;
                    }
                    if multi
                        && !crate::json_emit::write_stdout_ignore_epipe(
                            format!("==> {path} <==").as_bytes(),
                            true,
                        )?
                    {
                        break;
                    }
                    if !crate::json_emit::write_stdout_ignore_epipe(
                        output.content.as_bytes(),
                        false,
                    )? {
                        break;
                    }
                }
            }
            Err(e) => {
                // Always show errors on stderr, even with --quiet (#1179).
                if !structured {
                    eprintln!("read: {e}");
                }
                errors.push((path.clone(), e));
            }
        }
    }

    if errors.len() == args.files.len() {
        let fails: Vec<ReadFail> = errors.iter().map(|(_, e)| e.clone()).collect();
        let msg = fails
            .iter()
            .map(|e| e.msg.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        let (kind, code) = classify_read_failures(&fails);
        // All-fail: single error object (json/jsonl), not N lines.
        global.emit_error_json_kind(Some(kind), &msg)?;
        return Ok(code);
    }

    // Partial --jsonl: stream one failure object per bad path so agents that
    // only parse stdout still see error_kind (successes already emitted).
    if global.jsonl && !errors.is_empty() {
        for (path, e) in &errors {
            let _ = global.emit_json(&serde_json::json!({
                "ok": false,
                "path": path,
                "error_kind": e.kind,
                "error": e.msg,
            }));
        }
    }

    if global.json {
        if !multi && outputs.len() == 1 && errors.is_empty() {
            global.emit_json(&outputs[0])?;
        } else if multi && !errors.is_empty() {
            // Partial multi-path: bare success array hides failed paths from agents
            // that only parse stdout. Envelope with skipped[] + error_kind.
            #[derive(Serialize)]
            struct PartialReadReport {
                ok: bool,
                files: Vec<ReadOutput>,
                skipped: Vec<String>,
                error_kind: &'static str,
                error: String,
            }
            let fails: Vec<ReadFail> = errors.iter().map(|(_, e)| e.clone()).collect();
            let (kind, _) = classify_read_failures(&fails);
            let report = PartialReadReport {
                ok: false,
                files: outputs,
                skipped: errors.iter().map(|(_, e)| e.msg.clone()).collect(),
                error_kind: kind,
                error: format!("partial read failure: {} path(s) failed", errors.len()),
            };
            global.emit_json(&report)?;
        } else {
            global.emit_json(&outputs)?;
        }
    }

    // Partial failure: some files succeeded, some failed (#1166).
    if !errors.is_empty() {
        return Ok(exit::FAILURE);
    }

    Ok(exit::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_range_start_end() {
        assert_eq!(parse_line_range("5:10").unwrap(), (5, Some(10)));
    }

    #[test]
    fn parse_range_start_end_dash() {
        assert_eq!(parse_line_range("5-10").unwrap(), (5, Some(10)));
    }

    #[test]
    fn parse_range_single_line() {
        assert_eq!(parse_line_range("7").unwrap(), (7, Some(7)));
    }

    #[test]
    fn parse_range_zero_fails() {
        parse_line_range("0:5").expect_err("expected error");
    }

    #[test]
    fn parse_range_end_before_start_fails() {
        parse_line_range("10:5").expect_err("expected error");
    }

    #[test]
    fn parse_range_missing_start_fails() {
        let err = parse_line_range(":10").unwrap_err();
        assert!(
            err.to_string().contains("missing start line"),
            "expected 'missing start line', got: {err}"
        );
    }

    #[test]
    fn parse_range_open_ended() {
        assert_eq!(parse_line_range("5:").unwrap(), (5, None));
    }

    #[test]
    fn parse_range_non_numeric_single_fails() {
        let err = parse_line_range("abc").unwrap_err();
        assert!(
            err.to_string().contains("invalid line number"),
            "expected 'invalid line number', got: {err}"
        );
    }

    #[test]
    fn parse_range_single_zero_fails() {
        let err = parse_line_range("0").unwrap_err();
        assert!(
            err.to_string().contains("1-based"),
            "expected '1-based', got: {err}"
        );
    }

    #[test]
    fn parse_range_non_numeric_start_fails() {
        let err = parse_line_range("abc:10").unwrap_err();
        assert!(
            err.to_string().contains("invalid start line"),
            "expected 'invalid start line', got: {err}"
        );
    }

    #[test]
    fn parse_range_non_numeric_end_fails() {
        let err = parse_line_range("5:xyz").unwrap_err();
        assert!(
            err.to_string().contains("invalid end line"),
            "expected 'invalid end line', got: {err}"
        );
    }

    #[test]
    fn read_one_file_empty_file() {
        let dir = tempfile::TempDir::new().unwrap();
        let file = dir.path().join("empty.txt");
        fs::write(&file, "").unwrap();
        let result = read_one_file(file.to_str().unwrap(), None).unwrap();
        assert_eq!(result.content, "");
        assert_eq!(result.total_lines, 0);
        assert_eq!(result.start_line, 0);
        assert_eq!(result.end_line, 0);
    }

    #[test]
    fn read_one_file_line_range_clamped_to_file_length() {
        let dir = tempfile::TempDir::new().unwrap();
        let file = dir.path().join("short.txt");
        fs::write(&file, "line1\nline2\nline3\n").unwrap();
        let lines = Some((2, Some(100)));
        let result = read_one_file(file.to_str().unwrap(), lines).unwrap();
        assert_eq!(result.content, "line2\nline3\n");
        assert_eq!(result.start_line, 2);
        assert_eq!(result.end_line, 3);
        assert_eq!(result.total_lines, 3);
    }

    #[test]
    fn read_json_path_is_the_typed_name() {
        let dir = tempfile::TempDir::new().unwrap();
        let file = dir.path().join("note.txt");
        fs::write(&file, "alpha\nbeta\ngamma").unwrap();
        let result = read_one_file_at(&file, "note.txt", Some((2, Some(3)))).unwrap();
        assert_eq!(result.path, "note.txt");
        assert_eq!(result.content, "beta\ngamma");
        let missing = dir.path().join("missing.txt");
        let err = read_one_file_at(&missing, "missing.txt", None).expect_err("missing");
        assert!(err.msg.contains("missing.txt"), "{}", err.msg);
        assert!(
            !err.msg.contains(missing.to_str().unwrap()),
            "error named the IO path: {}",
            err.msg
        );
    }

    #[test]
    fn read_one_file_no_lines_spec_preserves_trailing_newline() {
        let dir = tempfile::TempDir::new().unwrap();
        let file = dir.path().join("trail.txt");
        fs::write(&file, "hello\n").unwrap();
        let result = read_one_file(file.to_str().unwrap(), None).unwrap();
        assert_eq!(result.content, "hello\n");
        assert_eq!(result.total_lines, 1);
    }

    #[test]
    fn read_one_file_no_trailing_newline() {
        let dir = tempfile::TempDir::new().unwrap();
        let file = dir.path().join("notrail.txt");
        fs::write(&file, "hello").unwrap();
        let result = read_one_file(file.to_str().unwrap(), None).unwrap();
        assert_eq!(result.content, "hello");
        assert_eq!(result.total_lines, 1);
    }

    #[test]
    fn read_one_file_with_lines_preserves_trailing_newline() {
        let dir = tempfile::TempDir::new().unwrap();
        let file = dir.path().join("trail.txt");
        fs::write(&file, "a\nb\nc\n").unwrap();
        // Request to end of file: trailing newline should be preserved.
        let lines = Some((2, Some(3)));
        let result = read_one_file(file.to_str().unwrap(), lines).unwrap();
        assert_eq!(result.content, "b\nc\n");
    }

    #[test]
    fn read_one_file_mid_range_no_trailing_newline() {
        let dir = tempfile::TempDir::new().unwrap();
        let file = dir.path().join("mid.txt");
        fs::write(&file, "a\nb\nc\nd\n").unwrap();
        // Request lines 2:3 (not end of file): no trailing newline added.
        let lines = Some((2, Some(3)));
        let result = read_one_file(file.to_str().unwrap(), lines).unwrap();
        assert_eq!(result.content, "b\nc");
    }

    #[test]
    fn read_one_file_empty_file_with_line_range() {
        let dir = tempfile::TempDir::new().unwrap();
        let file = dir.path().join("empty.txt");
        fs::write(&file, "").unwrap();
        let lines = Some((1, Some(5)));
        let result = read_one_file(file.to_str().unwrap(), lines);
        assert!(
            result.is_err(),
            "empty file with --lines must not look like success: {result:?}"
        );
        let err = result.unwrap_err();
        assert_eq!(err.kind, "no_matches");
        assert!(
            err.msg.contains("line range outside file"),
            "expected outside-file error, got: {err}"
        );
    }

    #[test]
    fn read_one_file_line_range_beyond_eof_errors() {
        let dir = tempfile::TempDir::new().unwrap();
        let file = dir.path().join("short.txt");
        fs::write(&file, "line1\nline2\nline3\n").unwrap();
        let result = read_one_file(file.to_str().unwrap(), Some((5, Some(10))));
        assert!(result.is_err(), "expected error, got Ok: {result:?}");
        let err = result.unwrap_err();
        assert_eq!(err.kind, "no_matches");
        assert!(
            err.msg.contains("line range outside file") && err.msg.contains("3 lines"),
            "got: {err}"
        );
    }

    #[test]
    fn read_one_file_nonexistent_returns_error() {
        // Unix `/tmp/...` is root-relative on Windows and peels
        // `invalid_input` (#2360). Use a unique missing dest under TempDir.
        let dir = tempfile::TempDir::new().unwrap();
        let missing = dir.path().join("does-not-exist-patchloom-test.txt");
        let result = read_one_file(missing.to_str().unwrap(), None);
        assert!(result.is_err(), "expected error, got Ok: {result:?}");
        let err = result.unwrap_err();
        assert_eq!(err.kind, "not_found");
    }

    #[test]
    fn read_one_file_directory_is_invalid_input() {
        let dir = tempfile::TempDir::new().unwrap();
        let result = read_one_file(dir.path().to_str().unwrap(), None);
        let err = result.expect_err("directory must fail");
        assert_eq!(err.kind, "invalid_input");
        assert!(err.msg.contains("not a file"), "got: {err}");
    }

    /// Create a file symlink; return false when the OS refuses (Windows
    /// without Developer Mode / admin).
    fn try_symlink_file(target: &std::path::Path, link: &std::path::Path) -> bool {
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(target, link).is_ok()
        }
        #[cfg(windows)]
        {
            match std::os::windows::fs::symlink_file(target, link) {
                Ok(()) => true,
                Err(e) => {
                    eprintln!("skip file symlink test: {e}");
                    false
                }
            }
        }
        #[cfg(not(any(unix, windows)))]
        {
            let _ = (target, link);
            false
        }
    }

    #[test]
    fn read_one_file_dangling_symlink_is_invalid_input() {
        let dir = tempfile::TempDir::new().unwrap();
        let link = dir.path().join("dangling.txt");
        if !try_symlink_file(&dir.path().join("missing-target"), &link) {
            return;
        }
        let err = read_one_file(link.to_str().unwrap(), None).expect_err("dangling must fail");
        assert_eq!(
            err.kind, "invalid_input",
            "dangling must not look missing: {err}"
        );
        assert!(
            err.msg.contains("symlink") || err.msg.contains("special"),
            "message must warn agents not to create over the name, got: {err}"
        );
    }

    #[test]
    fn read_dangling_symlink_json_is_invalid_input_not_not_found() {
        let dir = tempfile::TempDir::new().unwrap();
        let link = dir.path().join("dangling.txt");
        if !try_symlink_file(&dir.path().join("missing-target"), &link) {
            return;
        }
        let args = ReadArgs {
            files: vec![link.to_string_lossy().into_owned()],
            lines: None,
        };
        let mut global = GlobalFlags::test_default();
        global.json = true;
        let code = run(args, &global).unwrap();
        assert_eq!(code, exit::FAILURE, "invalid_input maps to FAILURE");
        assert_ne!(code, exit::NO_MATCHES, "must not look like no_matches");
        // Kind is locked on read_one_file; run() maps all-invalid_input to
        // FAILURE (1), not NO_MATCHES (3) or a missing-path code.
        let err = read_one_file(link.to_str().unwrap(), None).expect_err("dangling");
        assert_eq!(err.kind, "invalid_input");
        assert_ne!(err.kind, "not_found");
    }

    #[test]
    fn read_one_file_live_symlink_reads_content() {
        let dir = tempfile::TempDir::new().unwrap();
        let target = dir.path().join("real.txt");
        fs::write(&target, "hello via link\n").unwrap();
        let link = dir.path().join("live.txt");
        if !try_symlink_file(&target, &link) {
            return;
        }
        let result = read_one_file(link.to_str().unwrap(), None).expect("live file symlink");
        assert_eq!(result.content, "hello via link\n");
        assert!(result.ok);
    }

    #[test]
    fn read_one_file_missing_path_is_not_found() {
        let dir = tempfile::TempDir::new().unwrap();
        let missing = dir.path().join("does-not-exist.txt");
        let err = read_one_file(missing.to_str().unwrap(), None).expect_err("missing");
        assert_eq!(err.kind, "not_found");
    }

    #[test]
    #[cfg(unix)]
    fn read_one_file_unreadable_keeps_permission_detail() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("locked.txt");
        fs::write(&path, "secret\n").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
        if fs::read_to_string(&path).is_ok() {
            fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
            return;
        }
        let err = read_one_file(path.to_str().unwrap(), None).expect_err("mode 000 must fail");
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o644));
        assert_eq!(err.kind, "invalid_input", "got: {err:?}");
        assert!(
            err.msg.contains("Permission denied")
                || err.msg.contains("PermissionDenied")
                || err.msg.contains("os error"),
            "OS detail missing: {}",
            err.msg
        );
        assert_eq!(
            err.msg.matches("failed to read").count(),
            1,
            "double-wrap: {}",
            err.msg
        );
    }

    #[test]
    fn select_lines_start_beyond_file_returns_empty() {
        use crate::ops::read::SelectedLines;
        let content = "line1\nline2\n";
        let result = select_lines(content, (100, Some(200)));
        assert_eq!(result, SelectedLines::empty(2));
    }

    #[test]
    fn select_lines_crlf_content_normalizes_to_lf() {
        // text_lines strips LF / CRLF / lone CR, then join("\n") uses LF.
        // This documents the intentional output normalization.
        let content = "alpha\r\nbeta\r\ngamma\r\n";
        let result = select_lines(content, (2, Some(3)));
        assert_eq!(result.content, "beta\ngamma\n");
        assert_eq!(result.start_line, 2);
        assert_eq!(result.end_line, 3);
    }

    /// Partial failure (some files exist, some don't) must return FAILURE (#1166).
    #[test]
    fn partial_read_failure_returns_failure() {
        let dir = tempfile::TempDir::new().unwrap();
        let exists = dir.path().join("exists.txt");
        std::fs::write(&exists, "hello\n").unwrap();
        let missing = dir.path().join("missing.txt");

        let args = ReadArgs {
            files: vec![
                exists.to_string_lossy().into_owned(),
                missing.to_string_lossy().into_owned(),
            ],
            lines: None,
        };
        let global = GlobalFlags::test_default();
        let code = run(args, &global).unwrap();
        assert_eq!(code, exit::FAILURE);
    }

    /// #1179: Errors must be reported even with --quiet, so agents can
    /// diagnose failures. The run() function returns FAILURE and the error
    /// goes to stderr unconditionally.
    #[test]
    fn quiet_mode_still_returns_failure_for_missing_file() {
        let dir = tempfile::TempDir::new().unwrap();
        let missing = dir.path().join("does-not-exist.txt");

        let args = ReadArgs {
            files: vec![missing.to_string_lossy().into_owned()],
            lines: None,
        };
        let mut global = GlobalFlags::test_default();
        global.quiet = true;
        let code = run(args, &global).unwrap();
        assert_eq!(code, exit::FAILURE);
    }

    /// #1179: Invalid --lines with --quiet must still return FAILURE.
    #[test]
    fn quiet_mode_still_returns_failure_for_bad_lines() {
        let dir = tempfile::TempDir::new().unwrap();
        let file = dir.path().join("f.txt");
        std::fs::write(&file, "hello\n").unwrap();

        let args = ReadArgs {
            files: vec![file.to_string_lossy().into_owned()],
            lines: Some("abc".to_string()),
        };
        let mut global = GlobalFlags::test_default();
        global.quiet = true;
        let code = run(args, &global).unwrap();
        assert_eq!(code, exit::FAILURE);
    }

    #[test]
    fn read_dotdot_through_dir_symlink_reads_resolved_file() {
        let sandbox = tempfile::TempDir::new().unwrap();
        let mut proj = sandbox.path().to_path_buf();
        for name in ["d1", "d2", "d3", "d4", "d5", "d6"] {
            proj.push(name);
        }
        proj.push("proj");
        let nested = proj.join("a").join("b").join("c").join("d").join("e");
        std::fs::create_dir_all(&nested).unwrap();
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
        assert!(!lexical.exists());
        std::fs::write(proj.join("inside.txt"), "inside-token\n").unwrap();
        let args = ReadArgs {
            files: vec![rel.to_string_lossy().replace('\\', "/")],
            lines: None,
        };
        let mut global = GlobalFlags::test_with_cwd(&proj);
        global.quiet = true;
        let code = run(args, &global).unwrap();
        assert_eq!(code, exit::SUCCESS, "read must open the resolved file");
    }
}
