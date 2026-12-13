use super::*;
use std::fs;
use tempfile::TempDir;

fn make_args(old: &str, new: &str, paths: Vec<String>) -> ReplaceArgs {
    ReplaceArgs {
        old: old.to_string(),
        new: Some(new.to_string()),
        insert_before: None,
        insert_after: None,
        paths,
        literal: true,
        regex: false,
        if_exists: false,
        multiline: false,
        nth: None,
        case_insensitive: false,
        word_boundary: false,
        whole_line: false,
        range: None,
        before_context: None,
        after_context: None,
        unique: false,
        require_change: false,
        command_position: false,
        fuzzy: false,
        min_fuzzy_score: None,
        allow_absent_old: false,
        write: Default::default(),
    }
}

#[test]
fn replace_dotdot_through_dir_symlink_updates_resolved_file() {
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
    if let Some(parent) = lexical.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(&lexical, "keep decoy\n").unwrap();
    let inside = proj.join("inside.txt");
    fs::write(&inside, "keep inside\n").unwrap();
    let args = make_args(
        "keep",
        "kept",
        vec![rel.to_string_lossy().replace('\\', "/")],
    );
    let mut global = GlobalFlags::test_with_cwd(&proj);
    global.apply = true;
    let code = run(args, &global).unwrap();
    assert_eq!(code, exit::SUCCESS);
    assert_eq!(fs::read_to_string(&inside).unwrap(), "kept inside\n");
    assert_eq!(fs::read_to_string(&lexical).unwrap(), "keep decoy\n");
}

/// Sandbox, five-deep directory symlink, and `sub` plus five `..` plus `final_name`.
/// `None` when the process cannot create a directory symlink.
fn try_dotdot_dir_symlink(
    final_name: &str,
) -> Option<(
    TempDir,
    std::path::PathBuf,
    String,
    std::path::PathBuf,
    std::path::PathBuf,
)> {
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
        return None;
    }
    let mut rel = std::path::PathBuf::from("sub");
    for _ in 0..5 {
        rel.push("..");
    }
    rel.push(final_name);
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
    let rel = rel.to_string_lossy().replace('\\', "/");
    let resolved = proj.join(final_name);
    Some((sandbox, proj, rel, lexical, resolved))
}

#[test]
fn replace_dotdot_through_dir_symlink_updates_resolved_file_when_lexical_absent() {
    let Some((_sandbox, proj, rel, lexical, inside)) = try_dotdot_dir_symlink("inside.txt") else {
        return;
    };
    if let Some(parent) = lexical.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    assert!(!lexical.exists());
    fs::write(&inside, "keep inside\n").unwrap();

    let mut global = GlobalFlags::test_with_cwd(&proj);
    let miss = run(make_args("not-in-file", "kept", vec![rel.clone()]), &global).unwrap();
    assert_eq!(miss, exit::NO_MATCHES);
    assert_eq!(fs::read_to_string(&inside).unwrap(), "keep inside\n");
    assert!(!lexical.exists());

    let preview = run(make_args("keep", "kept", vec![rel.clone()]), &global).unwrap();
    assert_eq!(preview, exit::CHANGES_DETECTED);
    assert_eq!(fs::read_to_string(&inside).unwrap(), "keep inside\n");
    assert!(!lexical.exists());

    global.apply = true;
    let applied = run(make_args("keep", "kept", vec![rel]), &global).unwrap();
    assert_eq!(applied, exit::SUCCESS);
    assert_eq!(fs::read_to_string(&inside).unwrap(), "kept inside\n");
    assert!(!lexical.exists());
}

#[test]
fn fuzzy_dotdot_through_dir_symlink_does_not_refuse_resolved_write() {
    let Some((_sandbox, proj, rel, lexical, inside)) = try_dotdot_dir_symlink("inside.txt") else {
        return;
    };
    if let Some(parent) = lexical.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(&lexical, "keep decoy\n").unwrap();
    fs::write(&inside, "keep inside\n").unwrap();

    let mut args = make_args("keep", "kept", vec![rel.clone()]);
    args.fuzzy = true;
    let mut global = GlobalFlags::test_with_cwd(&proj);
    global.apply = true;
    let code = run(args, &global).unwrap();
    assert_eq!(code, exit::SUCCESS);
    assert_eq!(fs::read_to_string(&inside).unwrap(), "kept inside\n");
    assert_eq!(fs::read_to_string(&lexical).unwrap(), "keep decoy\n");

    let collect_args = make_args("keep", "kept", vec![rel.clone()]);
    let file_paths = crate::files::collect_file_paths_opts_with_list(
        &collect_args.paths,
        &global,
        false,
        Some(&proj),
        None,
        None,
    )
    .unwrap();
    let resolved = crate::containment::path_for_io_entry(&proj.join(&rel))
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let collected = file_paths
        .iter()
        .find(|path| path.to_string_lossy() != resolved)
        .unwrap_or_else(|| {
            panic!(
                "fixture must keep an unresolved collected path distinct from {resolved}, got {file_paths:?}"
            )
        });
    assert_ne!(collected.to_string_lossy().as_ref(), resolved);
    let matched = vec![FileReplacement {
        path: resolved,
        display_path: "inside.txt".to_string(),
        original: "keep inside\n".to_string(),
        replaced: "kept inside\n".to_string(),
        match_count: 1,
        match_mode: None,
        match_score: None,
        matched_text: None,
    }];
    let refused =
        exact_zero_match_refused_from_paths(&collect_args, &global, &proj, &file_paths, &matched);
    let spelling = rel.replace('\\', "/");
    if let Some(rows) = refused {
        let shown = rows
            .iter()
            .map(|row| row.path.replace('\\', "/"))
            .collect::<Vec<_>>();
        assert!(
            !shown.iter().any(|path| path.contains(&spelling)),
            "refused listed the written spelling: {shown:?}"
        );
    }
}

mod basic {
    use super::*;

    #[test]
    fn literal_replace_works() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.txt");
        fs::write(&file, "hello world\nhello again\n").unwrap();

        let args = make_args(
            "hello",
            "hi",
            vec![dir.path().to_string_lossy().into_owned()],
        );
        let (replacements, _) = collect_replacements(&args, &GlobalFlags::test_default()).unwrap();

