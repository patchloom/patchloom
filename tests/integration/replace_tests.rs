use super::*;

/// `replace --check | head` must not panic (human summary used `println!`).
#[test]
fn test_replace_check_broken_pipe_is_not_a_panic() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("f.rs"), "fn foo() {}\n").unwrap();
    let cwd = dir.path().to_str().expect("utf8 tempdir");
    assert_cli_broken_pipe_is_not_a_panic(&[
        "--cwd", cwd, "replace", "fn", "--new", "xx", "f.rs", "--check",
    ]);
}

/// `replace --jsonl … | head` must not panic (jsonl used `println!`).
#[test]
fn test_replace_jsonl_broken_pipe_is_not_a_panic() {
    let dir = TempDir::new().unwrap();
    for i in 0..12 {
        fs::write(dir.path().join(format!("f{i}.rs")), "fn foo() {}\n").unwrap();
    }
    let dir = dir.path().to_str().expect("utf8 tempdir");
    assert_cli_broken_pipe_is_not_a_panic(&[
        "--jsonl", "--cwd", dir, "replace", "fn", "--new", "xx", ".",
    ]);
}

#[test]
fn test_replace_json_no_match_emits_valid_json() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("f.txt"), "hello\n").unwrap();

    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .arg("--json")
        .arg("replace")
        .arg("zzz_no_match_zzz")
        .arg("--new")
        .arg("replacement")
        .arg(dir.path())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(3), "should exit 3 (no matches)");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let parsed: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(parsed["ok"], false);
    assert_eq!(parsed["match_count"], 0);
    assert_eq!(parsed["file_count"], 0);
    assert!(parsed["files"].as_array().unwrap().is_empty());
}

#[test]
fn test_replace_context_json_no_match_emits_ok_false() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("f.txt"), "hello world\n").unwrap();

    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .arg("--json")
        .arg("replace")
        .arg("nonexistent")
        .arg("--new")
        .arg("replacement")
        .arg("--before-context")
        .arg("hello")
        .arg(dir.path().join("f.txt"))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(3), "should exit 3 (no matches)");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let parsed: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(parsed["ok"], false);
    assert_eq!(parsed["match_count"], 0);
}

#[test]
fn test_replace_apply_modifies_file() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("test.txt");
    fs::write(&file, "old_text content\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .arg("replace")
        .arg("old_text")
        .arg("--new")
        .arg("new_text")
        .arg(&file)
        .arg("--apply")
        .assert()
        .code(0);

    let content = fs::read_to_string(&file).unwrap();
    assert!(content.contains("new_text"), "file should contain new_text");
    assert!(
        !content.contains("old_text"),
        "file should not contain old_text"
    );
}

#[test]
fn test_replace_dry_run_does_not_modify_file() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("test.txt");
    fs::write(&file, "old_text content\n").unwrap();

    // Without --apply, patchloom should show a diff but NOT modify the file.
    Command::cargo_bin("patchloom")
        .unwrap()
        .arg("replace")
        .arg("old_text")
        .arg("--new")
        .arg("new_text")
        .arg(&file)
        .assert()
        .code(2); // CHANGES_DETECTED: preview shows changes, not applied

    let content = fs::read_to_string(&file).unwrap();
    assert!(
        content.contains("old_text"),
        "file should be unchanged in dry-run mode"
    );
    assert!(
        !content.contains("new_text"),
        "file should not be modified in dry-run mode"
    );
}

#[test]
fn test_replace_if_exists_no_match_exit_0() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("test.txt");
    fs::write(&file, "some content\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .arg("replace")
        .arg("nonexistent")
        .arg("--new")
        .arg("new")
        .arg("--if-exists")
        .arg(&file)
        .arg("--apply")
        .assert()
        .code(0);
}

// ---------------------------------------------------------------------------
// --quiet flag
// ---------------------------------------------------------------------------

#[test]
fn test_replace_empty_from_rejected() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("test.txt");
    fs::write(&file, "hello\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .arg("replace")
        .arg("")
        .arg("--new")
        .arg("X")
        .arg("--apply")
        .arg(file.to_str().unwrap())
        .assert()
        .code(1)
        .stderr(predicate::str::contains(
            "replace pattern must not be empty",
        ));

    assert_eq!(fs::read_to_string(&file).unwrap(), "hello\n");
}

#[test]
fn test_replace_empty_from_json_error_kind() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("test.txt");
    fs::write(&file, "hello\n").unwrap();

    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .args([
            "--json",
            "replace",
            "",
            "--new",
            "X",
            "--apply",
            file.to_str().unwrap(),
        ])
        .assert()
        .code(1)
        .get_output()
        .stdout
        .clone();
    let json: serde_json::Value = serde_json::from_slice(&output).unwrap();
    assert_eq!(json["ok"], false);
    assert_eq!(json["error_kind"], "invalid_input");
    assert!(
        json["error"]
            .as_str()
            .unwrap_or("")
            .contains("replace pattern must not be empty"),
        "error should name replace, not search: {json}"
    );
}

#[test]
fn test_replace_invalid_regex_fails() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("test.txt");
    fs::write(&file, "hello world\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .arg("replace")
        .arg("--regex")
        .arg("[invalid(regex")
        .arg("--new")
        .arg("x")
        .arg(&file)
        .assert()
        .failure()
        .stderr(predicate::str::contains("regex parse error"));

    // --json must set error_kind so agents do not scrape English.
    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .args([
            "--json",
            "replace",
            "--regex",
            "[invalid(regex",
            "--new",
            "x",
        ])
        .arg(&file)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let parsed: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(parsed["ok"], false);
    assert_eq!(
        parsed["error_kind"], "invalid_input",
        "invalid replace regex should set error_kind: {parsed}"
    );
}

// ---------------------------------------------------------------------------
// replace --multiline
// ---------------------------------------------------------------------------

#[test]
fn test_replace_multiline_regex() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("code.rs");
    fs::write(&file, "fn main() {\n    println!(\"hi\");\n}\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .arg("replace")
        .arg("--regex")
        .arg("--multiline")
        .arg(r"fn main\(\) \{.*\}")
        .arg("--new")
        .arg("fn main() { /* replaced */ }")
        .arg(&file)
        .arg("--apply")
        .assert()
        .code(0);

    let content = fs::read_to_string(&file).unwrap();
    assert!(
        content.contains("/* replaced */"),
        "multiline replace should span newlines"
    );
}

/// Content-mode `$` must match CRLF line ends the same way search does (#2325).
#[test]
fn test_replace_regex_dollar_keeps_crlf() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("crlf.txt");
    fs::write(&file, b"end\r\nnext\r\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .args(["replace", "end$", "--new", "END", "--regex", "--apply"])
        .arg(&file)
        .assert()
        .code(0);

    assert_eq!(fs::read(&file).unwrap(), b"END\r\nnext\r\n");
}

#[test]
fn test_replace_regex_caret_keeps_utf8_bom_crlf() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("bom.txt");
    fs::write(&file, b"\xef\xbb\xbfend\r\nnext\r\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .args(["replace", "^end", "--new", "END", "--regex", "--apply"])
        .arg(&file)
        .assert()
        .code(0);

    assert_eq!(fs::read(&file).unwrap(), b"\xef\xbb\xbfEND\r\nnext\r\n");
}

#[test]
fn test_replace_regex_dollar_on_cr_only() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("cr.txt");
    fs::write(&file, b"end\r").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .args(["replace", "end$", "--new", "END", "--regex", "--apply"])
        .arg(&file)
        .assert()
        .code(0);

    assert_eq!(fs::read(&file).unwrap(), b"END");
}

/// Mid-file lone CR is a line end for search `$`; replace must agree (#2338).
#[test]
fn test_replace_regex_dollar_mid_file_cr() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("cr.txt");
    fs::write(&file, b"end\rnext\r").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .args(["replace", "end$", "--new", "END", "--regex", "--apply"])
        .arg(&file)
        .assert()
        .code(0);

    assert_eq!(fs::read(&file).unwrap(), b"END\rnext\r");
}

#[test]
fn test_replace_regex_caret_mid_file_cr() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("cr.txt");
    fs::write(&file, b"aaa\rbbb\r").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .args(["replace", "^bbb", "--new", "BBB", "--regex", "--apply"])
        .arg(&file)
        .assert()
        .code(0);

    assert_eq!(fs::read(&file).unwrap(), b"aaa\rBBB\r");
}

// ---------------------------------------------------------------------------
// replace --whole-line, --range, --collapse-blanks
// ---------------------------------------------------------------------------

#[test]
fn test_replace_whole_line_deletes_matching_lines() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("code.rs");
    fs::write(
        &file,
        "fn main() {\n    let _x = foo();\n    let y = bar();\n    let _z = baz();\n}\n",
    )
    .unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .arg("replace")
        .arg("let _")
        .arg("--whole-line")
        .arg("--new")
        .arg("")
        .arg(file.to_str().unwrap())
        .arg("--apply")
        .assert()
        .code(0);

    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        "fn main() {\n    let y = bar();\n}\n"
    );
}

#[test]
fn test_replace_whole_line_with_range() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("data.txt");
    fs::write(&file, "aaa\nbbb\nccc\nbbb\neee\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .arg("replace")
        .arg("bbb")
        .arg("--whole-line")
        .arg("--range")
        .arg("1:3")
        .arg("--new")
        .arg("")
        .arg(file.to_str().unwrap())
        .arg("--apply")
        .assert()
        .code(0);

    assert_eq!(fs::read_to_string(&file).unwrap(), "aaa\nccc\nbbb\neee\n");
}

#[test]
fn test_replace_collapse_blanks_after_whole_line_delete() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("data.txt");
    // Two blank lines surround "remove"; deleting it leaves consecutive blanks.
    fs::write(&file, "keep\n\nremove\n\nalso keep\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .arg("replace")
        .arg("remove")
        .arg("--whole-line")
        .arg("--new")
        .arg("")
        .arg("--collapse-blanks")
        .arg(file.to_str().unwrap())
        .arg("--apply")
        .assert()
        .code(0);

    assert_eq!(fs::read_to_string(&file).unwrap(), "keep\n\nalso keep\n");
}

#[test]
fn test_replace_range_requires_whole_line() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("data.txt");
    fs::write(&file, "hello\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .arg("replace")
        .arg("hello")
        .arg("--range")
        .arg("1:5")
        .arg("--new")
        .arg("hi")
        .arg(file.to_str().unwrap())
        .assert()
        .code(1)
        .stderr(predicate::str::contains("range requires whole_line"));

    assert_eq!(fs::read_to_string(&file).unwrap(), "hello\n");
}

#[test]
fn test_replace_check_exits_2() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("test.txt");
    fs::write(&file, "hello world\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .arg("replace")
        .arg("hello")
        .arg("--new")
        .arg("hi")
        .arg(&file)
        .arg("--check")
        .assert()
        .code(2);

    let content = fs::read_to_string(&file).unwrap();
    assert_eq!(
        content, "hello world\n",
        "file should be unchanged in --check mode"
    );
}

#[test]
fn test_replace_json_check_output() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("file.txt"), "hello world\n").unwrap();

    let result = Command::cargo_bin("patchloom")
        .unwrap()
        .arg("--json")
        .arg("replace")
        .arg("hello")
        .arg("--new")
        .arg("bye")
        .arg("--check")
        .arg(dir.path())
        .assert()
        .code(2); // CHANGES_DETECTED

    let output = result.get_output();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let v: serde_json::Value = serde_json::from_str(&stdout).expect("stdout should be valid JSON");
    assert_eq!(v["ok"], serde_json::json!(true));
    assert!(v["files"].is_array(), "files should list affected paths");
}

#[test]
fn test_replace_jsonl_check_output() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("a.txt"), "hello world\n").unwrap();
    fs::write(dir.path().join("b.txt"), "hello again\n").unwrap();

    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .arg("--jsonl")
        .arg("replace")
        .arg("hello")
        .arg("--new")
        .arg("bye")
        .arg("--check")
        .arg(dir.path())
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(2));

    let stdout = String::from_utf8_lossy(&output.stdout);
    let lines: Vec<serde_json::Value> = stdout
        .lines()
        .filter(|l| !l.is_empty())
        .map(|l| serde_json::from_str(l).expect("each line should be valid JSON"))
        .collect();

    // Multi-file jsonl may append a type:summary trailer (#1799).
    let file_lines: Vec<_> = lines
        .iter()
        .filter(|l| l.get("type").and_then(|t| t.as_str()) != Some("summary"))
        .collect();
    assert_eq!(
        file_lines.len(),
        2,
        "should have one JSONL line per matched file: {lines:?}"
    );
    for line in &file_lines {
        assert!(line["path"].is_string());
        assert!(line["match_count"].as_u64().unwrap() >= 1);
    }
}

// ---------------------------------------------------------------------------
// CLI flags
// ---------------------------------------------------------------------------

#[test]
fn test_replace_no_match_without_if_exists_exits_3() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("test.txt");
    fs::write(&file, "some content\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .arg("replace")
        .arg("nonexistent_pattern_xyz")
        .arg("--new")
        .arg("new")
        .arg(&file)
        .arg("--apply")
        .assert()
        .code(3);
}

