use super::*;
use crate::ops::md::{find_section, has_dangerous_git_add_dot, strip_inline_code};
use std::fs;
use tempfile::TempDir;

mod basic {
    use super::*;

    // -- backup ------------------------------------------------------------

    #[test]
    fn replace_section_apply_creates_backup_session() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.md");
        fs::write(&file, "# Title\nold content\n# Other\nkept\n").unwrap();

        let args = MdArgs {
            action: MdAction::ReplaceSection {
                files: vec![file.to_str().unwrap().to_string()],
                heading: "Title".into(),
                stdin: false,
                content: Some("new content".into()),
            },
            write: Default::default(),
        };
        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;

        let code = run(args, &global).unwrap();
        assert_eq!(code, exit::SUCCESS);

        let backup_dir = dir.path().join(".patchloom/backups");
        assert!(
            backup_dir.exists(),
            "backup directory should exist after md replace-section --apply"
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

    // -- replace-section ----------------------------------------------------

    #[test]
    fn replace_section_replaces_correct_content() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.md");
        fs::write(&file, "# Title\nold content\n# Other\nkept\n").unwrap();

        let args = MdArgs {
            action: MdAction::ReplaceSection {
                files: vec![file.to_str().unwrap().to_string()],
                heading: "Title".into(),
                stdin: false,
                content: Some("new content".into()),
            },
            write: Default::default(),
        };
        let code = run(args, &GlobalFlags::test_apply()).unwrap();
        assert_eq!(code, exit::SUCCESS);

        let result = fs::read_to_string(&file).unwrap();
        assert!(result.contains("new content"), "missing new content");
        assert!(!result.contains("old content"), "old content still present");
        assert!(
            result.contains("# Other\nkept\n"),
            "adjacent section damaged"
        );
    }

    #[test]
    fn replace_section_dotdot_through_dir_symlink_updates_resolved_file() {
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
        rel.push("inside.md");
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
        fs::write(&lexical, "# Title\nkeep decoy\n# End\ndecoy-tail\n").unwrap();
        let inside = proj.join("inside.md");
        fs::write(&inside, "# Title\nkeep inside\n# End\nstay\n").unwrap();
        let args = MdArgs {
            action: MdAction::ReplaceSection {
                files: vec![rel.to_string_lossy().replace('\\', "/")],
                heading: "Title".into(),
                stdin: false,
                content: Some("fresh".into()),
            },
            write: Default::default(),
        };
        let mut global = GlobalFlags::test_with_cwd(&proj);
        global.apply = true;
        let code = run(args, &global).unwrap();
        assert_eq!(code, exit::SUCCESS);
        assert_eq!(
            fs::read_to_string(&inside).unwrap(),
            "# Title\nfresh\n# End\nstay\n"
        );
        assert_eq!(
            fs::read_to_string(&lexical).unwrap(),
            "# Title\nkeep decoy\n# End\ndecoy-tail\n"
        );
    }

    // -- insert-after-heading -----------------------------------------------

    #[test]
    fn insert_after_heading_inserts_at_correct_position() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.md");
        fs::write(&file, "# Title\nexisting\n").unwrap();

        let args = MdArgs {
            action: MdAction::InsertAfterHeading {
                files: vec![file.to_str().unwrap().to_string()],
                heading: "Title".into(),
                stdin: false,
                content: Some("inserted".into()),
            },
            write: Default::default(),
        };
        let code = run(args, &GlobalFlags::test_apply()).unwrap();
        assert_eq!(code, exit::SUCCESS);