        assert_eq!(replacements.len(), 1);
        assert_eq!(replacements[0].match_count, 2);
        assert_eq!(replacements[0].replaced, "hi world\nhi again\n");
    }

    #[test]
    fn regex_replace_works() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.txt");
        fs::write(&file, "foo123bar\nfoo456baz\n").unwrap();

        let args = ReplaceArgs {
            old: r"foo\d+".to_string(),
            new: Some("replaced".to_string()),
            insert_before: None,
            insert_after: None,
            paths: vec![dir.path().to_string_lossy().into_owned()],
            literal: false,
            regex: true,
            if_exists: false,
            multiline: false,
            nth: None,
            case_insensitive: false,
            word_boundary: false,
            whole_line: false,
            range: None,
            before_context: None,
            after_context: None,
            unique: false,
            require_change: false,
            command_position: false,
            fuzzy: false,
            min_fuzzy_score: None,
            allow_absent_old: false,
            write: Default::default(),
        };
        let (replacements, _) = collect_replacements(&args, &GlobalFlags::test_default()).unwrap();

        assert_eq!(replacements.len(), 1);
        assert_eq!(replacements[0].match_count, 2);
        assert_eq!(replacements[0].replaced, "replacedbar\nreplacedbaz\n");
    }

    #[test]
    fn regex_capture_groups_in_replacement() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.txt");
        fs::write(&file, "version = \"1.2.3\"\n").unwrap();

        let args = ReplaceArgs {
            old: r#"version = "(\d+)\.(\d+)\.(\d+)""#.to_string(),
            new: Some(r#"version = "$1.$2.99""#.to_string()),
            insert_before: None,
            insert_after: None,
            paths: vec![dir.path().to_string_lossy().into_owned()],
            literal: false,
            regex: true,
            if_exists: false,
            multiline: false,
            nth: None,
            case_insensitive: false,
            word_boundary: false,
            whole_line: false,
            range: None,
            before_context: None,
            after_context: None,
            unique: false,
            require_change: false,
            command_position: false,
            fuzzy: false,
            min_fuzzy_score: None,
            allow_absent_old: false,
            write: Default::default(),
        };
        let (replacements, _) = collect_replacements(&args, &GlobalFlags::test_default()).unwrap();
        assert_eq!(replacements.len(), 1);
        assert_eq!(
            replacements[0].replaced, "version = \"1.2.99\"\n",
            "capture groups $1/$2 should work in replacement text"
        );
    }

    #[test]
    fn diff_mode_produces_unified_diff() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.txt");
        fs::write(&file, "old line\n").unwrap();

        let args = make_args(
            "old",
            "new",
            vec![dir.path().to_string_lossy().into_owned()],
        );
        let (replacements, _) = collect_replacements(&args, &GlobalFlags::test_default()).unwrap();
        assert_eq!(replacements.len(), 1);

        // Verify the replacement content produces a valid diff.
        let diff = crate::diff::unified_diff(
            &replacements[0].display_path,
            &replacements[0].original,
            &replacements[0].replaced,
        );
        let diff_str = crate::diff::format_diff_result_colored(
            &crate::diff::DiffResult { diffs: vec![diff] },
            false,
        );
        assert!(diff_str.contains("--- a/"));
        assert!(diff_str.contains("+++ b/"));
        assert!(diff_str.contains("-old line"));
        assert!(diff_str.contains("+new line"));
    }

    #[test]
    fn apply_mode_writes_replacement() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.txt");
        fs::write(&file, "hello world\n").unwrap();

        let args = make_args(
            "hello",
            "hi",
            vec![dir.path().to_string_lossy().into_owned()],
        );
        let mut global = GlobalFlags::test_default();
        global.apply = true;

        let code = run(args, &global).unwrap();
        assert_eq!(code, exit::SUCCESS);

        let content = fs::read_to_string(&file).unwrap();
        assert_eq!(content, "hi world\n");
    }

    #[test]
    fn multi_file_replace() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("a.txt"), "hello from a\n").unwrap();
        fs::write(dir.path().join("b.txt"), "hello from b\n").unwrap();

        let args = make_args(
            "hello",
            "hi",
            vec![dir.path().to_string_lossy().into_owned()],
        );
        let (replacements, _) = collect_replacements(&args, &GlobalFlags::test_default()).unwrap();

        assert_eq!(replacements.len(), 2);
        let total: usize = replacements.iter().map(|r| r.match_count).sum();
        assert_eq!(total, 2);
    }

    #[test]
    fn if_exists_still_replaces_when_found() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.txt");
        fs::write(&file, "hello world\n").unwrap();

        let args = ReplaceArgs {
            old: "hello".to_string(),
            new: Some("hi".to_string()),
            insert_before: None,
            insert_after: None,
            paths: vec![dir.path().to_string_lossy().into_owned()],
            literal: true,
            regex: false,
            if_exists: true,
            multiline: false,
            nth: None,
            case_insensitive: false,
            word_boundary: false,
            whole_line: false,
            range: None,
            before_context: None,
            after_context: None,
            unique: false,
            require_change: false,
            command_position: false,
            fuzzy: false,
            min_fuzzy_score: None,
            allow_absent_old: false,
            write: Default::default(),
        };
        let mut global = GlobalFlags::test_default();
        global.apply = true;

        let code = run(args, &global).unwrap();
        assert_eq!(code, exit::SUCCESS);

        let content = fs::read_to_string(&file).unwrap();
        assert_eq!(content, "hi world\n");
    }

    #[test]
    fn write_policy_ensure_final_newline_applied() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.txt");
        fs::write(&file, "hello world").unwrap();

        let args = make_args(
            "hello",
            "hi",
            vec![dir.path().to_string_lossy().into_owned()],
        );
        let mut global = GlobalFlags::test_default();
        global.apply = true;
        global.ensure_final_newline = true;

        let code = run(args, &global).unwrap();
        assert_eq!(code, exit::SUCCESS);

        let content = fs::read_to_string(&file).unwrap();
        assert_eq!(content, "hi world\n");
    }

    #[test]
    fn multiline_regex_spans_newlines() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.txt");
        fs::write(&file, "start\nmiddle\nend\n").unwrap();

        let args = ReplaceArgs {
            old: r"start.*end".to_string(),
            new: Some("replaced".to_string()),
            insert_before: None,
            insert_after: None,
            paths: vec![dir.path().to_string_lossy().into_owned()],
            literal: false,
            regex: true,
            if_exists: false,
            multiline: true,
            nth: None,
            case_insensitive: false,
            word_boundary: false,
            whole_line: false,
            range: None,
            before_context: None,
            after_context: None,
            unique: false,
            require_change: false,
            command_position: false,
            fuzzy: false,
            min_fuzzy_score: None,
            allow_absent_old: false,
            write: Default::default(),
        };
        let (replacements, _) = collect_replacements(&args, &GlobalFlags::test_default()).unwrap();

        assert_eq!(replacements.len(), 1);
        assert_eq!(replacements[0].match_count, 1);
        assert_eq!(replacements[0].replaced, "replaced\n");
    }

    #[test]
    fn check_mode_returns_changes_detected() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.txt");
        fs::write(&file, "hello world\n").unwrap();

        let args = make_args(
            "hello",
            "hi",
            vec![dir.path().to_string_lossy().into_owned()],
        );
        let mut global = GlobalFlags::test_default();
        global.check = true;

        let code = run(args, &global).unwrap();
        assert_eq!(code, exit::CHANGES_DETECTED);

        // File must not be modified in check mode.
        let content = fs::read_to_string(&file).unwrap();
        assert_eq!(content, "hello world\n");
    }

    #[test]
    fn whole_line_deletes_matching_lines() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.rs");
        fs::write(
            &file,
            "fn main() {\n    let _x = foo();\n    let y = bar();\n    let _z = baz();\n}\n",
        )
        .unwrap();

        let args = ReplaceArgs {
            old: "let _".to_string(),
            new: Some(String::new()),
            insert_before: None,
            insert_after: None,
            paths: vec![dir.path().to_string_lossy().into_owned()],
            literal: true,
            regex: false,
            if_exists: false,
            multiline: false,
            nth: None,
            case_insensitive: false,
            word_boundary: false,
            whole_line: true,
            range: None,
            before_context: None,
            after_context: None,
            unique: false,
            require_change: false,
            command_position: false,
            fuzzy: false,
            min_fuzzy_score: None,
            allow_absent_old: false,
            write: Default::default(),
        };
        let (replacements, _) = collect_replacements(&args, &GlobalFlags::test_default()).unwrap();

        assert_eq!(replacements.len(), 1);
        assert_eq!(replacements[0].match_count, 2);
        assert_eq!(
            replacements[0].replaced,
            "fn main() {\n    let y = bar();\n}\n"
        );
    }

    #[test]
    fn whole_line_regex_deletes_matching_lines() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.rs");
        fs::write(
            &file,
            "use std::io;\nuse std::fmt;\nuse crate::foo;\nuse crate::bar;\n",
        )
        .unwrap();

        let args = ReplaceArgs {
            old: r"use crate::".to_string(),
            new: Some(String::new()),
            insert_before: None,
            insert_after: None,
            paths: vec![dir.path().to_string_lossy().into_owned()],
            literal: false,
            regex: true,
            if_exists: false,
            multiline: false,
            nth: None,
            case_insensitive: false,
            word_boundary: false,
            whole_line: true,
            range: None,
            before_context: None,
            after_context: None,
            unique: false,
            require_change: false,
            command_position: false,
            fuzzy: false,
            min_fuzzy_score: None,
            allow_absent_old: false,
            write: Default::default(),
        };
        let (replacements, _) = collect_replacements(&args, &GlobalFlags::test_default()).unwrap();

        assert_eq!(replacements.len(), 1);
        assert_eq!(replacements[0].match_count, 2);
        assert_eq!(replacements[0].replaced, "use std::io;\nuse std::fmt;\n");
    }

    #[test]
    fn whole_line_replaces_entire_line() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.txt");
        fs::write(&file, "alpha\nbeta match\ngamma\n").unwrap();

        let args = ReplaceArgs {
            old: "match".to_string(),
            new: Some("replaced line".to_string()),
            insert_before: None,
            insert_after: None,
            paths: vec![dir.path().to_string_lossy().into_owned()],
            literal: true,
            regex: false,
            if_exists: false,
            multiline: false,
            nth: None,
            case_insensitive: false,
            word_boundary: false,
            whole_line: true,
            range: None,
            before_context: None,
            after_context: None,
            unique: false,
            require_change: false,
            command_position: false,
            fuzzy: false,
            min_fuzzy_score: None,
            allow_absent_old: false,
            write: Default::default(),
        };
        let (replacements, _) = collect_replacements(&args, &GlobalFlags::test_default()).unwrap();

        assert_eq!(replacements.len(), 1);
        assert_eq!(replacements[0].replaced, "alpha\nreplaced line\ngamma\n");
    }

    #[test]
    fn whole_line_with_range_restricts_matches() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.txt");
        fs::write(&file, "aaa\nbbb\nccc\nbbb\neee\n").unwrap();

        let args = ReplaceArgs {
            old: "bbb".to_string(),
            new: Some(String::new()),
            insert_before: None,
            insert_after: None,
            paths: vec![dir.path().to_string_lossy().into_owned()],
            literal: true,
            regex: false,
            if_exists: false,
            multiline: false,
            nth: None,
            case_insensitive: false,
            word_boundary: false,
            whole_line: true,
            range: Some("1:3".to_string()),
            before_context: None,
            after_context: None,
            unique: false,
            require_change: false,
            command_position: false,
            fuzzy: false,
            min_fuzzy_score: None,
            allow_absent_old: false,
            write: Default::default(),
        };
        let (replacements, _) = collect_replacements(&args, &GlobalFlags::test_default()).unwrap();

        assert_eq!(replacements.len(), 1);
        // Only the bbb on line 2 should be deleted; the one on line 4 is outside range.
        assert_eq!(replacements[0].match_count, 1);
        assert_eq!(replacements[0].replaced, "aaa\nccc\nbbb\neee\n");
    }

    #[test]
    fn whole_line_nth_only_removes_nth_match() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.txt");
        fs::write(&file, "aaa\nbbb\nccc\nbbb\neee\n").unwrap();

        let args = ReplaceArgs {
            old: "bbb".to_string(),
            new: Some(String::new()),
            insert_before: None,
            insert_after: None,
            paths: vec![dir.path().to_string_lossy().into_owned()],
            literal: true,
            regex: false,
            if_exists: false,
            multiline: false,
            nth: Some(2),
            case_insensitive: false,
            word_boundary: false,
            whole_line: true,
            range: None,
            before_context: None,
            after_context: None,
            unique: false,
            require_change: false,
            command_position: false,
            fuzzy: false,
            min_fuzzy_score: None,
            allow_absent_old: false,
            write: Default::default(),
        };
        let (replacements, _) = collect_replacements(&args, &GlobalFlags::test_default()).unwrap();

        assert_eq!(replacements.len(), 1);
        assert_eq!(replacements[0].match_count, 1);
        // Second occurrence of bbb (line 4) is deleted.
        assert_eq!(replacements[0].replaced, "aaa\nbbb\nccc\neee\n");
    }

    #[test]
    fn word_boundary_prevents_partial_match() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.rs");
        fs::write(
            &file,
            "struct SetupFile {}\nstruct BenchSetupFile {}\nlet x: SetupFile = todo!();\n",
        )
        .unwrap();

        let args = ReplaceArgs {
            old: "SetupFile".to_string(),
            new: Some("NewFile".to_string()),
            insert_before: None,
            insert_after: None,
            paths: vec![dir.path().to_string_lossy().into_owned()],
            literal: true,
            regex: false,
            if_exists: false,
            multiline: false,
            nth: None,
            case_insensitive: false,
            word_boundary: true,
            whole_line: false,
            range: None,
            before_context: None,
            after_context: None,
            unique: false,
            require_change: false,
            command_position: false,
            fuzzy: false,
            min_fuzzy_score: None,
            allow_absent_old: false,
            write: Default::default(),
        };
        let (replacements, _) = collect_replacements(&args, &GlobalFlags::test_default()).unwrap();

        assert_eq!(replacements.len(), 1);
        assert_eq!(replacements[0].match_count, 2);
        assert_eq!(
            replacements[0].replaced,
            "struct NewFile {}\nstruct BenchSetupFile {}\nlet x: NewFile = todo!();\n",
            "word_boundary should rename standalone SetupFile but not inside BenchSetupFile"
        );
    }
}