#[test]
fn test_replace_no_match_text_mode_emits_stderr() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("test.txt");
    fs::write(&file, "some content\n").unwrap();

    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .arg("replace")
        .arg("nonexistent_xyz")
        .arg("--new")
        .arg("new")
        .arg(file.to_str().unwrap())
        .arg("--apply")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("no matches"),
        "stderr should contain 'no matches' but was: {stderr}"
    );
}

#[test]
fn test_replace_no_match_quiet_suppresses_stderr() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("test.txt");
    fs::write(&file, "some content\n").unwrap();

    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .arg("--quiet")
        .arg("replace")
        .arg("nonexistent_xyz")
        .arg("--new")
        .arg("new")
        .arg(file.to_str().unwrap())
        .arg("--apply")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !stderr.contains("no matches"),
        "stderr should be suppressed with --quiet but was: {stderr}"
    );
}

#[test]
fn test_replace_no_match_files_from_mentions_files_from_not_dot() {
    // Existing file, pattern miss: soft no_matches. Missing list entries are not_found.
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("a.txt"), "hello\n").unwrap();
    fs::write(dir.path().join("list.txt"), "a.txt\n").unwrap();

    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .arg("--cwd")
        .arg(dir.path())
        .arg("--files-from")
        .arg("list.txt")
        .arg("replace")
        .arg("zzz_no_match_zzz")
        .arg("--new")
        .arg("bye")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("no matches") && stderr.contains("--files-from"),
        "stderr should mention --files-from: {stderr}"
    );
    assert!(
        !stderr.contains("in ."),
        "must not claim workspace root when using --files-from: {stderr}"
    );
}

#[test]
fn test_replace_empty_files_from_does_not_mutate_workspace() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("a.txt");
    fs::write(&file, "unique_replace_token\n").unwrap();
    fs::write(dir.path().join("empty.txt"), "").unwrap();

    // Empty path list is invalid_input (exit 1), not pattern no_matches (#1796).
    Command::cargo_bin("patchloom")
        .unwrap()
        .arg("--cwd")
        .arg(dir.path())
        .arg("--files-from")
        .arg("empty.txt")
        .arg("replace")
        .arg("unique_replace_token")
        .arg("--new")
        .arg("CHANGED")
        .arg("--apply")
        .assert()
        .code(1);

    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        "unique_replace_token\n",
        "empty files-from must not fall back to walking workspace"
    );
}

/// #1796: empty --files-from must not claim pattern no_matches.
#[test]
fn test_replace_empty_files_from_json_is_invalid_input() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("only.txt"), "a=1\n").unwrap();
    fs::write(dir.path().join("empty.txt"), "").unwrap();

    let out = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--json", "--cwd"])
        .arg(dir.path())
        .args([
            "--files-from",
            "empty.txt",
            "replace",
            "a=1",
            "--new",
            "a=2",
            "--apply",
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
    assert_eq!(v["ok"], false, "{v}");
    assert_eq!(v["error_kind"], "invalid_input", "{v}");
    assert!(
        v["error"]
            .as_str()
            .unwrap_or("")
            .contains("empty --files-from"),
        "must blame empty list, not pattern: {v}"
    );
}

/// #1796: empty stdin --files-from - is the same invalid_input contract.
#[test]
fn test_replace_empty_files_from_stdin_json_is_invalid_input() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("only.txt"), "a=1\n").unwrap();

    let out = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--json", "--cwd"])
        .arg(dir.path())
        .args([
            "--files-from",
            "-",
            "replace",
            "a=1",
            "--new",
            "a=2",
            "--apply",
        ])
        .write_stdin("")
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
    assert!(
        v["error"]
            .as_str()
            .unwrap_or("")
            .contains("empty --files-from"),
        "{v}"
    );
}

#[test]
fn test_replace_ambiguous_match_text_mode_emits_stderr() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("test.txt");
    fs::write(&file, "aaa bbb aaa\n").unwrap();

    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .arg("replace")
        .arg("aaa")
        .arg("--new")
        .arg("ccc")
        .arg("--unique")
        .arg(file.to_str().unwrap())
        .arg("--apply")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(5)); // AMBIGUOUS
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("ambiguous match"),
        "stderr should contain 'ambiguous match' but was: {stderr}"
    );
}

#[test]
fn test_replace_ambiguous_match_quiet_suppresses_stderr() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("test.txt");
    fs::write(&file, "aaa bbb aaa\n").unwrap();

    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .arg("--quiet")
        .arg("replace")
        .arg("aaa")
        .arg("--new")
        .arg("ccc")
        .arg("--unique")
        .arg(file.to_str().unwrap())
        .arg("--apply")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(5)); // AMBIGUOUS
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !stderr.contains("ambiguous match"),
        "stderr should be suppressed with --quiet but was: {stderr}"
    );
}

#[test]
fn test_replace_ambiguous_match_json_suppresses_stderr() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("test.txt");
    fs::write(&file, "aaa bbb aaa\n").unwrap();

    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .arg("--json")
        .arg("replace")
        .arg("aaa")
        .arg("--new")
        .arg("ccc")
        .arg("--unique")
        .arg(file.to_str().unwrap())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(5));
    let v: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(v["error_kind"], "ambiguous", "{v}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !stderr.contains("ambiguous match"),
        "stderr should be suppressed with --json but was: {stderr}"
    );
}

#[test]
fn test_replace_context_no_match_text_mode_emits_stderr() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("test.txt");
    fs::write(&file, "line one\nline two\nline three\n").unwrap();

    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .arg("replace")
        .arg("nonexistent_xyz")
        .arg("--new")
        .arg("replaced")
        .arg("--before-context")
        .arg("line one")
        .arg(file.to_str().unwrap())
        .arg("--apply")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("no matches"),
        "stderr should contain 'no matches' but was: {stderr}"
    );
}

#[test]
fn test_replace_normalize_eol_lf() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("crlf.txt");
    fs::write(&file, "old\r\ncontent\r\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .arg("replace")
        .arg("old")
        .arg("--new")
        .arg("new")
        .arg("--normalize-eol")
        .arg("lf")
        .arg(&file)
        .arg("--apply")
        .assert()
        .code(0);

    let content = fs::read(&file).unwrap();
    assert!(
        !content.windows(2).any(|w| w == b"\r\n"),
        "CRLF should be normalized to LF"
    );
    assert!(
        content.windows(3).any(|w| w == b"new"),
        "replacement should be applied"
    );
}

#[test]
fn test_replace_directory_modifies_all_matching_files() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("a.txt"), "hello world\n").unwrap();
    fs::write(dir.path().join("b.txt"), "hello again\n").unwrap();
    fs::write(dir.path().join("c.txt"), "no match here\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .arg("replace")
        .arg("hello")
        .arg("--new")
        .arg("bye")
        .arg(dir.path())
        .arg("--apply")
        .assert()
        .code(0);

    assert_eq!(
        fs::read_to_string(dir.path().join("a.txt")).unwrap(),
        "bye world\n",
        "a.txt should have hello replaced with bye"
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("b.txt")).unwrap(),
        "bye again\n",
        "b.txt should have hello replaced with bye"
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("c.txt")).unwrap(),
        "no match here\n",
        "file without match should be untouched"
    );
}

// ---------------------------------------------------------------------------
// --files-from error on bad path
// ---------------------------------------------------------------------------

#[test]
fn test_replace_nth_replaces_only_nth_occurrence() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("test.txt");
    fs::write(&file, "foo bar foo baz foo\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .arg("replace")
        .arg("foo")
        .arg("--new")
        .arg("REPLACED")
        .arg("--nth")
        .arg("2")
        .arg("--apply")
        .arg(file.to_str().unwrap())
        .assert()
        .code(0);

    let content = fs::read_to_string(&file).unwrap();
    assert_eq!(content, "foo bar REPLACED baz foo\n");
}

#[test]
fn test_replace_nth_zero_rejected() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("test.txt");
    fs::write(&file, "hello world\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .arg("replace")
        .arg("hello")
        .arg("--new")
        .arg("hi")
        .arg("--nth")
        .arg("0")
        .arg("--apply")
        .arg(file.to_str().unwrap())
        .assert()
        .code(1)
        .stderr(predicates::str::contains("1-based"));

    // File must be unchanged.
    let content = fs::read_to_string(&file).unwrap();
    assert_eq!(content, "hello world\n");
}

#[test]
fn test_replace_nth_no_match_when_out_of_range() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("test.txt");
    fs::write(&file, "foo bar\n").unwrap();

    // nth past last match is invalid_input (not "no matches for pattern"), so
    // agents can distinguish out-of-range nth from a missing pattern.
    Command::cargo_bin("patchloom")
        .unwrap()
        .arg("replace")
        .arg("foo")
        .arg("--new")
        .arg("REPLACED")
        .arg("--nth")
        .arg("5")
        .arg("--apply")
        .arg(file.to_str().unwrap())
        .assert()
        .code(1)
        .stderr(predicates::str::contains("nth 5 is out of range"))
        .stderr(predicates::str::contains("matches 1 time"));

    // File unchanged.
    assert_eq!(fs::read_to_string(&file).unwrap(), "foo bar\n");
}

#[test]
fn test_replace_nth_out_of_range_json() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("test.txt");
    fs::write(&file, "a\na\n").unwrap();

    let out = Command::cargo_bin("patchloom")
        .unwrap()
        .args([
            "--json",
            "replace",
            "a",
            "--new",
            "X",
            "--nth",
            "5",
            file.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(json["ok"], false);
    assert_eq!(json["error_kind"], "invalid_input");
    let err = json["error"].as_str().unwrap_or("");
    assert!(
        err.contains("nth 5 is out of range") && err.contains("matches 2 times"),
        "got: {err}"
    );
}

/// Whole-line mode counts matching lines, not substring occurrences.
#[test]
fn test_replace_whole_line_nth_out_of_range_counts_lines() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("t.txt");
    // Two lines contain "a", but three substring occurrences.
    fs::write(&file, "a a\na\n").unwrap();

    let out = Command::cargo_bin("patchloom")
        .unwrap()
        .args([
            "--json",
            "replace",
            "a",
            "--new",
            "X",
            "-L",
            "--nth",
            "3",
            file.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(1),
        "stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(json["error_kind"], "invalid_input");
    let err = json["error"].as_str().unwrap_or("");
    assert!(
        err.contains("nth 3 is out of range") && err.contains("matches 2 times"),
        "whole-line nth must count lines not substrings: {err}"
    );
}

/// Whole-line + range: nth candidates are limited to the line range.
#[test]
fn test_replace_whole_line_range_nth_out_of_range() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("r.txt");
    fs::write(&file, "a\nb\na\na\nc\n").unwrap();

    let out = Command::cargo_bin("patchloom")
        .unwrap()
        .args([
            "--json",
            "replace",
            "a",
            "--new",
            "X",
            "-L",
            "--range",
            "2:4",
            "--nth",
            "3",
            file.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(json["error_kind"], "invalid_input");
    let err = json["error"].as_str().unwrap_or("");
    assert!(
        err.contains("nth 3 is out of range") && err.contains("matches 2 times"),
        "range-limited whole-line nth count: {err}"
    );
}

#[test]
fn test_replace_insert_before() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("code.rs");
    fs::write(&file, "    /// Doc comment.\n    pub field: bool,\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .arg("replace")
        .arg("    /// Doc comment.")
        .arg("--insert-before")
        .arg("    // marker\n")
        .arg(file.to_str().unwrap())
        .arg("--apply")
        .assert()
        .code(0);

    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        "    // marker\n    /// Doc comment.\n    pub field: bool,\n"
    );
}

#[test]
fn test_replace_insert_after() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("code.rs");
    // Whole-line anchor + leading-space payload → line-oriented insert (#1885).
    fs::write(&file, "line1\nanchor\nline3\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .arg("replace")
        .arg("anchor")
        .arg("--insert-after")
        .arg(" // tagged")
        .arg(file.to_str().unwrap())
        .arg("--apply")
        .assert()
        .code(0);

    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        "line1\nanchor\n // tagged\nline3\n"
    );
}

/// #2209 sibling: `--insert-after` payload that already ends in a newline
/// must not insert a blank line (same wrap as apply-fragment `--after`).
#[test]
fn test_replace_insert_after_trailing_nl_does_not_add_blank_line() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("code.rs");
    fs::write(&file, "fn foo() {\n  a();\n}\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .arg("replace")
        .arg("fn foo() {")
        .arg("--insert-after")
        .arg("  bar();\n")
        .arg(file.to_str().unwrap())
        .arg("--apply")
        .assert()
        .code(0);

    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        "fn foo() {\n  bar();\n  a();\n}\n"
    );
}

#[test]
fn test_replace_insert_after_midline_bare_stays_exact() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("code.rs");
    fs::write(&file, "line1\nxx anchor yy\nline3\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .arg("replace")
        .arg("anchor")
        .arg("--insert-after")
        .arg("X")
        .arg(file.to_str().unwrap())
        .arg("--apply")
        .assert()
        .code(0);

    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        "line1\nxx anchorX yy\nline3\n"
    );
}

