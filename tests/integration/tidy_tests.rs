use super::*;

/// `tidy check … | head` must not panic (text listing used `println!`).
#[test]
fn test_tidy_check_broken_pipe_is_not_a_panic() {
    let dir = TempDir::new().unwrap();
    for i in 0..12 {
        fs::write(dir.path().join(format!("f{i}.txt")), "no newline").unwrap();
    }
    let dir = dir.path().to_str().expect("utf8 tempdir");
    assert_cli_broken_pipe_is_not_a_panic(&["tidy", "check", dir]);
}

/// #2365: `keep.txt\\` is Win32 `keep.txt`. Tidy must not peel not_found.
#[cfg(windows)]
#[test]
fn test_tidy_fix_trailing_backslash_existing_applies() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("keep.txt"), "KEEP ").unwrap();

    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--json", "--cwd"])
        .arg(dir.path())
        .args([
            "tidy",
            "fix",
            r"keep.txt\\",
            "--trim-trailing-whitespace",
            "--apply",
        ])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{:?}", output);
    let parsed: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(parsed["applied"], true, "{parsed}");
    assert_ne!(parsed["error_kind"], "not_found", "{parsed}");
    let body = fs::read_to_string(dir.path().join("keep.txt")).unwrap();
    assert!(
        body.starts_with("KEEP") && !body.contains("KEEP "),
        "trailing space must be gone: {body:?}"
    );
}

#[test]
fn test_tidy_check_detects_missing_newline() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("test.txt");
    fs::write(&file, "no trailing newline").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .arg("tidy")
        .arg("check")
        .arg(&file)
        .assert()
        .code(2);
}

/// Text `tidy fix --apply` names the file it wrote. JSON stays on stdout.
#[test]
fn test_tidy_fix_apply_prints_fixed_path() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("spaced.txt");
    fs::write(&file, "alpha \n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .arg("tidy")
        .arg("fix")
        .arg(&file)
        .arg("--apply")
        .assert()
        .code(0)
        .stderr(predicate::str::contains("fixed"))
        .stderr(predicate::str::contains("spaced.txt"));

    let body = fs::read_to_string(&file).unwrap();
    assert_eq!(body, "alpha\n", "trailing space must be gone: {body:?}");
}

/// Bare `tidy fix --apply` must unmix mixed EOL so a follow-up check is clean.
#[test]
fn test_tidy_fix_defaults_unmix_mixed_eol() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("mixed.rs");
    fs::write(
        &file,
        "pub fn area() {}\nfn extra() {}\nfn other() {\r\n    let x = 1;\n}\n",
    )
    .unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--json", "tidy", "fix"])
        .arg(&file)
        .arg("--apply")
        .assert()
        .code(0);

    let raw = fs::read(&file).unwrap();
    assert!(
        !raw.windows(2).any(|w| w == b"\r\n"),
        "LF-majority mixed file should become LF: {raw:?}"
    );

    Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--json", "tidy", "check"])
        .arg(&file)
        .assert()
        .code(0);
}

#[test]
fn test_tidy_fix_apply() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("test.txt");
    fs::write(&file, "no trailing newline").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .arg("tidy")
        .arg("fix")
        .arg(&file)
        .arg("--ensure-final-newline")
        .arg("--apply")
        .assert()
        .code(0);

    let content = fs::read(&file).unwrap();
    assert!(
        content.ends_with(b"\n"),
        "file should end with a newline after fix"
    );
}

#[test]
fn test_tidy_check_json_output() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("test.txt");
    fs::write(&file, "trailing spaces   \nno final newline").unwrap();

    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .arg("tidy")
        .arg("check")
        .arg(&file)
        .arg("--json")
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(2));

    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(json["ok"], false);
    assert!(json["issue_count"].as_u64().unwrap() >= 2);
    assert!(json["issues"].is_array());
    // Agents branch on error_kind (parity with search --assert-count).
    assert_eq!(
        json["error_kind"], "changes_detected",
        "tidy check with issues must set error_kind: {json}"
    );
    assert_eq!(json["status"], "changes_detected");
}