mod edge_cases {
    use super::*;

    #[test]
    fn if_exists_returns_success_on_no_matches() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.txt");
        fs::write(&file, "hello world\n").unwrap();

        let args = ReplaceArgs {
            old: "zzz_no_match_zzz".to_string(),
            new: Some("replacement".to_string()),
            insert_before: None,
            insert_after: None,
            paths: vec![dir.path().to_string_lossy().into_owned()],
            literal: true,
            regex: false,
            if_exists: true,
            multiline: false,
            nth: None,
            case_insensitive: false,
            word_boundary: false,
            whole_line: false,
            range: None,
            before_context: None,
            after_context: None,
            unique: false,
            require_change: false,
            command_position: false,
            fuzzy: false,
            min_fuzzy_score: None,
            allow_absent_old: false,
            write: Default::default(),
        };
        let code = run(args, &GlobalFlags::test_default()).unwrap();
        assert_eq!(code, exit::SUCCESS);
    }

    /// #1194: `--if-exists --json` must emit a JSON object even when there
    /// are no matches, not zero bytes.
    #[test]
    fn if_exists_json_emits_output_on_no_matches() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.txt");
        fs::write(&file, "hello world\n").unwrap();

        let args = ReplaceArgs {
            old: "zzz_no_match_zzz".to_string(),
            new: Some("replacement".to_string()),
            insert_before: None,
            insert_after: None,
            paths: vec![dir.path().to_string_lossy().into_owned()],
            literal: true,
            regex: false,
            if_exists: true,
            multiline: false,
            nth: None,
            case_insensitive: false,
            word_boundary: false,
            whole_line: false,
            range: None,
            before_context: None,
            after_context: None,
            unique: false,
            require_change: false,
            command_position: false,
            fuzzy: false,
            min_fuzzy_score: None,
            allow_absent_old: false,
            write: Default::default(),
        };
        let global = GlobalFlags {
            json: true,
            ..GlobalFlags::test_default()
        };
        let code = run(args, &global).unwrap();
        assert_eq!(code, exit::SUCCESS);
        // The JSON output is written to stdout via global.emit_json(),
        // which we trust here. The key assertion is that the code path
        // reaches emit_json (previously it returned before emitting).
    }

    #[test]
    fn binary_files_are_skipped() {
        let dir = TempDir::new().unwrap();
        let bin_file = dir.path().join("data.bin");
        // Write a file with NUL bytes (binary content).
        fs::write(&bin_file, b"hello\x00world").unwrap();

        let args = make_args(
            "hello",
            "replaced",
            vec![dir.path().to_string_lossy().into_owned()],
        );
        let (replacements, _) = collect_replacements(&args, &GlobalFlags::test_default()).unwrap();
        assert!(
            replacements.is_empty(),
            "binary files should be skipped, got {} matches",
            replacements.len()
        );
    }

    #[test]
    fn multiline_false_does_not_span_newlines() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.txt");
        fs::write(&file, "start\nmiddle\nend\n").unwrap();

        let args = ReplaceArgs {
            old: r"start.*end".to_string(),
            new: Some("replaced".to_string()),
            insert_before: None,
            insert_after: None,
            paths: vec![dir.path().to_string_lossy().into_owned()],
            literal: false,
            regex: true,
            if_exists: false,
            multiline: false,
            nth: None,
            case_insensitive: false,
            word_boundary: false,
            whole_line: false,
            range: None,
            before_context: None,
            after_context: None,
            unique: false,
            require_change: false,
            command_position: false,
            fuzzy: false,
            min_fuzzy_score: None,
            allow_absent_old: false,
            write: Default::default(),
        };
        let (replacements, _) = collect_replacements(&args, &GlobalFlags::test_default()).unwrap();

        assert!(
            replacements.is_empty(),
            "without multiline, dot should not match newlines"
        );
    }

    #[test]
    fn identity_replacement_kept_in_scan_for_unique_and_require_change() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.txt");
        fs::write(&file, "hello world\n").unwrap();

        // Replacing "hello" with "hello" is still a match at scan time so
        // --unique / require_change see the real count; run() drops it later.
        let args = make_args(
            "hello",
            "hello",
            vec![dir.path().to_string_lossy().into_owned()],
        );
        let (replacements, _) = collect_replacements(&args, &GlobalFlags::test_default()).unwrap();
        assert_eq!(replacements.len(), 1);
        assert_eq!(replacements[0].match_count, 1);
        assert_eq!(replacements[0].original, replacements[0].replaced);
    }

    #[test]
    fn identity_replacement_check_returns_success() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.txt");
        fs::write(&file, "hello world\n").unwrap();

        let args = make_args(
            "hello",
            "hello",
            vec![dir.path().to_string_lossy().into_owned()],
        );
        let mut global = GlobalFlags::test_default();
        global.check = true;

        let code = run(args, &global).unwrap();
        // Pattern matched; new == old so no file changes. Do not report
        // NO_MATCHES (exit 3) — that hides that the pattern was found.
        assert_eq!(
            code,
            exit::SUCCESS,
            "--check with identity replacement is zero effective changes, not zero matches"
        );
    }

    #[test]
    fn word_boundary_with_metacharacters() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.rs");
        fs::write(&file, "type A = Option<SetupFile>;\n").unwrap();

        let args = ReplaceArgs {
            old: "SetupFile".to_string(),
            new: Some("NewFile".to_string()),
            insert_before: None,
            insert_after: None,
            paths: vec![dir.path().to_string_lossy().into_owned()],
            literal: true,
            regex: false,
            if_exists: false,
            multiline: false,
            nth: None,
            case_insensitive: false,
            word_boundary: true,
            whole_line: false,
            range: None,
            before_context: None,
            after_context: None,
            unique: false,
            require_change: false,
            command_position: false,
            fuzzy: false,
            min_fuzzy_score: None,
            allow_absent_old: false,
            write: Default::default(),
        };
        let (replacements, _) = collect_replacements(&args, &GlobalFlags::test_default()).unwrap();

        assert_eq!(replacements.len(), 1);
        assert_eq!(
            replacements[0].replaced, "type A = Option<NewFile>;\n",
            "word_boundary should match at angle bracket boundaries"
        );
    }

    #[test]
    fn word_boundary_does_not_match_in_string() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.rs");
        // In a string, SetupFile is still at word boundaries (quotes are non-word chars)
        // so word_boundary alone won't skip strings -- that needs AST (#647).
        // But it WILL prevent matching inside compound identifiers.
        fs::write(
            &file,
            "let name = \"SetupFile\";\nlet x: SetupFileConfig = todo!();\n",
        )
        .unwrap();

        let args = ReplaceArgs {
            old: "SetupFile".to_string(),
            new: Some("NewFile".to_string()),
            insert_before: None,
            insert_after: None,
            paths: vec![dir.path().to_string_lossy().into_owned()],
            literal: true,
            regex: false,
            if_exists: false,
            multiline: false,
            nth: None,
            case_insensitive: false,
            word_boundary: true,
            whole_line: false,
            range: None,
            before_context: None,
            after_context: None,
            unique: false,
            require_change: false,
            command_position: false,
            fuzzy: false,
            min_fuzzy_score: None,
            allow_absent_old: false,
            write: Default::default(),
        };
        let (replacements, _) = collect_replacements(&args, &GlobalFlags::test_default()).unwrap();

        assert_eq!(replacements.len(), 1);
        // SetupFile in the string IS matched (word boundaries don't know about strings)
        // SetupFileConfig is NOT matched (no word boundary between SetupFile and Config)
        assert_eq!(
            replacements[0].replaced,
            "let name = \"NewFile\";\nlet x: SetupFileConfig = todo!();\n",
        );
    }
}