#[test]
fn test_replace_insert_before_with_regex() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("data.txt");
    fs::write(&file, "aaa\nbbb\nccc\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .arg("replace")
        .arg("b+")
        .arg("--regex")
        .arg("--insert-before")
        .arg("X")
        .arg(file.to_str().unwrap())
        .arg("--apply")
        .assert()
        .code(0);

    assert_eq!(fs::read_to_string(&file).unwrap(), "aaa\nXbbb\nccc\n");
}

#[test]
fn test_replace_insert_after_with_regex() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("data.txt");
    fs::write(&file, "aaa\nbbb\nccc\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .arg("replace")
        .arg("b+")
        .arg("--regex")
        .arg("--insert-after")
        .arg("X")
        .arg(file.to_str().unwrap())
        .arg("--apply")
        .assert()
        .code(0);

    assert_eq!(fs::read_to_string(&file).unwrap(), "aaa\nbbbX\nccc\n");
}

#[test]
fn test_replace_insert_before_nth() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("data.txt");
    fs::write(&file, "x a x a x\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .arg("replace")
        .arg("a")
        .arg("--insert-before")
        .arg("[")
        .arg("--nth")
        .arg("2")
        .arg(file.to_str().unwrap())
        .arg("--apply")
        .assert()
        .code(0);

    assert_eq!(fs::read_to_string(&file).unwrap(), "x a x [a x\n");
}

#[test]
fn test_replace_insert_after_nth() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("data.txt");
    fs::write(&file, "x a x a x\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .arg("replace")
        .arg("a")
        .arg("--insert-after")
        .arg("]")
        .arg("--nth")
        .arg("2")
        .arg(file.to_str().unwrap())
        .arg("--apply")
        .assert()
        .code(0);

    assert_eq!(fs::read_to_string(&file).unwrap(), "x a x a] x\n");
}

#[test]
fn test_replace_insert_before_and_to_conflict() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("data.txt");
    fs::write(&file, "hello\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .arg("replace")
        .arg("hello")
        .arg("--new")
        .arg("world")
        .arg("--insert-before")
        .arg("X")
        .arg(file.to_str().unwrap())
        .arg("--apply")
        .assert()
        .code(1)
        .stderr(
            predicate::str::contains("--new").and(predicate::str::contains(
                "cannot be combined with --insert-before",
            )),
        );
}

/// #1829: missing replacement mode names CLI flags, not internal field 'to'.
#[test]
fn test_replace_missing_mode_error_names_cli_new_flag() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("f.txt");
    fs::write(&file, "a=1\n").unwrap();

    // Classic agent habit: positional OLD NEW PATH (NEW is not a mode).
    let output = patchloom_in(dir.path())
        .args(["--json", "replace", "a=1", "a=2", "f.txt", "--apply"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let parsed: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(parsed["ok"], false, "{parsed}");
    assert_eq!(parsed["error_kind"], "invalid_input", "{parsed}");
    let err = parsed["error"].as_str().unwrap_or("");
    assert!(
        err.contains("--new") && err.contains("--insert-before") && err.contains("--insert-after"),
        "must name CLI flags (#1829): {err}"
    );
    assert!(
        !err.contains("one of 'to'"),
        "must not lead with internal field 'to': {err}"
    );
    assert!(
        err.contains("not positional") || err.contains("--new NEW"),
        "should hint correct usage: {err}"
    );
}

#[test]
fn test_replace_case_insensitive() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("test.txt");
    fs::write(&file, "Hello HELLO hello\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .arg("replace")
        .arg("hello")
        .arg("--new")
        .arg("HI")
        .arg("-i")
        .arg("--apply")
        .arg(file.to_str().unwrap())
        .assert()
        .code(0);

    let content = fs::read_to_string(&file).unwrap();
    assert_eq!(content, "HI HI HI\n");
}

#[test]
fn test_replace_nth_regex_replaces_only_nth() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("test.txt");
    fs::write(&file, "v1.0 and v2.0 and v3.0\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .arg("replace")
        .arg("--regex")
        .arg(r"v\d+\.\d+")
        .arg("--new")
        .arg("vX.Y")
        .arg("--nth")
        .arg("2")
        .arg("--apply")
        .arg(file.to_str().unwrap())
        .assert()
        .code(0);

    let content = fs::read_to_string(&file).unwrap();
    assert_eq!(content, "v1.0 and vX.Y and v3.0\n");
}

#[test]
fn test_replace_skips_binary_files() {
    let dir = TempDir::new().unwrap();
    let text_file = dir.path().join("text.txt");
    fs::write(&text_file, "old value\n").unwrap();
    // Binary file with the same target text.
    let bin_file = dir.path().join("data.bin");
    let mut bin_content = b"old value".to_vec();
    bin_content.push(0);
    bin_content.extend_from_slice(b" more data");
    fs::write(&bin_file, &bin_content).unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .arg("replace")
        .arg("old value")
        .arg("--new")
        .arg("new value")
        .arg(dir.path().to_str().unwrap())
        .arg("--apply")
        .assert()
        .code(0);

    let text_content = fs::read_to_string(&text_file).unwrap();
    assert_eq!(text_content, "new value\n");

    // Binary file should be untouched.
    let bin_after = fs::read(&bin_file).unwrap();
    assert_eq!(bin_after, bin_content, "binary file should not be modified");
}

#[test]
fn test_replace_skips_invalid_utf8_files() {
    let dir = TempDir::new().unwrap();
    let text_file = dir.path().join("text.txt");
    fs::write(&text_file, "old value\n").unwrap();

    let invalid_file = dir.path().join("invalid.txt");
    let invalid_content = b"old value\xff trailing".to_vec();
    fs::write(&invalid_file, &invalid_content).unwrap();

    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .arg("replace")
        .arg("old value")
        .arg("--new")
        .arg("new value")
        .arg(dir.path().to_str().unwrap())
        .arg("--apply")
        .output()
        .unwrap();

    assert!(output.status.success());

    let text_content = fs::read_to_string(&text_file).unwrap();
    assert_eq!(text_content, "new value\n");

    let invalid_after = fs::read(&invalid_file).unwrap();
    assert_eq!(
        invalid_after, invalid_content,
        "invalid UTF-8 file should not be modified"
    );

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("invalid.txt (invalid UTF-8)"),
        "expected replace invalid UTF-8 warning, got: {stderr}"
    );
}

#[test]
fn test_replace_apply_creates_backup_session() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("test.txt");
    fs::write(&file, "hello world\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .arg("replace")
        .arg("hello")
        .arg("--new")
        .arg("goodbye")
        .arg("--apply")
        .arg("--cwd")
        .arg(dir.path())
        .arg(file.to_str().unwrap())
        .assert()
        .code(0);

    // A backup session directory should exist under .patchloom/backups/.
    let backup_dir = dir.path().join(".patchloom/backups");
    assert!(backup_dir.exists(), "backup directory should be created");

    let sessions: Vec<_> = fs::read_dir(&backup_dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.path().is_dir())
        .collect();
    assert_eq!(sessions.len(), 1, "exactly one backup session expected");

    // The session should contain a manifest.json.
    let manifest = sessions[0].path().join("manifest.json");
    assert!(manifest.exists(), "manifest.json should exist in session");
}

#[test]
fn test_replace_apply_prunes_old_backup_sessions() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("test.txt");
    fs::write(&file, "aaa\n").unwrap();

    // Create a fake old backup session with a timestamp 8 days in the past.
    // Pruning uses the nanos prefix of the session dir (nanos_pid_seq).
    let eight_days_ago = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        - std::time::Duration::from_secs(8 * 24 * 60 * 60);
    let old_ts = format!("{}_0", eight_days_ago.as_nanos());
    let old_session = dir.path().join(format!(".patchloom/backups/{old_ts}"));
    fs::create_dir_all(&old_session).unwrap();
    fs::write(
        old_session.join("manifest.json"),
        r#"{"timestamp":"old","entries":[]}"#,
    )
    .unwrap();

    // Now run a replace --apply, which creates a new session and prunes old ones.
    Command::cargo_bin("patchloom")
        .unwrap()
        .arg("replace")
        .arg("aaa")
        .arg("--new")
        .arg("bbb")
        .arg("--apply")
        .arg("--cwd")
        .arg(dir.path())
        .arg(file.to_str().unwrap())
        .assert()
        .code(0);

    let backup_dir = dir.path().join(".patchloom/backups");
    let sessions: Vec<_> = fs::read_dir(&backup_dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.path().is_dir())
        .collect();

    // The old session should have been pruned; only the new one remains.
    assert_eq!(
        sessions.len(),
        1,
        "old session should be pruned, only the new one remains"
    );
    assert!(
        !old_session.exists(),
        "the old_session directory should be removed"
    );
}

#[test]
fn test_replace_apply_keeps_recent_backup_sessions() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("test.txt");
    fs::write(&file, "first\n").unwrap();

    // First apply creates a backup.
    Command::cargo_bin("patchloom")
        .unwrap()
        .arg("replace")
        .arg("first")
        .arg("--new")
        .arg("second")
        .arg("--apply")
        .arg("--cwd")
        .arg(dir.path())
        .arg(file.to_str().unwrap())
        .assert()
        .code(0);

    // Small delay to ensure different timestamps.
    std::thread::sleep(std::time::Duration::from_millis(10));

    // Second apply creates another backup. Both are recent.
    Command::cargo_bin("patchloom")
        .unwrap()
        .arg("replace")
        .arg("second")
        .arg("--new")
        .arg("third")
        .arg("--apply")
        .arg("--cwd")
        .arg(dir.path())
        .arg(file.to_str().unwrap())
        .assert()
        .code(0);

    let backup_dir = dir.path().join(".patchloom/backups");
    let sessions: Vec<_> = fs::read_dir(&backup_dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.path().is_dir())
        .collect();

    // Both sessions are recent; neither should be pruned.
    assert_eq!(
        sessions.len(),
        2,
        "both recent backup sessions should be kept"
    );
}

#[cfg(unix)]
#[test]
fn test_replace_follows_symlink_within_cwd() {
    let dir = TempDir::new().unwrap();
    let real_file = dir.path().join("real.txt");
    fs::write(&real_file, "hello world\n").unwrap();
    let link = dir.path().join("link.txt");
    std::os::unix::fs::symlink(&real_file, &link).unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .arg("replace")
        .arg("hello")
        .arg("--new")
        .arg("goodbye")
        .arg("--apply")
        .arg(&link)
        .assert()
        .code(0);

    // #1230: atomic_write resolves the symlink and updates the target; the
    // link path remains a symlink.
    assert!(
        link.is_symlink(),
        "replace --apply through a symlink must preserve the symlink entry"
    );
    assert_eq!(fs::read_to_string(&real_file).unwrap(), "goodbye world\n");
    assert_eq!(fs::read_to_string(&link).unwrap(), "goodbye world\n");
}

/// CLI Apply through one path of a hardlinked pair must update both (#1733).
#[cfg(unix)]
#[test]
fn test_replace_apply_preserves_hardlinks() {
    use std::os::unix::fs::MetadataExt;

    let dir = TempDir::new().unwrap();
    let a = dir.path().join("a.txt");
    let b = dir.path().join("b.txt");
    fs::write(&a, "shared line\n").unwrap();
    fs::hard_link(&a, &b).unwrap();
    let before_ino = fs::metadata(&a).unwrap().ino();
    assert_eq!(fs::metadata(&a).unwrap().nlink(), 2);

    Command::cargo_bin("patchloom")
        .unwrap()
        .arg("replace")
        .arg("shared line")
        .arg("--new")
        .arg("changed line")
        .arg("--apply")
        .arg(&a)
        .assert()
        .code(0);

    assert_eq!(fs::read_to_string(&a).unwrap(), "changed line\n");
    assert_eq!(
        fs::read_to_string(&b).unwrap(),
        "changed line\n",
        "sibling hardlink must see the same content after replace --apply"
    );
    let meta_a = fs::metadata(&a).unwrap();
    let meta_b = fs::metadata(&b).unwrap();
    assert_eq!(meta_a.ino(), before_ino, "inode must be preserved");
    assert_eq!(meta_b.ino(), before_ino);
    assert!(
        meta_a.nlink() > 1,
        "nlink must stay > 1, got {}",
        meta_a.nlink()
    );
}

#[cfg(unix)]
#[test]
fn test_replace_apply_readonly_dir_fails_gracefully() {
    use std::os::unix::fs::PermissionsExt;

    let dir = TempDir::new().unwrap();
    let sub = dir.path().join("locked");
    fs::create_dir(&sub).unwrap();
    let file = sub.join("target.txt");
    fs::write(&file, "hello world\n").unwrap();
    if !readonly_dir_blocks_writes(&sub) {
        return;
    }

    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .arg("replace")
        .arg("hello")
        .arg("--new")
        .arg("goodbye")
        .arg("--apply")
        .arg(&file)
        .output()
        .unwrap();

    // Should fail (exit code 1), not panic.
    assert_ne!(
        output.status.code(),
        Some(0),
        "write in readonly dir should fail"
    );
    // File should be unchanged.
    let content = fs::read_to_string(&file).unwrap();
    assert_eq!(content, "hello world\n");

    // Restore for cleanup.
    fs::set_permissions(&sub, fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn test_replace_format_flag_runs_after_apply() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("f.txt");
    fs::write(&file, "aaa\n").unwrap();
    let marker = dir.path().join("format_ran.marker");

    patchloom_in(dir.path())
        .args([
            "replace",
            "aaa",
            "--new",
            "bbb",
            "--apply",
            "--format",
            &shell_touch(&marker),
        ])
        .assert()
        .code(0);

    assert!(
        marker.exists(),
        "--format command should have created the marker file"
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), "bbb\n");
}