#[test]
fn test_tidy_check_jsonl_output() {
    let dir = TempDir::new().unwrap();
    let a = dir.path().join("a.txt");
    let b = dir.path().join("b.txt");
    fs::write(&a, "trailing   \n").unwrap();
    fs::write(&b, "no final newline").unwrap();

    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .arg("tidy")
        .arg("check")
        .arg(&a)
        .arg(&b)
        .arg("--jsonl")
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(2));

    let stdout = String::from_utf8_lossy(&output.stdout);
    let lines: Vec<serde_json::Value> = stdout
        .lines()
        .filter(|l| !l.is_empty())
        .map(|l| serde_json::from_str(l).expect("each line should be valid JSON"))
        .collect();

    assert!(
        lines.len() >= 3,
        "expect issue lines + dirty summary trailer, got {lines:?}"
    );
    let mut saw_issue = false;
    let mut saw_summary = false;
    for line in &lines {
        if line.get("type").and_then(|t| t.as_str()) == Some("summary") {
            saw_summary = true;
            assert_eq!(line["ok"], false, "{line}");
            assert_eq!(line["error_kind"], "changes_detected", "{line}");
        } else {
            saw_issue = true;
            assert!(line["path"].is_string());
            assert!(line["issue"].is_string());
        }
    }
    assert!(saw_issue, "expected issue lines");
    assert!(saw_summary, "expected type=summary dirty trailer");
}

#[test]
fn test_tidy_check_exits_0_when_clean() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("test.txt");
    fs::write(&file, "clean file\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .arg("tidy")
        .arg("check")
        .arg(&file)
        .assert()
        .code(0);
}

#[test]
fn test_tidy_fix_check_exits_2_no_write() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("test.txt");
    fs::write(&file, "trailing whitespace   ").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .arg("tidy")
        .arg("fix")
        .arg(&file)
        .arg("--ensure-final-newline")
        .arg("--check")
        .assert()
        .code(2);

    let content = fs::read_to_string(&file).unwrap();
    assert_eq!(
        content, "trailing whitespace   ",
        "file should be unchanged in --check mode"
    );
}

#[test]
fn test_tidy_fix_json_output() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("test.txt");
    fs::write(&file, "trailing   \nno final newline").unwrap();

    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .args([
            "tidy",
            "fix",
            ".",
            "--ensure-final-newline",
            "--trim-trailing-whitespace",
            "--json",
        ])
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(2),
        "expected exit 2 (changes detected)"
    );

    let json: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("stdout should be valid JSON");
    // Default tidy fix is dry-run: exit 2 means "would change", not command
    // failure. JSON still uses ok:true for successful execution (same as
    // replace/create preview).
    assert_eq!(json["ok"], true);
    assert!(json["files_changed"].as_u64().unwrap() >= 1);
    assert!(!json["files"].as_array().unwrap().is_empty());
    // In diff mode, diff should be present
    assert!(
        json["diff"].is_string(),
        "diff field should be present in default mode"
    );
}

#[test]
fn test_tidy_fix_jsonl_output() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("test.txt");
    fs::write(&file, "trailing   \n").unwrap();

    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["tidy", "fix", ".", "--trim-trailing-whitespace", "--jsonl"])
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));

    let stdout = String::from_utf8_lossy(&output.stdout);
    let lines: Vec<&str> = stdout.trim().lines().collect();
    assert!(
        lines.len() >= 2,
        "expected file row(s) + summary trailer, got: {lines:?}"
    );
    let mut saw_path = false;
    let mut saw_summary = false;
    for line in &lines {
        let v: serde_json::Value =
            serde_json::from_str(line).expect("each JSONL line should be valid JSON");
        if v.get("type").and_then(|t| t.as_str()) == Some("summary") {
            saw_summary = true;
            assert_eq!(v["ok"], true, "{v}");
            assert!(v.get("applied").is_some(), "summary needs applied: {v}");
        } else {
            saw_path = true;
            assert!(v["path"].is_string(), "{v}");
        }
    }
    assert!(saw_path, "expected at least one path row");
    assert!(
        saw_summary,
        "expected type=summary trailer for agent honesty"
    );
}

#[test]
fn test_tidy_fix_json_check_mode() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("dirty.txt");
    fs::write(&file, "no newline").unwrap();

    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .args([
            "tidy",
            "fix",
            ".",
            "--ensure-final-newline",
            "--check",
            "--json",
        ])
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));

    let json: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("stdout should be valid JSON");
    assert_eq!(json["ok"], true);
    assert!(json["files_changed"].as_u64().unwrap() >= 1);
    // In --check mode, diff should not be present
    assert!(
        json["diff"].is_null(),
        "diff should be absent in --check mode"
    );
}

#[test]
fn test_tidy_fix_json_no_changes() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("clean.txt");
    fs::write(&file, "already clean\n").unwrap();

    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["tidy", "fix", ".", "--ensure-final-newline", "--json"])
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert!(output.status.success());

    let json: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("stdout should be valid JSON");
    assert_eq!(json["ok"], true);
    assert_eq!(json["files_changed"], 0);
    assert!(json["files"].as_array().unwrap().is_empty());
}

// ---------------------------------------------------------------------------
// md --apply --check: check takes priority (bug fix)
// ---------------------------------------------------------------------------

