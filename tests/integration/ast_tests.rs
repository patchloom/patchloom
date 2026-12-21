use super::*;

/// `ast list | head` must not panic (human symbol dump uses stdout).
#[test]
#[cfg(feature = "ast")]
fn test_ast_list_broken_pipe_is_not_a_panic() {
    assert_cli_broken_pipe_is_not_a_panic(&["ast", "list", "src/lib.rs"]);
}

/// Directory `ast deps | head` must not panic (human import dump uses stdout).
#[test]
#[cfg(feature = "ast")]
fn test_ast_deps_broken_pipe_is_not_a_panic() {
    assert_cli_broken_pipe_is_not_a_panic(&["ast", "deps", "src"]);
}

/// `ast read | head` must not panic (numbered symbol dump uses stdout).
#[test]
#[cfg(feature = "ast")]
fn test_ast_read_broken_pipe_is_not_a_panic() {
    assert_cli_broken_pipe_is_not_a_panic(&["ast", "read", "src/lib.rs", "run"]);
}

/// `ast map | head` must not panic (ranked tree dump).
/// A generated file is enough: stdout is closed before the first write,
/// so EPIPE does not depend on walking this repo's `src/`.
#[test]
#[cfg(feature = "ast")]
fn test_ast_map_broken_pipe_is_not_a_panic() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("big.rs");
    fs::write(
        &path,
        "fn alpha() {}\nfn beta() {}\nfn gamma() { let n = 1; let _ = n; }\n",
    )
    .unwrap();
    assert_cli_broken_pipe_is_not_a_panic(&["ast", "map", dir.path().to_str().unwrap()]);
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_replace_apply_dispatch() {
    // Verifies the dispatch bug fix: `ast replace --apply` should actually
    // apply changes (previously WriteFlags were not merged for Replace).
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("test.rs");
    fs::write(&file, "fn greet() {\n    println!(\"hello\");\n}\n").unwrap();

    patchloom_in(dir.path())
        .args([
            "ast", "replace", "test.rs", "greet", "--old", "hello", "--new", "world", "--apply",
        ])
        .assert()
        .code(0);

    let content = fs::read_to_string(&file).unwrap();
    assert!(
        content.contains("world"),
        "ast replace --apply should modify file: {content}"
    );
    assert!(
        !content.contains("hello"),
        "old text should be replaced: {content}"
    );
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_replace_kind_without_symbol() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("test.rs");
    fs::write(&file, "fn f() {\n    let s = \"foo\";\n    // foo\n}\n").unwrap();

    patchloom_in(dir.path())
        .args([
            "ast",
            "replace",
            "test.rs",
            "--kind",
            "line_comment",
            "--old",
            "foo",
            "--new",
            "bar",
            "--apply",
        ])
        .assert()
        .code(0)
        .stdout(predicates::str::contains(
            "replaced in kind 'line_comment' in test.rs",
        ))
        .stdout(predicates::str::contains("symbol ''").not());

    let content = fs::read_to_string(&file).unwrap();
    assert!(content.contains("// bar"), "{content}");
    assert!(content.contains("\"foo\""), "{content}");
    assert!(!content.contains("// foo"), "{content}");
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_replace_kind_miss_names_the_kind() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("test.rs");
    let original = "fn f() {\n    let s = \"foo\";\n    // foo\n}\n";
    fs::write(&file, original).unwrap();

    let output = patchloom_in(dir.path())
        .args([
            "--json",
            "ast",
            "replace",
            "test.rs",
            "--kind",
            "line_comment",
            "--old",
            "missing",
            "--new",
            "bar",
        ])
        .output()
        .unwrap();

    assert_eq!(
        output.status.code(),
        Some(3),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(json["error_kind"], "no_matches", "{json}");
    let err = json["error"].as_str().unwrap_or("");
    assert!(err.contains("line_comment"), "{json}");
    assert!(!err.contains("symbol ''"), "{json}");
    assert_eq!(fs::read_to_string(&file).unwrap(), original);
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_replace_kind_no_grammar_is_invalid_input() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("notes.txt");
    let original = "hello\n";
    fs::write(&file, original).unwrap();

    let output = patchloom_in(dir.path())
        .args([
            "--json",
            "ast",
            "replace",
            "notes.txt",
            "--kind",
            "line_comment",
            "--old",
            "hello",
            "--new",
            "there",
        ])
        .output()
        .unwrap();

    assert_eq!(
        output.status.code(),
        Some(1),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(json["error_kind"], "invalid_input", "{json}");
    let err = json["error"].as_str().unwrap_or("");
    assert!(err.contains("no grammar"), "{json}");
    assert!(!err.contains("symbol ''"), "{json}");
    assert_eq!(fs::read_to_string(&file).unwrap(), original);
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_list_basic() {
    let dir = TempDir::new().unwrap();
    let f = dir.path().join("lib.rs");
    fs::write(&f, "pub fn foo() {}\nstruct Bar;\n").unwrap();
    patchloom_in(dir.path())
        .args(["ast", "list", "lib.rs", "--json"])
        .assert()
        .success()
        .stdout(predicates::str::contains("foo"))
        .stdout(predicates::str::contains("Bar"));
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_list_cr_only_line_numbers() {
    let dir = TempDir::new().unwrap();
    let f = dir.path().join("s.rs");
    fs::write(&f, b"fn foo() {}\rfn bar() {}\r").unwrap();
    let out = patchloom_in(dir.path())
        .args(["ast", "list", "s.rs", "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(out).unwrap();
    let val: serde_json::Value = serde_json::from_str(&text)
        .unwrap_or_else(|e| panic!("ast list --json must be single JSON document: {e}\n{text}"));
    let arr = val
        .as_array()
        .unwrap_or_else(|| panic!("ast list --json must be a JSON array, got: {val}"));
    let mut foo_line = None;
    let mut bar_line = None;
    for v in arr {
        match v.get("name").and_then(|n| n.as_str()) {
            Some("foo") => foo_line = v.get("start_line").and_then(|n| n.as_u64()),
            Some("bar") => bar_line = v.get("start_line").and_then(|n| n.as_u64()),
            _ => {}
        }
    }
    assert_eq!(foo_line, Some(1), "foo line from {text}");
    assert_eq!(bar_line, Some(2), "bar line from {text}");
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_list_proto() {
    let dir = TempDir::new().unwrap();
    let f = dir.path().join("svc.proto");
    fs::write(
        &f,
        "syntax = \"proto3\";\npackage demo;\nmessage Ping { string id = 1; }\nenum Status { UNKNOWN = 0; }\nservice Greeter { rpc SayHello (Ping) returns (Ping); }\n",
    )
    .unwrap();
    let out = patchloom_in(dir.path())
        .args(["ast", "list", "svc.proto", "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(out).unwrap();
    let val: serde_json::Value = serde_json::from_str(&text)
        .unwrap_or_else(|e| panic!("ast list --json must be single JSON document: {e}\n{text}"));
    let arr = val
        .as_array()
        .unwrap_or_else(|| panic!("ast list --json must be a JSON array, got: {val}"));
    fn collect_name_kinds(items: &[serde_json::Value], out: &mut Vec<(String, String)>) {
        for v in items {
            let name = v.get("name").and_then(|n| n.as_str()).unwrap_or("");
            let kind = v.get("kind").and_then(|k| k.as_str()).unwrap_or("");
            out.push((name.to_string(), kind.to_string()));
            if let Some(children) = v.get("children").and_then(|c| c.as_array()) {
                collect_name_kinds(children, out);
            }
        }
    }
    let mut pairs = Vec::new();
    collect_name_kinds(arr, &mut pairs);
    for expected in [
        ("Ping", "struct"),
        ("Status", "enum"),
        ("Greeter", "interface"),
        ("SayHello", "method"),
    ] {
        assert!(
            pairs
                .iter()
                .any(|(n, k)| n == expected.0 && k == expected.1),
            "missing ({}, {}) in {pairs:?}",
            expected.0,
            expected.1
        );
    }
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_list_proto_kind_message() {
    let dir = TempDir::new().unwrap();
    let f = dir.path().join("svc.proto");
    fs::write(
        &f,
        "syntax = \"proto3\";\npackage demo;\nmessage Ping { string id = 1; }\nenum Status { UNKNOWN = 0; }\nservice Greeter { rpc SayHello (Ping) returns (Ping); }\n",
    )
    .unwrap();
    let out = patchloom_in(dir.path())
        .args(["ast", "list", "svc.proto", "--json", "--kind", "message"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(out).unwrap();
    assert!(
        !text.contains("unknown symbol kind"),
        "message must be accepted as a proto kind alias: {text}"
    );
    let val: serde_json::Value = serde_json::from_str(&text)
        .unwrap_or_else(|e| panic!("ast list --json must be single JSON document: {e}\n{text}"));
    let arr = val
        .as_array()
        .unwrap_or_else(|| panic!("ast list --json must be a JSON array, got: {val}"));
    let names: Vec<&str> = arr
        .iter()
        .filter_map(|v| v.get("name").and_then(|n| n.as_str()))
        .collect();
    assert!(
        names.contains(&"Ping"),
        "ast list --kind message must list Ping, got {names:?}"
    );
    let kinds: Vec<&str> = arr
        .iter()
        .filter_map(|v| v.get("kind").and_then(|k| k.as_str()))
        .collect();
    assert!(
        kinds.iter().all(|k| *k == "struct"),
        "serialized kind must stay struct, got {kinds:?}"
    );
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_list_quiet_suppresses_text() {
    let dir = TempDir::new().unwrap();
    let f = dir.path().join("lib.rs");
    fs::write(&f, "pub fn foo() {}\nstruct Bar;\n").unwrap();
    patchloom_in(dir.path())
        .args(["--quiet", "ast", "list", "lib.rs"])
        .assert()
        .success()
        .stdout(predicates::str::is_empty());
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_map_quiet_suppresses_text() {
    let dir = TempDir::new().unwrap();
    let f = dir.path().join("lib.rs");
    fs::write(&f, "pub fn foo() {}\n").unwrap();
    patchloom_in(dir.path())
        .args(["--quiet", "ast", "map", "."])
        .assert()
        .success()
        .stdout(predicates::str::is_empty());
}

/// `--json` for multi-symbol list must be one parseable JSON array, not
/// pretty multi-documents (agents use `json.loads` on full stdout).
#[test]
#[cfg(feature = "ast")]
fn test_ast_list_json_is_single_array() {
    let dir = TempDir::new().unwrap();
    let f = dir.path().join("lib.rs");
    fs::write(&f, "pub fn foo() {}\nstruct Bar;\nfn baz() {}\n").unwrap();
    let out = patchloom_in(dir.path())
        .args(["ast", "list", "lib.rs", "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(out).unwrap();
    let val: serde_json::Value = serde_json::from_str(&text)
        .unwrap_or_else(|e| panic!("ast list --json must be single JSON document: {e}\n{text}"));
    let arr = val
        .as_array()
        .unwrap_or_else(|| panic!("ast list --json must be a JSON array, got: {val}"));
    assert!(
        arr.len() >= 3,
        "expected at least 3 symbols, got {}",
        arr.len()
    );
    let names: Vec<&str> = arr
        .iter()
        .filter_map(|v| v.get("name").and_then(|n| n.as_str()))
        .collect();
    assert!(names.contains(&"foo"), "missing foo in {names:?}");
    assert!(names.contains(&"Bar"), "missing Bar in {names:?}");
    assert!(names.contains(&"baz"), "missing baz in {names:?}");
}

/// Directory `ast list --json` must still be one array (not one array per file).
#[test]
#[cfg(feature = "ast")]
fn test_ast_list_dir_json_is_single_array() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("a.rs"), "fn a() {}\n").unwrap();
    fs::write(dir.path().join("b.rs"), "fn b() {}\nfn c() {}\n").unwrap();
    let out = patchloom_in(dir.path())
        .args(["ast", "list", ".", "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(out).unwrap();
    let val: serde_json::Value = serde_json::from_str(&text)
        .unwrap_or_else(|e| panic!("dir list --json must be single JSON: {e}\n{text}"));
    let arr = val.as_array().expect("dir list --json must be array");
    assert!(
        arr.len() >= 3,
        "expected symbols from both files, got {}",
        arr.len()
    );
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_read_basic() {
    let dir = TempDir::new().unwrap();
    let f = dir.path().join("main.rs");
    fs::write(&f, "fn target() { let x=1; }\n").unwrap();
    patchloom_in(dir.path())
        .args(["ast", "read", "main.rs", "target"])
        .assert()
        .success()
        .stdout(predicates::str::contains("target"));
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_read_cr_only_second_fn_is_not_empty() {
    let dir = TempDir::new().unwrap();
    let f = dir.path().join("lib.rs");
    fs::write(&f, b"fn one() { let x = 1; }\rfn two() { let y = 2; }\r").unwrap();
    let stdout = String::from_utf8(
        patchloom_in(dir.path())
            .args(["ast", "read", "lib.rs", "two", "--json"])
            .assert()
            .success()
            .get_output()
            .stdout
            .clone(),
    )
    .unwrap();
    assert!(
        stdout.contains("let y = 2"),
        "two body should be readable: {stdout}"
    );
    assert!(
        !stdout.contains("let x = 1"),
        "two must not include one: {stdout}"
    );

    let one = String::from_utf8(
        patchloom_in(dir.path())
            .args(["ast", "read", "lib.rs", "one", "--json"])
            .assert()
            .success()
            .get_output()
            .stdout
            .clone(),
    )
    .unwrap();
    assert!(
        one.contains("let x = 1"),
        "one body should be readable: {one}"
    );
    assert!(
        !one.contains("let y = 2"),
        "one must not include two: {one}"
    );
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_replace_cr_only_second_fn() {
    let dir = TempDir::new().unwrap();
    let f = dir.path().join("lib.rs");
    fs::write(&f, b"fn one() { let x = 1; }\rfn two() { let y = 2; }\r").unwrap();
    patchloom_in(dir.path())
        .args([
            "ast",
            "replace",
            "lib.rs",
            "two",
            "--old",
            "let y = 2;",
            "--new",
            "let y = 3;",
            "--apply",
        ])
        .assert()
        .code(0);
    let content = fs::read(&f).unwrap();
    let text = String::from_utf8_lossy(&content);
    assert!(text.contains("let y = 3;"), "replaced: {text}");
    assert!(text.contains("let x = 1;"), "one stays: {text}");
    assert!(!text.contains("let y = 2;"), "old gone: {text}");
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_read_symbol_not_found_exits_3() {
    let dir = TempDir::new().unwrap();
    let f = dir.path().join("main.rs");
    fs::write(&f, "fn target() { let x=1; }\n").unwrap();
    patchloom_in(dir.path())
        .args(["ast", "read", "main.rs", "nonexistent"])
        .assert()
        .code(3)
        .stderr(predicates::str::contains("not found"));
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_read_symbol_not_found_json() {
    let dir = TempDir::new().unwrap();
    let f = dir.path().join("main.rs");
    fs::write(&f, "fn target() { let x=1; }\n").unwrap();
    patchloom_in(dir.path())
        .args(["ast", "read", "main.rs", "nonexistent", "--json"])
        .assert()
        .code(3)
        .stdout(
            predicates::str::contains(r#""ok":false"#)
                .or(predicates::str::contains(r#""ok": false"#)),
        );
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_validate_ok() {
    let dir = TempDir::new().unwrap();
    let f = dir.path().join("ok.rs");
    fs::write(&f, "fn ok() {}\n").unwrap();
    patchloom_in(dir.path())
        .args(["ast", "validate", "ok.rs"])
        .assert()
        .success()
        .stdout(predicates::str::is_empty());
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_search_basic() {
    let dir = TempDir::new().unwrap();
    let f = dir.path().join("s.rs");
    fs::write(&f, "fn f() { let y = 42; }\n").unwrap();
    // simple structural query for function item
    let out = patchloom_in(dir.path())
        .args(["ast", "search", "(function_item) @fn", "s.rs", "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(out).unwrap();
    let v: serde_json::Value = serde_json::from_str(&text)
        .unwrap_or_else(|e| panic!("ast search --json must be single JSON: {e}\n{text}"));
    let arr = v.as_array().expect("ast search --json must be array");
    assert!(!arr.is_empty());
    let joined = text;
    assert!(joined.contains("fn f()"), "{joined}");
    assert!(joined.contains("let y = 42"), "{joined}");
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_search_empty_pattern_is_invalid_input() {
    let dir = TempDir::new().unwrap();
    let f = dir.path().join("s.rs");
    fs::write(&f, "fn f() {}\n").unwrap();
    let out = patchloom_in(dir.path())
        .args(["--json", "ast", "search", "--pattern", "", "s.rs"])
        .assert()
        .code(1)
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(out).unwrap();
    let v: serde_json::Value =
        serde_json::from_str(&text).unwrap_or_else(|e| panic!("empty --pattern JSON: {e}\n{text}"));
    assert_eq!(v["error_kind"].as_str(), Some("invalid_input"));
    assert!(
        v["error"]
            .as_str()
            .is_some_and(|s| s.contains("must not be empty")),
        "must name empty pattern, got: {text}"
    );
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_rename_empty_new_is_invalid_input() {
    let dir = TempDir::new().unwrap();
    let f = dir.path().join("s.rs");
    fs::write(&f, "fn foo() {}\n").unwrap();
    let out = patchloom_in(dir.path())
        .args([
            "--json", "ast", "rename", "s.rs", "--old", "foo", "--new", "", "--apply",
        ])
        .assert()
        .code(1)
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(out).unwrap();
    let v: serde_json::Value =
        serde_json::from_str(&text).unwrap_or_else(|e| panic!("empty --new JSON: {e}\n{text}"));
    assert_eq!(v["error_kind"].as_str(), Some("invalid_input"));
    assert_eq!(fs::read_to_string(&f).unwrap(), "fn foo() {}\n");
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_replace_empty_old_is_invalid_input() {
    let dir = TempDir::new().unwrap();
    let f = dir.path().join("s.rs");
    fs::write(&f, "fn foo() { let x = 1; }\n").unwrap();
    let out = patchloom_in(dir.path())
        .args([
            "--json", "ast", "replace", "s.rs", "foo", "--old", "", "--new", "x",
        ])
        .assert()
        .code(1)
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(out).unwrap();
    let v: serde_json::Value =
        serde_json::from_str(&text).unwrap_or_else(|e| panic!("empty --old JSON: {e}\n{text}"));
    assert_eq!(v["error_kind"].as_str(), Some("invalid_input"));
    assert_eq!(fs::read_to_string(&f).unwrap(), "fn foo() { let x = 1; }\n");
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_refs_basic() {
    let dir = TempDir::new().unwrap();
    let f = dir.path().join("r.rs");
    fs::write(&f, "fn callee() {}\nfn caller() { callee(); }\n").unwrap();
    patchloom_in(dir.path())
        .args(["ast", "refs", "callee", "r.rs", "--json"])
        .assert()
        .success()
        .stdout(predicates::str::contains("caller"));
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_deps_basic() {
    let dir = TempDir::new().unwrap();
    let f = dir.path().join("d.rs");
    fs::write(&f, "use std::collections::HashMap;\n").unwrap();
    patchloom_in(dir.path())
        .args(["ast", "deps", "d.rs", "--json"])
        .assert()
        .success()
        .stdout(predicates::str::contains("HashMap"))
        .stdout(predicates::str::contains("std"));
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_map_basic() {
    let dir = TempDir::new().unwrap();
    let f = dir.path().join("m.rs");
    fs::write(&f, "fn a(){} fn b(){ a(); }\n").unwrap();
    patchloom_in(dir.path())
        .args(["ast", "map", ".", "--json"])
        .assert()
        .success()
        .stdout(predicates::str::contains("\"name\": \"a\""))
        .stdout(predicates::str::contains("\"name\": \"b\""));
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_impact_basic() {
    let dir = TempDir::new().unwrap();
    let f = dir.path().join("i.rs");
    fs::write(&f, "fn entry(){ helper(); }\nfn helper(){}\n").unwrap();
    patchloom_in(dir.path())
        .args(["ast", "impact", "helper", "i.rs", "--json"])
        .assert()
        .success()
        .stdout(predicates::str::contains("entry"));
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_diff_basic() {
    let dir = TempDir::new().unwrap();
    let f = dir.path().join("diff.rs");
    fs::write(&f, "fn v1(){}\n").unwrap();
    // Initialize minimal git repo so --old HEAD works for dispatch coverage.
    // Use explicit author to make commit succeed in CI without global git config.
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .args(args)
            .current_dir(dir.path())
            .env("GIT_AUTHOR_NAME", "CI")
            .env("GIT_AUTHOR_EMAIL", "ci@example.com")
            .env("GIT_COMMITTER_NAME", "CI")
            .env("GIT_COMMITTER_EMAIL", "ci@example.com")
            .status()
            .expect("git command failed to spawn")
    };
    assert!(git(&["init", "-q"]).success(), "git init failed");
    assert!(git(&["add", "-A"]).success(), "git add failed");
    assert!(
        git(&["commit", "-q", "-m", "init"]).success(),
        "git commit failed; no HEAD"
    );
    // Modify after commit so there is a structural diff vs HEAD.
    fs::write(&f, "fn v1(){}\nfn v2(){}\n").unwrap();
    patchloom_in(dir.path())
        .args(["ast", "diff", "diff.rs", "--from", "HEAD", "--json"])
        .assert()
        .success()
        .stdout(predicates::str::contains("\"name\": \"v2\""))
        .stdout(predicates::str::contains("\"change\": \"added\""));
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_list_nonexistent_fails() {
    let dir = TempDir::new().unwrap();
    patchloom_in(dir.path())
        .args(["ast", "list", "no_such.rs"])
        .assert()
        .failure()
        .stderr(predicates::str::contains("path not found"));
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_validate_invalid_syntax_reports_failure() {
    let dir = TempDir::new().unwrap();
    let f = dir.path().join("bad.rs");
    fs::write(&f, "fn broken( { \n").unwrap();
    patchloom_in(dir.path())
        .args(["ast", "validate", "bad.rs"])
        .assert()
        .failure()
        .stderr(predicates::str::contains("INVALID (Rust)"));
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_list_jsonl_outputs_compact_lines() {
    let dir = TempDir::new().unwrap();
    let f = dir.path().join("lib.rs");
    fs::write(&f, "pub fn foo() {}\nstruct Bar;\n").unwrap();
    let out = patchloom_in(dir.path())
        .args(["ast", "list", "lib.rs", "--jsonl"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(out).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert!(
        lines.len() >= 2,
        "expected at least 2 JSONL lines for 2 symbols"
    );
    for line in &lines {
        let v: serde_json::Value = serde_json::from_str(line)
            .unwrap_or_else(|e| panic!("line is not valid JSON: {e}: {line}"));
        assert!(v.is_object(), "each JSONL line should be an object");
        // Compact: no pretty-printing (no leading whitespace on first char).
        assert!(
            !line.starts_with(' '),
            "JSONL should be compact, not pretty"
        );
    }
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_validate_jsonl_output() {
    let dir = TempDir::new().unwrap();
    let f = dir.path().join("ok.rs");
    fs::write(&f, "fn main() {}\n").unwrap();
    let out = patchloom_in(dir.path())
        .args(["ast", "validate", "ok.rs", "--jsonl"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(out).unwrap();
    let mut lines = text.lines().filter(|l| !l.is_empty());
    let file_row: serde_json::Value =
        serde_json::from_str(lines.next().expect("file row")).unwrap();
    assert_eq!(file_row["valid"], serde_json::json!(true));
    let summary: serde_json::Value =
        serde_json::from_str(lines.next().expect("jsonl summary trailer")).unwrap();
    assert_eq!(summary["type"], "summary", "{summary}");
    assert_eq!(summary["ok"], true, "{summary}");
    assert!(
        summary.get("error_kind").is_none() || summary["error_kind"].is_null(),
        "clean validate must not set error_kind: {summary}"
    );
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_validate_jsonl_invalid_sets_error_kind() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("bad.rs"), "fn broken( {}\n").unwrap();
    let out = patchloom_in(dir.path())
        .args(["ast", "validate", "bad.rs", "--jsonl"])
        .assert()
        .code(1)
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(out).unwrap();
    let last = text
        .lines()
        .rev()
        .find(|l| !l.is_empty())
        .expect("jsonl summary");
    let summary: serde_json::Value = serde_json::from_str(last).unwrap();
    assert_eq!(summary["type"], "summary", "{summary}");
    assert_eq!(summary["ok"], false, "{summary}");
    assert_eq!(summary["error_kind"], "validation_failed", "{summary}");
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_validate_json_exit_code_on_invalid_file() {
    let dir = TempDir::new().unwrap();
    let f = dir.path().join("bad.rs");
    fs::write(&f, "fn broken( {}\n").unwrap();
    let out = patchloom_in(dir.path())
        .args(["ast", "validate", "bad.rs", "--json"])
        .assert()
        .code(1) // exit::FAILURE, not SUCCESS
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(out).unwrap();
    // Multi-result commands emit a JSON array (even for a single file).
    let v: serde_json::Value = serde_json::from_str(text.trim()).unwrap();
    let arr = v.as_array().expect("validate --json must be array");
    assert_eq!(arr.len(), 1);
    assert_eq!(arr[0]["valid"], serde_json::json!(false));
    let text_field = arr[0]["errors"][0]["text"].as_str().unwrap_or_default();
    assert!(
        !text_field.trim().is_empty(),
        "validate JSON error text must be non-empty: {arr:?}"
    );
}

/// CR-only sources must number syntax errors like LF (#2344).
#[test]
#[cfg(feature = "ast")]
fn test_ast_validate_cr_only_error_is_line_2() {
    let dir = TempDir::new().unwrap();
    let f = dir.path().join("bad.rs");
    fs::write(&f, b"fn ok() {}\rfn bad( {}\r").unwrap();
    let out = patchloom_in(dir.path())
        .args(["ast", "validate", "bad.rs", "--json"])
        .assert()
        .code(1)
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(out).unwrap();
    let v: serde_json::Value = serde_json::from_str(text.trim()).unwrap();
    let arr = v.as_array().expect("validate --json must be array");
    assert_eq!(arr[0]["valid"], serde_json::json!(false));
    assert_eq!(
        arr[0]["errors"][0]["line"],
        serde_json::json!(2),
        "CR-only missing ) is on line 2: {arr:?}"
    );
}

/// Multi-file validate --json must be one array, not multi-document JSON.
#[test]
#[cfg(feature = "ast")]
fn test_ast_validate_multi_file_json_is_single_array() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("ok.rs"), "fn ok() {}\n").unwrap();
    fs::write(dir.path().join("also.rs"), "fn also() {}\n").unwrap();
    let out = patchloom_in(dir.path())
        .args(["ast", "validate", ".", "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(out).unwrap();
    let v: serde_json::Value = serde_json::from_str(text.trim())
        .unwrap_or_else(|e| panic!("validate multi --json must be single JSON: {e}\n{text}"));
    let arr = v.as_array().expect("validate --json must be array");
    assert!(arr.len() >= 2, "expected both files, got {}", arr.len());
    assert!(arr.iter().all(|e| e["valid"] == true));
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_search_jsonl_output() {
    let dir = TempDir::new().unwrap();
    let f = dir.path().join("lib.rs");
    fs::write(&f, "fn alpha() {}\nfn beta() {}\n").unwrap();
    let out = patchloom_in(dir.path())
        .args(["ast", "search", "(function_item) @fn", "lib.rs", "--jsonl"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(out).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert!(
        lines.len() >= 2,
        "should have at least 2 JSONL lines for 2 matches"
    );
    for line in &lines {
        let _: serde_json::Value =
            serde_json::from_str(line).unwrap_or_else(|e| panic!("not valid JSON: {e}: {line}"));
    }
}

// Regression: --max-results limited per-file but not globally, so N files
// with matches could produce up to N * max_results total.
#[test]
#[cfg(feature = "ast")]
fn test_ast_search_max_results_limits_globally() {
    let dir = TempDir::new().unwrap();
    // Create two files, each with 3 function_item matches.
    fs::write(
        dir.path().join("a.rs"),
        "fn a1() {}\nfn a2() {}\nfn a3() {}\n",
    )
    .unwrap();
    fs::write(
        dir.path().join("b.rs"),
        "fn b1() {}\nfn b2() {}\nfn b3() {}\n",
    )
    .unwrap();
    let out = patchloom_in(dir.path())
        .args([
            "ast",
            "search",
            "(function_item) @fn",
            ".",
            "--jsonl",
            "--max-results",
            "2",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(out).unwrap();
    let count = text.lines().count();
    assert!(
        count <= 2,
        "max-results 2 should produce at most 2 results globally, got {count}"
    );
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_map_jsonl_per_entry_output() {
    let dir = TempDir::new().unwrap();
    let f = dir.path().join("map.rs");
    fs::write(&f, "fn caller() { helper(); }\nfn helper() {}\n").unwrap();

    // JSONL mode: one compact JSON object per line.
    let jsonl_out = patchloom_in(dir.path())
        .args(["ast", "map", ".", "--jsonl"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let jsonl_text = String::from_utf8(jsonl_out).unwrap();
    let jsonl_lines: Vec<&str> = jsonl_text.lines().collect();
    assert!(
        jsonl_lines.len() >= 2,
        "expected at least 2 JSONL lines for 2 map entries, got {}",
        jsonl_lines.len()
    );
    for line in &jsonl_lines {
        let v: serde_json::Value = serde_json::from_str(line)
            .unwrap_or_else(|e| panic!("JSONL line is not valid JSON: {e}: {line}"));
        assert!(
            v.is_object(),
            "each JSONL line should be an object, not an array"
        );
        assert!(
            !line.starts_with(' '),
            "JSONL should be compact, not pretty-printed"
        );
    }

    // JSON mode: single array containing all entries.
    let json_out = patchloom_in(dir.path())
        .args(["ast", "map", ".", "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let json_text = String::from_utf8(json_out).unwrap();
    let json_val: serde_json::Value = serde_json::from_str(&json_text)
        .unwrap_or_else(|e| panic!("JSON output is not valid: {e}"));
    let json_arr = json_val.as_array().expect("--json should emit an array");

    // Line count in JSONL must equal array length in JSON.
    assert_eq!(
        jsonl_lines.len(),
        json_arr.len(),
        "JSONL line count ({}) should equal JSON array length ({})",
        jsonl_lines.len(),
        json_arr.len()
    );
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_list_unsupported_file_reports_language() {
    // Regression test for #937: unsupported language should report detected
    // language name and list supported languages.
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("data.csv");
    fs::write(&file, "a,b,c\n1,2,3\n").unwrap();
    patchloom_in(dir.path())
        .args(["ast", "list", "data.csv"])
        .assert()
        .code(1) // FAILURE / invalid_input (not empty-symbol no_matches)
        .stderr(predicates::str::contains("Unsupported language"))
        .stderr(predicates::str::contains("Rust"));
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_list_unsupported_quiet_suppresses_stderr() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("data.csv");
    fs::write(&file, "a,b,c\n1,2,3\n").unwrap();
    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--quiet", "--cwd"])
        .arg(dir.path())
        .args(["ast", "list", "data.csv"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1)); // invalid_input / FAILURE
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.is_empty(),
        "quiet should suppress stderr, got: {stderr}"
    );
}

// --- NO_MATCHES (exit 3) tests for AST subcommands ---
// These verify the exit code contract agents rely on for control flow.

#[test]
#[cfg(feature = "ast")]
fn test_ast_search_no_match_exits_3() {
    let dir = TempDir::new().unwrap();
    let f = dir.path().join("lib.rs");
    fs::write(&f, "fn foo() {}\n").unwrap();
    // Valid Rust S-expression that simply finds nothing (no structs in file).
    // Invalid node types for the language are parse_error exit 4, not no_matches.
    patchloom_in(dir.path())
        .args(["ast", "search", "(struct_item) @s", "lib.rs"])
        .assert()
        .code(3);
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_search_invalid_query_exits_4() {
    let dir = TempDir::new().unwrap();
    let f = dir.path().join("lib.rs");
    fs::write(&f, "fn foo() {}\n").unwrap();
    let out = patchloom_in(dir.path())
        .args([
            "--json",
            "ast",
            "search",
            "(class_declaration) @cls",
            "lib.rs",
        ])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(4),
        "invalid S-expression must be parse_error"
    );
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(json["error_kind"], "parse_error", "{json}");
}

/// Pattern-mode literals must not act as wildcards (`fn compute() {}` ≠ `fn other()`).
#[test]
#[cfg(feature = "ast")]
fn test_ast_search_pattern_literal_name_is_not_wildcard() {
    let dir = TempDir::new().unwrap();
    let f = dir.path().join("lib.rs");
    fs::write(&f, "fn compute() {}\nfn other() {}\n").unwrap();
    let out = patchloom_in(dir.path())
        .args([
            "--json",
            "ast",
            "search",
            "--pattern",
            "fn compute() {}",
            "--lang",
            "rust",
            "lib.rs",
        ])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let arr = json.as_array().expect("search --json is an array");
    assert_eq!(arr.len(), 1, "{json}");
    let blob = json.to_string();
    assert!(blob.contains("compute"), "{json}");
    assert!(!blob.contains("other"), "{json}");
}

/// Mixed-language `--pattern` must not leak compile text onto stderr under `--json`.
#[test]
#[cfg(feature = "ast")]
fn test_ast_search_pattern_json_mixed_lang_stderr_empty() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("lib.rs"), "fn compute() {}\n").unwrap();
    fs::write(dir.path().join("main.py"), "def compute():\n    pass\n").unwrap();
    let out = patchloom_in(dir.path())
        .args([
            "--json",
            "ast",
            "search",
            "--pattern",
            "fn compute() {}",
            ".",
        ])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    let v: serde_json::Value = serde_json::from_str(stdout.trim())
        .unwrap_or_else(|e| panic!("ast search --json must be one JSON value: {e}\n{stdout}"));
    assert!(v.is_array(), "{v}");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.is_empty(),
        "must not leak per-file pattern compile text under --json: {stderr}"
    );
}

/// Pattern mode must fail closed on compile errors (not soft no_matches).
#[test]
#[cfg(feature = "ast")]
fn test_ast_search_invalid_pattern_exits_4() {
    let dir = TempDir::new().unwrap();
    let f = dir.path().join("lib.rs");
    fs::write(&f, "fn foo() {}\n").unwrap();
    let out = patchloom_in(dir.path())
        .args([
            "--json",
            "ast",
            "search",
            "--pattern",
            "!!!not a valid pattern!!!",
            "lib.rs",
        ])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(4),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(json["error_kind"], "parse_error", "{json}");
}

/// Unsupported language on read is invalid_input, not symbol no_matches.
#[test]
#[cfg(feature = "ast")]
fn test_ast_read_unsupported_language_invalid_input() {
    let dir = TempDir::new().unwrap();
    let f = dir.path().join("data.csv");
    fs::write(&f, "a,b,c\n1,2,3\n").unwrap();
    let out = patchloom_in(dir.path())
        .args(["--json", "ast", "read", "data.csv", "SomeName"])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(1),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(json["error_kind"], "invalid_input", "{json}");
}

/// Nested methods must match --kind method (not only top-level symbols).
#[test]
#[cfg(feature = "ast")]
fn test_ast_list_kind_method_includes_impl_methods() {
    let dir = TempDir::new().unwrap();
    let f = dir.path().join("lib.rs");
    fs::write(&f, "struct Foo;\nimpl Foo {\n    fn bar(&self) {}\n}\n").unwrap();
    let out = patchloom_in(dir.path())
        .args(["--json", "ast", "list", "lib.rs", "--kind", "method"])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        text.contains("bar"),
        "expected nested method in list output: {text}"
    );
}

/// Unknown kind help must not advertise dead aliases (variable/field/property).
#[test]
#[cfg(feature = "ast")]
fn test_ast_list_unknown_kind_help_matches_allowlist() {
    let dir = TempDir::new().unwrap();
    let f = dir.path().join("lib.rs");
    fs::write(&f, "fn foo() {}\n").unwrap();
    let out = patchloom_in(dir.path())
        .args(["--json", "ast", "list", "lib.rs", "--kind", "variable"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(json["error_kind"], "invalid_input", "{json}");
    let err = json["error"].as_str().unwrap_or("");
    assert!(
        err.contains("impl") && !err.contains("variable, field"),
        "help must list real kinds only: {err}"
    );
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_refs_no_references_exits_3() {
    let dir = TempDir::new().unwrap();
    let f = dir.path().join("r.rs");
    // `lonely` is defined but never called, so refs should find nothing.
    fs::write(&f, "fn lonely() {}\n").unwrap();
    patchloom_in(dir.path())
        .args(["ast", "refs", "lonely", "r.rs"])
        .assert()
        .code(3);
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_deps_no_imports_exits_3() {
    let dir = TempDir::new().unwrap();
    let f = dir.path().join("d.rs");
    // No use/import statements
    fs::write(&f, "fn no_deps() {}\n").unwrap();
    patchloom_in(dir.path())
        .args(["ast", "deps", "d.rs"])
        .assert()
        .code(3);
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_map_no_symbols_exits_3() {
    let dir = TempDir::new().unwrap();
    let f = dir.path().join("empty.rs");
    // A file with only a comment has no symbols
    fs::write(&f, "// just a comment\n").unwrap();
    patchloom_in(dir.path())
        .args(["ast", "map", "."])
        .assert()
        .code(3);
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_rename_apply_exits_0() {
    let dir = TempDir::new().unwrap();
    let f = dir.path().join("rename.rs");
    fs::write(&f, "fn old_name() {}\nfn caller() { old_name(); }\n").unwrap();
    patchloom_in(dir.path())
        .args([
            "ast",
            "rename",
            "rename.rs",
            "--old",
            "old_name",
            "--new",
            "new_name",
            "--apply",
        ])
        .assert()
        .code(0);
    let content = fs::read_to_string(&f).unwrap();
    assert!(
        content.contains("new_name"),
        "ast rename --apply should rename symbol: {content}"
    );
    assert!(
        !content.contains("old_name"),
        "old symbol name should be replaced: {content}"
    );
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_rename_proto() {
    let dir = TempDir::new().unwrap();
    let f = dir.path().join("svc.proto");
    fs::write(
        &f,
        "syntax = \"proto3\";\npackage demo;\nmessage Ping { string id = 1; }\nenum Status { UNKNOWN = 0; }\nservice Greeter { rpc SayHello (Ping) returns (Ping); }\n",
    )
    .unwrap();
    patchloom_in(dir.path())
        .args([
            "ast",
            "rename",
            "svc.proto",
            "--old",
            "Ping",
            "--new",
            "Pong",
            "--apply",
        ])
        .assert()
        .code(0);
    let content = fs::read_to_string(&f).unwrap();
    assert_eq!(
        content,
        "syntax = \"proto3\";\npackage demo;\nmessage Pong { string id = 1; }\nenum Status { UNKNOWN = 0; }\nservice Greeter { rpc SayHello (Pong) returns (Pong); }\n"
    );
}

/// Identity rename (old==new) must not claim files_changed or applied.
/// CSS class rename matches `class_name` text, not a word-boundary regex.
/// CLI and tx plan (no `lang` field) must both leave `.button-icon` alone.
#[test]
#[cfg(feature = "ast")]
fn test_ast_rename_css_class_leaves_longer_class() {
    let css = ".button { color: red; }\n.button-icon { color: blue; }\n";
    let expected = ".btn { color: red; }\n.button-icon { color: blue; }\n";

    let dir = TempDir::new().unwrap();
    let file = dir.path().join("file.css");
    fs::write(&file, css).unwrap();
    patchloom_in(dir.path())
        .args([
            "ast", "rename", "file.css", "--old", ".button", "--new", ".btn", "--apply",
        ])
        .assert()
        .code(0);
    assert_eq!(fs::read_to_string(&file).unwrap(), expected);

    let dir = TempDir::new().unwrap();
    let file = dir.path().join("file.css");
    fs::write(&file, css).unwrap();
    let plan = serde_json::json!({
        "version": 1,
        "operations": [{
            "op": "ast.rename",
            "path": "file.css",
            "old": ".button",
            "new": ".btn"
        }]
    });
    assert!(
        plan["operations"][0].get("lang").is_none(),
        "tx plan must not set lang"
    );
    let plan_file = dir.path().join("plan.json");
    fs::write(&plan_file, serde_json::to_string(&plan).unwrap()).unwrap();
    patchloom_in(dir.path())
        .args(["tx", "plan.json", "--apply"])
        .assert()
        .code(0);
    assert_eq!(fs::read_to_string(&file).unwrap(), expected);
}

/// HTML tag rename matches `tag_name`, not a word-boundary regex.
/// CLI and tx plan (no `lang` field) must leave the class and `div-item` alone.
#[test]
#[cfg(feature = "ast")]
fn test_ast_rename_html_tag_leaves_class_and_longer_name() {
    let html = "<div class=\"div\">x</div><div-item></div-item>\n";
    let expected = "<section class=\"div\">x</section><div-item></div-item>\n";

    let dir = TempDir::new().unwrap();
    let file = dir.path().join("page.html");
    fs::write(&file, html).unwrap();
    patchloom_in(dir.path())
        .args([
            "ast",
            "rename",
            "page.html",
            "--old",
            "div",
            "--new",
            "section",
            "--apply",
        ])
        .assert()
        .code(0);
    assert_eq!(fs::read_to_string(&file).unwrap(), expected);

    let dir = TempDir::new().unwrap();
    let file = dir.path().join("page.html");
    fs::write(&file, html).unwrap();
    let plan = serde_json::json!({
        "version": 1,
        "operations": [{
            "op": "ast.rename",
            "path": "page.html",
            "old": "div",
            "new": "section"
        }]
    });
    assert!(plan["operations"][0].get("lang").is_none());
    let plan_file = dir.path().join("plan.json");
    fs::write(&plan_file, serde_json::to_string(&plan).unwrap()).unwrap();
    patchloom_in(dir.path())
        .args(["tx", "plan.json", "--apply"])
        .assert()
        .code(0);
    assert_eq!(fs::read_to_string(&file).unwrap(), expected);
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_rename_identity_json_files_changed_zero() {
    let dir = TempDir::new().unwrap();
    let f = dir.path().join("same.rs");
    fs::write(&f, "fn foo() {}\n").unwrap();
    let out = patchloom_in(dir.path())
        .args([
            "--json", "ast", "rename", "same.rs", "--old", "foo", "--new", "foo", "--apply",
        ])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["ok"], true, "{v}");
    assert_eq!(
        v["files_changed"], 0,
        "identity rename must not claim a change: {v}"
    );
    assert_eq!(
        v["applied"], false,
        "identity rename must set applied:false: {v}"
    );
    assert_eq!(fs::read_to_string(&f).unwrap(), "fn foo() {}\n");
}

/// Legacy path-last positionals are no longer accepted (canonical: path + --old/--new).
#[test]
#[cfg(feature = "ast")]
fn test_ast_rename_legacy_positionals_rejected() {
    let dir = TempDir::new().unwrap();
    let f = dir.path().join("rename.rs");
    fs::write(&f, "fn alpha() {}\n").unwrap();
    // Clap usage error → FAILURE (1), not CHANGES_DETECTED (2).
    patchloom_in(dir.path())
        .args(["ast", "rename", "alpha", "beta", "rename.rs", "--apply"])
        .assert()
        .code(1)
        .stderr(predicates::str::contains("--old"))
        .stderr(predicates::str::contains("--new"));
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_rename_nonexistent_symbol_exits_3() {
    let dir = TempDir::new().unwrap();
    let f = dir.path().join("rename.rs");
    fs::write(&f, "fn real() {}\n").unwrap();
    patchloom_in(dir.path())
        .args([
            "ast",
            "rename",
            "rename.rs",
            "--old",
            "nonexistent",
            "--new",
            "new_name",
            "--apply",
        ])
        .assert()
        .code(3);
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_rename_check_mode_exits_2() {
    let dir = TempDir::new().unwrap();
    let f = dir.path().join("rename.rs");
    fs::write(&f, "fn old_name() {}\n").unwrap();
    patchloom_in(dir.path())
        .args([
            "ast",
            "rename",
            "rename.rs",
            "--old",
            "old_name",
            "--new",
            "new_name",
            "--check",
        ])
        .assert()
        .code(2);
    // File should be unchanged in check mode.
    let content = fs::read_to_string(&f).unwrap();
    assert!(
        content.contains("old_name"),
        "check mode should not modify file: {content}"
    );
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_replace_missing_symbol_exits_3() {
    let dir = TempDir::new().unwrap();
    let f = dir.path().join("test.rs");
    fs::write(&f, "fn real() {}\n").unwrap();
    patchloom_in(dir.path())
        .args([
            "ast",
            "replace",
            "test.rs",
            "nonexistent",
            "--old",
            "x",
            "--new",
            "y",
            "--apply",
        ])
        .assert()
        .code(3);
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_replace_symbol_apply() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("test.rs");
    fs::write(
        &file,
        "fn greet() {\n    println!(\"hello\");\n}\nfn keep() {}\n",
    )
    .unwrap();

    patchloom_in(dir.path())
        .args([
            "ast",
            "replace-symbol",
            "test.rs",
            "--symbol",
            "greet",
            "--content",
            "fn greet() {\n    println!(\"world\");\n}",
            "--apply",
        ])
        .assert()
        .code(0);

    let content = fs::read_to_string(&file).unwrap();
    assert!(
        content.contains("world"),
        "ast replace-symbol --apply should modify file: {content}"
    );
    assert!(
        !content.contains("hello"),
        "old body should be gone: {content}"
    );
    assert!(content.contains("fn keep() {}"));
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_delete_symbol_apply() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("test.rs");
    fs::write(&file, "fn keep() {}\n\nfn victim() {}\n\nfn other() {}\n").unwrap();

    patchloom_in(dir.path())
        .args([
            "ast",
            "delete-symbol",
            "test.rs",
            "--symbol",
            "victim",
            "--apply",
        ])
        .assert()
        .code(0);

    let content = fs::read_to_string(&file).unwrap();
    assert!(
        !content.contains("fn victim"),
        "symbol should be gone: {content}"
    );
    assert!(content.contains("fn keep() {}"));
    assert!(content.contains("fn other() {}"));
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_replace_symbol_missing_exits_3() {
    let dir = TempDir::new().unwrap();
    let f = dir.path().join("test.rs");
    fs::write(&f, "fn real() {}\n").unwrap();
    patchloom_in(dir.path())
        .args([
            "ast",
            "replace-symbol",
            "test.rs",
            "--symbol",
            "nonexistent",
            "--content",
            "fn nonexistent() {}",
            "--apply",
        ])
        .assert()
        .code(3);
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_insert_apply() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("lib.rs");
    fs::write(&file, "fn existing() {}\n").unwrap();

    patchloom_in(dir.path())
        .args([
            "ast",
            "insert",
            "lib.rs",
            "--content",
            "fn added() { 1 }",
            "--after",
            "existing",
            "--apply",
        ])
        .assert()
        .code(0);

    let content = fs::read_to_string(&file).unwrap();
    assert!(
        content.contains("fn added()"),
        "ast insert --apply should add fn: {content}"
    );
    assert!(
        content.find("fn existing").unwrap() < content.find("fn added").unwrap(),
        "added after existing: {content}"
    );
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_insert_missing_content_is_invalid_input() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("lib.rs"), "fn existing() {}\n").unwrap();
    let out = patchloom_in(dir.path())
        .args([
            "--json", "ast", "insert", "lib.rs", "--after", "existing", "--apply",
        ])
        .assert()
        .code(1)
        .get_output()
        .stdout
        .clone();
    let v: serde_json::Value = serde_json::from_slice(&out).unwrap();
    assert_eq!(v["error_kind"], "invalid_input", "{v}");
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_insert_missing_file_is_not_found() {
    let dir = TempDir::new().unwrap();
    let out = patchloom_in(dir.path())
        .args([
            "--json",
            "ast",
            "insert",
            "gone.rs",
            "--content",
            "fn added() {}",
            "--after",
            "existing",
            "--apply",
        ])
        .assert()
        .code(1)
        .get_output()
        .stdout
        .clone();
    let v: serde_json::Value = serde_json::from_slice(&out).unwrap();
    let kind = v["error_kind"].as_str().unwrap_or("");
    assert!(
        kind == "not_found" || kind == "invalid_input",
        "missing file must be not_found or invalid_input, got {v}"
    );
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_rewrite_signature_check() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("lib.rs");
    fs::write(&file, "fn process(x: i32) {}\n").unwrap();

    patchloom_in(dir.path())
        .args([
            "ast",
            "rewrite-signature",
            "lib.rs",
            "--old",
            "process",
            "--parameters",
            "(x: u64)",
            "--return-type",
            "-> u64",
            "--check",
        ])
        .assert()
        .code(2);

    let content = fs::read_to_string(&file).unwrap();
    assert_eq!(content, "fn process(x: i32) {}\n");
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_rewrite_signature_kotlin_apply() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("Widget.kt");
    fs::write(&file, "fun process(x: Int): Int {\n    return x\n}\n").unwrap();

    patchloom_in(dir.path())
        .args([
            "ast",
            "rewrite-signature",
            "Widget.kt",
            "--old",
            "process",
            "--parameters",
            "(x: Int, y: Int)",
            "--return-type",
            ": List<Int>",
            "--apply",
        ])
        .assert()
        .code(0);

    let content = fs::read_to_string(&file).unwrap();
    assert!(
        content.contains("fun process(x: Int, y: Int): List<Int>"),
        "{content}"
    );
    assert!(content.contains("return x"), "{content}");
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_rewrite_signature_shell_check_invalid() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("script.sh");
    let original = "bar() { echo 1; }\n";
    fs::write(&file, original).unwrap();

    patchloom_in(dir.path())
        .args([
            "ast",
            "rewrite-signature",
            "script.sh",
            "--old",
            "bar",
            "--parameters",
            "()",
            "--check",
        ])
        .assert()
        .code(1);

    assert_eq!(fs::read_to_string(&file).unwrap(), original);
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_wrap_apply() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("lib.rs");
    fs::write(&file, "fn test_a() {}\nfn test_b() {}\n").unwrap();

    patchloom_in(dir.path())
        .args([
            "ast",
            "wrap",
            "lib.rs",
            "--wrapper",
            "mod tests",
            "--symbols",
            "test_a,test_b",
            "--apply",
        ])
        .assert()
        .code(0);

    let content = fs::read_to_string(&file).unwrap();
    assert!(
        content.contains("mod tests"),
        "wrapper should appear: {content}"
    );
    assert!(
        content.contains("fn test_a"),
        "wrapped symbol remains: {content}"
    );
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_imports_apply() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("main.rs");
    fs::write(&file, "use std::io;\n\nfn main() {}\n").unwrap();

    patchloom_in(dir.path())
        .args([
            "ast",
            "imports",
            "main.rs",
            "--add",
            "use std::collections::HashMap;",
            "--apply",
        ])
        .assert()
        .code(0);

    let content = fs::read_to_string(&file).unwrap();
    assert!(
        content.contains("use std::collections::HashMap"),
        "import should be added: {content}"
    );
    assert!(
        content.contains("use std::io"),
        "existing import remains: {content}"
    );
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_impact_no_refs_exits_3() {
    let dir = TempDir::new().unwrap();
    let f = dir.path().join("i.rs");
    // `isolated` is defined but never referenced
    fs::write(&f, "fn isolated() {}\n").unwrap();
    patchloom_in(dir.path())
        .args(["ast", "impact", "isolated", "i.rs"])
        .assert()
        .code(3);
}

#[test]
#[cfg(feature = "ast")]
fn test_ast_diff_no_changes_exits_3() {
    let dir = TempDir::new().unwrap();
    let f = dir.path().join("same.rs");
    fs::write(&f, "fn stable() {}\n").unwrap();
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .args(args)
            .current_dir(dir.path())
            .env("GIT_AUTHOR_NAME", "CI")
            .env("GIT_AUTHOR_EMAIL", "ci@example.com")
            .env("GIT_COMMITTER_NAME", "CI")
            .env("GIT_COMMITTER_EMAIL", "ci@example.com")
            .status()
            .expect("git command failed to spawn")
    };
    assert!(git(&["init", "-q"]).success());
    assert!(git(&["add", "-A"]).success());
    assert!(git(&["commit", "-q", "-m", "init"]).success());
    // File unchanged after commit, so diff should find no structural changes.
    patchloom_in(dir.path())
        .args(["ast", "diff", "same.rs", "--from", "HEAD"])
        .assert()
        .code(3);
}

/// `--glob` flag should filter files in AST directory scanning (#1171).
#[test]
fn test_ast_list_respects_glob_flag() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("lib.rs"), "fn foo() {}\n").unwrap();
    fs::write(dir.path().join("main.py"), "def bar(): pass\n").unwrap();

    // Without glob: both files should produce output.
    let out_all = patchloom_in(dir.path())
        .args(["ast", "list", "."])
        .output()
        .unwrap();
    let stdout_all = String::from_utf8_lossy(&out_all.stdout);
    assert!(stdout_all.contains("foo"), "should list foo from lib.rs");
    assert!(stdout_all.contains("bar"), "should list bar from main.py");

    // With glob *.rs: only Rust file should produce output.
    let out_rs = patchloom_in(dir.path())
        .args(["ast", "list", ".", "--glob", "*.rs"])
        .output()
        .unwrap();
    let stdout_rs = String::from_utf8_lossy(&out_rs.stdout);
    assert!(stdout_rs.contains("foo"), "should list foo from lib.rs");
    assert!(
        !stdout_rs.contains("bar"),
        "should NOT list bar from main.py"
    );
}

// ---------------------------------------------------------------------------
// --contain on ast list (MPI 2026-07-07 cycle 1 QA)
// ---------------------------------------------------------------------------

#[cfg(feature = "ast")]
#[test]
fn test_ast_list_contain_rejects_parent_escape() {
    let dir = TempDir::new().unwrap();
    let escape_name = format!(
        "patchloom-ast-escape-{}.rs",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis()
    );
    let outside = dir.path().parent().unwrap().join(&escape_name);
    fs::write(&outside, "fn secret() {}\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--cwd"])
        .arg(dir.path())
        .args(["--contain", "ast", "list", &format!("../{escape_name}")])
        .assert()
        .code(1)
        .stderr(
            predicate::str::contains("escapes")
                .or(predicate::str::contains("rejected"))
                .or(predicate::str::contains("workspace guard")),
        );

    let _ = fs::remove_file(&outside);
}

#[cfg(feature = "ast")]
#[test]
fn test_ast_deps_contain_rejects_parent_escape() {
    let dir = TempDir::new().unwrap();
    let escape_name = format!(
        "patchloom-ast-deps-escape-{}.rs",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis()
    );
    let outside = dir.path().parent().unwrap().join(&escape_name);
    fs::write(&outside, "fn secret() {}\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--cwd"])
        .arg(dir.path())
        .args(["--contain", "ast", "deps", &format!("../{escape_name}")])
        .assert()
        .code(1)
        .stderr(
            predicate::str::contains("escapes")
                .or(predicate::str::contains("rejected"))
                .or(predicate::str::contains("workspace guard")),
        );

    let _ = fs::remove_file(&outside);
}

#[cfg(feature = "ast")]
#[test]
fn test_ast_map_contain_rejects_parent_escape() {
    let dir = TempDir::new().unwrap();
    let escape_name = format!(
        "patchloom-ast-map-escape-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis()
    );
    let outside = dir.path().parent().unwrap().join(&escape_name);
    fs::create_dir_all(&outside).unwrap();
    fs::write(outside.join("lib.rs"), "fn secret() {}\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--cwd"])
        .arg(dir.path())
        .args(["--contain", "ast", "map", &format!("../{escape_name}")])
        .assert()
        .code(1)
        .stderr(
            predicate::str::contains("escapes")
                .or(predicate::str::contains("rejected"))
                .or(predicate::str::contains("workspace guard")),
        );

    let _ = fs::remove_dir_all(&outside);
}

#[cfg(feature = "ast")]
#[test]
fn test_ast_list_contain_rejects_absolute_outside_workspace() {
    let dir = TempDir::new().unwrap();
    let outside = std::env::temp_dir().join(format!(
        "patchloom-ast-abs-escape-{}.rs",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis()
    ));
    fs::write(&outside, "fn secret() {}\n").unwrap();

    Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--cwd"])
        .arg(dir.path())
        .args(["--contain", "ast", "list"])
        .arg(&outside)
        .assert()
        .code(1)
        .stderr(
            predicate::str::contains("escapes")
                .or(predicate::str::contains("rejected"))
                .or(predicate::str::contains("workspace guard")),
        );

    let _ = fs::remove_file(&outside);
}

#[cfg(feature = "ast")]
#[test]
fn test_ast_list_without_contain_allows_parent_escape() {
    let dir = TempDir::new().unwrap();
    let escape_name = format!(
        "patchloom-ast-open-escape-{}.rs",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis()
    );
    let outside = dir.path().parent().unwrap().join(&escape_name);
    fs::write(&outside, "fn open_secret() {}\n").unwrap();

    // Default CLI is unrestricted: reading ../ is allowed without --contain
    // (same trust model as create without --contain).
    Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--cwd"])
        .arg(dir.path())
        .args(["ast", "list", &format!("../{escape_name}")])
        .assert()
        .code(0)
        .stdout(predicate::str::contains("open_secret"));

    let _ = fs::remove_file(&outside);
}

#[cfg(feature = "ast")]
#[test]
fn test_ast_list_empty_path_rejected() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("lib.rs"), "fn keep() {}\n").unwrap();

    // Empty path previously joined to cwd and listed the entire workspace
    // (agent footgun when a path argument is omitted or blank).
    Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--cwd"])
        .arg(dir.path())
        .args(["ast", "list", ""])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("path must not be empty"));
}

#[cfg(feature = "ast")]
#[test]
fn test_ast_list_whitespace_only_path_rejected() {
    let dir = TempDir::new().unwrap();
    Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--cwd"])
        .arg(dir.path())
        .args(["ast", "list", "   "])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("path must not be empty"));
}

// ---------------------------------------------------------------------------
// ast validate must not vacuous-succeed on unsupported / empty targets
// ---------------------------------------------------------------------------

#[cfg(feature = "ast")]
#[test]
fn test_ast_validate_unsupported_language_is_invalid_input() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("notes.txt"), "not source code\n").unwrap();

    let output = patchloom_in(dir.path())
        .args(["--json", "ast", "validate", "notes.txt"])
        .output()
        .unwrap();

    assert_eq!(
        output.status.code(),
        Some(1),
        "unsupported language is invalid_input (not empty-symbol no_matches); stdout={}",
        String::from_utf8_lossy(&output.stdout)
    );
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(json["ok"], false);
    assert_eq!(json["error_kind"], "invalid_input");
    assert!(
        json["error"]
            .as_str()
            .unwrap_or("")
            .contains("Unsupported language"),
        "error should name unsupported language: {json}"
    );
}

#[cfg(feature = "ast")]
#[test]
fn test_ast_validate_empty_dir_is_no_matches() {
    let dir = TempDir::new().unwrap();
    fs::create_dir(dir.path().join("empty")).unwrap();
    fs::write(dir.path().join("empty/readme.md"), "# no grammar\n").unwrap();

    let output = patchloom_in(dir.path())
        .args(["--json", "ast", "validate", "empty"])
        .output()
        .unwrap();

    assert_eq!(
        output.status.code(),
        Some(3),
        "dir with no source files must not vacuous-succeed; stdout={}",
        String::from_utf8_lossy(&output.stdout)
    );
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(json["error_kind"], "no_matches");
}

#[cfg(feature = "ast")]
#[test]
fn test_ast_validate_ok_rust_still_succeeds() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("ok.rs"), "fn main() {}\n").unwrap();

    let output = patchloom_in(dir.path())
        .args(["--json", "ast", "validate", "ok.rs"])
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(0));
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let arr = json.as_array().expect("validate --json is an array");
    assert_eq!(arr.len(), 1);
    assert_eq!(arr[0]["valid"], true);
}

/// Sole explicit binary AST paths must be `error_kind: binary`, not
/// no_matches / unsupported-language / missing-symbol (NUL is valid UTF-8).
#[cfg(feature = "ast")]
#[test]
fn test_ast_sole_binary_is_binary_error_kind() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("blob.bin"), b"hello\x00world").unwrap();

    for args in [
        vec!["--json", "ast", "list", "blob.bin"],
        vec!["--json", "ast", "validate", "blob.bin"],
        vec![
            "--json", "ast", "rename", "blob.bin", "--old", "foo", "--new", "bar",
        ],
        vec![
            "--json", "ast", "replace", "blob.bin", "foo", "--old", "a", "--new", "b",
        ],
    ] {
        let output = patchloom_in(dir.path()).args(&args).output().unwrap();
        assert_eq!(
            output.status.code(),
            Some(1),
            "args={args:?} stdout={}",
            String::from_utf8_lossy(&output.stdout)
        );
        let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(json["error_kind"], "binary", "args={args:?} json={json}");
        assert!(
            json["error"]
                .as_str()
                .unwrap_or("")
                .to_lowercase()
                .contains("binary"),
            "args={args:?} json={json}"
        );
    }
}

/// Sole-path AST invalid UTF-8 peels as `invalid_encoding` (#1963 / #1974).
#[cfg(feature = "ast")]
#[test]
fn test_ast_sole_invalid_encoding_error_kind() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("bad.rs"), b"fn foo() { \xff }\n").unwrap();

    for args in [
        vec!["--json", "ast", "list", "bad.rs"],
        vec!["--json", "ast", "validate", "bad.rs"],
        vec![
            "--json", "ast", "rename", "bad.rs", "--old", "foo", "--new", "bar",
        ],
        vec![
            "--json", "ast", "replace", "bad.rs", "foo", "--old", "a", "--new", "b",
        ],
    ] {
        let output = patchloom_in(dir.path()).args(&args).output().unwrap();
        assert_eq!(
            output.status.code(),
            Some(1),
            "args={args:?} stdout={}",
            String::from_utf8_lossy(&output.stdout)
        );
        let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(
            json["error_kind"], "invalid_encoding",
            "args={args:?} json={json}"
        );
        assert_eq!(json["ok"], false, "args={args:?} json={json}");
    }
}

/// Directory rename walk: unreadable files must not be reported as symbol
/// not found when they may have masked the scan (SoftTextSkip::Unreadable).
#[cfg(all(unix, feature = "ast"))]
#[test]
fn test_ast_rename_dir_unreadable_not_no_matches() {
    use std::os::unix::fs::PermissionsExt;

    let dir = TempDir::new().unwrap();
    let src = dir.path().join("src");
    fs::create_dir(&src).unwrap();
    // No matching symbol; only an unreadable file. Soft-skip must not look
    // like "symbol not found".
    let locked = src.join("locked.rs");
    fs::write(&locked, "fn secret() {}\n").unwrap();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
    // Root can still read mode-000; skip when permissions do not block.
    if fs::read_to_string(&locked).is_ok() {
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o644)).unwrap();
        return;
    }

    let output = patchloom_in(dir.path())
        .args([
            "--json", "ast", "rename", "src", "--old", "secret", "--new", "public",
        ])
        .output()
        .unwrap();
    let _ = fs::set_permissions(&locked, fs::Permissions::from_mode(0o644));

    assert_eq!(
        output.status.code(),
        Some(1),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(json["error_kind"], "invalid_input", "{json}");
    let err = json["error"].as_str().unwrap_or("");
    assert!(
        err.contains("could not read") && err.contains("not reporting as symbol"),
        "expected unreadable mask message, got: {json}"
    );
    // Real no_matches uses "symbol '…' not found"; must not use that shape.
    assert!(
        !err.contains("symbol '") && !err.contains("no_matches"),
        "must not use no_matches shape: {json}"
    );
}

/// Content SoftSkip (binary) in a dir with no matches is still no_matches.
#[cfg(feature = "ast")]
#[test]
fn test_ast_rename_dir_binary_only_is_no_matches() {
    let dir = TempDir::new().unwrap();
    let src = dir.path().join("src");
    fs::create_dir(&src).unwrap();
    fs::write(src.join("blob.bin"), b"fn secret()\x00{}\n").unwrap();

    let output = patchloom_in(dir.path())
        .args([
            "--json", "ast", "rename", "src", "--old", "secret", "--new", "public",
        ])
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(3),
        "stdout={}",
        String::from_utf8_lossy(&output.stdout)
    );
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(json["error_kind"], "no_matches", "{json}");
}

/// Directory ast list with only unreadable sources is not no_matches.
#[test]
fn test_ast_list_dir_all_unreadable_not_no_matches() {
    let dir = TempDir::new().unwrap();
    let a = dir.path().join("a.rs");
    fs::write(&a, "fn foo() {}\n").unwrap();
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
            .args(["ast", "list", "."])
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