#[test]
fn test_replace_format_flag_skipped_in_diff_mode() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("f.txt");
    fs::write(&file, "aaa\n").unwrap();
    let marker = dir.path().join("format_ran.marker");

    patchloom_in(dir.path())
        .args([
            "replace",
            "aaa",
            "--new",
            "bbb",
            "--format",
            &shell_touch(&marker),
        ])
        .assert()
        .code(2); // CHANGES_DETECTED: preview mode, not applied

    assert!(
        !marker.exists(),
        "--format should NOT run in diff-only mode"
    );
}

#[test]
fn test_replace_format_failure_json_error_kind() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("f.txt");
    fs::write(&file, "aaa\n").unwrap();

    let output = patchloom_in(dir.path())
        .args([
            "--json", "replace", "aaa", "--new", "bbb", "--apply", "--format", "false",
        ])
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(1));
    let parsed: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(parsed["ok"], false);
    assert_eq!(
        parsed["error_kind"], "format_failed",
        "standalone replace --format failure should set error_kind: {parsed}"
    );
    assert!(
        parsed["backup_session"]
            .as_str()
            .is_some_and(|s| !s.is_empty()),
        "format_failed after write must expose backup_session for undo: {parsed}"
    );
    assert!(
        parsed["error"]
            .as_str()
            .unwrap_or("")
            .contains("backup session"),
        "error text should mention backup session: {parsed}"
    );
    // Write still applied before format failure (#1795 / #1831).
    assert_eq!(fs::read_to_string(&file).unwrap(), "bbb\n");
    assert_eq!(
        parsed["applied"], true,
        "canonical applied when write landed: {parsed}"
    );
    assert_eq!(
        parsed["write_applied"], true,
        "deprecated alias retained: {parsed}"
    );
    assert_eq!(parsed["files_changed"], 1, "{parsed}");
    let files = parsed["files"]
        .as_array()
        .expect("files list on format_failed");
    assert!(
        files.iter().any(|f| f["path"].as_str() == Some("f.txt")),
        "format_failed must list written paths: {parsed}"
    );
}

/// #1795: multi-file format_failed JSON lists every written path.
#[test]
fn test_replace_format_failure_json_lists_multi_file_paths() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("a.txt"), "a=1\n").unwrap();
    fs::write(dir.path().join("b.txt"), "a=1\n").unwrap();

    let output = patchloom_in(dir.path())
        .args([
            "--json", "replace", "a=1", "--new", "a=2", "a.txt", "b.txt", "--apply", "--format",
            "false",
        ])
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(1));
    let parsed: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(parsed["ok"], false);
    assert_eq!(parsed["error_kind"], "format_failed", "{parsed}");
    assert!(
        parsed["backup_session"]
            .as_str()
            .is_some_and(|s| !s.is_empty()),
        "{parsed}"
    );
    assert_eq!(
        parsed["applied"], true,
        "canonical applied when write landed (#1831): {parsed}"
    );
    assert_eq!(
        parsed["write_applied"], true,
        "deprecated alias retained: {parsed}"
    );
    assert_eq!(parsed["files_changed"], 2, "{parsed}");
    let files = parsed["files"].as_array().expect("files");
    let paths: Vec<&str> = files.iter().filter_map(|f| f["path"].as_str()).collect();
    assert!(paths.contains(&"a.txt"), "{parsed}");
    assert!(paths.contains(&"b.txt"), "{parsed}");
    assert_eq!(
        fs::read_to_string(dir.path().join("a.txt")).unwrap(),
        "a=2\n"
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("b.txt")).unwrap(),
        "a=2\n"
    );
}

#[test]
fn test_replace_before_context_disambiguates() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("f.txt");
    // Two identical "port = 8080" lines; before_context picks the right one.
    fs::write(&file, "[server]\nport = 8080\n\n[database]\nport = 8080\n").unwrap();

    patchloom_in(dir.path())
        .arg("replace")
        .arg("port = 8080")
        .arg("--new")
        .arg("port = 9090")
        .arg("--before-context")
        .arg("[database]")
        .arg(file.to_str().unwrap())
        .arg("--apply")
        .assert()
        .code(0);

    let result = fs::read_to_string(&file).unwrap();
    assert!(
        result.contains("[server]\nport = 8080"),
        "server port should be unchanged: {result}"
    );
    assert!(
        result.contains("[database]\nport = 9090"),
        "database port should be updated: {result}"
    );
}

#[test]
fn test_replace_after_context_disambiguates() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("f.txt");
    fs::write(
        &file,
        "name = alpha\nrole = admin\n\nname = beta\nrole = user\n",
    )
    .unwrap();

    patchloom_in(dir.path())
        .arg("replace")
        .arg("name = alpha")
        .arg("--new")
        .arg("name = gamma")
        .arg("--after-context")
        .arg("role = admin")
        .arg(file.to_str().unwrap())
        .arg("--apply")
        .assert()
        .code(0);

    let result = fs::read_to_string(&file).unwrap();
    assert!(
        result.contains("name = gamma\nrole = admin"),
        "first name should be updated: {result}"
    );
    assert!(
        result.contains("name = beta"),
        "second name should be unchanged: {result}"
    );
}

#[test]
fn test_replace_context_or_fuzzy_expands_cwd_when_paths_omitted() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("f.txt"), "hello\n").unwrap();

    // No positional paths: fuzzy/context path expands cwd (same as ordinary replace).
    patchloom_in(dir.path())
        .arg("replace")
        .arg("hello")
        .arg("--new")
        .arg("world")
        .arg("--before-context")
        .arg("ctx")
        .arg("--apply")
        .assert()
        .code(0);
    assert_eq!(
        fs::read_to_string(dir.path().join("f.txt")).unwrap(),
        "world\n"
    );
}

#[test]
fn test_replace_context_in_tx_plan() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("conf.ini");
    fs::write(&file, "[a]\nval = 1\n\n[b]\nval = 1\n").unwrap();

    let plan = dir.path().join("plan.json");
    fs::write(
        &plan,
        format!(
            r#"{{"version":1,"operations":[{{"op":"replace","path":"{}","old":"val = 1","new":"val = 2","before_context":"[b]"}}]}}"#,
            portable_path_str(&file)
        ),
    )
    .unwrap();

    patchloom_in(dir.path())
        .arg("tx")
        .arg(plan.to_str().unwrap())
        .arg("--apply")
        .assert()
        .code(0);

    let result = fs::read_to_string(&file).unwrap();
    assert!(
        result.contains("[a]\nval = 1"),
        "section [a] should be unchanged: {result}"
    );
    assert!(
        result.contains("[b]\nval = 2"),
        "section [b] should be updated: {result}"
    );
}

// ---------------------------------------------------------------------------
// --contain on replace (precomputed multi-file write path) (MPI cycle 15)
// ---------------------------------------------------------------------------

#[test]
fn test_replace_contain_rejects_parent_escape() {
    let dir = TempDir::new().unwrap();
    let escape_name = format!(
        "patchloom-replace-escape-{}.txt",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis()
    );
    let outside = dir.path().parent().unwrap().join(&escape_name);
    fs::write(&outside, "foo bar\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--cwd"])
        .arg(dir.path())
        .args([
            "--contain",
            "replace",
            "foo",
            "--new",
            "ZAZ",
            &format!("../{escape_name}"),
            "--apply",
        ])
        .assert()
        .failure()
        .stderr(
            predicate::str::contains("escapes")
                .or(predicate::str::contains("rejected"))
                .or(predicate::str::contains("workspace guard")),
        );

    assert_eq!(
        fs::read_to_string(&outside).unwrap(),
        "foo bar\n",
        "replace --contain must not mutate escaped path"
    );
    let _ = fs::remove_file(&outside);
}

#[test]
fn test_replace_contain_allows_in_workspace() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("inside.txt"), "foo bar\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--cwd"])
        .arg(dir.path())
        .args([
            "--contain",
            "replace",
            "foo",
            "--new",
            "ZAZ",
            "inside.txt",
            "--apply",
        ])
        .assert()
        .code(0);

    assert_eq!(
        fs::read_to_string(dir.path().join("inside.txt")).unwrap(),
        "ZAZ bar\n"
    );
}

// -- command_position CLI surface (#1494 / MPI loop21) ----------------------

#[test]
fn test_replace_cli_command_position_fish_c() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("install.sh");
    fs::write(&file, "fish -c python script.py\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--cwd"])
        .arg(dir.path())
        .args([
            "replace",
            "python",
            "--new",
            "python3",
            "--command-position",
            "install.sh",
            "--apply",
        ])
        .assert()
        .code(0);

    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        "fish -c python3 script.py\n"
    );
}

#[test]
fn test_replace_cli_command_position_apply() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("install.sh");
    fs::write(&file, "sudo pip install x\nuv pip install\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--cwd"])
        .arg(dir.path())
        .args([
            "replace",
            "pip",
            "--new",
            "uv",
            "--command-position",
            "install.sh",
            "--apply",
        ])
        .assert()
        .code(0);

    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        "sudo uv install x\nuv pip install\n"
    );
}

#[test]
fn test_replace_cli_command_position_rejects_regex() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("install.sh");
    fs::write(&file, "sudo pip install\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--cwd"])
        .arg(dir.path())
        .args([
            "replace",
            "pip",
            "--new",
            "uv",
            "--command-position",
            "--regex",
            "install.sh",
            "--apply",
        ])
        .assert()
        .failure()
        .stderr(predicate::str::contains(
            "command_position cannot be combined",
        ));
}

#[test]
fn test_replace_cli_require_change_no_match() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("install.sh");
    fs::write(&file, "hello\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--cwd"])
        .arg(dir.path())
        .args([
            "replace",
            "missing",
            "--new",
            "x",
            "--require-change",
            "install.sh",
            "--apply",
        ])
        .assert()
        .code(3); // NO_MATCHES

    assert_eq!(fs::read_to_string(&file).unwrap(), "hello\n");
}

#[test]
fn test_replace_cli_identity_match_is_success_not_no_matches() {
    // Pattern is present but new == old: do not claim "no matches".
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("install.sh");
    fs::write(&file, "sudo pip install\n").unwrap();

    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--cwd"])
        .arg(dir.path())
        .args([
            "replace",
            "pip",
            "--new",
            "pip",
            "--command-position",
            "--require-change",
            "install.sh",
            "--apply",
        ])
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(0),
        "identity match should satisfy require_change: stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("identical") || stderr.contains("no file changes"),
        "should explain identity-only matches: {stderr}"
    );
    assert!(
        !stderr.contains("no matches for"),
        "must not claim no matches when the pattern was found: {stderr}"
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), "sudo pip install\n");
}

#[test]
fn test_replace_cli_identity_json_sets_identity_flag() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("install.sh");
    fs::write(&file, "sudo pip install\n").unwrap();

    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--json", "--cwd"])
        .arg(dir.path())
        .args([
            "replace",
            "pip",
            "--new",
            "pip",
            "--command-position",
            "install.sh",
            "--apply",
        ])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&output.stdout);
    let v: serde_json::Value = serde_json::from_str(&stdout).expect("valid JSON");
    assert_eq!(v["ok"], true);
    assert_eq!(v["match_count"], 1);
    assert_eq!(v["file_count"], 0);
    assert_eq!(
        v["identity"], true,
        "JSON should flag identity-only matches: {v}"
    );
    assert!(
        v.get("error_kind").is_none() || v["error_kind"].is_null(),
        "success identity JSON must omit error_kind: {v}"
    );
}

#[test]
fn test_replace_cli_json_error_kind_no_matches() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("a.txt");
    fs::write(&file, "hello\n").unwrap();

    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--json", "--cwd"])
        .arg(dir.path())
        .args(["replace", "missing", "--new", "x", "a.txt"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(3));
    let v: serde_json::Value =
        serde_json::from_str(&String::from_utf8_lossy(&output.stdout)).expect("valid JSON");
    assert_eq!(v["ok"], false);
    assert_eq!(
        v["error_kind"], "no_matches",
        "CLI replace no-match JSON should set error_kind: {v}"
    );
    assert_eq!(
        v["applied"], false,
        "hard no_matches must include applied:false (#1835): {v}"
    );
    let err = v["error"].as_str().unwrap_or("");
    assert!(
        err.contains("no matches") && err.contains("missing"),
        "pure no-match JSON must include error message: {v}"
    );
}