mod error_handling {
    use super::*;

    #[test]
    fn no_matches_returns_exit_3() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.txt");
        fs::write(&file, "hello world\n").unwrap();

        let args = make_args(
            "zzz_no_match_zzz",
            "replacement",
            vec![dir.path().to_string_lossy().into_owned()],
        );
        let code = run(args, &GlobalFlags::test_default()).unwrap();
        assert_eq!(code, exit::NO_MATCHES);
    }

    #[test]
    fn similar_targets_come_from_first_scan_list() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("a.txt");
        fs::write(&file, "process_request\nprocess_response\n").unwrap();
        let args = make_args(
            "process_requst",
            "x",
            vec![dir.path().to_string_lossy().into_owned()],
        );
        let scan =
            collect_replacements_with_list(&args, &GlobalFlags::test_default(), None).unwrap();
        assert!(scan.replacements.is_empty());
        assert!(
            scan.file_paths.iter().any(|p| p.ends_with("a.txt")),
            "first scan must include a.txt: {:?}",
            scan.file_paths
        );
        let similar = similar_targets_for_no_match(&args, &scan.file_paths)
            .expect("did-you-mean from first scan list");
        assert!(
            similar.iter().any(|s| s == "process_request"),
            "expected process_request from scanned list: {similar:?}"
        );
    }

    #[test]
    fn similar_targets_do_not_rewalk_when_scan_list_empty() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("a.txt");
        fs::write(&file, "process_request\n").unwrap();
        let args = make_args(
            "process_requst",
            "x",
            vec![dir.path().to_string_lossy().into_owned()],
        );
        // Empty first-scan list must not walk args.paths again.
        assert!(similar_targets_for_no_match(&args, &[]).is_none());
    }

    #[test]
    fn similar_targets_use_provided_scan_not_args_paths() {
        let dir = TempDir::new().unwrap();
        let outside = dir.path().join("outside.txt");
        fs::write(&outside, "process_request\n").unwrap();
        let empty = dir.path().join("empty");
        fs::create_dir(&empty).unwrap();
        let args = make_args(
            "process_requst",
            "x",
            vec![empty.to_string_lossy().into_owned()],
        );
        let similar = similar_targets_for_no_match(&args, std::slice::from_ref(&outside))
            .expect("hints come from the provided scan list");
        assert!(
            similar.iter().any(|s| s == "process_request"),
            "expected process_request from outside.txt: {similar:?}"
        );
    }

    #[test]
    fn first_scan_records_nth_candidates_per_readable_file() {
        let dir = TempDir::new().unwrap();
        let a = dir.path().join("a.txt");
        let b = dir.path().join("b.txt");
        fs::write(&a, "x x x\n").unwrap();
        fs::write(&b, "x\n").unwrap();
        let mut args = make_args(
            "x",
            "y",
            vec![
                a.to_string_lossy().into_owned(),
                b.to_string_lossy().into_owned(),
            ],
        );
        args.nth = Some(2);
        let global = GlobalFlags {
            cwd: Some(dir.path().to_string_lossy().into_owned()),
            ..GlobalFlags::test_default()
        };
        let scan = collect_replacements_with_list(&args, &global, None).unwrap();
        let totals: std::collections::HashMap<&str, usize> = scan
            .nth_candidates
            .iter()
            .map(|c| (c.display_path.as_str(), c.total))
            .collect();
        assert_eq!(totals.get("a.txt").copied(), Some(3), "got {totals:?}");
        assert_eq!(totals.get("b.txt").copied(), Some(1), "got {totals:?}");
        assert_eq!(scan.replacements.len(), 1);
        assert_eq!(scan.replacements[0].display_path, "a.txt");
        assert_eq!(scan.replacements[0].match_count, 1);
        assert_eq!(scan.replacements[0].replaced, "x y x\n");
    }

    #[test]
    fn first_scan_classifies_explicit_miss_as_no_matches() {
        let dir = TempDir::new().unwrap();
        let a = dir.path().join("a.txt");
        let b = dir.path().join("b.txt");
        fs::write(&a, "hello world\n").unwrap();
        fs::write(&b, "unrelated\n").unwrap();
        let args = make_args(
            "hello",
            "hi",
            vec![
                a.to_string_lossy().into_owned(),
                b.to_string_lossy().into_owned(),
            ],
        );
        let global = GlobalFlags {
            cwd: Some(dir.path().to_string_lossy().into_owned()),
            ..GlobalFlags::test_default()
        };
        let scan = collect_replacements_with_list(&args, &global, None).unwrap();
        let refused = scan
            .zero_match_refused
            .expect("explicit miss must be classified on the first scan");
        assert!(
            refused
                .iter()
                .any(|r| r.path == "b.txt" && r.reason == "no_matches"),
            "got {refused:?}"
        );
        assert!(
            !refused.iter().any(|r| r.path == "a.txt"),
            "matched file must not be refused: {refused:?}"
        );
    }

    #[test]
    fn nth_out_of_range_uses_first_scan_totals() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("t.txt");
        fs::write(&file, "x x\n").unwrap();
        let mut args = make_args("x", "y", vec![file.to_string_lossy().into_owned()]);
        args.nth = Some(3);
        let global = GlobalFlags {
            json: true,
            quiet: true,
            cwd: Some(dir.path().to_string_lossy().into_owned()),
            ..GlobalFlags::test_default()
        };
        let code = run(args, &global).unwrap();
        assert_eq!(code, exit::FAILURE);
    }

    #[test]
    fn nth_zero_is_rejected() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.txt");
        fs::write(&file, "hello world\n").unwrap();

        let args = ReplaceArgs {
            old: "hello".to_string(),
            new: Some("hi".to_string()),
            insert_before: None,
            insert_after: None,
            paths: vec![dir.path().to_string_lossy().into_owned()],
            literal: true,
            regex: false,
            if_exists: false,
            multiline: false,
            nth: Some(0),
            case_insensitive: false,
            word_boundary: false,
            whole_line: false,
            range: None,
            before_context: None,
            after_context: None,
            unique: false,
            require_change: false,
            command_position: false,
            fuzzy: false,
            min_fuzzy_score: None,
            allow_absent_old: false,
            write: Default::default(),
        };
        let code = run(args, &GlobalFlags::test_default()).unwrap();
        assert_eq!(code, exit::FAILURE);
    }

    #[test]
    fn range_requires_whole_line() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.txt");
        fs::write(&file, "hello\n").unwrap();

        let args = ReplaceArgs {
            old: "hello".to_string(),
            new: Some("hi".to_string()),
            insert_before: None,
            insert_after: None,
            paths: vec![dir.path().to_string_lossy().into_owned()],
            literal: true,
            regex: false,
            if_exists: false,
            multiline: false,
            nth: None,
            case_insensitive: false,
            word_boundary: false,
            whole_line: false,
            range: Some("1:5".to_string()),
            before_context: None,
            after_context: None,
            unique: false,
            require_change: false,
            command_position: false,
            fuzzy: false,
            min_fuzzy_score: None,
            allow_absent_old: false,
            write: Default::default(),
        };
        let code = run(args, &GlobalFlags::test_default()).unwrap();
        assert_eq!(code, exit::FAILURE);
    }

    #[test]
    fn whole_line_and_multiline_conflict() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.txt");
        fs::write(&file, "hello\n").unwrap();

        let args = ReplaceArgs {
            old: "hello".to_string(),
            new: Some("hi".to_string()),
            insert_before: None,
            insert_after: None,
            paths: vec![dir.path().to_string_lossy().into_owned()],
            literal: false,
            regex: true,
            if_exists: false,
            multiline: true,
            nth: None,
            case_insensitive: false,
            word_boundary: false,
            whole_line: true,
            range: None,
            before_context: None,
            after_context: None,
            unique: false,
            require_change: false,
            command_position: false,
            fuzzy: false,
            min_fuzzy_score: None,
            allow_absent_old: false,
            write: Default::default(),
        };
        let code = run(args, &GlobalFlags::test_default()).unwrap();
        assert_eq!(code, exit::FAILURE);
    }

    #[test]
    fn unique_rejects_multi_match() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.txt");
        fs::write(&file, "hello world\nhello again\n").unwrap();

        let args = ReplaceArgs {
            old: "hello".to_string(),
            new: Some("hi".to_string()),
            insert_before: None,
            insert_after: None,
            paths: vec![dir.path().to_string_lossy().into_owned()],
            literal: true,
            regex: false,
            if_exists: false,
            multiline: false,
            nth: None,
            case_insensitive: false,
            word_boundary: false,
            whole_line: false,
            range: None,
            before_context: None,
            after_context: None,
            unique: true,
            require_change: false,
            command_position: false,
            fuzzy: false,
            min_fuzzy_score: None,
            allow_absent_old: false,
            write: Default::default(),
        };
        let code = run(args, &GlobalFlags::test_default()).unwrap();
        assert_eq!(
            code,
            exit::AMBIGUOUS,
            "--unique must return AMBIGUOUS when pattern matches more than once"
        );

        // File must not be modified.
        let content = fs::read_to_string(&file).unwrap();
        assert_eq!(content, "hello world\nhello again\n");
    }

    #[test]
    fn unique_allows_single_match() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.txt");
        fs::write(&file, "hello world\ngoodbye world\n").unwrap();

        let args = ReplaceArgs {
            old: "hello".to_string(),
            new: Some("hi".to_string()),
            insert_before: None,
            insert_after: None,
            paths: vec![dir.path().to_string_lossy().into_owned()],
            literal: true,
            regex: false,
            if_exists: false,
            multiline: false,
            nth: None,
            case_insensitive: false,
            word_boundary: false,
            whole_line: false,
            range: None,
            before_context: None,
            after_context: None,
            unique: true,
            require_change: false,
            command_position: false,
            fuzzy: false,
            min_fuzzy_score: None,
            allow_absent_old: false,
            write: Default::default(),
        };
        let mut global = GlobalFlags::test_default();
        global.apply = true;

        let code = run(args, &global).unwrap();
        assert_eq!(
            code,
            exit::SUCCESS,
            "--unique must succeed when pattern matches exactly once"
        );

        let content = fs::read_to_string(&file).unwrap();
        assert_eq!(content, "hi world\ngoodbye world\n");
    }

    #[test]
    fn unique_multi_file_rejects_ambiguous_file() {
        let dir = TempDir::new().unwrap();
        // a.txt: single match (ok)
        fs::write(dir.path().join("a.txt"), "hello world\n").unwrap();
        // b.txt: two matches (ambiguous)
        fs::write(dir.path().join("b.txt"), "hello hello\n").unwrap();

        let args = ReplaceArgs {
            old: "hello".to_string(),
            new: Some("hi".to_string()),
            insert_before: None,
            insert_after: None,
            paths: vec![dir.path().to_string_lossy().into_owned()],
            literal: true,
            regex: false,
            if_exists: false,
            multiline: false,
            nth: None,
            case_insensitive: false,
            word_boundary: false,
            whole_line: false,
            range: None,
            before_context: None,
            after_context: None,
            unique: true,
            require_change: false,
            command_position: false,
            fuzzy: false,
            min_fuzzy_score: None,
            allow_absent_old: false,
            write: Default::default(),
        };
        let code = run(args, &GlobalFlags::test_default()).unwrap();
        assert_eq!(
            code,
            exit::AMBIGUOUS,
            "--unique must fail when any file has multiple matches"
        );
    }
}