        let result = fs::read_to_string(&file).unwrap();
        assert!(
            result.starts_with("# Title\ninserted\n"),
            "insertion not at correct position: {result}"
        );
        assert!(result.contains("existing"), "existing content lost");
    }

    // -- upsert-bullet ------------------------------------------------------

    #[test]
    fn upsert_bullet_adds_new_bullet() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.md");
        fs::write(&file, "# List\n- item1\n").unwrap();

        let args = MdArgs {
            action: MdAction::UpsertBullet {
                files: vec![file.to_str().unwrap().to_string()],
                heading: "List".into(),
                bullet: "item2".into(),
            },
            write: Default::default(),
        };
        let code = run(args, &GlobalFlags::test_apply()).unwrap();
        assert_eq!(code, exit::SUCCESS);

        let result = fs::read_to_string(&file).unwrap();
        assert!(result.contains("- item2"), "new bullet missing");
        assert!(result.contains("- item1"), "existing bullet lost");
    }

    // -- dedupe-headings ----------------------------------------------------

    #[test]
    fn dedupe_headings_removes_duplicate_headings() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.md");
        fs::write(
            &file,
            "# Section\nfirst\n# Section\nsecond\n# Other\nkept\n",
        )
        .unwrap();

        let args = MdArgs {
            action: MdAction::DedupeHeadings {
                files: vec![file.to_str().unwrap().to_string()],
            },
            write: Default::default(),
        };
        let code = run(args, &GlobalFlags::test_apply()).unwrap();
        assert_eq!(code, exit::SUCCESS);

        let result = fs::read_to_string(&file).unwrap();
        assert_eq!(
            result.matches("# Section").count(),
            1,
            "duplicate not removed: {result}"
        );
        assert!(result.contains("first"), "first occurrence body lost");
        assert!(!result.contains("second"), "duplicate body remains");
        assert!(
            result.contains("# Other\nkept\n"),
            "unrelated section damaged"
        );
    }

    #[test]
    fn dedupe_preview_says_would_remove() {
        let line = super::super::dedupe_human_line("Section", false);
        assert!(
            line.contains("would remove duplicate"),
            "preview must be future tense: {line}"
        );
        assert!(
            !line.contains("removed duplicate"),
            "preview must not say the file already changed: {line}"
        );
        let applied = super::super::dedupe_human_line("Section", true);
        assert!(
            applied.contains("removed duplicate"),
            "apply must be past tense: {applied}"
        );
        assert!(
            !applied.contains("would remove"),
            "apply must not say the edit is still pending: {applied}"
        );

        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.md");
        let original = "# Section\nfirst\n# Section\nsecond\n";
        fs::write(&file, original).unwrap();
        let args = MdArgs {
            action: MdAction::DedupeHeadings {
                files: vec![file.to_str().unwrap().to_string()],
            },
            write: Default::default(),
        };
        let code = run(args, &GlobalFlags::test_default()).unwrap();
        assert_eq!(code, exit::CHANGES_DETECTED);
        assert_eq!(fs::read_to_string(&file).unwrap(), original);
    }

    #[test]
    fn lint_agents_finds_missing_final_newline() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("AGENTS.md");
        fs::write(&file, "# Rules\nNo trailing newline").unwrap();

        let args = MdArgs {
            action: MdAction::LintAgents {
                files: vec![file.to_str().unwrap().to_string()],
            },
            write: Default::default(),
        };
        let code = run(args, &GlobalFlags::test_apply()).unwrap();
        assert_eq!(code, exit::CHANGES_DETECTED);
    }

    #[test]
    fn missing_md_file_names_the_os_error_once() {
        let dir = TempDir::new().unwrap();
        let missing = dir.path().join("missing.md");
        let path = missing.to_str().unwrap().to_string();
        for action in [
            MdAction::LintAgents {
                files: vec![path.clone()],
            },
            MdAction::DedupeHeadings {
                files: vec![path.clone()],
            },
        ] {
            let err = run(
                MdArgs {
                    action,
                    write: Default::default(),
                },
                &GlobalFlags::test_default(),
            )
            .expect_err("missing file");
            let (payload, code) = crate::exit::structured_error_payload(&err);
            assert_eq!(code, exit::FAILURE);
            assert_eq!(payload["error_kind"], "not_found");
            assert_eq!(payload["applied"], false);
            let msg = payload["error"].as_str().unwrap_or("");
            assert_eq!(msg.matches("os error 2").count(), 1, "{msg}");
            assert!(msg.contains(&format!("failed to read {path}")), "{msg}");
            assert!(!msg.contains("reading "), "{msg}");
            let (text, text_code) = crate::exit::classify_dispatch_error(&err);
            assert_eq!(text_code, exit::FAILURE);
            assert_eq!(text.matches("os error 2").count(), 1, "{text}");
        }
        assert!(!missing.exists());
    }

    #[test]
    fn strip_inline_code_removes_backtick_spans() {
        assert_eq!(
            strip_inline_code("use `git add .` carefully"),
            "use  carefully"
        );
        assert_eq!(strip_inline_code("no backticks here"), "no backticks here");
        assert_eq!(strip_inline_code("`all code`"), "");
        assert_eq!(strip_inline_code("a `b` c `d` e"), "a  c  e");
    }

    // -- parser unit tests --------------------------------------------------

    #[test]
    fn parse_headings_basic() {
        let content = "# A\ntext\n## B\nmore\n# C\n";
        let h = crate::ops::md::parse_headings(content);
        assert_eq!(h.len(), 3);
        assert_eq!(h[0].level, 1);
        assert_eq!(h[0].text, "A");
        assert_eq!(h[1].level, 2);
        assert_eq!(h[1].text, "B");
        assert_eq!(h[2].level, 1);
        assert_eq!(h[2].text, "C");
        // A ends at C (level 1 <= 1).
        assert_eq!(h[0].line_end, 4);
        // B ends at C (level 1 <= 2).
        assert_eq!(h[1].line_end, 4);
        // C ends at EOF.
        assert_eq!(h[2].line_end, 5);
    }

    #[test]
    fn find_section_returns_correct_body() {
        let content = "# A\nbody a\n# B\nbody b\n";
        let (start, end) = find_section(content, "A").unwrap();
        assert_eq!(&content[start..end], "body a\n");

        let (start, end) = find_section(content, "B").unwrap();
        assert_eq!(&content[start..end], "body b\n");
    }

    // -- table-append -------------------------------------------------------

    #[test]
    fn table_append_adds_row() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.md");
        fs::write(&file, "# Table\n| H1 | H2 |\n|---|---|\n| A | B |\n").unwrap();

        let args = MdArgs {
            action: MdAction::TableAppend {
                files: vec![file.to_str().unwrap().to_string()],
                heading: "Table".into(),
                row: "| C | D |".into(),
            },
            write: Default::default(),
        };
        let code = run(args, &GlobalFlags::test_apply()).unwrap();
        assert_eq!(code, exit::SUCCESS);

        let result = fs::read_to_string(&file).unwrap();
        assert!(result.contains("| C | D |"), "new row missing");
        let a_pos = result.find("| A | B |").unwrap();
        let c_pos = result.find("| C | D |").unwrap();
        assert!(c_pos > a_pos, "new row not after existing data row");
    }

    // -- move-section -------------------------------------------------------

    #[test]
    fn move_section_same_file_reorder_before() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.md");
        fs::write(&file, "# A\na-content\n# B\nb-content\n# C\nc-content\n").unwrap();

        let args = MdArgs {
            action: MdAction::MoveSection {
                file: file.to_str().unwrap().to_string(),
                heading: "C".into(),
                to: None,
                before: Some("B".into()),
                after: None,
            },
            write: Default::default(),
        };
        let code = run(args, &GlobalFlags::test_apply()).unwrap();
        assert_eq!(code, exit::SUCCESS);

        let result = fs::read_to_string(&file).unwrap();
        let a_pos = result.find("# A").unwrap();
        let c_pos = result.find("# C").unwrap();
        let b_pos = result.find("# B").unwrap();
        assert!(a_pos < c_pos, "A should come before C");
        assert!(c_pos < b_pos, "C should come before B after move");
        assert!(result.contains("a-content"), "A content lost");
        assert!(result.contains("b-content"), "B content lost");
        assert!(result.contains("c-content"), "C content lost");
    }

    #[test]
    fn move_section_same_file_reorder_after() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.md");
        fs::write(&file, "# A\na-content\n# B\nb-content\n# C\nc-content\n").unwrap();

        let args = MdArgs {
            action: MdAction::MoveSection {
                file: file.to_str().unwrap().to_string(),
                heading: "A".into(),
                to: None,
                before: None,
                after: Some("B".into()),
            },
            write: Default::default(),
        };
        let code = run(args, &GlobalFlags::test_apply()).unwrap();
        assert_eq!(code, exit::SUCCESS);

        let result = fs::read_to_string(&file).unwrap();
        let b_pos = result.find("# B").unwrap();
        let a_pos = result.find("# A").unwrap();
        let c_pos = result.find("# C").unwrap();
        assert!(b_pos < a_pos, "B should come before A after move");
        assert!(a_pos < c_pos, "A should come before C");
    }

    #[test]
    fn move_section_cross_file() {
        let dir = TempDir::new().unwrap();
        let src = dir.path().join("source.md");
        let dst = dir.path().join("dest.md");
        fs::write(
            &src,
            "# Keep\nkept\n# Move Me\nmoved content\n# Also Keep\nalso\n",
        )
        .unwrap();
        fs::write(&dst, "# Intro\nintro text\n# End\nend text\n").unwrap();

        let args = MdArgs {
            action: MdAction::MoveSection {
                file: src.to_str().unwrap().to_string(),
                heading: "Move Me".into(),
                to: Some(dst.to_str().unwrap().to_string()),
                before: Some("End".into()),
                after: None,
            },
            write: Default::default(),
        };
        let code = run(args, &GlobalFlags::test_apply()).unwrap();
        assert_eq!(code, exit::SUCCESS);

        let src_result = fs::read_to_string(&src).unwrap();
        assert!(
            !src_result.contains("# Move Me"),
            "section not removed from source"
        );
        assert!(
            !src_result.contains("moved content"),
            "section body not removed from source"
        );
        assert!(src_result.contains("# Keep"), "kept section lost");
        assert!(src_result.contains("# Also Keep"), "other section lost");

        let dst_result = fs::read_to_string(&dst).unwrap();
        assert!(
            dst_result.contains("# Move Me"),
            "section not added to dest"
        );
        assert!(
            dst_result.contains("moved content"),
            "section body not in dest"
        );
        let move_pos = dst_result.find("# Move Me").unwrap();
        let end_pos = dst_result.find("# End").unwrap();
        assert!(move_pos < end_pos, "section not inserted before End");
    }
}