#[test]
fn test_tidy_skips_binary_files() {
    let dir = TempDir::new().unwrap();
    // Text file with trailing whitespace.
    let text_file = dir.path().join("text.txt");
    fs::write(&text_file, "hello   \n").unwrap();
    // Binary file with trailing spaces (should not be touched).
    let bin_file = dir.path().join("data.bin");
    let mut bin_content = b"hello   ".to_vec();
    bin_content.push(0);
    fs::write(&bin_file, &bin_content).unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .arg("tidy")
        .arg("fix")
        .arg(dir.path().to_str().unwrap())
        .arg("--trim-trailing-whitespace")
        .arg("--apply")
        .assert()
        .code(0);

    let text_content = fs::read_to_string(&text_file).unwrap();
    assert_eq!(text_content, "hello\n");

    let bin_after = fs::read(&bin_file).unwrap();
    assert_eq!(bin_after, bin_content, "binary file should not be modified");
}

/// Sole unreadable tidy check is invalid_input (not vacuous clean).
#[test]
fn test_tidy_check_sole_unreadable_is_invalid_input() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("locked.txt");
    fs::write(&file, "trail  \n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&file, fs::Permissions::from_mode(0o000)).unwrap();
        if fs::read_to_string(&file).is_ok() {
            fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
            return;
        }
        let out = Command::cargo_bin("patchloom")
            .unwrap()
            .args(["--json", "--cwd"])
            .arg(dir.path())
            .args(["tidy", "check", "locked.txt"])
            .output()
            .unwrap();
        let _ = fs::set_permissions(&file, fs::Permissions::from_mode(0o644));
        assert_eq!(
            out.status.code(),
            Some(1),
            "stdout={} stderr={}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(v["error_kind"], "invalid_input", "{v}");
        assert_ne!(v["ok"], true, "must not report vacuous clean: {v}");
    }
}

/// Sole binary via --files-from is `error_kind: binary` (not vacuous clean/tidy).
#[test]
fn test_tidy_check_files_from_sole_binary_is_binary_error_kind() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("data.bin"), b"x\x00y").unwrap();
    fs::write(dir.path().join("list.txt"), "data.bin\n").unwrap();
    let out = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--json", "--cwd"])
        .arg(dir.path())
        .args(["--files-from", "list.txt", "tidy", "check"])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(1),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["error_kind"], "binary", "{v}");
    assert!(v["error"].as_str().unwrap_or("").contains("binary"), "{v}");
}

/// Multi-file --files-from: FIFO co-path appears as not_regular_file (MPI 2026-08-03).
#[cfg(unix)]
#[test]
fn test_tidy_check_files_from_multi_fifo_refused_not_regular_file() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("ok.txt"), "hello\n").unwrap();
    let fifo = dir.path().join("f.pipe");
    std::process::Command::new("mkfifo")
        .arg(&fifo)
        .status()
        .expect("mkfifo");
    fs::write(dir.path().join("list.txt"), "ok.txt\nf.pipe\n").unwrap();
    let out = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--json", "--cwd"])
        .arg(dir.path())
        .args(["--files-from", "list.txt", "tidy", "check"])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let refused = v["refused"]
        .as_array()
        .expect("refused[] for FIFO files-from co-path");
    assert!(
        refused.iter().any(|r| {
            r["path"].as_str() == Some("f.pipe") && r["reason"].as_str() == Some("not_regular_file")
        }),
        "{v}"
    );
}

/// Multi-file --files-from: non-text co-path appears in refused[].
#[test]
fn test_tidy_check_files_from_multi_invalid_utf8_refused() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("ok.txt"), "hello\n").unwrap();
    fs::write(dir.path().join("bad.txt"), b"hello \xff\n").unwrap();
    fs::write(dir.path().join("list.txt"), "ok.txt\nbad.txt\n").unwrap();
    let out = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--json", "--cwd"])
        .arg(dir.path())
        .args(["--files-from", "list.txt", "tidy", "check"])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let refused = v["refused"]
        .as_array()
        .expect("refused[] for non-text files-from co-path");
    assert!(
        refused.iter().any(|r| {
            r["path"].as_str() == Some("bad.txt") && r["reason"].as_str() == Some("invalid_utf8")
        }),
        "{v}"
    );
}

/// Dirty tidy fix --files-from must still report refused[] (same slice as
/// the clean-tree arm and tidy check). Using positional `paths` here is
/// empty when --files-from is set.
#[test]
fn test_tidy_fix_files_from_dirty_multi_invalid_utf8_refused() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("ok.txt"), "hello   \n").unwrap();
    fs::write(dir.path().join("bad.txt"), b"hello \xff\n").unwrap();
    fs::write(dir.path().join("list.txt"), "ok.txt\nbad.txt\n").unwrap();
    let out = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--json", "--cwd"])
        .arg(dir.path())
        .args([
            "--files-from",
            "list.txt",
            "tidy",
            "fix",
            "--trim-trailing-whitespace",
        ])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(2),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let refused = v["refused"]
        .as_array()
        .expect("refused[] for dirty tidy fix files-from co-path");
    assert!(
        refused.iter().any(|r| {
            r["path"].as_str() == Some("bad.txt") && r["reason"].as_str() == Some("invalid_utf8")
        }),
        "{v}"
    );
}