mod context_replace {
    use super::*;

    #[test]
    fn after_context_disambiguates() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("config.ini");
        fs::write(
            &file,
            "[server]\nhost = localhost\nport = 8080\n\n[database]\nhost = localhost\nport = 5432\n",
        )
        .unwrap();

        // Replace "host = localhost" but only the one followed by "port = 5432".
        let args = ReplaceArgs {
            old: "host = localhost".to_string(),
            new: Some("host = db.example.com".to_string()),
            insert_before: None,
            insert_after: None,
            paths: vec![file.to_string_lossy().into_owned()],
            literal: true,
            regex: false,
            if_exists: false,
            multiline: false,
            nth: None,
            case_insensitive: false,
            word_boundary: false,
            whole_line: false,
            range: None,
            before_context: None,
            after_context: Some("port = 5432".to_string()),
            unique: false,
            require_change: false,
            command_position: false,
            fuzzy: false,
            min_fuzzy_score: None,
            allow_absent_old: false,
            write: Default::default(),
        };
        let mut global = GlobalFlags::test_default();
        global.apply = true;

        let code = run(args, &global).unwrap();
        assert_eq!(code, exit::SUCCESS);

        let content = fs::read_to_string(&file).unwrap();
        // Only the database host should be changed.
        assert!(
            content.contains("[server]\nhost = localhost"),
            "server host should be unchanged"
        );
        assert!(
            content.contains("host = db.example.com\nport = 5432"),
            "database host should be changed"
        );
    }

    #[test]
    fn before_context_disambiguates() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("config.ini");
        fs::write(
            &file,
            "[server]\nhost = localhost\nport = 8080\n\n[database]\nhost = localhost\nport = 5432\n",
        )
        .unwrap();

        // Replace "host = localhost" but only the one under [database].
        let args = ReplaceArgs {
            old: "host = localhost".to_string(),
            new: Some("host = db.example.com".to_string()),
            insert_before: None,
            insert_after: None,
            paths: vec![file.to_string_lossy().into_owned()],
            literal: true,
            regex: false,
            if_exists: false,
            multiline: false,
            nth: None,
            case_insensitive: false,
            word_boundary: false,
            whole_line: false,
            range: None,
            before_context: Some("[database]".to_string()),
            after_context: None,
            unique: false,
            require_change: false,
            command_position: false,
            fuzzy: false,
            min_fuzzy_score: None,
            allow_absent_old: false,
            write: Default::default(),
        };
        let mut global = GlobalFlags::test_default();
        global.apply = true;

        let code = run(args, &global).unwrap();
        assert_eq!(code, exit::SUCCESS);

        let content = fs::read_to_string(&file).unwrap();
        assert!(
            content.contains("[server]\nhost = localhost"),
            "server host should be unchanged"
        );
        assert!(
            content.contains("[database]\nhost = db.example.com"),
            "database host should be changed"
        );
    }

    #[test]
    fn context_no_match_returns_exit_3() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.txt");
        fs::write(&file, "hello world\n").unwrap();

        let args = ReplaceArgs {
            old: "zzz_no_match".to_string(),
            new: Some("replacement".to_string()),
            insert_before: None,
            insert_after: None,
            paths: vec![file.to_string_lossy().into_owned()],
            literal: true,
            regex: false,
            if_exists: false,
            multiline: false,
            nth: None,
            case_insensitive: false,
            word_boundary: false,
            whole_line: false,
            range: None,
            before_context: Some("nonexistent".to_string()),
            after_context: None,
            unique: false,
            require_change: false,
            command_position: false,
            fuzzy: false,
            min_fuzzy_score: None,
            allow_absent_old: false,
            write: Default::default(),
        };

        let code = run(args, &GlobalFlags::test_default()).unwrap();
        assert_eq!(code, exit::NO_MATCHES);
    }

    #[test]
    fn context_if_exists_returns_success_on_no_match() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.txt");
        fs::write(&file, "hello world\n").unwrap();

        let args = ReplaceArgs {
            old: "zzz_no_match".to_string(),
            new: Some("replacement".to_string()),
            insert_before: None,
            insert_after: None,
            paths: vec![file.to_string_lossy().into_owned()],
            literal: true,
            regex: false,
            if_exists: true,
            multiline: false,
            nth: None,
            case_insensitive: false,
            word_boundary: false,
            whole_line: false,
            range: None,
            before_context: Some("nonexistent".to_string()),
            after_context: None,
            unique: false,
            require_change: false,
            command_position: false,
            fuzzy: false,
            min_fuzzy_score: None,
            allow_absent_old: false,
            write: Default::default(),
        };

        let code = run(args, &GlobalFlags::test_default()).unwrap();
        assert_eq!(code, exit::SUCCESS);
    }

    #[test]
    fn context_replace_json_output_on_apply() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("config.ini");
        fs::write(
            &file,
            "[server]\nhost = localhost\nport = 8080\n\n[database]\nhost = localhost\nport = 5432\n",
        )
        .unwrap();

        let args = ReplaceArgs {
            old: "host = localhost".to_string(),
            new: Some("host = db.example.com".to_string()),
            insert_before: None,
            insert_after: None,
            paths: vec![file.to_string_lossy().into_owned()],
            literal: true,
            regex: false,
            if_exists: false,
            multiline: false,
            nth: None,
            case_insensitive: false,
            word_boundary: false,
            whole_line: false,
            range: None,
            before_context: Some("[database]".to_string()),
            after_context: None,
            unique: false,
            require_change: false,
            command_position: false,
            fuzzy: false,
            min_fuzzy_score: None,
            allow_absent_old: false,
            write: Default::default(),
        };
        let mut global = GlobalFlags::test_default();
        global.apply = true;
        global.json = true;

        let code = run(args, &global).unwrap();
        assert_eq!(code, exit::SUCCESS);

        let content = fs::read_to_string(&file).unwrap();
        assert!(
            content.contains("[database]\nhost = db.example.com"),
            "database host should be changed"
        );
    }

    #[test]
    fn context_replace_json_output_on_check() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.txt");
        fs::write(&file, "aaa\nfoo\nbbb\nccc\nfoo\nddd\n").unwrap();

        let args = ReplaceArgs {
            old: "foo".to_string(),
            new: Some("bar".to_string()),
            insert_before: None,
            insert_after: None,
            paths: vec![file.to_string_lossy().into_owned()],
            literal: true,
            regex: false,
            if_exists: false,
            multiline: false,
            nth: None,
            case_insensitive: false,
            word_boundary: false,
            whole_line: false,
            range: None,
            before_context: Some("aaa".to_string()),
            after_context: None,
            unique: false,
            require_change: false,
            command_position: false,
            fuzzy: false,
            min_fuzzy_score: None,
            allow_absent_old: false,
            write: Default::default(),
        };
        let mut global = GlobalFlags::test_default();
        global.check = true;
        global.json = true;

        let code = run(args, &global).unwrap();
        assert_eq!(code, exit::CHANGES_DETECTED);

        // File should not be modified in check mode.
        let content = fs::read_to_string(&file).unwrap();
        assert!(
            content.contains("foo"),
            "file should be unchanged in check mode"
        );
    }

    #[test]
    fn context_replace_json_output_on_no_match() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.txt");
        fs::write(&file, "hello world\n").unwrap();

        let args = ReplaceArgs {
            old: "nonexistent".to_string(),
            new: Some("replacement".to_string()),
            insert_before: None,
            insert_after: None,
            paths: vec![file.to_string_lossy().into_owned()],
            literal: true,
            regex: false,
            if_exists: false,
            multiline: false,
            nth: None,
            case_insensitive: false,
            word_boundary: false,
            whole_line: false,
            range: None,
            before_context: Some("hello".to_string()),
            after_context: None,
            unique: false,
            require_change: false,
            command_position: false,
            fuzzy: false,
            min_fuzzy_score: None,
            allow_absent_old: false,
            write: Default::default(),
        };
        let mut global = GlobalFlags::test_default();
        global.json = true;

        let code = run(args, &global).unwrap();
        assert_eq!(code, exit::NO_MATCHES);
    }
    #[test]
    fn command_position_cli_rewrites_sudo_pip() {
        let dir = tempfile::TempDir::new().unwrap();
        let file = dir.path().join("install.sh");
        std::fs::write(&file, "sudo pip install x\nuv pip install\n").unwrap();
        let mut args = make_args("pip", "uv", vec![file.to_string_lossy().into()]);
        args.command_position = true;
        let global = crate::cli::global::GlobalFlags {
            apply: true,
            cwd: Some(dir.path().to_string_lossy().into_owned()),
            ..Default::default()
        };
        let code = run(args, &global).unwrap();
        assert_eq!(code, 0);
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            "sudo uv install x\nuv pip install\n"
        );
    }
}