mod edge_cases {
    use super::*;

    #[test]
    fn upsert_bullet_is_idempotent_when_bullet_exists() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.md");
        fs::write(&file, "# List\n- item1\n").unwrap();

        let args = MdArgs {
            action: MdAction::UpsertBullet {
                files: vec![file.to_str().unwrap().to_string()],
                heading: "List".into(),
                bullet: "- item1".into(),
            },
            write: Default::default(),
        };
        let code = run(args, &GlobalFlags::test_apply()).unwrap();
        assert_eq!(code, exit::SUCCESS);

        let result = fs::read_to_string(&file).unwrap();
        assert_eq!(
            result.matches("- item1").count(),
            1,
            "bullet duplicated: {result}"
        );
    }

    #[test]
    fn find_section_accepts_hash_prefixed_query() {
        let content = "## Sub\ndata\n";
        let (start, end) = find_section(content, "## Sub").unwrap();
        assert_eq!(&content[start..end], "data\n");
    }

    #[test]
    fn move_section_explicit_to_same_file_reorders_not_duplicates() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.md");
        fs::write(&file, "# A\na-content\n# B\nb-content\n# C\nc-content\n").unwrap();

        let path_str = file.to_str().unwrap().to_string();
        let args = MdArgs {
            action: MdAction::MoveSection {
                file: path_str.clone(),
                heading: "C".into(),
                to: Some(path_str),
                before: Some("B".into()),
                after: None,
            },
            write: Default::default(),
        };
        let code = run(args, &GlobalFlags::test_apply()).unwrap();
        assert_eq!(code, exit::SUCCESS);

        let result = fs::read_to_string(&file).unwrap();
        let a_pos = result.find("# A").unwrap();
        let c_pos = result.find("# C").unwrap();
        let b_pos = result.find("# B").unwrap();
        assert!(a_pos < c_pos, "A should come before C");
        assert!(c_pos < b_pos, "C should come before B after move");
        assert_eq!(
            result.matches("# C").count(),
            1,
            "section C must appear exactly once (not duplicated)"
        );
        assert_eq!(
            result.matches("c-content").count(),
            1,
            "content must not be duplicated"
        );
    }
}