#[test]
fn test_tidy_skips_invalid_utf8_files() {
    let dir = TempDir::new().unwrap();
    let text_file = dir.path().join("text.txt");
    fs::write(&text_file, "hello   \n").unwrap();

    let invalid_file = dir.path().join("invalid.txt");
    let invalid_content = b"hello\xff   ".to_vec();
    fs::write(&invalid_file, &invalid_content).unwrap();

    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .arg("tidy")
        .arg("fix")
        .arg(dir.path().to_str().unwrap())
        .arg("--trim-trailing-whitespace")
        .arg("--ensure-final-newline")
        .arg("--apply")
        .output()
        .unwrap();

    assert!(output.status.success());

    let text_content = fs::read_to_string(&text_file).unwrap();
    assert_eq!(text_content, "hello\n");

    let invalid_after = fs::read(&invalid_file).unwrap();
    assert_eq!(
        invalid_after, invalid_content,
        "invalid UTF-8 file should not be modified"
    );

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("invalid.txt (invalid UTF-8)"),
        "expected tidy invalid UTF-8 warning, got: {stderr}"
    );
}

// ---------------------------------------------------------------------------
// status: staged new file (porcelain code "A") shows as created
// ---------------------------------------------------------------------------

#[cfg(unix)]
#[test]
fn test_tidy_apply_readonly_dir_fails_gracefully() {
    use std::os::unix::fs::PermissionsExt;

    let dir = TempDir::new().unwrap();
    let sub = dir.path().join("locked");
    fs::create_dir(&sub).unwrap();
    let file = sub.join("target.txt");
    fs::write(&file, "trailing spaces   \n").unwrap();
    if !readonly_dir_blocks_writes(&sub) {
        return;
    }

    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .arg("tidy")
        .arg("fix")
        .arg(&file)
        .arg("--trim-trailing-whitespace")
        .arg("--apply")
        .output()
        .unwrap();

    assert_ne!(
        output.status.code(),
        Some(0),
        "write in readonly dir should fail"
    );
    let content = fs::read_to_string(&file).unwrap();
    assert_eq!(content, "trailing spaces   \n", "file should be unchanged");

    fs::set_permissions(&sub, fs::Permissions::from_mode(0o755)).unwrap();
}

// ---------------------------------------------------------------------------
// tidy fix --dedent / --indent
// ---------------------------------------------------------------------------

#[test]
fn test_tidy_fix_dedent_auto_apply() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("indented.txt");
    fs::write(&file, "    line1\n        line2\n    line3\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .args(["tidy", "fix", ".", "--dedent", "auto", "--apply"])
        .current_dir(dir.path())
        .assert()
        .code(0);

    let content = fs::read_to_string(&file).unwrap();
    assert_eq!(content, "line1\n    line2\nline3\n");
}

#[test]
fn test_tidy_fix_dedent_numeric_apply() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("indented.txt");
    fs::write(&file, "        line1\n    line2\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .args(["tidy", "fix", ".", "--dedent", "4", "--apply"])
        .current_dir(dir.path())
        .assert()
        .code(0);

    let content = fs::read_to_string(&file).unwrap();
    assert_eq!(content, "    line1\nline2\n");
}

#[test]
fn test_tidy_fix_indent_numeric_apply() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("flat.txt");
    fs::write(&file, "line1\nline2\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .args(["tidy", "fix", ".", "--indent", "4", "--apply"])
        .current_dir(dir.path())
        .assert()
        .code(0);

    let content = fs::read_to_string(&file).unwrap();
    assert_eq!(content, "    line1\n    line2\n");
}

#[test]
fn test_tidy_fix_indent_tab_apply() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("flat.txt");
    fs::write(&file, "line1\nline2\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .args(["tidy", "fix", ".", "--indent", "tab", "--apply"])
        .current_dir(dir.path())
        .assert()
        .code(0);

    let content = fs::read_to_string(&file).unwrap();
    assert_eq!(content, "\tline1\n\tline2\n");
}

#[test]
fn test_tidy_fix_dedent_with_line_range() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("ranged.txt");
    fs::write(&file, "    line1\n    line2\n    line3\n    line4\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .args([
            "tidy", "fix", ".", "--dedent", "4", "--lines", "2:3", "--apply",
        ])
        .current_dir(dir.path())
        .assert()
        .code(0);

    let content = fs::read_to_string(&file).unwrap();
    assert_eq!(content, "    line1\nline2\nline3\n    line4\n");
}