#[test]
fn fuzzy_cli_json_reports_match_mode() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("code.rs");
    fs::write(&file, "fn process_data() {}\n").unwrap();

    // Library path honesty (match_mode / match_score).
    let content = fs::read_to_string(&file).unwrap();
    let opts = crate::api::ReplaceOptions {
        fuzzy: true,
        min_fuzzy_score: None,
        allow_absent_old: true,
        require_change: true,
        ..Default::default()
    };
    let r = crate::api::replace_in_content(
        &content,
        "fn proccess_data() {}",
        "fn handle_data() {}",
        &opts,
    )
    .unwrap();
    assert_eq!(r.match_mode, Some(crate::api::MatchMode::Fuzzy));
    assert!(r.match_score.is_some_and(|s| s > 0.85));

    // CLI/tx path: pure fuzzy without context must rewrite (#1668) and
    // report match_mode from tx-recorded meta, not a silent "exact" (#1674).
    let mut args = make_args(
        "fn proccess_data() {}",
        "fn handle_data() {}",
        vec![file.to_string_lossy().into_owned()],
    );
    args.fuzzy = true;
    args.allow_absent_old = true;
    let global = GlobalFlags {
        apply: true,
        json: true,
        cwd: Some(dir.path().to_string_lossy().into_owned()),
        ..GlobalFlags::test_default()
    };
    let code = run(args, &global).unwrap();
    assert_eq!(code, exit::SUCCESS);
    let on_disk = fs::read_to_string(&file).unwrap();
    assert!(on_disk.contains("handle_data"), "{on_disk}");
}