mod error_handling {
    use super::*;

    #[test]
    fn replace_section_missing_heading_returns_exit_3() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.md");
        fs::write(&file, "# Title\ncontent\n").unwrap();

        let args = MdArgs {
            action: MdAction::ReplaceSection {
                files: vec![file.to_str().unwrap().to_string()],
                heading: "Missing".into(),
                stdin: false,
                content: Some("new".into()),
            },
            write: Default::default(),
        };
        let code = run(args, &GlobalFlags::test_apply()).unwrap();
        assert_eq!(code, exit::NO_MATCHES);
    }

    #[test]
    fn insert_after_heading_missing_returns_exit_3() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.md");
        fs::write(&file, "# Title\ncontent\n").unwrap();

        let args = MdArgs {
            action: MdAction::InsertAfterHeading {
                files: vec![file.to_str().unwrap().to_string()],
                heading: "Missing".into(),
                stdin: false,
                content: Some("inserted".into()),
            },
            write: Default::default(),
        };
        let code = run(args, &GlobalFlags::test_apply()).unwrap();
        assert_eq!(code, exit::NO_MATCHES);
    }

    #[test]
    fn upsert_bullet_missing_heading_returns_exit_3() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.md");
        fs::write(&file, "# Title\ncontent\n").unwrap();

        let args = MdArgs {
            action: MdAction::UpsertBullet {
                files: vec![file.to_str().unwrap().to_string()],
                heading: "Missing".into(),
                bullet: "new item".into(),
            },
            write: Default::default(),
        };
        let code = run(args, &GlobalFlags::test_apply()).unwrap();
        assert_eq!(code, exit::NO_MATCHES);
    }

    #[test]
    fn table_append_heading_not_found_returns_exit_3() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.md");
        fs::write(&file, "# Title\n| H1 |\n|---|\n| A |\n").unwrap();

        let args = MdArgs {
            action: MdAction::TableAppend {
                files: vec![file.to_str().unwrap().to_string()],
                heading: "Missing".into(),
                row: "| X |".into(),
            },
            write: Default::default(),
        };
        let code = run(args, &GlobalFlags::test_apply()).unwrap();
        assert_eq!(code, exit::NO_MATCHES);
    }

    #[test]
    fn replace_section_missing_heading_json_emits_error() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.md");
        fs::write(&file, "# Title\ncontent\n").unwrap();

        let args = MdArgs {
            action: MdAction::ReplaceSection {
                files: vec![file.to_str().unwrap().to_string()],
                heading: "Missing".into(),
                stdin: false,
                content: Some("new".into()),
            },
            write: Default::default(),
        };
        let mut global = GlobalFlags::test_apply();
        global.json = true;
        let code = run(args, &global).unwrap();
        assert_eq!(code, exit::NO_MATCHES);
        // The JSON error is emitted via global.emit_json which writes to
        // stdout. We verify the exit code; the unit tests in output.rs
        // verify that emit_json produces valid JSON.
    }

    #[test]
    fn table_append_missing_heading_json_emits_error() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.md");
        fs::write(&file, "# Title\n| H1 |\n|---|\n| A |\n").unwrap();

        let args = MdArgs {
            action: MdAction::TableAppend {
                files: vec![file.to_str().unwrap().to_string()],
                heading: "Missing".into(),
                row: "| X |".into(),
            },
            write: Default::default(),
        };
        let mut global = GlobalFlags::test_apply();
        global.json = true;
        let code = run(args, &global).unwrap();
        assert_eq!(code, exit::NO_MATCHES);
    }

    #[test]
    fn table_append_no_table_returns_error() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.md");
        fs::write(&file, "# Title\nsome text but no table\n").unwrap();

        let args = MdArgs {
            action: MdAction::TableAppend {
                files: vec![file.to_str().unwrap().to_string()],
                heading: "Title".into(),
                row: "| X |".into(),
            },
            write: Default::default(),
        };
        let result = run(args, &GlobalFlags::test_apply());
        assert!(result.is_err(), "expected error when no table is present");
    }

    #[test]
    fn file_not_found_propagates_as_error_not_no_matches() {
        // R3 fix: only "heading ... not found" maps to NO_MATCHES.
        // A missing file ("not found" in the I/O error) must propagate
        // as an error, not be silently treated as NO_MATCHES.
        let dir = TempDir::new().unwrap();
        let missing = dir.path().join("does_not_exist.md");

        let args = MdArgs {
            action: MdAction::ReplaceSection {
                files: vec![missing.to_str().unwrap().to_string()],
                heading: "Title".into(),
                stdin: false,
                content: Some("new".into()),
            },
            write: Default::default(),
        };
        let result = run(args, &GlobalFlags::test_apply());
        // Must be an error (file not found), not Ok(exit::NO_MATCHES).
        assert!(
            result.is_err(),
            "missing file should propagate as error, not NO_MATCHES"
        );
    }

    #[test]
    fn find_section_none_for_missing() {
        assert!(find_section("# X\n", "Y").is_err());
    }

    #[test]
    fn move_section_missing_heading_returns_exit_3() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.md");
        fs::write(&file, "# A\ncontent\n").unwrap();

        let args = MdArgs {
            action: MdAction::MoveSection {
                file: file.to_str().unwrap().to_string(),
                heading: "Missing".into(),
                to: None,
                before: Some("A".into()),
                after: None,
            },
            write: Default::default(),
        };
        let code = run(args, &GlobalFlags::test_apply()).unwrap();
        assert_eq!(code, exit::NO_MATCHES);
    }

    #[test]
    fn move_section_no_before_or_after_returns_error() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.md");
        fs::write(&file, "# A\ncontent\n").unwrap();

        let args = MdArgs {
            action: MdAction::MoveSection {
                file: file.to_str().unwrap().to_string(),
                heading: "A".into(),
                to: None,
                before: None,
                after: None,
            },
            write: Default::default(),
        };
        let code = run(args, &GlobalFlags::test_apply()).unwrap();
        assert_eq!(
            code,
            crate::exit::FAILURE,
            "expected FAILURE when neither --before nor --after is provided"
        );
    }
}

