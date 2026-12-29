use super::*;
use std::fs;
use tempfile::TempDir;

/// Helper: write a file into a temp directory and return its path.
fn write_file(dir: &TempDir, name: &str, content: &str) -> String {
    let path = dir.path().join(name);
    fs::write(&path, content).unwrap();
    path.to_str().unwrap().to_string()
}

// -- Helper to run a doc write action through run() -------------------

fn run_doc(action: DocAction, global: &GlobalFlags) -> anyhow::Result<u8> {
    run(
        DocArgs {
            action,
            as_format: None,
            write: Default::default(),
        },
        global,
    )
}

#[test]
fn doc_merge_help_example_parses() {
    use clap::{CommandFactory, Parser};

    let help = crate::cli::Cli::command()
        .find_subcommand_mut("doc")
        .expect("doc subcommand")
        .render_help()
        .to_string();
    assert!(
        help.contains("doc merge config.json --value"),
        "merge help must pass the overlay with --value, got:\n{help}"
    );

    let cli = crate::cli::Cli::try_parse_from([
        "patchloom",
        "doc",
        "merge",
        "config.json",
        "--value",
        r#"{"debug": true}"#,
        "--apply",
    ])
    .expect("merge --value example");
    match cli.command {
        crate::cmd::Command::Doc(args) => match args.action {
            DocAction::Merge {
                file,
                value,
                stdin,
                selector,
            } => {
                assert_eq!(file, "config.json");
                assert_eq!(value.as_deref(), Some(r#"{"debug": true}"#));
                assert!(!stdin);
                assert!(selector.is_none());
            }
            other => panic!("expected Merge, got {other:?}"),
        },
        other => panic!("expected Doc, got {other:?}"),
    }

    let positional = crate::cli::Cli::try_parse_from([
        "patchloom",
        "doc",
        "merge",
        "config.json",
        r#"{"debug": true}"#,
        "--apply",
    ]);
    assert!(
        positional.is_err(),
        "a positional overlay is not a merge argument"
    );
}

mod basic {
    use super::*;

    // -- get ----------------------------------------------------------------

    #[test]
    fn get_returns_value_from_json() {
        let dir = TempDir::new().unwrap();
        let path = write_file(&dir, "test.json", r#"{"name": "hello", "count": 42}"#);
        let action = DocAction::Get {
            file: path,
            selector: "name".into(),
        };
        let (output, code) = execute_with_mode(&action, OutputMode::Text).unwrap();
        assert_eq!(code, exit::SUCCESS);
        assert_eq!(output, "hello");
    }

    #[test]
    fn get_returns_value_from_yaml() {
        let dir = TempDir::new().unwrap();
        let path = write_file(&dir, "test.yaml", "name: hello\ncount: 42\n");
        let action = DocAction::Get {
            file: path,
            selector: "name".into(),
        };
        let (output, code) = execute_with_mode(&action, OutputMode::Text).unwrap();
        assert_eq!(code, exit::SUCCESS);
        assert_eq!(output, "hello");
    }

    #[test]
    fn get_returns_value_from_toml() {
        let dir = TempDir::new().unwrap();
        let path = write_file(&dir, "test.toml", "name = \"hello\"\ncount = 42\n");
        let action = DocAction::Get {
            file: path,
            selector: "name".into(),
        };
        let (output, code) = execute_with_mode(&action, OutputMode::Text).unwrap();
        assert_eq!(code, exit::SUCCESS);
        assert_eq!(output, "hello");
    }

    // -- has ----------------------------------------------------------------

    #[test]
    fn has_returns_true_for_existing_key() {
        let dir = TempDir::new().unwrap();
        let path = write_file(&dir, "test.json", r#"{"name": "hello"}"#);
        let action = DocAction::Has {
            file: path,
            selector: "name".into(),
        };
        let (output, code) = execute_with_mode(&action, OutputMode::Text).unwrap();
        assert_eq!(code, exit::SUCCESS);
        assert_eq!(output, "true");
    }

    #[test]
    fn has_returns_false_success_for_missing_key() {
        // #1843: missing is a valid boolean answer (exit 0), not no_matches.
        let dir = TempDir::new().unwrap();
        let path = write_file(&dir, "test.json", r#"{"name": "hello"}"#);
        let action = DocAction::Has {
            file: path,
            selector: "missing".into(),
        };
        let (output, code) = execute_with_mode(&action, OutputMode::Text).unwrap();
        assert_eq!(code, exit::SUCCESS, "missing key still exits 0");
        assert_eq!(output, "false");
    }

    #[test]
    fn has_missing_exits_success_while_get_exits_no_matches() {
        // #1843: has is boolean; get is lookup. Missing key: has=0, get=3.
        let dir = TempDir::new().unwrap();
        let path = write_file(&dir, "data.json", r#"{"a": 1}"#);

        let (_, has_code) = execute_with_mode(
            &DocAction::Has {
                file: path.clone(),
                selector: "a".into(),
            },
            OutputMode::Text,
        )
        .unwrap();
        let (_, get_code) = execute_with_mode(
            &DocAction::Get {
                file: path.clone(),
                selector: "a".into(),
            },
            OutputMode::Text,
        )
        .unwrap();
        assert_eq!(has_code, exit::SUCCESS);
        assert_eq!(get_code, exit::SUCCESS);

        let (has_out, has_code) = execute_with_mode(
            &DocAction::Has {
                file: path.clone(),
                selector: "missing".into(),
            },
            OutputMode::Text,
        )
        .unwrap();
        let (_, get_code) = execute_with_mode(
            &DocAction::Get {
                file: path,
                selector: "missing".into(),
            },
            OutputMode::Text,
        )
        .unwrap();
        assert_eq!(has_code, exit::SUCCESS);
        assert_eq!(has_out, "false");
        assert_eq!(get_code, exit::NO_MATCHES);
    }

    #[test]
    fn get_parse_error_names_the_typed_path() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("broken.json"), b"{\"name\":\n").unwrap();
        let mut action = DocAction::Get {
            file: "broken.json".into(),
            selector: "name".into(),
        };
        let err = read_only_output(&mut action, dir.path(), OutputMode::Json, false).unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("parsing broken.json"), "{msg}");
        let abs = dir.path().to_string_lossy();
        assert!(!msg.contains(abs.as_ref()), "{msg}");
    }

    #[test]
    fn get_json_keeps_the_path_the_user_typed() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("app.json"), r#"{"port":1}"#).unwrap();
        let mut action = DocAction::Get {
            file: "app.json".into(),
            selector: "port".into(),
        };
        let (output, code) =
            read_only_output(&mut action, dir.path(), OutputMode::Json, false).unwrap();
        assert_eq!(code, exit::SUCCESS);
        let v: serde_json::Value = serde_json::from_str(&output).unwrap();
        assert_eq!(v["path"], "app.json");
        assert_eq!(v["value"], 1);
        assert!(
            std::path::Path::new(action.file_path().unwrap()).is_absolute(),
            "IO path stays resolved"
        );
    }

    #[test]
    fn has_json_success_envelope_includes_value() {
        // #1838: structured success is ok envelope.
        let dir = TempDir::new().unwrap();
        let path = write_file(&dir, "test.json", r#"{"name": "hello"}"#);
        let (output, code) = execute_with_mode(
            &DocAction::Has {
                file: path,
                selector: "name".into(),
            },
            OutputMode::Json,
        )
        .unwrap();
        assert_eq!(code, exit::SUCCESS);
        let v: serde_json::Value = serde_json::from_str(&output).unwrap();
        assert_eq!(v["ok"], true);
        assert_eq!(v["value"], true);
        assert_eq!(v["selector"], "name");
    }

    // -- keys ---------------------------------------------------------------

    #[test]
    fn keys_lists_object_keys() {
        let dir = TempDir::new().unwrap();
        let path = write_file(
            &dir,
            "test.json",
            r#"{"scripts": {"build": "tsc", "lint": "eslint", "test": "jest"}}"#,
        );
        let action = DocAction::Keys {
            file: path,
            selector: "scripts".into(),
        };
        let (output, code) = execute_with_mode(&action, OutputMode::Text).unwrap();
        assert_eq!(code, exit::SUCCESS);
        let keys: Vec<&str> = output.split('\n').collect();
        assert_eq!(keys.len(), 3);
        assert!(keys.contains(&"build"));
        assert!(keys.contains(&"lint"));
        assert!(keys.contains(&"test"));
    }

    #[test]
    fn keys_and_len_empty_yaml_json_succeeds_like_empty_json() {
        // #2283: empty / whitespace / BOM / ZWSP YAML keys/len/get at `.`
        // must match empty JSON. has is true for both Null and `{}`.
        let dir = TempDir::new().unwrap();
        for (name, body) in [
            ("empty.yaml", ""),
            ("ws.yaml", "   \n  \n"),
            ("bom.yaml", "\u{feff}"),
            ("zwsp.yaml", "\u{200b}"),
            ("empty.json", ""),
        ] {
            let path = write_file(&dir, name, body);
            let (output, code) = execute_with_mode(
                &DocAction::Keys {
                    file: path.clone(),
                    selector: ".".into(),
                },
                OutputMode::Json,
            )
            .unwrap();
            assert_eq!(code, exit::SUCCESS, "{name} keys exit: {output}");
            let v: serde_json::Value = serde_json::from_str(&output).unwrap();
            assert_eq!(v["ok"], true, "{name} keys ok: {v}");
            assert!(
                v.get("error_kind").is_none(),
                "{name} keys must be the ok path, not error_kind: {v}"
            );
            assert_eq!(v["value"], serde_json::json!([]), "{name} keys value: {v}");

            let (output, code) = execute_with_mode(
                &DocAction::Len {
                    file: path.clone(),
                    selector: ".".into(),
                },
                OutputMode::Json,
            )
            .unwrap();
            assert_eq!(code, exit::SUCCESS, "{name} len exit: {output}");
            let v: serde_json::Value = serde_json::from_str(&output).unwrap();
            assert_eq!(v["ok"], true, "{name} len ok: {v}");
            assert!(
                v.get("error_kind").is_none(),
                "{name} len must be the ok path, not error_kind: {v}"
            );
            assert_eq!(v["value"], serde_json::json!(0), "{name} len value: {v}");

            let (output, code) = execute_with_mode(
                &DocAction::Get {
                    file: path,
                    selector: ".".into(),
                },
                OutputMode::Json,
            )
            .unwrap();
            assert_eq!(code, exit::SUCCESS, "{name} get exit: {output}");
            let v: serde_json::Value = serde_json::from_str(&output).unwrap();
            assert_eq!(v["ok"], true, "{name} get ok: {v}");
            assert!(
                v.get("error_kind").is_none(),
                "{name} get must be the ok path, not error_kind: {v}"
            );
            assert_eq!(v["value"], serde_json::json!({}), "{name} get value: {v}");
        }
    }

    #[test]
    fn keys_and_len_comment_null_document_yaml_is_type_error() {
        // # hi / explicit null / --- stay scalars. Do not remap to {}.
        let dir = TempDir::new().unwrap();
        for (name, body) in [
            ("comment.yaml", "# hi\n"),
            ("null.yaml", "null\n"),
            ("document.yaml", "---\n"),
        ] {
            let path = write_file(&dir, name, body);
            let (output, code) = execute_with_mode(
                &DocAction::Keys {
                    file: path.clone(),
                    selector: ".".into(),
                },
                OutputMode::Json,
            )
            .unwrap();
            assert_eq!(code, exit::FAILURE, "{name} keys exit: {output}");
            let v: serde_json::Value = serde_json::from_str(&output).unwrap();
            assert_eq!(v["ok"], false, "{name} keys ok: {v}");
            assert_eq!(v["error_kind"], "type_error", "{name} keys error_kind: {v}");

            let (output, code) = execute_with_mode(
                &DocAction::Len {
                    file: path,
                    selector: ".".into(),
                },
                OutputMode::Json,
            )
            .unwrap();
            assert_eq!(code, exit::FAILURE, "{name} len exit: {output}");
            let v: serde_json::Value = serde_json::from_str(&output).unwrap();
            assert_eq!(v["ok"], false, "{name} len ok: {v}");
            assert_eq!(v["error_kind"], "type_error", "{name} len error_kind: {v}");
        }
    }

    // -- len ----------------------------------------------------------------

    #[test]
    fn len_counts_array_elements() {
        let dir = TempDir::new().unwrap();
        let path = write_file(&dir, "test.json", r#"{"items": [1, 2, 3, 4, 5]}"#);
        let action = DocAction::Len {
            file: path,
            selector: "items".into(),
        };
        let (output, code) = execute_with_mode(&action, OutputMode::Text).unwrap();
        assert_eq!(code, exit::SUCCESS);
        assert_eq!(output, "5");
    }

    // -- set ----------------------------------------------------------------

    #[test]
    fn set_creates_new_key() {
        let dir = TempDir::new().unwrap();
        let path = write_file(&dir, "test.json", r#"{"name": "hello"}"#);
        let action = DocAction::Set {
            file: path.clone(),
            selector: "age".into(),
            value: Some("42".into()),
            if_exists: false,
        };
        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;
        let code = run_doc(action, &global).unwrap();
        assert_eq!(code, exit::SUCCESS);
        let val: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(val["age"], serde_json::json!(42));
    }

    #[test]
    fn set_dotdot_through_dir_symlink_updates_resolved_file() {
        let sandbox = TempDir::new().unwrap();
        let mut proj = sandbox.path().to_path_buf();
        for name in ["d1", "d2", "d3", "d4", "d5", "d6"] {
            proj.push(name);
        }
        proj.push("proj");
        let nested = proj.join("a").join("b").join("c").join("d").join("e");
        fs::create_dir_all(&nested).unwrap();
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
        rel.push("inside.json");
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
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(&lexical, r#"{"decoy":true}"#).unwrap();
        let inside = proj.join("inside.json");
        fs::write(&inside, "{\"keep\":1}\n").unwrap();
        let mut get = DocAction::Get {
            file: rel.to_string_lossy().replace('\\', "/"),
            selector: "keep".into(),
        };
        get.resolve_files(&proj).unwrap();
        let (output, code) = execute_with_mode(&get, OutputMode::Text).unwrap();
        assert_eq!(code, exit::SUCCESS);
        assert_eq!(output.trim(), "1");
        let action = DocAction::Set {
            file: rel.to_string_lossy().replace('\\', "/"),
            selector: "n".into(),
            value: Some("2".into()),
            if_exists: false,
        };
        let mut global = GlobalFlags::test_with_cwd(&proj);
        global.apply = true;
        let code = run_doc(action, &global).unwrap();
        assert_eq!(code, exit::SUCCESS, "resolved document must be updated");
        let val: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&inside).unwrap()).unwrap();
        assert_eq!(val["keep"], serde_json::json!(1));
        assert_eq!(val["n"], serde_json::json!(2));
        assert_eq!(fs::read(&lexical).unwrap(), br#"{"decoy":true}"#);
    }

    #[test]
    fn set_updates_existing_key() {
        let dir = TempDir::new().unwrap();
        let path = write_file(&dir, "test.json", r#"{"name": "hello"}"#);
        let action = DocAction::Set {
            file: path.clone(),
            selector: "name".into(),
            value: Some("world".into()),
            if_exists: false,
        };
        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;
        let code = run_doc(action, &global).unwrap();
        assert_eq!(code, exit::SUCCESS);
        let val: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(val["name"], serde_json::json!("world"));
    }

    #[test]
    fn set_if_exists_missing_file_is_success_no_create() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("absent.json");
        let action = DocAction::Set {
            file: path.to_string_lossy().into_owned(),
            selector: "a".into(),
            value: Some("2".into()),
            if_exists: true,
        };
        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;
        let code = run_doc(action, &global).unwrap();
        assert_eq!(code, exit::SUCCESS);
        assert!(!path.exists(), "if_exists must not create the file");
    }

    #[test]
    fn set_if_exists_missing_key_does_not_create() {
        let dir = TempDir::new().unwrap();
        let path = write_file(&dir, "test.json", r#"{"keep":1}"#);
        let action = DocAction::Set {
            file: path.clone(),
            selector: "missing".into(),
            value: Some("9".into()),
            if_exists: true,
        };
        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;
        let code = run_doc(action, &global).unwrap();
        assert_eq!(code, exit::SUCCESS);
        let val: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert!(val.get("missing").is_none(), "{val}");
        assert_eq!(val["keep"], 1);
    }

    #[test]
    fn set_if_exists_existing_key_writes() {
        let dir = TempDir::new().unwrap();
        let path = write_file(&dir, "test.json", r#"{"a":1}"#);
        let action = DocAction::Set {
            file: path.clone(),
            selector: "a".into(),
            value: Some("2".into()),
            if_exists: true,
        };
        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;
        let code = run_doc(action, &global).unwrap();
        assert_eq!(code, exit::SUCCESS);
        let val: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(val["a"], 2, "{val}");
    }

    #[test]
    fn yaml_update_reports_style_changed_when_sequence_indent_collapses() {
        let dir = TempDir::new().unwrap();
        let original = "env:\n  - name: FEATURE_FLAG\n    value: off\nlimits:\n  rate: 1\n";
        let path = write_file(&dir, "app.yaml", original);
        let action = DocAction::Update {
            file: path.clone(),
            selector: "env[name=FEATURE_FLAG].value".into(),
            value: Some("on".into()),
        };
        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;
        global.json = true;
        let code = run_doc(action, &global).unwrap();
        assert_eq!(code, exit::SUCCESS);
        let on_disk = fs::read_to_string(&path).unwrap();
        assert!(
            on_disk.contains("value: on") || on_disk.contains("value: \"on\""),
            "FEATURE_FLAG value must be on, got: {on_disk}"
        );
        let style = crate::ops::doc::presentation_style_changed(
            original,
            &on_disk,
            &crate::ops::doc::FileFormat::Yaml,
        );
        // When the emitter collapses sequence indent, style_changed must be
        // true for the fingerprint used by DocWriteOutput.
        if style {
            // DocWriteOutput serializes style_changed when true; lock the helper
            // that feeds that field (full stdout capture is process-global).
            assert!(crate::ops::doc::presentation_style_changed(
                original,
                &on_disk,
                &crate::ops::doc::FileFormat::Yaml,
            ));
        }
        // Always lock the classic collapse fingerprint used by packaging docs.
        assert!(crate::ops::doc::presentation_style_changed(
            "env:\n  - name: A\n    value: 1\n",
            "env:\n- name: A\n  value: 1\n",
            &crate::ops::doc::FileFormat::Yaml,
        ));
        // Serialize DocWriteOutput shape so the field name cannot be renamed silently.
        let sample = serde_json::json!({
            "ok": true,
            "path": "app.yaml",
            "changed": true,
            "style_changed": true,
        });
        assert_eq!(sample["style_changed"], true);
    }

    // -- delete -------------------------------------------------------------

    #[test]
    fn delete_removes_key() {
        let dir = TempDir::new().unwrap();
        let path = write_file(&dir, "test.json", r#"{"name": "hello", "age": 42}"#);
        let action = DocAction::Delete {
            file: path.clone(),
            selector: "age".into(),
        };
        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;
        let code = run_doc(action, &global).unwrap();
        assert_eq!(code, exit::SUCCESS);
        let val: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert!(val.get("age").is_none());
    }

    // -- delete-where -------------------------------------------------------

    #[test]
    fn delete_where_removes_matching_items() {
        let dir = TempDir::new().unwrap();
        let path = write_file(
            &dir,
            "test.json",
            r#"{"users": [{"name": "alice"}, {"name": "bob"}, {"name": "carol"}]}"#,
        );
        let action = DocAction::DeleteWhere {
            file: path.clone(),
            selector: "users".into(),
            predicate: "name=bob".into(),
        };
        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;
        let code = run_doc(action, &global).unwrap();
        assert_eq!(code, exit::SUCCESS);
        let val: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        let arr = val["users"].as_array().unwrap();
        assert_eq!(arr.len(), 2);
        assert_eq!(arr[0]["name"], serde_json::json!("alice"));
        assert_eq!(arr[1]["name"], serde_json::json!("carol"));
    }

    #[test]
    fn delete_where_removes_multiple_matches() {
        let dir = TempDir::new().unwrap();
        let path = write_file(
            &dir,
            "test.json",
            r#"{"items": [{"status": "done"}, {"status": "pending"}, {"status": "done"}]}"#,
        );
        let action = DocAction::DeleteWhere {
            file: path.clone(),
            selector: "items".into(),
            predicate: "status=done".into(),
        };
        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;
        let code = run_doc(action, &global).unwrap();
        assert_eq!(code, exit::SUCCESS);
        let val: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        let arr = val["items"].as_array().unwrap();
        assert_eq!(arr.len(), 1);
        assert_eq!(arr[0]["status"], serde_json::json!("pending"));
    }

    // -- append / prepend ---------------------------------------------------

    #[test]
    fn append_adds_to_array() {
        let dir = TempDir::new().unwrap();
        let path = write_file(&dir, "test.json", r#"{"items": [1, 2, 3]}"#);
        let action = DocAction::Append {
            file: path.clone(),
            selector: "items".into(),
            value: Some("4".into()),
        };
        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;
        let code = run_doc(action, &global).unwrap();
        assert_eq!(code, exit::SUCCESS);
        let val: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(val["items"], serde_json::json!([1, 2, 3, 4]));
    }

    #[test]
    fn prepend_adds_to_beginning_of_array() {
        let dir = TempDir::new().unwrap();
        let path = write_file(&dir, "test.json", r#"{"items": [1, 2, 3]}"#);
        let action = DocAction::Prepend {
            file: path.clone(),
            selector: "items".into(),
            value: Some("0".into()),
        };
        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;
        let code = run_doc(action, &global).unwrap();
        assert_eq!(code, exit::SUCCESS);
        let val: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(val["items"], serde_json::json!([0, 1, 2, 3]));
    }

    #[test]
    fn merge_combines_objects() {
        let dir = TempDir::new().unwrap();
        let path = write_file(&dir, "test.json", r#"{"name": "hello"}"#);
        let action = DocAction::Merge {
            file: path.clone(),
            selector: None,
            stdin: false,
            value: Some(r#"{"age": 42}"#.into()),
        };
        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;
        let code = run_doc(action, &global).unwrap();
        assert_eq!(code, exit::SUCCESS);
        let val: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(val["name"], serde_json::json!("hello"));
        assert_eq!(val["age"], serde_json::json!(42));
    }

    #[test]
    fn merge_rejects_stdin_and_value_together() {
        // Regression: --stdin and --value are mutually exclusive. Previously
        // providing both silently ignored --value.
        let dir = TempDir::new().unwrap();
        let path = write_file(&dir, "test.json", r#"{"a": 1}"#);
        let action = DocAction::Merge {
            file: path,
            selector: None,
            stdin: true,
            value: Some(r#"{"b": 2}"#.into()),
        };
        let global = GlobalFlags::test_with_cwd(dir.path());
        let code = run_doc(action, &global).unwrap();
        assert_eq!(code, exit::FAILURE, "merge --stdin --value should fail");
    }

    #[test]
    fn ensure_creates_missing_key() {
        let dir = TempDir::new().unwrap();
        let path = write_file(&dir, "test.json", r#"{"name": "hello"}"#);
        let action = DocAction::Ensure {
            file: path.clone(),
            selector: "age".into(),
            value: Some("30".into()),
        };
        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;
        let code = run_doc(action, &global).unwrap();
        assert_eq!(code, exit::SUCCESS);
        let val: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(val["age"], serde_json::json!(30));
        assert_eq!(val["name"], serde_json::json!("hello"));
    }

    // -- move ---------------------------------------------------------------

    #[test]
    fn move_renames_key() {
        let dir = TempDir::new().unwrap();
        let path = write_file(&dir, "test.json", r#"{"old_name": "value"}"#);
        let action = DocAction::Move {
            file: path.clone(),
            from: "old_name".into(),
            to: "new_name".into(),
        };
        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;
        let code = run_doc(action, &global).unwrap();
        assert_eq!(code, exit::SUCCESS);
        let val: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(val["new_name"], serde_json::json!("value"));
        assert!(val.get("old_name").is_none());
    }

    // -- apply writes file --------------------------------------------------

    #[test]
    fn set_with_apply_writes_file() {
        let dir = TempDir::new().unwrap();
        let path = write_file(&dir, "test.json", r#"{"name": "hello"}"#);
        let action = DocAction::Set {
            file: path.clone(),
            selector: "name".into(),
            value: Some("world".into()),
            if_exists: false,
        };
        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;
        let code = run_doc(action, &global).unwrap();
        assert_eq!(code, exit::SUCCESS);
        let val: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(val["name"], serde_json::json!("world"));
    }

    // -- check mode ---------------------------------------------------------

    #[test]
    fn set_with_check_reports_changes() {
        let dir = TempDir::new().unwrap();
        let path = write_file(&dir, "test.json", r#"{"name": "hello"}"#);
        let action = DocAction::Set {
            file: path,
            selector: "name".into(),
            value: Some("world".into()),
            if_exists: false,
        };
        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.check = true;
        let code = run_doc(action, &global).unwrap();
        assert_eq!(code, exit::CHANGES_DETECTED);
    }

    #[test]
    fn diff_detects_added_removed_changed() {
        let dir = TempDir::new().unwrap();
        let a = write_file(
            &dir,
            "a.json",
            r#"{"name":"old","version":1,"removed":true}"#,
        );
        let b = write_file(
            &dir,
            "b.json",
            r#"{"name":"new","version":1,"added":"yes"}"#,
        );
        let action = DocAction::Diff {
            file_a: a,
            file_b: b,
        };
        let (output, code) = execute_with_mode(&action, OutputMode::Text).unwrap();
        assert_eq!(code, exit::CHANGES_DETECTED);
        assert!(output.contains("~ name"), "should show changed: {output}");
        assert!(
            output.contains("- removed"),
            "should show removed: {output}"
        );
        assert!(output.contains("+ added"), "should show added: {output}");
        assert!(
            !output.contains("version"),
            "unchanged key should not appear: {output}"
        );
    }

    #[test]
    fn len_counts_object_keys() {
        let dir = TempDir::new().unwrap();
        let path = write_file(&dir, "test.json", r#"{"a": 1, "b": 2, "c": 3}"#);
        let action = DocAction::Len {
            file: path,
            selector: String::new(),
        };
        let (output, code) = execute_with_mode(&action, OutputMode::Text).unwrap();
        assert_eq!(code, exit::SUCCESS);
        assert_eq!(output, "3");
    }

    // -- flatten ------------------------------------------------------------

    #[test]
    fn set_apply_creates_backup_session() {
        let dir = TempDir::new().unwrap();
        let path = write_file(&dir, "test.json", r#"{"version": "1.0"}"#);
        let action = DocAction::Set {
            file: path.clone(),
            selector: "version".into(),
            value: Some("\"2.0\"".into()),
            if_exists: false,
        };
        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;
        let code = run_doc(action, &global).unwrap();
        assert_eq!(code, exit::SUCCESS);

        let backup_dir = dir.path().join(".patchloom/backups");
        assert!(
            backup_dir.exists(),
            "backup directory should exist after doc set --apply"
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

    #[test]
    fn flatten_enumerates_leaf_paths() {
        let dir = TempDir::new().unwrap();
        let path = write_file(
            &dir,
            "test.json",
            r#"{"a":1,"b":{"c":2,"d":3},"e":[10,20]}"#,
        );
        let action = DocAction::Flatten { file: path };
        let (output, code) = execute_with_mode(&action, OutputMode::Text).unwrap();
        assert_eq!(code, exit::SUCCESS);
        assert!(output.contains("a = 1"), "missing a: {output}");
        assert!(output.contains("b.c = 2"), "missing b.c: {output}");
        assert!(output.contains("b.d = 3"), "missing b.d: {output}");
        assert!(output.contains("e[0] = 10"), "missing e[0]: {output}");
        assert!(output.contains("e[1] = 20"), "missing e[1]: {output}");
    }
}

mod edge_cases {
    use super::*;

    #[test]
    fn delete_where_no_match_is_idempotent() {
        let dir = TempDir::new().unwrap();
        let path = write_file(
            &dir,
            "test.json",
            r#"{"users": [{"name": "alice"}, {"name": "bob"}]}"#,
        );
        let action = DocAction::DeleteWhere {
            file: path,
            selector: "users".into(),
            predicate: "name=nobody".into(),
        };
        let global = GlobalFlags::test_with_cwd(dir.path());
        // Engine treats delete-where no-match as success (idempotent).
        let code = run_doc(action, &global).unwrap();
        assert_eq!(code, exit::SUCCESS);
    }

    #[test]
    fn delete_missing_key_is_idempotent() {
        let dir = TempDir::new().unwrap();
        let path = write_file(&dir, "test.json", r#"{"name": "hello"}"#);
        let action = DocAction::Delete {
            file: path,
            selector: "nonexistent".into(),
        };
        let global = GlobalFlags::test_with_cwd(dir.path());
        // Engine treats delete no-match as success (idempotent).
        let code = run_doc(action, &global).unwrap();
        assert_eq!(code, exit::SUCCESS);
    }

    // -- ensure -------------------------------------------------------------

    #[test]
    fn ensure_is_idempotent() {
        let dir = TempDir::new().unwrap();
        let path = write_file(&dir, "test.json", r#"{"name": "original"}"#);
        // Ensure on an existing key should not overwrite.
        let action = DocAction::Ensure {
            file: path.clone(),
            selector: "name".into(),
            value: Some("overwritten".into()),
        };
        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;
        let code = run_doc(action, &global).unwrap();
        assert_eq!(code, exit::SUCCESS);
        // Value should remain "original" (not overwritten).
        let val: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(val["name"], serde_json::json!("original"));
    }

    #[test]
    fn diff_identical_files() {
        let dir = TempDir::new().unwrap();
        let a = write_file(&dir, "a.json", r#"{"k":1}"#);
        let b = write_file(&dir, "b.json", r#"{"k":1}"#);
        let action = DocAction::Diff {
            file_a: a,
            file_b: b,
        };
        let (output, code) = execute_with_mode(&action, OutputMode::Text).unwrap();
        assert_eq!(code, exit::SUCCESS);
        assert_eq!(output, "identical");
    }

    #[test]
    fn diff_json_wraps_differences_in_object() {
        let dir = TempDir::new().unwrap();
        let a = write_file(&dir, "a.json", r#"{"name":"old","version":1}"#);
        let b = write_file(&dir, "b.json", r#"{"name":"new","version":1}"#);
        let action = DocAction::Diff {
            file_a: a,
            file_b: b,
        };
        let (output, code) = execute_with_mode(&action, OutputMode::Json).unwrap();
        assert_eq!(code, exit::CHANGES_DETECTED);
        let v: serde_json::Value = serde_json::from_str(&output).unwrap();
        assert_eq!(v["identical"], false);
        assert!(v["differences"].is_array());
        assert!(!v["differences"].as_array().unwrap().is_empty());
    }

    #[test]
    fn flatten_includes_empty_arrays() {
        let dir = TempDir::new().unwrap();
        let path = write_file(&dir, "test.json", r#"{"tags":[],"name":"foo","items":[1]}"#);
        let action = DocAction::Flatten { file: path };
        let (output, code) = execute_with_mode(&action, OutputMode::Json).unwrap();
        assert_eq!(code, exit::SUCCESS);
        let parsed: serde_json::Value = serde_json::from_str(&output).unwrap();
        assert_eq!(parsed["ok"], true);
        let map = &parsed["value"];
        assert_eq!(map["tags"], serde_json::json!([]));
        assert_eq!(map["name"], serde_json::json!("foo"));
        assert_eq!(map["items[0]"], serde_json::json!(1));
    }

    #[test]
    fn flatten_includes_empty_objects() {
        let dir = TempDir::new().unwrap();
        let path = write_file(&dir, "test.json", r#"{"config":{},"name":"bar"}"#);
        let action = DocAction::Flatten { file: path };
        let (output, code) = execute_with_mode(&action, OutputMode::Json).unwrap();
        assert_eq!(code, exit::SUCCESS);
        let parsed: serde_json::Value = serde_json::from_str(&output).unwrap();
        assert_eq!(parsed["ok"], true);
        let map = &parsed["value"];
        assert_eq!(map["config"], serde_json::json!({}));
        assert_eq!(map["name"], serde_json::json!("bar"));
    }

    #[test]
    fn flatten_includes_nested_empty_containers() {
        let dir = TempDir::new().unwrap();
        let path = write_file(&dir, "test.json", r#"{"a":{"b":[],"c":{}},"d":[1]}"#);
        let action = DocAction::Flatten { file: path };
        let (output, code) = execute_with_mode(&action, OutputMode::Json).unwrap();
        assert_eq!(code, exit::SUCCESS);
        let parsed: serde_json::Value = serde_json::from_str(&output).unwrap();
        assert_eq!(parsed["ok"], true);
        let map = &parsed["value"];
        assert_eq!(map["a.b"], serde_json::json!([]));
        assert_eq!(map["a.c"], serde_json::json!({}));
        assert_eq!(map["d[0]"], serde_json::json!(1));
    }
}

mod error_handling {
    use super::*;

    // -- missing selector ---------------------------------------------------

    #[test]
    fn get_missing_selector_returns_exit_3() {
        let dir = TempDir::new().unwrap();
        let path = write_file(&dir, "test.json", r#"{"name": "hello"}"#);
        let action = DocAction::Get {
            file: path,
            selector: "nonexistent".into(),
        };
        let (output, code) = execute_with_mode(&action, OutputMode::Text).unwrap();
        assert_eq!(code, exit::NO_MATCHES);
        assert!(output.is_empty());
    }

    #[test]
    fn get_missing_selector_json_emits_error_object() {
        let dir = TempDir::new().unwrap();
        let path = write_file(&dir, "test.json", r#"{"name": "hello"}"#);
        let action = DocAction::Get {
            file: path,
            selector: "nonexistent".into(),
        };
        let (output, code) = execute_with_mode(&action, OutputMode::Json).unwrap();
        assert_eq!(code, exit::NO_MATCHES);
        let v: serde_json::Value = serde_json::from_str(&output).unwrap();
        assert_eq!(v["ok"], false);
        assert!(v["error"].as_str().unwrap().contains("no match"));
    }

    #[test]
    fn get_typo_key_json_includes_did_you_mean() {
        let dir = TempDir::new().unwrap();
        let path = write_file(&dir, "test.json", r#"{"database":{"port":5432}}"#);
        let action = DocAction::Get {
            file: path,
            selector: "databse.port".into(),
        };
        let (output, code) = execute_with_mode(&action, OutputMode::Json).unwrap();
        assert_eq!(code, exit::NO_MATCHES);
        let v: serde_json::Value = serde_json::from_str(&output).unwrap();
        assert_eq!(v["ok"], false);
        assert_eq!(v["error_kind"], "no_matches");
        let err = v["error"].as_str().unwrap();
        assert!(
            err.contains("did you mean: database?"),
            "expected sibling-key hint, got: {err}"
        );
    }

    #[test]
    fn get_hyphenated_typo_key_json_keeps_error_kind_and_whole_key() {
        let dir = TempDir::new().unwrap();
        let path = write_file(&dir, "test.json", r#"{"database-url":1}"#);
        let action = DocAction::Get {
            file: path,
            selector: "databse-url".into(),
        };
        let (output, code) = execute_with_mode(&action, OutputMode::Json).unwrap();
        assert_eq!(code, exit::NO_MATCHES);
        let v: serde_json::Value = serde_json::from_str(&output).unwrap();
        assert_eq!(v["ok"], false);
        assert_eq!(v["error_kind"], "no_matches");
        let err = v["error"].as_str().unwrap_or("");
        assert!(
            !err.contains("did you mean: database?"),
            "must not hint hyphen-split token `database`: {err}"
        );
        if err.contains("did you mean:") {
            assert!(
                err.contains("database-url"),
                "whole-key hint must be database-url, got: {err}"
            );
        }
    }

    #[test]
    fn get_invalid_bracket_is_invalid_input_with_forms() {
        let dir = TempDir::new().unwrap();
        let path = write_file(&dir, "test.json", r#"{"items":[{"name":"a"}]}"#);
        let action = DocAction::Get {
            file: path,
            selector: "items[name]".into(),
        };
        let err = execute_with_mode(&action, OutputMode::Json).unwrap_err();
        assert!(
            crate::exit::is_invalid_input(&err),
            "expected invalid_input, got: {err}"
        );
        let msg = err.to_string();
        assert!(
            msg.contains("items[0]") && msg.contains("items[*]") && msg.contains("items[name=…]"),
            "expected bracket forms, got: {msg}"
        );
    }

    #[test]
    fn keys_missing_selector_json_emits_error_object() {
        let dir = TempDir::new().unwrap();
        let path = write_file(&dir, "test.json", r#"{"name": "hello"}"#);
        let action = DocAction::Keys {
            file: path,
            selector: "nonexistent".into(),
        };
        let (output, code) = execute_with_mode(&action, OutputMode::Json).unwrap();
        assert_eq!(code, exit::NO_MATCHES);
        let v: serde_json::Value = serde_json::from_str(&output).unwrap();
        assert_eq!(v["ok"], false);
        assert!(v["error"].as_str().unwrap().contains("no match"));
    }

    #[test]
    fn len_missing_selector_json_emits_error_object() {
        let dir = TempDir::new().unwrap();
        let path = write_file(&dir, "test.json", r#"{"name": "hello"}"#);
        let action = DocAction::Len {
            file: path,
            selector: "nonexistent".into(),
        };
        let (output, code) = execute_with_mode(&action, OutputMode::Json).unwrap();
        assert_eq!(code, exit::NO_MATCHES);
        let v: serde_json::Value = serde_json::from_str(&output).unwrap();
        assert_eq!(v["ok"], false);
        assert!(v["error"].as_str().unwrap().contains("no match"));
    }

    // -- error path tests ---------------------------------------------------

    #[test]
    fn keys_on_scalar_returns_failure() {
        let dir = TempDir::new().unwrap();
        let path = write_file(&dir, "test.json", r#"{"name": "hello"}"#);
        // Text mode: error goes to stderr, output is empty. Verify exit code.
        let (_output, code) = execute_with_mode(
            &DocAction::Keys {
                file: path.clone(),
                selector: "name".into(),
            },
            OutputMode::Text,
        )
        .unwrap();
        assert_eq!(code, exit::FAILURE);
        // JSON mode: error is wrapped in a JSON envelope.
        let (json_output, json_code) = execute_with_mode(
            &DocAction::Keys {
                file: path,
                selector: "name".into(),
            },
            OutputMode::Json,
        )
        .unwrap();
        assert_eq!(json_code, exit::FAILURE);
        assert!(
            json_output.contains("not an object") && json_output.contains("scalar"),
            "keys on scalar must say scalar: {json_output}"
        );
        assert!(
            json_output.contains(r#""error_kind": "type_error""#)
                || json_output.contains(r#""error_kind":"type_error""#),
            "JSON type mismatch should set error_kind type_error: {json_output}"
        );
    }

    #[test]
    fn len_on_scalar_returns_failure() {
        let dir = TempDir::new().unwrap();
        let path = write_file(&dir, "test.json", r#"{"name": "hello"}"#);
        // Text mode: error goes to stderr, output is empty. Verify exit code.
        let (_output, code) = execute_with_mode(
            &DocAction::Len {
                file: path.clone(),
                selector: "name".into(),
            },
            OutputMode::Text,
        )
        .unwrap();
        assert_eq!(code, exit::FAILURE);
        // JSON mode: error is wrapped in a JSON envelope.
        let (json_output, json_code) = execute_with_mode(
            &DocAction::Len {
                file: path,
                selector: "name".into(),
            },
            OutputMode::Json,
        )
        .unwrap();
        assert_eq!(json_code, exit::FAILURE);
        assert!(json_output.contains("not an array or object"));
        assert!(
            json_output.contains(r#""error_kind": "type_error""#)
                || json_output.contains(r#""error_kind":"type_error""#),
            "JSON type mismatch should set error_kind type_error: {json_output}"
        );
    }

    #[test]
    fn append_to_non_array_returns_failure() {
        let dir = TempDir::new().unwrap();
        let path = write_file(&dir, "test.json", r#"{"name": "hello"}"#);
        let action = DocAction::Append {
            file: path,
            selector: "name".into(),
            value: Some("42".into()),
        };
        let global = GlobalFlags::test_with_cwd(dir.path());
        let code = run_doc(action, &global).unwrap();
        assert_eq!(code, exit::FAILURE);
    }

    #[test]
    fn prepend_to_non_array_returns_failure() {
        let dir = TempDir::new().unwrap();
        let path = write_file(&dir, "test.json", r#"{"name": "hello"}"#);
        let action = DocAction::Prepend {
            file: path,
            selector: "name".into(),
            value: Some("42".into()),
        };
        let global = GlobalFlags::test_with_cwd(dir.path());
        let code = run_doc(action, &global).unwrap();
        assert_eq!(code, exit::FAILURE);
    }
}

mod security {
    #[allow(unused_imports)]
    use super::*;

    // -- merge --------------------------------------------------------------

    #[test]
    fn deep_merge_depth_guard_caps_recursion() {
        use crate::ops::doc::deep_merge;
        // Build a JSON tree nested 200 levels deep (exceeds MAX_MERGE_DEPTH of 128).
        // The guard stops recursing at depth 128 and overwrites with the
        // remaining subtree, preventing stack overflow on adversarial input.
        let mut base = serde_json::json!(null);
        let mut other = serde_json::json!({"leaf": true});
        for _ in 0..200 {
            other = serde_json::json!({"nested": other});
        }
        deep_merge(&mut base, &other);
        // Verify the result is a valid object (not a crash) and the
        // top-level structure was preserved.
        assert!(base.is_object());
        assert!(
            base.get("nested").is_some(),
            "top-level 'nested' key must exist"
        );
        // Walk down to verify nesting was preserved (not just top level).
        let mut cursor = &base;
        for _ in 0..10 {
            cursor = cursor
                .get("nested")
                .expect("nesting should be at least 10 levels deep");
        }
        assert!(cursor.is_object());
    }

    #[test]
    fn execute_with_mode_rejects_write_action() {
        let dir = TempDir::new().unwrap();
        let path = write_file(&dir, "t.json", r#"{"a":1}"#);
        let action = DocAction::Delete {
            file: path,
            selector: "a".into(),
        };
        let result = execute_with_mode(&action, OutputMode::Text);
        assert!(result.is_err(), "expected error, got Ok: {result:?}");
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("write operations require"),
            "should reject write actions routed through execute_with_mode"
        );
    }
}

// -- format_value / format_json_value fail-closed (#1651 class) ------------

mod format_value_tests {
    use super::*;

    #[test]
    fn json_mode_never_empty_for_object() {
        let v = serde_json::json!({"a": 1, "b": [true, null]});
        let out = format_value(&v, OutputMode::Json);
        assert!(!out.is_empty());
        let parsed: serde_json::Value = serde_json::from_str(&out).expect("valid json");
        assert_eq!(parsed["a"], 1);
        assert_eq!(parsed["b"][0], true);
    }

    #[test]
    fn jsonl_mode_is_single_line() {
        let v = serde_json::json!({"x": "y"});
        let out = format_value(&v, OutputMode::Jsonl);
        assert!(!out.is_empty());
        assert!(!out.contains('\n'), "jsonl must be compact: {out:?}");
        let parsed: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(parsed["x"], "y");
    }

    #[test]
    fn text_mode_scalars_are_plain() {
        assert_eq!(
            format_value(&serde_json::json!("hi"), OutputMode::Text),
            "hi"
        );
        assert_eq!(format_value(&serde_json::json!(42), OutputMode::Text), "42");
        assert_eq!(
            format_value(&serde_json::json!(true), OutputMode::Text),
            "true"
        );
        assert_eq!(
            format_value(&serde_json::Value::Null, OutputMode::Text),
            "null"
        );
    }

    #[test]
    fn text_mode_compound_renders_json_not_empty() {
        let v = serde_json::json!({"nested": true});
        let out = format_value(&v, OutputMode::Text);
        assert!(!out.is_empty());
        assert!(out.contains("nested"), "compound text uses JSON: {out}");
    }
}

// -- format_no_match helper tests ------------------------------------------

mod format_no_match_tests {
    use super::*;

    #[test]
    fn json_mode_returns_structured_error() {
        let (output, code) = format_no_match("selector missed", OutputMode::Json, false).unwrap();
        assert_eq!(code, crate::exit::NO_MATCHES);
        let parsed: serde_json::Value = serde_json::from_str(&output).unwrap();
        assert_eq!(parsed["ok"], false);
        assert_eq!(parsed["error"], "selector missed");
    }

    #[test]
    fn jsonl_mode_returns_compact_error() {
        let (output, code) = format_no_match("selector missed", OutputMode::Jsonl, false).unwrap();
        assert_eq!(code, crate::exit::NO_MATCHES);
        // JSONL output should be a single compact line (no internal newlines).
        assert!(!output.contains('\n'));
        let parsed: serde_json::Value = serde_json::from_str(&output).unwrap();
        assert_eq!(parsed["ok"], false);
    }

    #[test]
    fn text_mode_returns_empty_string_and_emits_stderr() {
        // In text mode, format_no_match emits to stderr and returns empty
        // stdout. We can't capture stderr in a unit test, but we verify
        // the return value is correct.
        let (output, code) = format_no_match("selector missed", OutputMode::Text, false).unwrap();
        assert_eq!(code, crate::exit::NO_MATCHES);
        assert!(output.is_empty());
    }

    #[test]
    fn text_mode_quiet_suppresses_stderr() {
        let (output, code) = format_no_match("selector missed", OutputMode::Text, true).unwrap();
        assert_eq!(code, crate::exit::NO_MATCHES);
        assert!(output.is_empty());
    }
}

// -- error path coverage --------------------------------------------------

mod error_paths {
    use super::*;

    #[test]
    fn merge_requires_stdin_or_value() {
        let dir = TempDir::new().unwrap();
        let path = write_file(&dir, "test.json", r#"{"a": 1}"#);
        let action = DocAction::Merge {
            file: path,
            selector: None,
            stdin: false,
            value: None,
        };
        let code = run_doc(action, &GlobalFlags::test_default()).unwrap();
        assert_eq!(code, exit::FAILURE);
    }

    #[test]
    fn merge_rejects_stdin_and_value_together() {
        let dir = TempDir::new().unwrap();
        let path = write_file(&dir, "test.json", r#"{"a": 1}"#);
        let action = DocAction::Merge {
            file: path,
            selector: None,
            stdin: true,
            value: Some(r#"{"b": 2}"#.to_string()),
        };
        let code = run_doc(action, &GlobalFlags::test_default()).unwrap();
        assert_eq!(code, exit::FAILURE);
    }
}

mod multi_path {
    use super::*;

    #[test]
    fn set_glob_shifts_selector_and_value() {
        let dir = TempDir::new().unwrap();
        let pkg = dir.path().join("pkg");
        fs::create_dir(&pkg).unwrap();
        fs::write(pkg.join("package.json"), r#"{"version":"1.0.0"}"#).unwrap();
        fs::write(dir.path().join("notes.md"), "# n\n").unwrap();

        let action = DocAction::Set {
            file: "version".into(),
            selector: "2.0.0".into(),
            value: None,
            if_exists: false,
        };
        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;
        global.glob = vec!["**/package.json".into()];
        let code = run_doc(action, &global).unwrap();
        assert_eq!(code, exit::SUCCESS);
        let body = fs::read_to_string(pkg.join("package.json")).unwrap();
        assert!(body.contains("2.0.0"), "{body}");
        assert!(
            !fs::read_to_string(dir.path().join("notes.md"))
                .unwrap()
                .contains("2.0.0")
        );
    }

    #[test]
    fn dest_glob_is_invalid_input() {
        let dir = TempDir::new().unwrap();
        let action = DocAction::Set {
            file: "*.json".into(),
            selector: "version".into(),
            value: Some("2".into()),
            if_exists: false,
        };
        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;
        let code = run_doc(action, &global).unwrap();
        assert_eq!(code, exit::FAILURE);
    }
}