#[test]
fn test_replace_cli_json_no_matches_includes_similar_targets() {
    // Agents branch on structured similar_targets (not English scrape).
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("a.txt");
    fs::write(&file, "process_request\nprocess_response\n").unwrap();

    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--json", "--cwd"])
        .arg(dir.path())
        .args(["replace", "process_requst", "--new", "x", "a.txt"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(3));
    let v: serde_json::Value =
        serde_json::from_str(&String::from_utf8_lossy(&output.stdout)).expect("valid JSON");
    assert_eq!(v["error_kind"], "no_matches");
    let similar = v["similar_targets"]
        .as_array()
        .expect("similar_targets array on literal no-match");
    assert!(
        similar
            .iter()
            .any(|s| s.as_str() == Some("process_request")),
        "expected process_request suggestion: {v}"
    );
    let err = v["error"].as_str().unwrap_or("");
    assert!(
        err.contains("did you mean") && err.contains("process_request"),
        "exact no-match JSON error must carry did-you-mean prose: {v}"
    );
}

#[test]
fn test_replace_cli_json_no_matches_omits_weak_similar_targets() {
    // Multi-file / large-tree no-match must not invent short-token hints
    // for long unrelated patterns (fixrealloop stress: "did you mean: nold?").
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("a.txt");
    fs::write(&file, "fn nold() {}\nlet compute = 1;\n").unwrap();

    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--json", "--cwd"])
        .arg(dir.path())
        .args([
            "replace",
            "this_string_should_not_exist_xyzzy",
            "--new",
            "x",
            "a.txt",
        ])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(3));
    let v: serde_json::Value =
        serde_json::from_str(&String::from_utf8_lossy(&output.stdout)).expect("valid JSON");
    assert_eq!(v["error_kind"], "no_matches");
    let similar = v["similar_targets"].as_array().cloned().unwrap_or_default();
    assert!(
        similar.is_empty(),
        "weak JW noise must not populate similar_targets: {v}"
    );
    let err = v["error"].as_str().unwrap_or("");
    assert!(
        !err.contains("did you mean"),
        "no-match prose must omit weak did-you-mean: {v}"
    );
}

#[test]
fn test_replace_cli_json_error_kind_ambiguous() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("a.txt");
    fs::write(&file, "pip\npip\n").unwrap();

    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--json", "--cwd"])
        .arg(dir.path())
        .args(["replace", "pip", "--new", "uv", "--unique", "a.txt"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(5));
    let v: serde_json::Value =
        serde_json::from_str(&String::from_utf8_lossy(&output.stdout)).expect("valid JSON");
    assert_eq!(v["ok"], false);
    assert_eq!(
        v["error_kind"], "ambiguous",
        "CLI replace unique multi-match JSON should set error_kind: {v}"
    );
    assert_eq!(
        v["applied"], false,
        "ambiguous must include applied:false (#1835): {v}"
    );
}

#[test]
fn test_replace_cli_unique_rejects_identity_multi_match() {
    // --unique must count identity matches, not only content-changing ones.
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("install.sh");
    fs::write(&file, "pip install\npip list\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--cwd"])
        .arg(dir.path())
        .args([
            "replace",
            "pip",
            "--new",
            "pip",
            "--command-position",
            "--unique",
            "install.sh",
            "--apply",
        ])
        .assert()
        .code(5) // AMBIGUOUS
        .stderr(predicate::str::contains("ambiguous match"));

    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        "pip install\npip list\n"
    );
}

#[test]
fn test_replace_json_range_without_whole_line_sets_error_kind() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("t.txt");
    fs::write(&file, "hello\n").unwrap();
    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .args([
            "--json", "replace", "hello", "--new", "hi", "--range", "1:1",
        ])
        .arg(&file)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let parsed: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(parsed["ok"], false);
    assert_eq!(
        parsed["error_kind"], "invalid_input",
        "replace range without whole_line: {parsed}"
    );
}

#[test]
fn test_replace_missing_path_is_not_found() {
    let dir = TempDir::new().unwrap();
    let missing = dir.path().join("nope.txt");
    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--json", "replace", "foo", "--new", "bar"])
        .arg(&missing)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let parsed: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(parsed["ok"], false);
    assert_eq!(parsed["error_kind"], "not_found");
}

// ---------------------------------------------------------------------------
// Fuzzy identifier typo safety for embedders (#1694 contract)
// ---------------------------------------------------------------------------

/// CLI repro from #1694: bare identifier typo must not replace the whole line.
#[test]
fn test_replace_fuzzy_identifier_typo_preserves_syntax() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("f.rs");
    fs::write(
        &file,
        "const CONFIGURATION_VALUE_PRIMARY: i32 = 1;\nfn use_it() -> i32 { CONFIGURATION_VALUE_PRIMARY }\n",
    )
    .unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .args([
            "replace",
            "CONFIGURATION_VALUE_PRIMRY",
            "--new",
            "CONFIGURATION_VALUE_SECONDARY",
            "--fuzzy",
            "--allow-absent-old",
            "--apply",
        ])
        .arg(&file)
        .assert()
        .code(0);

    let on_disk = fs::read_to_string(&file).unwrap();
    assert_eq!(
        on_disk,
        "const CONFIGURATION_VALUE_SECONDARY: i32 = 1;\nfn use_it() -> i32 { CONFIGURATION_VALUE_PRIMARY }\n",
        "CLI fuzzy must keep const/type and the second site: {on_disk}"
    );
}

/// CLI `--min-fuzzy-score` rejects weak fuzzy hits (plan/MCP parity; fixrealloop R4).
#[test]
fn test_replace_cli_min_fuzzy_score_rejects_weak_match() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("typo.txt");
    fs::write(&file, "hello wrold foo\n").unwrap();

    // Score for "hello world" vs "hello wrold" is ~0.93; floor 0.99 must miss.
    Command::cargo_bin("patchloom")
        .unwrap()
        .args([
            "replace",
            "hello world",
            "--new",
            "hello earth",
            "--fuzzy",
            "--allow-absent-old",
            "--min-fuzzy-score",
            "0.99",
            "--apply",
        ])
        .arg(&file)
        .assert()
        .code(3);
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        "hello wrold foo\n",
        "high floor must leave content unchanged"
    );

    // Soft floor reject under --json must surface engine replace_hint in `error`
    // so agents do not only get error_kind=no_matches with an empty body (#1754).
    let json_out = Command::cargo_bin("patchloom")
        .unwrap()
        .args([
            "--json",
            "replace",
            "hello world",
            "--new",
            "hello earth",
            "--fuzzy",
            "--allow-absent-old",
            "--min-fuzzy-score",
            "0.99",
        ])
        .arg(&file)
        .output()
        .unwrap();
    assert_eq!(
        json_out.status.code(),
        Some(3),
        "stderr={}",
        String::from_utf8_lossy(&json_out.stderr)
    );
    let v: serde_json::Value =
        serde_json::from_str(&String::from_utf8_lossy(&json_out.stdout)).expect("valid JSON");
    assert_eq!(v["ok"], false);
    assert_eq!(v["error_kind"], "no_matches");
    let err = v["error"].as_str().unwrap_or("");
    assert!(
        err.contains("min_fuzzy_score") || err.contains("below"),
        "CLI fuzzy floor no-match JSON must include floor hint in error: {v}"
    );

    // Lower floor accepts the same fuzzy hit.
    Command::cargo_bin("patchloom")
        .unwrap()
        .args([
            "replace",
            "hello world",
            "--new",
            "hello earth",
            "--fuzzy",
            "--allow-absent-old",
            "--min-fuzzy-score",
            "0.5",
            "--apply",
        ])
        .arg(&file)
        .assert()
        .code(0);
    // Fuzzy may replace a larger token span than the query string alone.
    let on_disk = fs::read_to_string(&file).unwrap();
    assert!(
        on_disk.contains("hello earth"),
        "low floor must apply fuzzy replacement: {on_disk}"
    );
    assert!(
        !on_disk.contains("wrold"),
        "typo token must be gone: {on_disk}"
    );
}

/// CLI JSON reports fuzzy mode for identifier typo without span corruption.
#[test]
fn test_replace_fuzzy_identifier_typo_json_match_mode() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("f.rs");
    fs::write(&file, "fn process_request(x: i32) {}\n").unwrap();

    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .args([
            "--json",
            "replace",
            "process_requets",
            "--new",
            "handle_request",
            "--fuzzy",
            "--allow-absent-old",
            "--apply",
        ])
        .arg(&file)
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    let parsed: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    // Aggregate or per-file match_mode should be fuzzy when present.
    let mode = parsed["match_mode"]
        .as_str()
        .or_else(|| parsed["files"][0]["match_mode"].as_str())
        .unwrap_or("");
    assert_eq!(
        mode, "fuzzy",
        "expected fuzzy match_mode in success payload: {parsed}"
    );
    assert_eq!(parsed["ok"], true, "expected ok in payload: {parsed}");
    let on_disk = fs::read_to_string(&file).unwrap();
    assert_eq!(on_disk, "fn handle_request(x: i32) {}\n");
}

/// Fuzzy/context engine path must sum per-file match_count (not file count).
#[test]
fn test_replace_fuzzy_path_match_count_sums_multi_match() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("f.txt"), "foo\nfoo\n").unwrap();

    let out = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--json", "--cwd"])
        .arg(dir.path())
        .args([
            "replace", "foo", "--new", "bar", "--fuzzy", "f.txt", "--apply",
        ])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["ok"], true, "{v}");
    assert_eq!(
        v["match_count"], 2,
        "top-level match_count must sum edits, not files: {v}"
    );
    assert_eq!(v["files"][0]["match_count"], 2, "{v}");
    assert_eq!(
        fs::read_to_string(dir.path().join("f.txt")).unwrap(),
        "bar\nbar\n"
    );
}

/// #1736: CLI fuzzy JSON must report matched_text for agent verification.
#[test]
fn test_replace_fuzzy_json_reports_matched_text() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("app.py");
    fs::write(
        &file,
        "def compute_checksum(payload: bytes) -> str:\n    return payload.hex()\n",
    )
    .unwrap();

    let out = Command::cargo_bin("patchloom")
        .unwrap()
        .args([
            "--json",
            "replace",
            "compute_cheksum",
            "--new",
            "compute_digest",
            "--fuzzy",
            "--allow-absent-old",
            "--min-fuzzy-score",
            "0.95",
            "--apply",
        ])
        .arg(&file)
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["match_mode"], "fuzzy");
    let matched = v["matched_text"]
        .as_str()
        .expect("top-level matched_text for single-file fuzzy");
    assert_ne!(matched, "compute_cheksum");
    assert!(
        matched.contains("compute_checksum"),
        "matched_text should be live identifier: {matched}"
    );
    let file_matched = v["files"][0]["matched_text"]
        .as_str()
        .expect("per-file matched_text");
    assert_eq!(file_matched, matched);
    let content = fs::read_to_string(&file).unwrap();
    assert!(content.contains("compute_digest"), "file: {content}");
}

/// #1755: --fuzzy must not undo --word-boundary by bare Exact fallback.
#[test]
fn test_replace_word_boundary_fuzzy_does_not_partial_match() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("ids.txt");
    fs::write(&file, "process_data process_data_extra\n").unwrap();

    // word_boundary alone: miss (process_dat is a prefix, not a whole word).
    Command::cargo_bin("patchloom")
        .unwrap()
        .args([
            "replace",
            "process_dat",
            "--new",
            "X",
            "--word-boundary",
            "--apply",
        ])
        .arg(&file)
        .assert()
        .code(3);
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        "process_data process_data_extra\n"
    );

    // word_boundary + fuzzy: must not re-accept the bare substring via Exact.
    // Token similarity may rewrite the full identifier process_data, which is
    // correct whole-word recovery; partial "process_dat" -> "X" + "a" is not.
    let out = Command::cargo_bin("patchloom")
        .unwrap()
        .args([
            "--json",
            "replace",
            "process_dat",
            "--new",
            "X",
            "--word-boundary",
            "--fuzzy",
            "--allow-absent-old",
            "--apply",
        ])
        .arg(&file)
        .output()
        .unwrap();
    let on_disk = fs::read_to_string(&file).unwrap();
    assert!(
        !on_disk.starts_with("Xa"),
        "must not partial-match inside process_data: {on_disk}"
    );
    if out.status.code() == Some(0) {
        let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        let mode = v["match_mode"].as_str().unwrap_or("");
        assert_ne!(mode, "exact", "skip_exact must block bare Exact: {v}");
        let matched = v["matched_text"].as_str().unwrap_or("");
        assert_ne!(matched, "process_dat", "must not match bare substring: {v}");
        // Whole-token recovery rewrites process_data -> X (process_data_extra may remain).
        assert!(
            on_disk.starts_with("X "),
            "fuzzy whole-token recovery expected: {on_disk}"
        );
        assert_eq!(matched, "process_data", "should match full identifier: {v}");
    } else {
        assert_eq!(
            out.status.code(),
            Some(3),
            "soft miss ok if similarity does not fire: status={} stderr={}",
            out.status.code().unwrap_or(255),
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(on_disk, "process_data process_data_extra\n");
    }
}