#[test]
fn test_tidy_fix_dedent_with_line_range_dash_separator() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("ranged_dash.txt");
    fs::write(&file, "    line1\n    line2\n    line3\n    line4\n").unwrap();

    // Dash separator must work identically to colon after parse_line_range unification.
    Command::cargo_bin("patchloom")
        .unwrap()
        .args([
            "tidy", "fix", ".", "--dedent", "4", "--lines", "2-3", "--apply",
        ])
        .current_dir(dir.path())
        .assert()
        .code(0);

    let content = fs::read_to_string(&file).unwrap();
    assert_eq!(content, "    line1\nline2\nline3\n    line4\n");
}

#[test]
fn test_tidy_fix_dedent_and_indent_rejects() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("test.txt");
    fs::write(&file, "    line1\n").unwrap();

    // Both --dedent and --indent should fail validation.
    Command::cargo_bin("patchloom")
        .unwrap()
        .args([
            "tidy", "fix", ".", "--dedent", "auto", "--indent", "4", "--apply",
        ])
        .current_dir(dir.path())
        .assert()
        .code(1);

    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .args([
            "--json", "tidy", "fix", ".", "--dedent", "auto", "--indent", "4", "--apply",
        ])
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let parsed: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(parsed["ok"], false);
    assert_eq!(
        parsed["error_kind"], "invalid_input",
        "tidy dual flags should set error_kind: {parsed}"
    );
}

/// #2378: an unparseable spec used to exit 0 having changed nothing, so an
/// agent would believe the edit was applied. It must be a typed rejection,
/// and it must happen before any file is touched.
#[test]
fn test_tidy_fix_invalid_dedent_spec_rejects_without_touching_files() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("test.txt");
    let original = "        line1\n";
    fs::write(&file, original).unwrap();

    for spec in ["abc", "2.5", "4x", ""] {
        let output = Command::cargo_bin("patchloom")
            .unwrap()
            .args(["--json", "tidy", "fix", ".", "--dedent", spec, "--apply"])
            .current_dir(dir.path())
            .output()
            .unwrap();
        assert_eq!(
            output.status.code(),
            Some(1),
            "--dedent {spec:?} should fail: stdout={} stderr={}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        let parsed: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(parsed["ok"], false, "{parsed}");
        assert_eq!(
            parsed["error_kind"], "invalid_input",
            "invalid --dedent {spec:?} needs a typed error_kind: {parsed}"
        );
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            original,
            "--dedent {spec:?} must not modify the file"
        );
    }
}

/// `--indent auto` has nothing to infer from; it was silently a no-op (#2378).
#[test]
fn test_tidy_fix_indent_auto_rejects() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("test.txt");
    fs::write(&file, "line1\n").unwrap();

    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--json", "tidy", "fix", ".", "--indent", "auto", "--apply"])
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let parsed: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(parsed["error_kind"], "invalid_input", "{parsed}");
    assert_eq!(fs::read_to_string(&file).unwrap(), "line1\n");
}

/// `--dedent 0` remains a deliberate no-op, not an error (#2378).
#[test]
fn test_tidy_fix_dedent_zero_is_a_noop_not_an_error() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("test.txt");
    let original = "    line1\n";
    fs::write(&file, original).unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .args(["tidy", "fix", ".", "--dedent", "0", "--apply"])
        .current_dir(dir.path())
        .assert()
        .code(0);
    assert_eq!(fs::read_to_string(&file).unwrap(), original);
}

/// #2377: multi-byte whitespace indentation used to abort the process.
#[test]
fn test_tidy_fix_dedent_wide_whitespace_does_not_abort() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("wide.txt");
    // U+00A0 indent, then a mixed ASCII / U+3000 pair.
    fs::write(&file, "\u{a0}foo\n  a\n\u{3000}b\n").unwrap();

    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["tidy", "fix", ".", "--dedent", "auto", "--apply"])
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(0),
        "should not panic: stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), "foo\n a\nb\n");
}

#[test]
fn test_tidy_fix_dedent_dry_run_no_modify() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("indented.txt");
    let original = "    line1\n    line2\n";
    fs::write(&file, original).unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .args(["tidy", "fix", ".", "--dedent", "auto"])
        .current_dir(dir.path())
        .assert()
        .code(2);

    let content = fs::read_to_string(&file).unwrap();
    assert_eq!(content, original, "file should not be modified in dry-run");
}

// ---------------------------------------------------------------------------
// --contain on tidy fix (MPI 2026-07-07 cycle 1 QA)
// ---------------------------------------------------------------------------