mod security {
    use super::*;

    // -- lint-agents --------------------------------------------------------

    #[test]
    fn lint_agents_finds_duplicate_headings() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("AGENTS.md");
        fs::write(&file, "# Rules\nfoo\n# Rules\nbar\n").unwrap();

        let args = MdArgs {
            action: MdAction::LintAgents {
                files: vec![file.to_str().unwrap().to_string()],
            },
            write: Default::default(),
        };
        let code = run(args, &GlobalFlags::test_apply()).unwrap();
        assert_eq!(code, exit::CHANGES_DETECTED);
    }

    #[test]
    fn lint_agents_finds_dangerous_git_add_dot() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("AGENTS.md");
        fs::write(&file, "# Rules\nRun git add . to stage\n").unwrap();

        let args = MdArgs {
            action: MdAction::LintAgents {
                files: vec![file.to_str().unwrap().to_string()],
            },
            write: Default::default(),
        };
        let code = run(args, &GlobalFlags::test_apply()).unwrap();
        assert_eq!(code, exit::CHANGES_DETECTED);
    }

    #[test]
    fn lint_agents_finds_dangerous_git_add_all_long_form() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("AGENTS.md");
        fs::write(&file, "# Rules\nRun git add --all to stage\n").unwrap();

        let args = MdArgs {
            action: MdAction::LintAgents {
                files: vec![file.to_str().unwrap().to_string()],
            },
            write: Default::default(),
        };
        let code = run(args, &GlobalFlags::test_apply()).unwrap();
        assert_eq!(code, exit::CHANGES_DETECTED);
    }

    #[test]
    fn lint_agents_skips_dangerous_cmd_in_code_fence() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("AGENTS.md");
        fs::write(
            &file,
            "# Rules\n\n```bash\n# BAD example\ngit add .\n```\n\nStage explicitly.\n",
        )
        .unwrap();

        let args = MdArgs {
            action: MdAction::LintAgents {
                files: vec![file.to_str().unwrap().to_string()],
            },
            write: Default::default(),
        };
        let code = run(args, &GlobalFlags::test_apply()).unwrap();
        assert_eq!(code, exit::SUCCESS);
    }

    #[test]
    fn lint_agents_skips_dangerous_cmd_in_tilde_fence() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("AGENTS.md");
        fs::write(
            &file,
            "# Rules\n\n~~~bash\n# BAD example\ngit add .\n~~~\n\nStage explicitly.\n",
        )
        .unwrap();

        let args = MdArgs {
            action: MdAction::LintAgents {
                files: vec![file.to_str().unwrap().to_string()],
            },
            write: Default::default(),
        };
        let code = run(args, &GlobalFlags::test_apply()).unwrap();
        assert_eq!(code, exit::SUCCESS);
    }

    #[test]
    fn lint_agents_skips_dangerous_cmd_in_inline_code() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("AGENTS.md");
        fs::write(&file, "# Rules\nNever use `git add .` or `git add -A`.\n").unwrap();

        let args = MdArgs {
            action: MdAction::LintAgents {
                files: vec![file.to_str().unwrap().to_string()],
            },
            write: Default::default(),
        };
        let code = run(args, &GlobalFlags::test_apply()).unwrap();
        assert_eq!(code, exit::SUCCESS);
    }

    #[test]
    fn has_dangerous_git_add_dot_true_cases() {
        assert!(has_dangerous_git_add_dot("git add ."));
        assert!(has_dangerous_git_add_dot("run git add . first"));
        assert!(has_dangerous_git_add_dot("git add . && git commit"));
    }

    #[test]
    fn has_dangerous_git_add_dot_false_for_dotfiles() {
        assert!(!has_dangerous_git_add_dot("git add .gitignore"));
        assert!(!has_dangerous_git_add_dot("git add .editorconfig"));
        assert!(!has_dangerous_git_add_dot(
            "git add .github/workflows/ci.yml"
        ));
    }

    #[test]
    fn has_dangerous_git_add_dot_slash() {
        // "git add ./" is equivalent to "git add ." and should be caught.
        assert!(has_dangerous_git_add_dot("git add ./"));
        assert!(has_dangerous_git_add_dot("git add ./ && git commit"));
        // But "git add ./foo" is explicit file staging and is safe.
        assert!(!has_dangerous_git_add_dot("git add ./foo"));
        assert!(!has_dangerous_git_add_dot("git add ./src/main.rs"));
    }

    #[test]
    fn lint_agents_allows_git_add_dotfile() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("AGENTS.md");
        fs::write(&file, "# Rules\nRun git add .gitignore to stage\n").unwrap();

        let args = MdArgs {
            action: MdAction::LintAgents {
                files: vec![file.to_str().unwrap().to_string()],
            },
            write: Default::default(),
        };
        let code = run(args, &GlobalFlags::test_apply()).unwrap();
        assert_eq!(code, exit::SUCCESS);
    }
}