/// Explicit missing paths (not only --files-from) must appear in JSON `skipped`.
#[test]
fn test_replace_explicit_missing_path_reported_in_json() {
    let dir = TempDir::new().unwrap();
    let a = dir.path().join("a.txt");
    fs::write(&a, "hello\n").unwrap();

    let out = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--json", "--quiet", "--cwd"])
        .arg(dir.path())
        .args([
            "replace",
            "hello",
            "--new",
            "hi",
            "a.txt",
            "missing.txt",
            "--apply",
        ])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["ok"], true, "{v}");
    assert_eq!(v["match_count"], 1, "{v}");
    let skipped = v["skipped"]
        .as_array()
        .expect("skipped array for explicit missing path");
    assert!(
        skipped.iter().any(|s| s.as_str() == Some("missing.txt")),
        "expected missing.txt in skipped: {v}"
    );
    assert_eq!(fs::read_to_string(&a).unwrap(), "hi\n");
}

/// #1797: under --json, soft-missing paths in skipped[] must not also print
/// a human stderr "No such file" line (agents merge streams).
#[test]
fn test_replace_json_missing_path_quiet_stderr() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("only.txt"), "x=1\n").unwrap();

    let out = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--json", "--cwd"])
        .arg(dir.path())
        .args([
            "replace",
            "x=1",
            "--new",
            "x=2",
            "only.txt",
            "missing.txt",
            "--apply",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        !stderr.contains("No such file or directory"),
        "stderr must not duplicate skipped[] under --json: {stderr}"
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let skipped = v["skipped"].as_array().expect("skipped");
    assert!(
        skipped.iter().any(|s| s.as_str() == Some("missing.txt")),
        "{v}"
    );
}

/// #1792: CLI multi-file exact replace must list zero-match paths in refused[].
#[test]
fn test_replace_multi_exact_partial_reports_refused() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("a.env"), "foo=1\n").unwrap();
    fs::write(dir.path().join("b.env"), "bar=1\n").unwrap();
    fs::write(dir.path().join("c.env"), "foo=1\n").unwrap();

    let out = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--json", "--cwd"])
        .arg(dir.path())
        .args([
            "replace", "foo=1", "--new", "foo=9", "a.env", "b.env", "c.env", "--apply",
        ])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["ok"], true, "{v}");
    assert_eq!(v["match_count"], 2, "{v}");
    let refused = v["refused"]
        .as_array()
        .expect("partial multi-file exact must report refused paths");
    assert_eq!(refused.len(), 1, "{v}");
    assert_eq!(refused[0]["path"], "b.env", "{v}");
    assert_eq!(refused[0]["reason"], "no_matches", "{v}");
    assert_eq!(refused[0]["match_mode"], "exact", "{v}");
    assert_eq!(
        fs::read_to_string(dir.path().join("a.env")).unwrap(),
        "foo=9\n"
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("b.env")).unwrap(),
        "bar=1\n"
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("c.env")).unwrap(),
        "foo=9\n"
    );
}

/// #1792 + #1793: missing path in skipped[] must not suppress refused[] for a
/// co-listed existing zero-match file.
#[test]
fn test_replace_multi_exact_refused_with_skipped_missing() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("a.env"), "foo=1\n").unwrap();
    fs::write(dir.path().join("b.env"), "bar=1\n").unwrap();

    let out = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--json", "--cwd"])
        .arg(dir.path())
        .args([
            "replace",
            "foo=1",
            "--new",
            "foo=9",
            "a.env",
            "b.env",
            "missing.env",
            "--apply",
        ])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["ok"], true, "{v}");
    assert_eq!(v["match_count"], 1, "{v}");
    let skipped = v["skipped"].as_array().expect("skipped");
    assert!(
        skipped.iter().any(|s| s.as_str() == Some("missing.env")),
        "{v}"
    );
    let refused = v["refused"]
        .as_array()
        .expect("zero-match b.env must still appear in refused when missing co-listed");
    assert!(
        refused.iter().any(|r| {
            r["path"].as_str() == Some("b.env") && r["reason"].as_str() == Some("no_matches")
        }),
        "{v}"
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("a.env")).unwrap(),
        "foo=9\n"
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("b.env")).unwrap(),
        "bar=1\n"
    );
}

/// #1756: --files-from missing paths must appear in JSON under --quiet.
#[test]
fn test_replace_files_from_missing_reported_in_json() {
    let dir = TempDir::new().unwrap();
    let list = dir.path().join("list.txt");
    let a = dir.path().join("a.txt");
    fs::write(&a, "hello\n").unwrap();
    fs::write(&list, "a.txt\nmissing.txt\n").unwrap();

    let out = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--json", "--quiet", "--cwd"])
        .arg(dir.path())
        .args([
            "--files-from",
            "list.txt",
            "replace",
            "hello",
            "--new",
            "hi",
            "--apply",
        ])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["ok"], true);
    assert_eq!(v["match_count"], 1);
    let skipped = v["skipped"]
        .as_array()
        .expect("skipped array for missing files-from entry");
    assert!(
        skipped.iter().any(|s| s.as_str() == Some("missing.txt")),
        "expected missing.txt in skipped: {v}"
    );
    assert_eq!(fs::read_to_string(&a).unwrap(), "hi\n");
}

/// #1758: invented typo near a live identifier must not rewrite without opt-in.
#[test]
fn test_replace_fuzzy_absent_old_fails_closed() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("app.py");
    fs::write(
        &file,
        "def compute_checksum(payload: bytes) -> str:\n    return payload.hex()\n",
    )
    .unwrap();

    // Default: refuse (no --allow-absent-old).
    let out = Command::cargo_bin("patchloom")
        .unwrap()
        .args([
            "--json",
            "replace",
            "compute_cheksum",
            "--new",
            "compute_digest",
            "--fuzzy",
            "--min-fuzzy-score",
            "0.95",
            "--apply",
        ])
        .arg(&file)
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(3),
        "stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["error_kind"], "no_matches");
    let err = v["error"].as_str().unwrap_or("");
    assert!(
        err.contains("exact old absent") && err.contains("compute_checksum"),
        "JSON error must explain refuse: {v}"
    );
    // Structured candidate honesty for agents (not only English error).
    assert_eq!(
        v["match_mode"], "fuzzy",
        "refuse must report fuzzy mode: {v}"
    );
    assert!(
        v["match_score"].as_f64().is_some_and(|s| s >= 0.95),
        "refuse must report score: {v}"
    );
    assert_eq!(
        v["matched_text"], "compute_checksum",
        "refuse must report live candidate: {v}"
    );
    assert!(
        fs::read_to_string(&file)
            .unwrap()
            .contains("compute_checksum"),
        "file must be unchanged without opt-in"
    );

    // Opt-in restores apply.
    Command::cargo_bin("patchloom")
        .unwrap()
        .args([
            "replace",
            "compute_cheksum",
            "--new",
            "compute_digest",
            "--fuzzy",
            "--allow-absent-old",
            "--min-fuzzy-score",
            "0.95",
            "--apply",
        ])
        .arg(&file)
        .assert()
        .code(0);
    let on_disk = fs::read_to_string(&file).unwrap();
    assert!(on_disk.contains("compute_digest"), "{on_disk}");
    assert!(!on_disk.contains("compute_checksum"), "{on_disk}");
}

/// Multi-file fuzzy: exact hits must not hide refuse on other paths.
#[test]
fn test_replace_multi_fuzzy_partial_reports_refused() {
    let dir = TempDir::new().unwrap();
    let exact = dir.path().join("exact.txt");
    let typo = dir.path().join("typo.txt");
    fs::write(&exact, "hello world\n").unwrap();
    fs::write(&typo, "helo world\n").unwrap();

    let out = Command::cargo_bin("patchloom")
        .unwrap()
        .args([
            "--json",
            "replace",
            "hello world",
            "--new",
            "hi",
            "--fuzzy",
            "--apply",
        ])
        .arg(&exact)
        .arg(&typo)
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "partial exact apply should succeed: stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["ok"], true);
    assert_eq!(v["file_count"], 1);
    assert_eq!(fs::read_to_string(&exact).unwrap(), "hi\n");
    assert_eq!(
        fs::read_to_string(&typo).unwrap(),
        "helo world\n",
        "typo file must not rewrite without allow_absent_old"
    );
    let refused = v["refused"]
        .as_array()
        .expect("partial multi-file fuzzy must report refused paths");
    assert_eq!(refused.len(), 1, "one refused path: {v}");
    assert_eq!(refused[0]["reason"], "exact_old_absent");
    assert_eq!(refused[0]["match_mode"], "fuzzy");
    assert!(
        refused[0]["matched_text"]
            .as_str()
            .is_some_and(|t| t.contains("helo")),
        "refused must name candidate: {v}"
    );
}

/// Multi-file floor: exact hits must not hide below-min_fuzzy_score on other paths.
#[test]
fn test_replace_multi_fuzzy_floor_reports_refused() {
    let dir = TempDir::new().unwrap();
    let exact = dir.path().join("exact.txt");
    let typo = dir.path().join("typo.txt");
    fs::write(&exact, "hello world\n").unwrap();
    fs::write(&typo, "helo world\n").unwrap();

    let out = Command::cargo_bin("patchloom")
        .unwrap()
        .args([
            "--json",
            "replace",
            "hello world",
            "--new",
            "hi",
            "--fuzzy",
            "--min-fuzzy-score",
            "0.99",
            "--apply",
        ])
        .arg(&exact)
        .arg(&typo)
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "partial exact apply should succeed: stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["ok"], true);
    assert_eq!(v["file_count"], 1);
    assert_eq!(fs::read_to_string(&exact).unwrap(), "hi\n");
    assert_eq!(
        fs::read_to_string(&typo).unwrap(),
        "helo world\n",
        "floor reject must not rewrite"
    );
    let refused = v["refused"]
        .as_array()
        .expect("partial multi-file floor must report refused paths");
    assert_eq!(refused.len(), 1, "one refused path: {v}");
    assert_eq!(refused[0]["reason"], "below_min_fuzzy_score");
    assert_eq!(refused[0]["match_mode"], "fuzzy");
    assert!(
        refused[0]["matched_text"]
            .as_str()
            .is_some_and(|t| t.contains("helo")),
        "refused must name candidate: {v}"
    );
}

/// Context that fails to score must not replace-all multi-match.
#[test]
fn test_replace_context_fail_closed_not_replace_all() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("a.txt");
    fs::write(&file, "alpha foo\nbeta foo\n").unwrap();
    let out = Command::cargo_bin("patchloom")
        .unwrap()
        .args([
            "--json",
            "replace",
            "foo",
            "--new",
            "X",
            "--before-context",
            "zzz",
            "--apply",
        ])
        .arg(&file)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(5), "want ambiguous exit 5");
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["error_kind"], "ambiguous", "{v}");
    assert!(
        v["error"]
            .as_str()
            .unwrap_or("")
            .contains("context did not select"),
        "{v}"
    );
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        "alpha foo\nbeta foo\n",
        "must not rewrite when context fails"
    );
}

/// Multi-file --nth: fail closed when any file has matches but fewer than nth,
/// even if another file could apply successfully.
#[test]
fn test_replace_multi_file_nth_out_of_range_fail_closed() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("m1.txt"), "a\n").unwrap();
    fs::write(dir.path().join("m2.txt"), "a\na\n").unwrap();

    let out = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--json", "--cwd"])
        .arg(dir.path())
        .args([
            "replace", "a", "--new", "X", "--nth", "2", "m1.txt", "m2.txt",
        ])
        .output()
        .unwrap();

    assert_eq!(
        out.status.code(),
        Some(1),
        "stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(json["error_kind"], "invalid_input");
    let err = json["error"].as_str().unwrap_or("");
    assert!(
        err.contains("nth 2 is out of range") && err.contains("m1.txt"),
        "must name the under-matched file: {err}"
    );
    // Neither file should change.
    assert_eq!(
        fs::read_to_string(dir.path().join("m1.txt")).unwrap(),
        "a\n"
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("m2.txt")).unwrap(),
        "a\na\n"
    );
}

/// #1808: --check JSON must set applied:false (distinct from --apply).
#[test]
fn test_replace_check_json_applied_false() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("c.txt"), "x=1\n").unwrap();
    let out = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--json", "--cwd"])
        .arg(dir.path())
        .args(["replace", "x=1", "--new", "x=2", "c.txt", "--check"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["ok"], true, "{v}");
    assert_eq!(v["applied"], false, "check must not look like apply: {v}");
    assert!(
        v.get("backup_session").is_none() || v["backup_session"].is_null(),
        "{v}"
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("c.txt")).unwrap(),
        "x=1\n"
    );
}

/// #1802: successful apply JSON includes backup_session when a backup was created.
#[test]
fn test_replace_apply_json_includes_backup_session() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("f.txt"), "a=1\n").unwrap();
    let out = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--json", "--cwd"])
        .arg(dir.path())
        .args(["replace", "a=1", "--new", "a=2", "f.txt", "--apply"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["ok"], true, "{v}");
    assert_eq!(v["applied"], true, "{v}");
    assert!(
        v["backup_session"].as_str().is_some_and(|s| !s.is_empty()),
        "success must expose backup_session: {v}"
    );
}