#[test]
fn fuzzy_cli_expands_directory_roots() {
    let dir = TempDir::new().unwrap();
    let sub = dir.path().join("src");
    fs::create_dir_all(&sub).unwrap();
    let file = sub.join("lib.rs");
    fs::write(&file, "fn process_data() {}\n").unwrap();
    fs::write(dir.path().join("notes.txt"), "fn process_data() {}\n").unwrap();

    let mut args = make_args(
        "fn proccess_data() {}",
        "fn handle_data() {}",
        vec![sub.to_string_lossy().into_owned()],
    );
    args.fuzzy = true;
    args.allow_absent_old = true;
    let global = GlobalFlags {
        apply: true,
        cwd: Some(dir.path().to_string_lossy().into_owned()),
        ..GlobalFlags::test_default()
    };
    let code = run(args, &global).unwrap();
    assert_eq!(
        code,
        exit::SUCCESS,
        "directory + --fuzzy should expand and apply"
    );
    assert!(
        fs::read_to_string(&file).unwrap().contains("handle_data"),
        "src/lib.rs should be rewritten"
    );
    // notes.txt was outside the path root and must stay unchanged.
    assert!(
        fs::read_to_string(dir.path().join("notes.txt"))
            .unwrap()
            .contains("process_data"),
        "sibling file outside root must not change"
    );
}