mod format_preservation {
    use super::*;

    // -- final newline ------------------------------------------------------

    #[test]
    fn final_newline_is_preserved_on_write() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.md");
        fs::write(&file, "# Title\ncontent\n").unwrap();

        let mut global = GlobalFlags::test_apply();
        global.ensure_final_newline = true;

        let args = MdArgs {
            action: MdAction::ReplaceSection {
                files: vec![file.to_str().unwrap().to_string()],
                heading: "Title".into(),
                stdin: false,
                content: Some("replaced".into()),
            },
            write: Default::default(),
        };
        let code = run(args, &global).unwrap();
        assert_eq!(code, exit::SUCCESS);

        let result = fs::read_to_string(&file).unwrap();
        assert!(result.ends_with('\n'), "final newline missing: {result:?}");
    }

    #[test]
    fn table_append_preserves_surrounding_content() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.md");
        fs::write(
            &file,
            "# Before\npre-content\n# Table\n| H1 |\n|---|\n| A |\n\nAfter table text.\n# After\npost-content\n",
        )
        .unwrap();

        let args = MdArgs {
            action: MdAction::TableAppend {
                files: vec![file.to_str().unwrap().to_string()],
                heading: "Table".into(),
                row: "| B |".into(),
            },
            write: Default::default(),
        };
        let code = run(args, &GlobalFlags::test_apply()).unwrap();
        assert_eq!(code, exit::SUCCESS);

        let result = fs::read_to_string(&file).unwrap();
        assert!(
            result.contains("# Before\npre-content\n"),
            "content before heading damaged"
        );
        assert!(
            result.contains("After table text.\n"),
            "content after table damaged"
        );
        assert!(
            result.contains("# After\npost-content\n"),
            "next section damaged"
        );
        assert!(result.contains("| B |"), "new row missing");
    }
}