/// #1799: --jsonl multi-file includes refused + summary trailer.
#[test]
fn test_replace_jsonl_multi_includes_refused_and_summary() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("a.env"), "a=1\n").unwrap();
    fs::write(dir.path().join("b.env"), "b=1\n").unwrap();
    fs::write(dir.path().join("c.env"), "a=1\n").unwrap();
    let out = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--jsonl", "--cwd"])
        .arg(dir.path())
        .args([
            "replace", "a=1", "--new", "a=9", "a.env", "b.env", "c.env", "--apply",
        ])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    let lines: Vec<&str> = stdout.lines().filter(|l| !l.is_empty()).collect();
    assert!(
        lines
            .iter()
            .any(|l| l.contains("b.env") && l.contains("refused")),
        "jsonl must stream refused path: {stdout}"
    );
    assert!(
        lines
            .iter()
            .any(|l| l.contains("\"type\":\"summary\"") || l.contains("\"type\": \"summary\"")),
        "jsonl must emit summary: {stdout}"
    );
}

/// #1811: # comment lines in --files-from are ignored (not skipped paths).
#[test]
fn test_replace_files_from_hash_comments_ignored() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("a.txt"), "a=1\n").unwrap();
    fs::write(dir.path().join("list.txt"), "# header\na.txt\n").unwrap();
    let out = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--json", "--cwd"])
        .arg(dir.path())
        .args([
            "--files-from",
            "list.txt",
            "replace",
            "a=1",
            "--new",
            "a=2",
            "--apply",
        ])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["ok"], true, "{v}");
    assert!(
        v.get("skipped").is_none()
            || v["skipped"]
                .as_array()
                .map(|a| a.is_empty())
                .unwrap_or(true),
        "comment must not appear in skipped: {v}"
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("a.txt")).unwrap(),
        "a=2\n"
    );
}

/// Sole unreadable is invalid_input (not pattern no_matches).
#[test]
fn test_replace_sole_unreadable_is_invalid_input() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("locked.txt");
    fs::write(&file, "hello\n").unwrap();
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
            .args(["replace", "hello", "--new", "hi", "locked.txt", "--apply"])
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
        assert_ne!(v["error_kind"], "no_matches", "{v}");
    }
}

/// #1813: multi-file binary co-listed appears as refused reason binary.
#[test]
fn test_replace_multi_binary_refused_not_no_matches() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("t.txt"), "hello\n").unwrap();
    fs::write(dir.path().join("bin.dat"), b"a\0b").unwrap();
    let out = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--json", "--cwd"])
        .arg(dir.path())
        .args([
            "replace", "hello", "--new", "hi", "t.txt", "bin.dat", "--apply",
        ])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["ok"], true, "{v}");
    let refused = v["refused"].as_array().expect("binary must be refused");
    assert!(
        refused.iter().any(|r| {
            r["path"].as_str() == Some("bin.dat") && r["reason"].as_str() == Some("binary")
        }),
        "{v}"
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("t.txt")).unwrap(),
        "hi\n"
    );
}

/// Multi-file invalid UTF-8 co-path is refused with reason invalid_utf8.
#[test]
fn test_replace_multi_invalid_utf8_refused() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("t.txt"), "hello\n").unwrap();
    fs::write(dir.path().join("bad.txt"), b"hello \xff\n").unwrap();
    let out = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--json", "--cwd"])
        .arg(dir.path())
        .args([
            "replace", "hello", "--new", "hi", "t.txt", "bad.txt", "--apply",
        ])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let refused = v["refused"]
        .as_array()
        .expect("invalid_utf8 must be refused");
    assert!(
        refused.iter().any(|r| {
            r["path"].as_str() == Some("bad.txt") && r["reason"].as_str() == Some("invalid_utf8")
        }),
        "{v}"
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("t.txt")).unwrap(),
        "hi\n"
    );
}

/// #1800: if_exists softens require_change (exit 0 on zero matches).
#[test]
fn test_replace_if_exists_softens_require_change() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("z.txt"), "z=1\n").unwrap();
    let out = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--json", "--cwd"])
        .arg(dir.path())
        .args([
            "replace",
            "missing",
            "--new",
            "x",
            "z.txt",
            "--if-exists",
            "--require-change",
            "--apply",
        ])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["ok"], true, "{v}");
    assert_eq!(v["match_count"], 0, "{v}");
}

/// Identity replace (old==new) reports applied:false even with --apply.
#[test]
fn test_replace_identity_json_applied_false() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("s.txt"), "same\n").unwrap();
    let out = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--json", "--cwd"])
        .arg(dir.path())
        .args(["replace", "same", "--new", "same", "s.txt", "--apply"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["identity"], true, "{v}");
    assert_eq!(v["applied"], false, "identity write is a no-op: {v}");
    assert_eq!(v["match_count"], 1, "{v}");
}

/// if_exists soft success (including fuzzy path) must set applied:false.
#[test]
fn test_replace_if_exists_json_applied_false() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("s.txt"), "hello\n").unwrap();

    let exact = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--json", "--cwd"])
        .arg(dir.path())
        .args([
            "replace",
            "missing",
            "--new",
            "x",
            "s.txt",
            "--if-exists",
            "--apply",
        ])
        .output()
        .unwrap();
    assert_eq!(exact.status.code(), Some(0));
    let v: serde_json::Value = serde_json::from_slice(&exact.stdout).unwrap();
    assert_eq!(v["ok"], true, "{v}");
    assert_eq!(
        v["applied"], false,
        "if_exists exact no-match must not claim applied: {v}"
    );

    let fuzzy = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--json", "--cwd"])
        .arg(dir.path())
        .args([
            "replace",
            "zzznomatch",
            "--new",
            "x",
            "s.txt",
            "--fuzzy",
            "--if-exists",
            "--apply",
        ])
        .output()
        .unwrap();
    assert_eq!(fuzzy.status.code(), Some(0));
    let v: serde_json::Value = serde_json::from_slice(&fuzzy.stdout).unwrap();
    assert_eq!(v["ok"], true, "{v}");
    assert_eq!(
        v["applied"], false,
        "if_exists fuzzy soft success must set applied:false: {v}"
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("s.txt")).unwrap(),
        "hello\n"
    );
}

/// Directory walk with only unreadable files must not report pattern no_matches.
#[test]
fn test_replace_dir_all_unreadable_not_no_matches() {
    let dir = TempDir::new().unwrap();
    let a = dir.path().join("a.txt");
    fs::write(&a, "hello\n").unwrap();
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
            .args(["replace", "hello", "--new", "hi", ".", "--apply"])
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
        assert_ne!(v["error_kind"], "no_matches", "{v}");
    }
}

/// #2018: CLI apply-fragment binary path (subprocess) with Morph markers + after-anchor.
#[test]
fn test_apply_fragment_cli_after_strips_markers() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("t.rs");
    fs::write(&file, "fn foo() {\n  a();\n}\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .arg("apply-fragment")
        .arg(file.to_str().unwrap())
        .arg("--after")
        .arg("  a();")
        .arg("--fragment")
        .arg("// ... existing code ...\n  b();\n// ... existing code ...\n")
        .arg("--apply")
        .assert()
        .code(0);

    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        "fn foo() {\n  a();\n  b();\n}\n",
        "markers stripped and insert after a(); no extra blank line"
    );
}

/// #2187: --before must keep indent on the original anchor line.
#[test]
fn test_apply_fragment_cli_before_preserves_anchor_indent() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("m.rs");
    fs::write(&file, "fn main() {\n    let x = 1;\n}\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .arg("apply-fragment")
        .arg(file.to_str().unwrap())
        .arg("--before")
        .arg("let x = 1;")
        .arg("--fragment")
        .arg("    let y = 0;")
        .arg("--apply")
        .assert()
        .code(0);

    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        "fn main() {\n    let y = 0;\n    let x = 1;\n}\n"
    );
}

/// #2200: fragment without indent or trailing NL is still its own indented line.
#[test]
fn test_apply_fragment_cli_before_bare_fragment_own_line() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("m.rs");
    fs::write(&file, "fn main() {\n    let x = 1;\n}\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .arg("apply-fragment")
        .arg(file.to_str().unwrap())
        .arg("--before")
        .arg("let x = 1;")
        .arg("--fragment")
        .arg("let y = 2;")
        .arg("--apply")
        .assert()
        .code(0);

    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        "fn main() {\n    let y = 2;\n    let x = 1;\n}\n"
    );
}

#[test]
fn test_apply_fragment_cli_after_bare_fragment_own_line() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("m.rs");
    fs::write(&file, "fn main() {\n    let x = 1;\n}\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .arg("apply-fragment")
        .arg(file.to_str().unwrap())
        .arg("--after")
        .arg("let x = 1;")
        .arg("--fragment")
        .arg("let y = 2;")
        .arg("--apply")
        .assert()
        .code(0);

    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        "fn main() {\n    let x = 1;\n    let y = 2;\n}\n"
    );
}

#[test]
fn test_apply_fragment_cli_after_anchor_includes_indent() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("m.rs");
    fs::write(&file, "fn main() {\n    let x = 1;\n}\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .arg("apply-fragment")
        .arg(file.to_str().unwrap())
        .arg("--after")
        .arg("    let x = 1;")
        .arg("--fragment")
        .arg("let y = 2;")
        .arg("--apply")
        .assert()
        .code(0);

    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        "fn main() {\n    let x = 1;\n    let y = 2;\n}\n"
    );
}

#[test]
fn test_apply_fragment_cli_before_anchor_includes_indent() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("m.rs");
    fs::write(&file, "fn main() {\n    let x = 1;\n}\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .arg("apply-fragment")
        .arg(file.to_str().unwrap())
        .arg("--before")
        .arg("    let x = 1;")
        .arg("--fragment")
        .arg("let y = 2;")
        .arg("--apply")
        .assert()
        .code(0);

    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        "fn main() {\n    let y = 2;\n    let x = 1;\n}\n"
    );
}

/// #2018: CLI apply-fragment dry-run preview is exit 2 and leaves file unchanged.
#[test]
fn test_apply_fragment_cli_preview_exit_2() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("t.rs");
    fs::write(&file, "a\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .arg("apply-fragment")
        .arg(file.to_str().unwrap())
        .arg("--after")
        .arg("a")
        .arg("--fragment")
        .arg("b\n")
        .assert()
        .code(2);

    assert_eq!(fs::read_to_string(&file).unwrap(), "a\n");
}

/// Ambiguous apply-fragment hint must mention --allow-non-unique (not only replace --nth).
#[test]
fn test_apply_fragment_cli_ambiguous_json_hint() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("t.txt");
    fs::write(&file, "dup\ndup\n").unwrap();

    let out = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--json", "apply-fragment"])
        .arg(file.to_str().unwrap())
        .args(["--after", "dup", "--fragment", "x", "--apply"])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(5),
        "stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["error_kind"], "ambiguous", "{v}");
    let err = v["error"].as_str().unwrap_or("");
    assert!(
        err.contains("allow-non-unique"),
        "ambiguous hint must name --allow-non-unique (not only replace --nth): {v}"
    );
}