#[test]
fn test_tidy_fix_contain_rejects_parent_escape() {
    let dir = TempDir::new().unwrap();
    let escape_name = format!(
        "patchloom-tidy-escape-{}.txt",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis()
    );
    let outside = dir.path().parent().unwrap().join(&escape_name);
    // Missing final newline so tidy fix would change the file if not blocked.
    fs::write(&outside, "no final newline").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--cwd"])
        .arg(dir.path())
        .args([
            "--contain",
            "tidy",
            "fix",
            &format!("../{escape_name}"),
            "--ensure-final-newline",
            "--apply",
        ])
        .assert()
        .code(1)
        .stderr(
            predicate::str::contains("escapes")
                .or(predicate::str::contains("rejected"))
                .or(predicate::str::contains("workspace guard")),
        );

    assert_eq!(
        fs::read_to_string(&outside).unwrap(),
        "no final newline",
        "escaped file must not be tidied under --contain"
    );
    let _ = fs::remove_file(&outside);
}

#[test]
fn test_tidy_check_missing_path_is_not_found() {
    let dir = TempDir::new().unwrap();
    let missing = dir.path().join("nope.txt");
    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--json", "tidy", "check"])
        .arg(&missing)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let parsed: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(parsed["ok"], false);
    assert_eq!(parsed["error_kind"], "not_found");
}

#[test]
fn test_tidy_fix_positional_glob_dest_applies() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("keep.txt"), "KEEP ").unwrap();
    fs::write(dir.path().join("skip.md"), "KEEP ").unwrap();

    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--json", "--cwd"])
        .arg(dir.path())
        .args([
            "tidy",
            "fix",
            "*.txt",
            "--trim-trailing-whitespace",
            "--apply",
        ])
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(0),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        !stdout.contains("\"skipped\""),
        "glob dest must not appear in skipped: {stdout}"
    );
    let keep = fs::read_to_string(dir.path().join("keep.txt")).unwrap();
    assert!(
        keep.starts_with("KEEP") && !keep.contains("KEEP "),
        "positional *.txt must tidy keep.txt: {keep:?}"
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("skip.md")).unwrap(),
        "KEEP ",
        "positional *.txt must not tidy md"
    );
}

#[test]
fn test_tidy_fix_missing_path_is_not_found() {
    let dir = TempDir::new().unwrap();
    let missing = dir.path().join("nope.txt");
    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--json", "tidy", "fix"])
        .arg(&missing)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let parsed: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(parsed["ok"], false);
    assert_eq!(parsed["error_kind"], "not_found");
}

#[test]
fn test_tidy_fix_format_failure_json_error_kind() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("f.txt");
    // Needs tidy so apply path runs (trailing spaces + missing final newline).
    fs::write(&file, "x  ").unwrap();

    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .args([
            "--json",
            "tidy",
            "fix",
            "f.txt",
            "--trim-trailing-whitespace",
            "--ensure-final-newline",
            "--apply",
            "--format",
            "false",
            "--cwd",
        ])
        .arg(dir.path())
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(1));
    let parsed: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(parsed["ok"], false);
    assert_eq!(
        parsed["error_kind"], "format_failed",
        "tidy fix --format failure should set error_kind: {parsed}"
    );
    // Tidy write still applied before format failure.
    assert_eq!(fs::read_to_string(&file).unwrap(), "x\n");
}

/// --files-from missing entries must appear in tidy fix JSON skipped[] (agent honesty).
#[test]
fn test_tidy_fix_files_from_missing_reports_skipped() {
    let dir = TempDir::new().unwrap();
    let existing = dir.path().join("a.txt");
    // Dirty so fix reports a change; also covers clean+skipped path.
    fs::write(&existing, "x  ").unwrap();
    let list = dir.path().join("list.txt");
    fs::write(&list, "a.txt\nmissing.txt\n").unwrap();

    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--json", "--cwd"])
        .arg(dir.path())
        .args(["--files-from", "list.txt", "tidy", "fix", "--apply"])
        .output()
        .unwrap();

    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    let parsed: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(parsed["ok"], true, "{parsed}");
    assert_eq!(parsed["files_changed"], 1, "{parsed}");
    let skipped = parsed["skipped"]
        .as_array()
        .expect("tidy fix must report files-from missing in skipped");
    assert_eq!(skipped.len(), 1, "{parsed}");
    assert_eq!(skipped[0], "missing.txt");
}