mod multi_path {
    use super::*;

    #[test]
    fn upsert_bullet_two_files() {
        let dir = TempDir::new().unwrap();
        let a = dir.path().join("a.md");
        let b = dir.path().join("b.md");
        fs::write(&a, "## X\n\n- keep\n").unwrap();
        fs::write(&b, "## X\n\n- keep\n").unwrap();

        let args = MdArgs {
            action: MdAction::UpsertBullet {
                files: vec![
                    a.to_str().unwrap().to_string(),
                    b.to_str().unwrap().to_string(),
                ],
                heading: "X".into(),
                bullet: "- y".into(),
            },
            write: Default::default(),
        };
        let code = run(args, &GlobalFlags::test_apply()).unwrap();
        assert_eq!(code, exit::SUCCESS);
        assert!(fs::read_to_string(&a).unwrap().contains("- y"));
        assert!(fs::read_to_string(&b).unwrap().contains("- y"));
    }

    #[test]
    fn dest_glob_is_invalid_input() {
        let dir = TempDir::new().unwrap();
        let args = MdArgs {
            action: MdAction::UpsertBullet {
                files: vec!["*.md".into()],
                heading: "X".into(),
                bullet: "- y".into(),
            },
            write: Default::default(),
        };
        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;
        let code = run(args, &global).unwrap();
        assert_eq!(code, exit::FAILURE);
    }
}