fn apply_fragment_json_check(dir: &TempDir, dest: &str) -> (Option<i32>, serde_json::Value) {
    let out = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--json", "apply-fragment", dest])
        .args(["--old", "fn x() {}", "--fragment", "fn y() {}\n", "--check"])
        .arg("--cwd")
        .arg(dir.path())
        .output()
        .unwrap();
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|_| {
        panic!(
            "expected JSON stdout, got: {} stderr={}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    });
    (out.status.code(), json)
}

/// Dest directory is invalid_input on check and apply (not a walk).
#[test]
fn test_apply_fragment_dest_dir_is_invalid_input() {
    let dir = TempDir::new().unwrap();
    fs::create_dir(dir.path().join("adir")).unwrap();

    let (code, json) = apply_fragment_json_check(&dir, "adir");
    assert_eq!(code, Some(1), "check: {json}");
    assert_eq!(json["error_kind"], "invalid_input", "check: {json}");
    assert_eq!(json["applied"], false, "check: {json}");

    let out = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--json", "apply-fragment", "adir"])
        .args(["--old", "fn x() {}", "--fragment", "fn y() {}\n", "--apply"])
        .arg("--cwd")
        .arg(dir.path())
        .output()
        .unwrap();
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(out.status.code(), Some(1), "apply: {json}");
    assert_eq!(json["error_kind"], "invalid_input", "apply: {json}");
    assert!(
        !dir.path().join(".patchloom/backups").exists(),
        "must not create a backup for a dest that was never written"
    );
}

#[cfg(unix)]
#[test]
fn test_apply_fragment_dest_dangling_is_invalid_input() {
    let dir = TempDir::new().unwrap();
    std::os::unix::fs::symlink(dir.path().join("missing"), dir.path().join("broken")).unwrap();

    let (code, json) = apply_fragment_json_check(&dir, "broken");
    assert_eq!(code, Some(1), "check: {json}");
    assert_eq!(json["error_kind"], "invalid_input", "check: {json}");

    let out = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--json", "apply-fragment", "broken"])
        .args(["--old", "fn x() {}", "--fragment", "fn y() {}\n", "--apply"])
        .arg("--cwd")
        .arg(dir.path())
        .output()
        .unwrap();
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(out.status.code(), Some(1), "apply: {json}");
    assert_eq!(json["error_kind"], "invalid_input", "apply: {json}");
}

/// Multi-path FIFO co-list must refuse with `not_regular_file` (not
/// `unreadable`) so agents do not retry chmod (fixrealloop 2026-08-03).
#[cfg(unix)]
#[test]
fn test_replace_files_from_fifo_refused_not_regular_file() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("a.txt"), "hit me\n").unwrap();
    let fifo = dir.path().join("f.pipe");
    std::process::Command::new("mkfifo")
        .arg(&fifo)
        .status()
        .expect("mkfifo");
    let list = dir.path().join("list.txt");
    fs::write(&list, "a.txt\nf.pipe\n").unwrap();

    let out = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--json", "--cwd"])
        .arg(dir.path())
        .args([
            "--files-from",
            list.to_str().unwrap(),
            "replace",
            "hit",
            "--new",
            "HIT",
            "--apply",
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["ok"], true, "{v}");
    assert_eq!(
        fs::read_to_string(dir.path().join("a.txt")).unwrap(),
        "HIT me\n"
    );
    let refused = v["refused"].as_array().expect("refused[]");
    let fifo_row = refused
        .iter()
        .find(|r| r["path"].as_str() == Some("f.pipe"))
        .expect("fifo in refused");
    assert_eq!(
        fifo_row["reason"], "not_regular_file",
        "FIFO must not look like chmod-able unreadable: {v}"
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.trim().is_empty(),
        "--json keeps FIFO skip off stderr (reason is refused[]): {stderr}"
    );
}

/// Windows FILE_ATTRIBUTE_READONLY blocks persist after backup. Restore also
/// fails (same attribute). JSON must not claim `applied: true`.
#[cfg(windows)]
#[test]
fn test_replace_readonly_fail_restore_json_not_applied() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("ro.txt");
    fs::write(&file, "hello-win\n").unwrap();
    let mut perms = fs::metadata(&file).unwrap().permissions();
    perms.set_readonly(true);
    fs::set_permissions(&file, perms).unwrap();

    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .current_dir(dir.path())
        .args([
            "--json",
            "replace",
            "hello-win",
            "--new",
            "HELLO-WIN",
            "--apply",
            "ro.txt",
        ])
        .output()
        .unwrap();

    let parsed: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(parsed["ok"], false, "readonly persist must fail: {parsed}");
    assert_eq!(
        parsed["applied"], false,
        "persist never landed; applied must be false: {parsed}"
    );
    assert_ne!(
        parsed
            .get("write_applied")
            .cloned()
            .unwrap_or(serde_json::Value::Null),
        serde_json::Value::Bool(true),
        "must not set write_applied: {parsed}"
    );
    assert_eq!(
        parsed["error_kind"], "rollback_failed",
        "restore also hits readonly: {parsed}"
    );
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        "hello-win\n",
        "readonly dest must keep original bytes"
    );

    // Clear FILE_ATTRIBUTE_READONLY so TempDir cleanup can unlink.
    // Do not use Permissions::set_readonly(false): clippy denies it
    // (Unix would become world-writable).
    let _ = std::process::Command::new("attrib")
        .args(["-R"])
        .arg(&file)
        .status();
}

/// Open handle share-locks the dest. Persist fails; restore succeeds.
/// JSON is `rollback` / exit 7 / `applied: false`.
#[cfg(windows)]
#[test]
fn test_replace_locked_file_restored_json_not_applied() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("locked.txt");
    fs::write(&file, "alpha\n").unwrap();
    let _hold = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&file)
        .expect("hold exclusive-ish handle");

    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .current_dir(dir.path())
        .args([
            "--json",
            "replace",
            "alpha",
            "--new",
            "BETA",
            "--apply",
            "locked.txt",
        ])
        .output()
        .unwrap();

    let parsed: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(parsed["ok"], false, "{parsed}");
    assert_eq!(
        parsed["applied"], false,
        "successful restore must not claim applied: {parsed}"
    );
    assert_eq!(
        parsed["error_kind"], "rollback",
        "restore succeeded: {parsed}"
    );
    assert_eq!(output.status.code(), Some(7), "{parsed}");
    assert_eq!(fs::read_to_string(&file).unwrap(), "alpha\n");
}

/// `replace --apply` must keep Mark of the Web (temp+rename persist).
#[cfg(windows)]
#[test]
fn test_replace_keeps_zone_identifier() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("dl.txt");
    fs::write(&file, "old line\n").unwrap();
    let motw = b"[ZoneTransfer]\r\nZoneId=3\r\n";
    let mut ads = file.as_os_str().to_os_string();
    ads.push(":Zone.Identifier");
    fs::write(&ads, motw).unwrap();

    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .current_dir(dir.path())
        .args([
            "--json", "replace", "old", "--new", "new", "--apply", "dl.txt",
        ])
        .output()
        .unwrap();

    assert!(
        output.status.success(),
        "replace apply: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), "new line\n");
    assert_eq!(
        fs::read(&ads).expect("Zone.Identifier must remain after replace"),
        motw
    );
}

/// `replace --apply` must keep a custom NTFS named stream (#2341).
#[cfg(windows)]
#[test]
fn test_replace_keeps_custom_named_stream() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("ads.txt");
    fs::write(&file, "old line\n").unwrap();
    let custom = b"secret";
    let mut ads = file.as_os_str().to_os_string();
    ads.push(":custom");
    fs::write(&ads, custom).unwrap();

    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .current_dir(dir.path())
        .args([
            "--json", "replace", "old", "--new", "new", "--apply", "ads.txt",
        ])
        .output()
        .unwrap();

    assert!(
        output.status.success(),
        "replace apply: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), "new line\n");
    assert_eq!(
        fs::read(&ads).expect("custom named stream must remain after replace"),
        custom
    );
}

/// `--contain` must allow an in-workspace dest spelled as `\\localhost\C$\...`.
#[cfg(windows)]
#[test]
fn test_contain_localhost_admin_share_in_workspace() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("in.txt");
    fs::write(&file, "x\n").unwrap();
    let drive = dir.path().to_string_lossy();
    assert!(drive.len() >= 3 && drive.as_bytes()[1] == b':');
    let letter = drive.as_bytes()[0] as char;
    let rest = drive[2..].trim_start_matches(['\\', '/']);
    let unc = format!(r"\\localhost\{letter}$\{rest}\in.txt");

    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .current_dir(dir.path())
        .args([
            "--json",
            "--contain",
            "replace",
            "x",
            "--new",
            "y",
            "--apply",
            &unc,
        ])
        .output()
        .unwrap();

    assert!(
        output.status.success(),
        "contain UNC in-ws: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), "y\n");
}

/// `--contain` must allow an in-workspace dest spelled as `\\[::1]\C$\...`.
#[cfg(windows)]
#[test]
fn test_contain_ipv6_loopback_admin_share_in_workspace() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("in.txt");
    fs::write(&file, "x\n").unwrap();
    let drive = dir.path().to_string_lossy();
    assert!(drive.len() >= 3 && drive.as_bytes()[1] == b':');
    let letter = drive.as_bytes()[0] as char;
    let rest = drive[2..].trim_start_matches(['\\', '/']);
    let unc = format!(r"\\[::1]\{letter}$\{rest}\in.txt");

    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .current_dir(dir.path())
        .args([
            "--json",
            "--contain",
            "replace",
            "x",
            "--new",
            "y",
            "--apply",
            &unc,
        ])
        .output()
        .unwrap();

    assert!(
        output.status.success(),
        "contain IPv6 UNC in-ws: stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), "y\n");
}

/// `//?/C:/...` replace must back up (CopyFile rejects that spelling).
#[cfg(windows)]
#[test]
fn test_replace_forward_extended_prefix_applies() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("in.txt");
    fs::write(&file, "x\n").unwrap();
    let fwd = format!("//?/{}", file.display().to_string().replace('\\', "/"));

    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .current_dir(dir.path())
        .args(["--json", "replace", "x", "--new", "y", "--apply", &fwd])
        .output()
        .unwrap();

    assert!(
        output.status.success(),
        "forward extended replace: stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), "y\n");

    let backup_root = dir.path().join(".patchloom/backups");
    let session = fs::read_dir(&backup_root)
        .unwrap()
        .next()
        .expect("one backup session")
        .unwrap();
    let manifest: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(session.path().join("manifest.json")).unwrap())
            .unwrap();
    let rel = manifest["entries"][0]["path"].as_str().unwrap();
    assert_eq!(
        rel.replace('\\', "/"),
        "in.txt",
        "backup must be workspace-relative, not __external__: {rel}"
    );
    assert!(!rel.contains('?'), "backup path must not keep ?: {rel}");
    assert_eq!(
        fs::read_to_string(session.path().join("in.txt")).unwrap(),
        "x\n"
    );
}

/// `--contain` + `//?/C:/ws/in.txt` must apply when dest is in-ws (#2320).
#[cfg(windows)]
#[test]
fn test_contain_forward_extended_prefix_in_workspace() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("in.txt");
    fs::write(&file, "x\n").unwrap();
    let fwd = format!("//?/{}", file.display().to_string().replace('\\', "/"));

    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .current_dir(dir.path())
        .args([
            "--json",
            "--contain",
            "replace",
            "x",
            "--new",
            "y",
            "--apply",
            &fwd,
        ])
        .output()
        .unwrap();

    assert!(
        output.status.success(),
        "contain //?/ in-ws: stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), "y\n");
}

/// `\\.\C:\ws\in.txt` exists and must apply like `C:\ws\in.txt` (#2322).
#[cfg(windows)]
#[test]
fn test_replace_dot_device_drive_applies() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("in.txt");
    fs::write(&file, "x\n").unwrap();
    let drive = file.to_string_lossy();
    assert!(drive.len() >= 3 && drive.as_bytes()[1] == b':');
    let dev = format!(r"\\.\{}", drive);

    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .current_dir(dir.path())
        .args(["--json", "replace", "x", "--new", "y", "--apply", &dev])
        .output()
        .unwrap();

    assert!(
        output.status.success(),
        "dot-device drive replace: stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), "y\n");
}

/// `read \\.\CON` must refuse before open (console device hangs).
#[cfg(windows)]
#[test]
fn test_read_dot_device_con_refuses() {
    let start = std::time::Instant::now();
    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--json", "read", r"\\.\CON"])
        .output()
        .unwrap();
    assert!(
        start.elapsed().as_secs() < 15,
        "read \\\\.\\CON hung: {:?}",
        start.elapsed()
    );

    assert!(
        !output.status.success(),
        "read \\\\.\\CON must not succeed: stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let blob = format!("{stdout}{stderr}");
    assert!(
        blob.contains("not a file name") || blob.contains("invalid_input"),
        "expected illegal dest refuse, got stdout={stdout} stderr={stderr}"
    );
}

#[test]
fn test_replace_positional_glob_dest_applies() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("keep.txt"), "KEEP\n").unwrap();
    fs::write(dir.path().join("skip.md"), "KEEP\n").unwrap();

    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--json", "--cwd"])
        .arg(dir.path())
        .args(["replace", "KEEP", "--new", "ZZ", "*.txt", "--apply"])
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(0),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("keep.txt")).unwrap(),
        "ZZ\n"
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("skip.md")).unwrap(),
        "KEEP\n"
    );
}

#[test]
fn test_replace_positional_glob_dest_cwd_miss_is_no_matches() {
    let dir = TempDir::new().unwrap();
    fs::create_dir(dir.path().join("sub")).unwrap();
    fs::write(dir.path().join("sub").join("nested.txt"), "KEEP\n").unwrap();

    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--json", "--cwd"])
        .arg(dir.path())
        .args(["replace", "KEEP", "--new", "ZZ", "*.txt"])
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(3),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(v["error_kind"], "no_matches", "{v}");
    let err = v["error"].as_str().unwrap_or("");
    assert!(
        err.contains("dest `*.txt` matches files in the current directory only")
            && err.contains("--glob"),
        "replace dest-glob miss JSON error must name dest-subject cwd-only and --glob nested: {v}"
    );
}

#[test]
fn test_replace_positional_glob_dest_cwd_miss_skips_i_tip() {
    let dir = TempDir::new().unwrap();
    fs::create_dir(dir.path().join("sub")).unwrap();
    fs::write(dir.path().join("sub").join("nested.txt"), "KEEP\n").unwrap();

    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--cwd"])
        .arg(dir.path())
        .args(["replace", "KEEP", "--new", "ZZ", "*.txt"])
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(3),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("dest `*.txt` matches files in the current directory only")
            && stderr.contains("--glob"),
        "human replace dest-glob miss must name dest-subject cwd-only and --glob nested: {stderr}"
    );
    assert!(
        !stderr.contains("try -i"),
        "dest-glob miss must not tip -i: {stderr}"
    );
}