/// tidy check on a git repo must not walk .git/objects (invalid-UTF-8 noise).
#[test]
fn test_tidy_check_skips_git_directory() {
    let dir = TempDir::new().unwrap();
    // Minimal git-like layout (no real git required).
    fs::create_dir_all(dir.path().join(".git/objects/ab")).unwrap();
    fs::write(
        dir.path().join(".git/objects/ab/cdef"),
        [0xffu8, 0xfe, 0x00],
    )
    .unwrap();
    fs::write(dir.path().join("tw.txt"), "x  \n").unwrap();
    fs::write(dir.path().join(".env"), "A=1  \n").unwrap();

    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--json", "--cwd"])
        .arg(dir.path())
        .args(["tidy", "check", "."])
        .output()
        .unwrap();

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !stderr.contains(".git"),
        "tidy must not touch .git: {stderr}"
    );
    assert!(
        !stderr.contains("invalid UTF-8"),
        "no invalid-UTF-8 noise from .git objects: {stderr}"
    );
    let parsed: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    // Should still find issues in real files including hidden .env
    assert!(
        parsed["issue_count"].as_u64().unwrap_or(0) >= 1,
        "expected issues in tw.txt/.env: {parsed}"
    );
    let issues = parsed["issues"].as_array().unwrap();
    assert!(
        !issues
            .iter()
            .any(|i| i["path"].as_str().unwrap_or("").contains(".git")),
        "issues must not list .git paths: {parsed}"
    );
}

/// #1796: empty --files-from must not report tidy check ok:true / zero issues.
#[test]
fn test_tidy_check_empty_files_from_json_is_invalid_input() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("messy.txt"), "trail  \n").unwrap();
    fs::write(dir.path().join("empty.txt"), "").unwrap();

    let out = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--json", "--cwd"])
        .arg(dir.path())
        .args(["--files-from", "empty.txt", "tidy", "check"])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(1),
        "stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["ok"], false, "{v}");
    assert_eq!(v["error_kind"], "invalid_input", "{v}");
    assert!(
        v["error"]
            .as_str()
            .unwrap_or("")
            .contains("empty --files-from"),
        "must blame empty list: {v}"
    );
}

/// #1796: empty --files-from for tidy fix is invalid_input, not a successful no-op.
#[test]
fn test_tidy_fix_empty_files_from_json_is_invalid_input() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("messy.txt"), "trail  \n").unwrap();
    fs::write(dir.path().join("empty.txt"), "").unwrap();

    let out = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--json", "--cwd"])
        .arg(dir.path())
        .args([
            "--files-from",
            "empty.txt",
            "tidy",
            "fix",
            "--apply",
            "--trim-trailing-whitespace",
        ])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(1),
        "stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["error_kind"], "invalid_input", "{v}");
    // Workspace file must remain dirty.
    assert_eq!(
        fs::read_to_string(dir.path().join("messy.txt")).unwrap(),
        "trail  \n"
    );
}

/// Directory walk with only unreadable files must not report vacuous clean.
#[test]
fn test_tidy_check_dir_all_unreadable_not_clean() {
    let dir = TempDir::new().unwrap();
    let a = dir.path().join("a.txt");
    fs::write(&a, "trail  \n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&a, fs::Permissions::from_mode(0o000)).unwrap();
        if fs::read_to_string(&a).is_ok() {
            fs::set_permissions(&a, fs::Permissions::from_mode(0o644)).unwrap();
            return;
        }
        let out = Command::cargo_bin("patchloom")
            .unwrap()
            .args(["--json", "--cwd"])
            .arg(dir.path())
            .args(["tidy", "check", "."])
            .output()
            .unwrap();
        let _ = fs::set_permissions(&a, fs::Permissions::from_mode(0o644));
        assert_eq!(
            out.status.code(),
            Some(1),
            "stdout={} stderr={}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(v["error_kind"], "invalid_input", "{v}");
        assert_ne!(v["ok"], true, "must not vacuous clean: {v}");
    }
}

#[test]
fn test_tidy_fix_respect_editorconfig_utf8_bom() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join(".editorconfig"),
        "root = true\n\n[*]\ncharset = utf-8-bom\nend_of_line = lf\n",
    )
    .unwrap();
    let file = dir.path().join("x.txt");
    fs::write(&file, "hello\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .current_dir(dir.path())
        .args(["tidy", "fix", "x.txt", "--respect-editorconfig", "--apply"])
        .assert()
        .code(0);

    let got = fs::read(&file).unwrap();
    assert!(
        got.starts_with(&[0xef, 0xbb, 0xbf]),
        "charset=utf-8-bom must write U+FEFF, got {got:?}"
    );
    assert_eq!(&got[3..], b"hello\n");
}

#[test]
fn test_tidy_fix_respect_editorconfig_utf8_does_not_insert_bom() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join(".editorconfig"),
        "root = true\n\n[*]\ncharset = utf-8\n",
    )
    .unwrap();
    let file = dir.path().join("x.txt");
    fs::write(&file, "hello\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .current_dir(dir.path())
        .args(["tidy", "fix", "x.txt", "--respect-editorconfig", "--apply"])
        .assert()
        .code(0);

    let got = fs::read(&file).unwrap();
    assert_eq!(got, b"hello\n", "charset=utf-8 must not insert a BOM");
}