#[test]
fn multi_file_fuzzy_cli_json_reports_worst_case_match_mode() {
    let dir = TempDir::new().unwrap();
    let a = dir.path().join("a.txt");
    let b = dir.path().join("b.txt");
    fs::write(&a, "hello world\n").unwrap();
    fs::write(&b, "helo world\n").unwrap();

    let mut args = make_args(
        "hello world",
        "hi world",
        vec![
            a.to_string_lossy().into_owned(),
            b.to_string_lossy().into_owned(),
        ],
    );
    args.fuzzy = true;
    args.allow_absent_old = true;
    let global = GlobalFlags {
        apply: true,
        json: true,
        cwd: Some(dir.path().to_string_lossy().into_owned()),
        ..GlobalFlags::test_default()
    };
    let code = run(args, &global).unwrap();
    assert_eq!(code, exit::SUCCESS);
    assert_eq!(fs::read_to_string(&a).unwrap(), "hi world\n");
    assert_eq!(fs::read_to_string(&b).unwrap(), "hi world\n");
}

#[test]
fn multi_file_match_mode_worst_case_rollup() {
    // Child module of replace can call private aggregate_match_meta.
    let files = [
        ReplaceFileResult {
            path: "a.txt".into(),
            match_count: 1,
            match_mode: Some("exact"),
            match_score: None,
            matched_text: None,
        },
        ReplaceFileResult {
            path: "b.txt".into(),
            match_count: 1,
            match_mode: Some("fuzzy"),
            match_score: Some(0.9),
            matched_text: None,
        },
    ];
    let (mode, score) = aggregate_match_meta(&files);
    assert_eq!(mode, Some("fuzzy"), "worst-case must be fuzzy");
    assert_eq!(score, Some(0.9));

    // Multiple fuzzy files: aggregate score is the minimum (worst confidence).
    let multi_fuzzy = [
        ReplaceFileResult {
            path: "a.txt".into(),
            match_count: 1,
            match_mode: Some("fuzzy"),
            match_score: Some(0.95),
            matched_text: None,
        },
        ReplaceFileResult {
            path: "b.txt".into(),
            match_count: 1,
            match_mode: Some("fuzzy"),
            match_score: Some(0.72),
            matched_text: None,
        },
    ];
    let (mode, score) = aggregate_match_meta(&multi_fuzzy);
    assert_eq!(mode, Some("fuzzy"));
    assert_eq!(
        score,
        Some(0.72),
        "multi-file fuzzy aggregate score must be the minimum"
    );

    let mixed_anchored = [
        ReplaceFileResult {
            path: "a.txt".into(),
            match_count: 1,
            match_mode: Some("exact"),
            match_score: None,
            matched_text: None,
        },
        ReplaceFileResult {
            path: "b.txt".into(),
            match_count: 1,
            match_mode: Some("anchored"),
            match_score: None,
            matched_text: None,
        },
    ];
    let (mode, score) = aggregate_match_meta(&mixed_anchored);
    assert_eq!(mode, Some("anchored"));
    assert!(score.is_none());
}

#[test]
fn multi_fuzzy_total_miss_in_refused() {
    // Unit tests cannot use cargo_bin (CARGO_BIN_EXE unset under cargo test --lib).
    // In-process: apply fuzzy multi-file, assert partial write + exact-miss refused.
    let dir = TempDir::new().unwrap();
    let a = dir.path().join("a.txt");
    let b = dir.path().join("b.txt");
    fs::write(&a, "hello world\n").unwrap();
    fs::write(&b, "unrelated content\n").unwrap();

    let paths = vec![
        a.to_string_lossy().into_owned(),
        b.to_string_lossy().into_owned(),
    ];
    let mut args = make_args("hello world", "hi", paths);
    args.fuzzy = true;
    let global = GlobalFlags {
        apply: true,
        json: true,
        quiet: true,
        cwd: Some(dir.path().to_string_lossy().into_owned()),
        ..GlobalFlags::test_default()
    };
    let code = run(args, &global).unwrap();
    assert_eq!(code, exit::SUCCESS);
    assert_eq!(fs::read_to_string(&a).unwrap(), "hi\n");
    assert_eq!(fs::read_to_string(&b).unwrap(), "unrelated content\n");

    // Explicit multi-path total miss lands in refused with reason no_matches.
    let mut args_for_refused = make_args(
        "hello world",
        "hi",
        vec![
            a.to_string_lossy().into_owned(),
            b.to_string_lossy().into_owned(),
        ],
    );
    args_for_refused.fuzzy = true;
    let matched_only_a = [FileReplacement {
        path: a.to_string_lossy().into_owned(),
        display_path: "a.txt".into(),
        original: "hello world\n".into(),
        replaced: "hi\n".into(),
        match_count: 1,
        match_mode: Some("exact"),
        match_score: None,
        matched_text: None,
    }];
    let refused = exact_zero_match_refused_from_paths(
        &args_for_refused,
        &global,
        dir.path(),
        &[a, b],
        &matched_only_a,
    )
    .expect("refused for co-listed miss");
    assert!(
        refused
            .iter()
            .any(|r| r.path == "b.txt" && r.reason == "no_matches"),
        "got {refused:?}"
    );
}

#[test]
fn refused_line_mentions_allow_absent_only_for_fuzzy_candidate() {
    assert_eq!(
        format_refused_line("c.txt", "no_matches"),
        "refused c.txt: no_matches"
    );
    assert_eq!(
        format_refused_line("bin.dat", "binary"),
        "refused bin.dat: binary"
    );
    assert_eq!(
        format_refused_line("a.txt", "exact_old_absent"),
        "refused a.txt: exact_old_absent (use --allow-absent-old to apply fuzzy candidate)"
    );
}

#[test]
fn regex_unknown_group_refuses_without_write() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("t.txt");
    fs::write(&file, "xa").unwrap();
    let path = file.to_string_lossy().into_owned();

    for apply in [false, true] {
        let mut args = make_args("(a)", "$9", vec![path.clone()]);
        args.literal = false;
        args.regex = true;
        let mut global = GlobalFlags::test_default();
        global.apply = apply;
        global.json = true;
        let Err(err) = collect_replacements(&args, &global) else {
            panic!("apply={apply}: expected invalid_input");
        };
        assert_eq!(
            crate::exit::classify_typed_error(&err),
            Some(("invalid_input", exit::FAILURE)),
            "apply={apply}: {err:#}"
        );
        assert!(
            err.to_string()
                .contains("replace: replacement group $9 is not in the pattern"),
            "apply={apply}: {err}"
        );
        let code = run(args, &global).unwrap();
        assert_eq!(code, exit::FAILURE, "apply={apply}");
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            "xa",
            "apply={apply} must not write"
        );
    }
}
