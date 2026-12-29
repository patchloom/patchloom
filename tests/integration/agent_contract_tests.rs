use super::*;

fn missing_error(dir: &std::path::Path, args: &[&str]) -> (Option<i32>, String) {
    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .args(["--json", "--cwd"])
        .arg(dir)
        .args(args)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let err = serde_json::from_str::<serde_json::Value>(&stdout)
        .ok()
        .and_then(|v| v.get("error").and_then(|e| e.as_str()).map(str::to_string))
        .unwrap_or_else(|| stdout.to_string());
    (output.status.code(), err)
}

fn assert_typed_missing(args: &[&str], needle: &str) {
    let dir = TempDir::new().unwrap();
    let (code, err) = missing_error(dir.path(), args);
    assert_ne!(code, Some(0), "{args:?} should fail: {err}");
    assert!(
        err.contains(needle),
        "{args:?} must name the typed path: {err}"
    );
    let abs = dir.path().to_string_lossy().replace('\\', "/");
    assert!(
        !err.replace('\\', "/").contains(&abs),
        "{args:?} must not use the resolved directory: {err}"
    );
}

#[test]
fn missing_files_name_the_typed_path() {
    assert_typed_missing(&["tx", "missing.json"], "failed to read missing.json");
    assert_typed_missing(&["explain", "missing.json"], "failed to read missing.json");
    assert_typed_missing(&["batch", "missing.txt"], "failed to read missing.txt");
    assert_typed_missing(&["read", "missing.txt"], "failed to read missing.txt");
    assert_typed_missing(
        &["doc", "get", "missing.json", "name"],
        "failed to read missing.json",
    );
    assert_typed_missing(
        &["patch", "check", "missing.diff"],
        "failed to read missing.diff",
    );
}

#[test]
fn nested_json_paths_use_forward_slashes() {
    let dir = TempDir::new().unwrap();
    let nested = dir.path().join("src");
    fs::create_dir(&nested).unwrap();
    fs::write(nested.join("note.txt"), "hello needle\n").unwrap();

    for args in [
        vec!["search", "needle", "--json"],
        vec!["list-files", "--json"],
    ] {
        let output = Command::cargo_bin("patchloom")
            .unwrap()
            .args(["--cwd"])
            .arg(dir.path())
            .args(&args)
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&output.stdout);
        assert!(
            text.contains("src/note.txt"),
            "{args:?} must use a forward slash: {text}"
        );
        assert!(
            !text.contains(r"src\note.txt"),
            "{args:?} must not use a backslash: {text}"
        );
    }
}