#[test]
fn test_tidy_fix_respect_editorconfig_utf16le_is_invalid_input() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join(".editorconfig"),
        "root = true\n\n[*]\ncharset = utf-16le\n",
    )
    .unwrap();
    let file = dir.path().join("x.txt");
    fs::write(&file, "hello\n").unwrap();

    let out = Command::cargo_bin("patchloom")
        .unwrap()
        .current_dir(dir.path())
        .args([
            "--json",
            "tidy",
            "fix",
            "x.txt",
            "--respect-editorconfig",
            "--apply",
        ])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(1),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["error_kind"], "invalid_input", "{v}");
    let msg = v["error"].as_str().unwrap_or("");
    assert!(msg.contains("utf-16le"), "error should name charset: {v}");
    assert_eq!(fs::read(&file).unwrap(), b"hello\n");
}

#[test]
fn test_tidy_fix_empty_utf8_bom_and_final_newline() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join(".editorconfig"),
        "root = true\n\n[*]\ncharset = utf-8-bom\ninsert_final_newline = true\nend_of_line = lf\n",
    )
    .unwrap();
    let file = dir.path().join("x.txt");
    fs::write(&file, b"").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .current_dir(dir.path())
        .args(["tidy", "fix", "x.txt", "--respect-editorconfig", "--apply"])
        .assert()
        .code(0);

    assert_eq!(fs::read(&file).unwrap(), [0xef, 0xbb, 0xbf, b'\n']);
}

#[test]
fn test_tidy_check_utf16le_walk_keeps_clean_bom_file() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join(".editorconfig"),
        "root = true\n\n[*.txt]\ncharset = utf-16le\n",
    )
    .unwrap();
    fs::write(
        dir.path().join("x.txt"),
        [0xff, 0xfe, 0x68, 0x00, 0x69, 0x00, 0x0a, 0x00],
    )
    .unwrap();

    let out = Command::cargo_bin("patchloom")
        .unwrap()
        .current_dir(dir.path())
        .args(["--json", "tidy", "check", ".", "--respect-editorconfig"])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let got = fs::read(dir.path().join("x.txt")).unwrap();
    assert_eq!(got, [0xff, 0xfe, 0x68, 0x00, 0x69, 0x00, 0x0a, 0x00]);
}

#[test]
fn test_tidy_fix_utf32_names_token() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join(".editorconfig"),
        "root = true\n\n[*]\ncharset = utf-32\n",
    )
    .unwrap();
    let file = dir.path().join("x.txt");
    fs::write(&file, b"hello\n").unwrap();

    let out = Command::cargo_bin("patchloom")
        .unwrap()
        .current_dir(dir.path())
        .args([
            "--json",
            "tidy",
            "fix",
            "x.txt",
            "--respect-editorconfig",
            "--apply",
        ])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(1),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["error_kind"], "invalid_input", "{v}");
    let msg = v["error"].as_str().unwrap_or("");
    assert!(msg.contains("utf-32"), "error should name charset: {v}");
    assert_eq!(fs::read(&file).unwrap(), b"hello\n");
}

#[test]
fn test_tidy_check_walk_utf16le_lone_surrogate() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join(".editorconfig"),
        "root = true\n\n[*.txt]\ncharset = utf-16le\n",
    )
    .unwrap();
    let file = dir.path().join("x.txt");
    let original = [0xff, 0xfe, 0x00, 0xd8];
    fs::write(&file, original).unwrap();

    let out = Command::cargo_bin("patchloom")
        .unwrap()
        .current_dir(dir.path())
        .args(["--json", "tidy", "check", ".", "--respect-editorconfig"])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(1),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["error_kind"], "invalid_encoding", "{v}");
    assert_ne!(v["error_kind"], "binary", "{v}");
    assert_eq!(fs::read(&file).unwrap(), original);
}

#[test]
fn test_tidy_check_walk_utf32_is_not_clean() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join(".editorconfig"),
        "root = true\n\n[*]\ncharset = utf-32\n",
    )
    .unwrap();
    let file = dir.path().join("x.txt");
    fs::write(&file, b"hello\n").unwrap();

    let out = Command::cargo_bin("patchloom")
        .unwrap()
        .current_dir(dir.path())
        .args(["--json", "tidy", "check", ".", "--respect-editorconfig"])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(1),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["error_kind"], "invalid_input", "{v}");
    assert!(v["error"].as_str().unwrap_or("").contains("utf-32"), "{v}");
    assert_ne!(v["ok"], true, "must not report the walk clean: {v}");
    assert_eq!(fs::read(&file).unwrap(), b"hello\n");
}
