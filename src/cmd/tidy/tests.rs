//! Unit tests for tidy check/fix.

use super::check::{check_file, collect_issues, collect_issues_with_list, render_issues};
use super::fix::eol_mode_to_str;
use super::*;
use crate::cli::global::GlobalFlags;
use crate::exit;
use tempfile::TempDir;

#[test]
fn check_issue_path_stays_the_typed_name() {
    let tmp = TempDir::new().unwrap();
    std::fs::write(tmp.path().join("note.txt"), b"alpha \r\nbeta").unwrap();
    let global = GlobalFlags {
        cwd: Some(tmp.path().to_string_lossy().into_owned()),
        ..GlobalFlags::default()
    };
    let issues = collect_issues(&["note.txt".to_string()], &global).unwrap();
    assert!(
        issues.iter().any(|issue| issue.path == "note.txt"),
        "{issues:?}"
    );
    assert!(
        issues.iter().all(|issue| !issue.path.contains(':')),
        "{issues:?}"
    );
}

#[test]
fn detects_missing_final_newline() {
    let tmp = TempDir::new().unwrap();
    let file = tmp.path().join("no_newline.txt");
    std::fs::write(&file, b"hello").unwrap();

    let issues = check_file(&file, true, None, true, crate::write::CharsetMode::Keep);
    assert!(
        issues.iter().any(|i| i.issue == "missing final newline"),
        "expected missing final newline issue, got: {issues:?}"
    );
}

#[test]
fn empty_file_no_missing_newline() {
    // Regression: empty files should not be flagged for "missing final newline"
    // since they have no content at all.
    let tmp = TempDir::new().unwrap();
    let file = tmp.path().join("empty.txt");
    std::fs::write(&file, b"").unwrap();

    let issues = check_file(&file, true, None, true, crate::write::CharsetMode::Keep);
    assert!(
        !issues.iter().any(|i| i.issue == "missing final newline"),
        "empty file should not be flagged for missing final newline: {issues:?}"
    );
}

#[test]
fn detects_mixed_line_endings() {
    let tmp = TempDir::new().unwrap();
    let file = tmp.path().join("mixed.txt");
    // First line uses CRLF, second uses bare LF.
    std::fs::write(&file, b"line1\r\nline2\nline3\n").unwrap();

    let issues = check_file(&file, true, None, true, crate::write::CharsetMode::Keep);
    assert!(
        issues.iter().any(|i| i.issue == "mixed line endings"),
        "expected mixed line endings issue, got: {issues:?}"
    );
}

#[test]
fn detects_trailing_whitespace() {
    let tmp = TempDir::new().unwrap();
    let file = tmp.path().join("trailing.txt");
    std::fs::write(&file, b"hello   \nworld\n").unwrap();

    let issues = check_file(&file, true, None, true, crate::write::CharsetMode::Keep);
    let trailing: Vec<_> = issues
        .iter()
        .filter(|i| i.issue == "trailing whitespace")
        .collect();
    assert_eq!(trailing.len(), 1, "expected 1 trailing whitespace issue");
    assert_eq!(trailing[0].line, Some(1));
}

#[test]
fn detects_trailing_whitespace_on_cr_only_lines() {
    let tmp = TempDir::new().unwrap();
    let file = tmp.path().join("cr.txt");
    std::fs::write(&file, b"foo   \rbar\r").unwrap();

    let issues = check_file(&file, true, None, true, crate::write::CharsetMode::Keep);
    let trailing: Vec<_> = issues
        .iter()
        .filter(|i| i.issue == "trailing whitespace")
        .collect();
    assert_eq!(
        trailing.len(),
        1,
        "CR-only trailing spaces must be reported, got {issues:?}"
    );
    assert_eq!(trailing[0].line, Some(1));
    assert!(
        !issues.iter().any(|i| i.issue == "missing final newline"),
        "trailing CR is the file EOL, not a missing newline: {issues:?}"
    );
}

#[test]
fn clean_file_produces_no_issues_and_exit_zero() {
    let tmp = TempDir::new().unwrap();
    let file = tmp.path().join("clean.txt");
    std::fs::write(&file, b"hello\nworld\n").unwrap();

    let issues = check_file(&file, true, None, true, crate::write::CharsetMode::Keep);
    assert!(issues.is_empty(), "expected no issues for clean file");

    let global = GlobalFlags::test_with_cwd(tmp.path());
    let args = TidyArgs {
        action: TidyAction::Check {
            paths: vec![".".to_string()],
        },
        write: Default::default(),
    };
    let code = run(args, &global).unwrap();
    assert_eq!(code, exit::SUCCESS);
}

#[test]
fn multiple_issues_in_one_file() {
    let tmp = TempDir::new().unwrap();
    let file = tmp.path().join("multi.txt");
    // Missing final newline + trailing whitespace on line 1 + mixed endings.
    std::fs::write(&file, b"hello \r\nworld\nfoo").unwrap();

    let issues = check_file(&file, true, None, true, crate::write::CharsetMode::Keep);
    let issue_types: Vec<&str> = issues.iter().map(|i| i.issue).collect();
    assert!(
        issue_types.contains(&"missing final newline"),
        "missing final newline not found in {issue_types:?}"
    );
    assert!(
        issue_types.contains(&"mixed line endings"),
        "mixed line endings not found in {issue_types:?}"
    );
    assert!(
        issue_types.contains(&"trailing whitespace"),
        "trailing whitespace not found in {issue_types:?}"
    );
}

#[test]
fn binary_files_are_skipped() {
    let tmp = TempDir::new().unwrap();
    let file = tmp.path().join("binary.bin");
    // Binary content with NUL bytes, missing final newline, trailing ws.
    let mut data = b"hello \nworld".to_vec();
    data.insert(3, 0x00);
    std::fs::write(&file, &data).unwrap();

    let issues = check_file(&file, true, None, true, crate::write::CharsetMode::Keep);
    assert!(
        issues.is_empty(),
        "expected no issues for binary file, got: {issues:?}"
    );
}

#[test]
fn large_binary_files_are_skipped_via_header_probe() {
    let tmp = TempDir::new().unwrap();
    let file = tmp.path().join("large.bin");
    let mut data = vec![b'a'; 10_000];
    data[4096] = 0;
    std::fs::write(&file, &data).unwrap();

    let issues = check_file(&file, true, None, true, crate::write::CharsetMode::Keep);
    assert!(
        issues.is_empty(),
        "expected no issues for large binary file, got: {issues:?}"
    );
}

#[test]
fn glob_filtering_works() {
    let tmp = TempDir::new().unwrap();
    // Create two files: one .rs and one .txt. The .txt has an issue.
    let rs_file = tmp.path().join("clean.rs");
    std::fs::write(&rs_file, b"fn main() {}\n").unwrap();

    let txt_file = tmp.path().join("dirty.txt");
    std::fs::write(&txt_file, b"no newline").unwrap();

    // Filter to only *.rs — should find no issues.
    let mut global = GlobalFlags::test_with_cwd(tmp.path());
    global.glob = vec!["*.rs".to_string()];

    let issues = collect_issues(&[".".to_string()], &global).unwrap();
    assert!(
        issues.is_empty(),
        "expected no issues when filtering to *.rs, got: {issues:?}"
    );

    // Filter to only *.txt — should find the missing newline.
    global.glob = vec!["*.txt".to_string()];
    let issues = collect_issues(&[".".to_string()], &global).unwrap();
    assert!(
        !issues.is_empty(),
        "expected issues when filtering to *.txt"
    );
    assert!(issues.iter().any(|i| i.issue == "missing final newline"));
}

#[test]
fn check_returns_changes_detected_for_dirty_file() {
    let tmp = TempDir::new().unwrap();
    let file = tmp.path().join("no_newline.txt");
    std::fs::write(&file, b"hello").unwrap();

    let global = GlobalFlags::test_with_cwd(tmp.path());
    let args = TidyArgs {
        action: TidyAction::Check {
            paths: vec![".".to_string()],
        },
        write: Default::default(),
    };
    let code = run(args, &global).unwrap();
    assert_eq!(code, exit::CHANGES_DETECTED);
}

#[test]
fn fix_adds_missing_newline() {
    let tmp = TempDir::new().unwrap();
    let file = tmp.path().join("no_nl.txt");
    std::fs::write(&file, b"hello").unwrap();

    let mut global = GlobalFlags::test_with_cwd(tmp.path());
    global.ensure_final_newline = true;
    global.apply = true;

    let args = TidyArgs {
        action: TidyAction::Fix {
            paths: vec![".".to_string()],
            dedent: None,
            indent: None,
            lines: None,
        },
        write: Default::default(),
    };
    let code = run(args, &global).unwrap();
    assert_eq!(code, exit::SUCCESS);

    let content = std::fs::read(&file).unwrap();
    assert!(
        content.ends_with(b"\n"),
        "expected file to end with newline after fix"
    );
}

/// Bare `tidy fix --apply` must fix issues that bare `tidy check` reports
/// (final newline + trailing whitespace). fixrealloop feature gap.
#[test]
fn fix_defaults_match_check_parity() {
    let tmp = TempDir::new().unwrap();
    let file = tmp.path().join("messy.txt");
    // Trailing spaces and no final newline — both reported by tidy check.
    std::fs::write(&file, b"line  ").unwrap();

    let mut global = GlobalFlags::test_with_cwd(tmp.path());
    global.apply = true;
    // Deliberately leave ensure_final_newline / trim_trailing_whitespace false
    // so the check-parity defaults must kick in.

    let args = TidyArgs {
        action: TidyAction::Fix {
            paths: vec![".".to_string()],
            dedent: None,
            indent: None,
            lines: None,
        },
        write: Default::default(),
    };
    let code = run(args, &global).unwrap();
    assert_eq!(code, exit::SUCCESS);

    let content = std::fs::read_to_string(&file).unwrap();
    assert_eq!(
        content, "line\n",
        "bare tidy fix should trim trailing ws and add final newline"
    );
}

/// Bare `tidy fix --apply` must unmix files that `tidy check` flags.
#[test]
fn fix_defaults_unmix_mixed_eol() {
    let tmp = TempDir::new().unwrap();
    let file = tmp.path().join("mixed.txt");
    std::fs::write(
        &file,
        b"pub fn area() {}\nfn extra() {}\nfn other() {\r\n    let x = 1;\n}\n",
    )
    .unwrap();

    let mut global = GlobalFlags::test_with_cwd(tmp.path());
    global.apply = true;

    let args = TidyArgs {
        action: TidyAction::Fix {
            paths: vec![".".to_string()],
            dedent: None,
            indent: None,
            lines: None,
        },
        write: Default::default(),
    };
    let code = run(args, &global).unwrap();
    assert_eq!(code, exit::SUCCESS);

    let raw = std::fs::read(&file).unwrap();
    let has_crlf = raw.windows(2).any(|w| w == b"\r\n");
    let has_bare_lf = raw
        .iter()
        .enumerate()
        .any(|(i, &b)| b == b'\n' && (i == 0 || raw[i - 1] != b'\r'));
    assert!(
        !(has_crlf && has_bare_lf),
        "bare tidy fix must unmix: {raw:?}"
    );
    assert!(
        !has_crlf,
        "LF-majority mixed file should become LF after unmix: {raw:?}"
    );

    let check = TidyArgs {
        action: TidyAction::Check {
            paths: vec![".".to_string()],
        },
        write: Default::default(),
    };
    let check_code = run(check, &global).unwrap();
    assert_eq!(check_code, exit::SUCCESS, "tidy check after default fix");
}

/// Mixed CRLF/LF that already ends with a newline must not gain a blank line.
#[test]
fn fix_unmix_keeps_line_count_when_final_newline_style_differs() {
    let tmp = TempDir::new().unwrap();
    let file = tmp.path().join("mixed.txt");
    std::fs::write(&file, b"a\r\nb\n").unwrap();

    let mut global = GlobalFlags::test_with_cwd(tmp.path());
    global.apply = true;

    let args = TidyArgs {
        action: TidyAction::Fix {
            paths: vec!["mixed.txt".to_string()],
            dedent: None,
            indent: None,
            lines: None,
        },
        write: Default::default(),
    };
    let code = run(args, &global).unwrap();
    assert_eq!(code, exit::SUCCESS);

    let raw = std::fs::read(&file).unwrap();
    assert_eq!(
        raw, b"a\r\nb\r\n",
        "unmix must not insert a blank line: {raw:?}"
    );
}

/// LF-majority file ending in CR must gain a final newline and unmix to LF.
#[test]
fn fix_unmix_completes_trailing_cr_on_lf_file() {
    let tmp = TempDir::new().unwrap();
    let file = tmp.path().join("mixed.txt");
    std::fs::write(&file, b"a\nb\nc\r").unwrap();

    let mut global = GlobalFlags::test_with_cwd(tmp.path());
    global.apply = true;

    let args = TidyArgs {
        action: TidyAction::Fix {
            paths: vec!["mixed.txt".to_string()],
            dedent: None,
            indent: None,
            lines: None,
        },
        write: Default::default(),
    };
    let code = run(args, &global).unwrap();
    assert_eq!(code, exit::SUCCESS);
    assert_eq!(std::fs::read(&file).unwrap(), b"a\nb\nc\n");

    global.apply = false;
    let check = TidyArgs {
        action: TidyAction::Check {
            paths: vec!["mixed.txt".to_string()],
        },
        write: Default::default(),
    };
    let check_code = run(check, &global).unwrap();
    assert_eq!(
        check_code,
        exit::SUCCESS,
        "tidy check after completing trailing CR"
    );
}

/// CR-majority text that already ends in LF must not gain a blank line.
#[test]
fn fix_does_not_append_cr_after_trailing_lf() {
    let tmp = TempDir::new().unwrap();
    let file = tmp.path().join("cr.txt");
    let original = b"a\rb\rc\n";
    std::fs::write(&file, original).unwrap();

    let mut global = GlobalFlags::test_with_cwd(tmp.path());
    global.apply = true;
    let args = TidyArgs {
        action: TidyAction::Fix {
            paths: vec!["cr.txt".to_string()],
            dedent: None,
            indent: None,
            lines: None,
        },
        write: Default::default(),
    };
    let code = run(args, &global).unwrap();
    assert_eq!(code, exit::SUCCESS);
    assert_eq!(std::fs::read(&file).unwrap(), original);
}

/// Uniform CRLF stays CRLF under default tidy fix (keep, not convert).
#[test]
fn fix_defaults_keep_uniform_crlf() {
    let tmp = TempDir::new().unwrap();
    let file = tmp.path().join("win.txt");
    std::fs::write(&file, b"line1\r\nline2\r\n").unwrap();

    let mut global = GlobalFlags::test_with_cwd(tmp.path());
    global.apply = true;

    let args = TidyArgs {
        action: TidyAction::Fix {
            paths: vec![".".to_string()],
            dedent: None,
            indent: None,
            lines: None,
        },
        write: Default::default(),
    };
    let code = run(args, &global).unwrap();
    assert_eq!(code, exit::SUCCESS);

    let raw = std::fs::read(&file).unwrap();
    assert_eq!(raw, b"line1\r\nline2\r\n");
}

/// Explicit `--normalize-eol keep` opts out of unmix.
#[test]
fn fix_explicit_keep_does_not_unmix() {
    let tmp = TempDir::new().unwrap();
    let file = tmp.path().join("mixed.txt");
    let original = b"a\nb\r\n";
    std::fs::write(&file, original).unwrap();

    let mut global = GlobalFlags::test_with_cwd(tmp.path());
    global.apply = true;
    global.normalize_eol = Some(crate::cli::global::EolMode::Keep);

    let args = TidyArgs {
        action: TidyAction::Fix {
            paths: vec![".".to_string()],
            dedent: None,
            indent: None,
            lines: None,
        },
        write: Default::default(),
    };
    let code = run(args, &global).unwrap();
    assert_eq!(code, exit::SUCCESS);
    assert_eq!(std::fs::read(&file).unwrap(), original);
}

/// Explicit `--normalize-eol keep` must not fail tidy check on mixed EOL.
#[test]
fn check_explicit_keep_skips_mixed_eol() {
    let tmp = TempDir::new().unwrap();
    let file = tmp.path().join("mixed.txt");
    std::fs::write(&file, b"a\nb\r\n").unwrap();

    let mut global = GlobalFlags::test_with_cwd(tmp.path());
    global.normalize_eol = Some(crate::cli::global::EolMode::Keep);

    let args = TidyArgs {
        action: TidyAction::Check {
            paths: vec![".".to_string()],
        },
        write: Default::default(),
    };
    let code = run(args, &global).unwrap();
    assert_eq!(code, exit::SUCCESS);
}

/// Explicit single-policy flag must not auto-enable the other defaults.
#[test]
fn fix_explicit_trim_only_does_not_force_final_newline() {
    let tmp = TempDir::new().unwrap();
    let file = tmp.path().join("trim_only.txt");
    std::fs::write(&file, b"line  ").unwrap();

    let mut global = GlobalFlags::test_with_cwd(tmp.path());
    global.apply = true;
    global.trim_trailing_whitespace = true;
    // ensure_final_newline left false; because an explicit policy flag is set,
    // check-parity defaults must not force final newline.

    let args = TidyArgs {
        action: TidyAction::Fix {
            paths: vec![".".to_string()],
            dedent: None,
            indent: None,
            lines: None,
        },
        write: Default::default(),
    };
    let code = run(args, &global).unwrap();
    assert_eq!(code, exit::SUCCESS);

    let content = std::fs::read_to_string(&file).unwrap();
    assert_eq!(
        content, "line",
        "explicit --trim-trailing-whitespace only should not force final newline"
    );
}

#[test]
fn fix_normalizes_eol() {
    let tmp = TempDir::new().unwrap();
    let file = tmp.path().join("crlf.txt");
    std::fs::write(&file, b"line1\r\nline2\r\n").unwrap();

    let mut global = GlobalFlags::test_with_cwd(tmp.path());
    global.normalize_eol = Some(crate::cli::global::EolMode::Lf);
    global.apply = true;

    let args = TidyArgs {
        action: TidyAction::Fix {
            paths: vec![".".to_string()],
            dedent: None,
            indent: None,
            lines: None,
        },
        write: Default::default(),
    };
    let code = run(args, &global).unwrap();
    assert_eq!(code, exit::SUCCESS);

    let content = std::fs::read(&file).unwrap();
    assert!(
        !content.windows(2).any(|w| w == b"\r\n"),
        "expected no CRLF sequences after fix"
    );
}

#[test]
fn fix_trims_trailing_whitespace() {
    let tmp = TempDir::new().unwrap();
    let file = tmp.path().join("trailing.txt");
    std::fs::write(&file, b"hello   \nworld\t\n").unwrap();

    let mut global = GlobalFlags::test_with_cwd(tmp.path());
    global.trim_trailing_whitespace = true;
    global.apply = true;

    let args = TidyArgs {
        action: TidyAction::Fix {
            paths: vec![".".to_string()],
            dedent: None,
            indent: None,
            lines: None,
        },
        write: Default::default(),
    };
    let code = run(args, &global).unwrap();
    assert_eq!(code, exit::SUCCESS);

    let content = std::fs::read_to_string(&file).unwrap();
    assert_eq!(content, "hello\nworld\n");
}

#[test]
fn fix_dotdot_through_dir_symlink_updates_resolved_file() {
    let sandbox = TempDir::new().unwrap();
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
    if let Some(parent) = lexical.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(&lexical, b"keep decoy  \n").unwrap();
    let inside = proj.join("inside.txt");
    std::fs::write(&inside, b"keep inside  \n").unwrap();
    let mut global = GlobalFlags::test_with_cwd(&proj);
    global.trim_trailing_whitespace = true;
    global.apply = true;
    let args = TidyArgs {
        action: TidyAction::Fix {
            paths: vec![rel.to_string_lossy().replace('\\', "/")],
            dedent: None,
            indent: None,
            lines: None,
        },
        write: Default::default(),
    };
    let code = run(args, &global).unwrap();
    assert_eq!(code, exit::SUCCESS);
    assert_eq!(std::fs::read_to_string(&inside).unwrap(), "keep inside\n");
    assert_eq!(std::fs::read_to_string(&lexical).unwrap(), "keep decoy  \n");
}

#[test]
fn fix_is_idempotent_on_clean_file() {
    let tmp = TempDir::new().unwrap();
    let file = tmp.path().join("clean.txt");
    std::fs::write(&file, b"hello\nworld\n").unwrap();

    let mut global = GlobalFlags::test_with_cwd(tmp.path());
    global.ensure_final_newline = true;
    global.trim_trailing_whitespace = true;
    global.normalize_eol = Some(crate::cli::global::EolMode::Lf);
    global.apply = true;

    let args = TidyArgs {
        action: TidyAction::Fix {
            paths: vec![".".to_string()],
            dedent: None,
            indent: None,
            lines: None,
        },
        write: Default::default(),
    };
    let code = run(args, &global).unwrap();
    assert_eq!(code, exit::SUCCESS);

    let content = std::fs::read_to_string(&file).unwrap();
    assert_eq!(content, "hello\nworld\n");
}

#[test]
fn fix_dry_run_returns_changes_detected_when_dirty() {
    let tmp = TempDir::new().unwrap();
    let file = tmp.path().join("no_nl.txt");
    std::fs::write(&file, b"hello").unwrap();

    let mut global = GlobalFlags::test_with_cwd(tmp.path());
    global.ensure_final_newline = true;
    // No --apply: default dry-run mode.

    let args = TidyArgs {
        action: TidyAction::Fix {
            paths: vec![".".to_string()],
            dedent: None,
            indent: None,
            lines: None,
        },
        write: Default::default(),
    };
    let code = run(args, &global).unwrap();
    assert_eq!(code, exit::CHANGES_DETECTED);

    // File must not be modified in dry-run mode.
    let content = std::fs::read(&file).unwrap();
    assert_eq!(content, b"hello");
}

#[test]
fn fix_dry_run_returns_success_when_clean() {
    let tmp = TempDir::new().unwrap();
    let file = tmp.path().join("clean.txt");
    std::fs::write(&file, b"hello\n").unwrap();

    let mut global = GlobalFlags::test_with_cwd(tmp.path());
    global.ensure_final_newline = true;
    // No --apply: default dry-run mode.

    let args = TidyArgs {
        action: TidyAction::Fix {
            paths: vec![".".to_string()],
            dedent: None,
            indent: None,
            lines: None,
        },
        write: Default::default(),
    };
    let code = run(args, &global).unwrap();
    assert_eq!(code, exit::SUCCESS);
}

#[test]
fn fix_apply_creates_backup_session() {
    let tmp = TempDir::new().unwrap();
    let file = tmp.path().join("no_nl.txt");
    std::fs::write(&file, b"hello").unwrap();

    let mut global = GlobalFlags::test_with_cwd(tmp.path());
    global.ensure_final_newline = true;
    global.apply = true;

    let args = TidyArgs {
        action: TidyAction::Fix {
            paths: vec![".".to_string()],
            dedent: None,
            indent: None,
            lines: None,
        },
        write: Default::default(),
    };
    let code = run(args, &global).unwrap();
    assert_eq!(code, exit::SUCCESS);

    let backup_dir = tmp.path().join(".patchloom").join("backups");
    assert!(
        backup_dir.exists(),
        "backup directory should exist after tidy fix --apply"
    );
    let sessions: Vec<_> = std::fs::read_dir(&backup_dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .collect();
    assert!(
        !sessions.is_empty(),
        "at least one backup session should be created"
    );
}

#[test]
fn eol_mode_conversion_round_trips() {
    use crate::cli::global::EolMode;
    assert_eq!(eol_mode_to_str(EolMode::Lf), "lf");
    assert_eq!(eol_mode_to_str(EolMode::Crlf), "crlf");
    assert_eq!(eol_mode_to_str(EolMode::Cr), "cr");
    assert_eq!(eol_mode_to_str(EolMode::Keep), "keep");
}

/// Regression: structured emit must not discard serialize errors (`let _ =`).
/// `render_issues` returns `Result` and uses `emit_json`/`emit_json_items` with
/// `?` so agent `--json`/`--jsonl` paths stay fail-closed (#1651 class).
#[test]
fn check_render_issues_json_ok() {
    let issues = vec![TidyIssue {
        path: "f.txt".into(),
        line: Some(1),
        issue: "trailing whitespace",
    }];
    let global = GlobalFlags {
        json: true,
        ..GlobalFlags::default()
    };
    render_issues(&issues, &global, None, None).expect("json emit must succeed for TidyIssue");
}

#[test]
fn check_render_issues_jsonl_ok() {
    let issues = vec![TidyIssue {
        path: "f.txt".into(),
        line: None,
        issue: "missing final newline",
    }];
    let global = GlobalFlags {
        jsonl: true,
        ..GlobalFlags::default()
    };
    render_issues(&issues, &global, None, None).expect("jsonl emit must succeed for TidyIssue");
}

/// Regression: `tidy check --quiet --json` must still emit JSON output.
/// The old code gated render_issues entirely on `!global.quiet`, which
/// suppressed JSON/JSONL output. Only human-readable text should be
/// suppressed by --quiet.
#[test]
fn check_quiet_still_emits_json() {
    let tmp = TempDir::new().unwrap();
    let file = tmp.path().join("no_nl.txt");
    std::fs::write(&file, b"hello").unwrap();

    let mut global = GlobalFlags::test_with_cwd(tmp.path());
    global.quiet = true;
    global.json = true;

    // Collect issues directly (render_issues is called by run()).
    let issues = collect_issues(&[".".to_string()], &global).unwrap();
    assert!(!issues.is_empty(), "should detect issues even when quiet");

    // Verify that run() returns CHANGES_DETECTED (not SUCCESS) with --quiet.
    let args = TidyArgs {
        action: TidyAction::Check {
            paths: vec![".".to_string()],
        },
        write: Default::default(),
    };
    let code = run(args, &global).unwrap();
    assert_eq!(
        code,
        exit::CHANGES_DETECTED,
        "exit code must reflect issues even with --quiet"
    );
}

/// #1176: collapse_blanks flag must be forwarded from global flags
/// into TidyFix operations so the tx engine can apply it.
#[test]
fn collapse_blanks_flag_forwarded_to_tidy_fix() {
    let tmp = TempDir::new().unwrap();
    let file = tmp.path().join("blank.txt");
    // File with consecutive blank lines.
    std::fs::write(&file, "a\n\n\n\nb\n").unwrap();

    let mut global = GlobalFlags::test_with_cwd(tmp.path());
    global.apply = true;
    global.collapse_blanks = true;

    let args = TidyArgs {
        action: TidyAction::Fix {
            paths: vec![".".to_string()],
            dedent: None,
            indent: None,
            lines: None,
        },
        write: Default::default(),
    };
    let code = run(args, &global).unwrap();
    assert_eq!(code, exit::SUCCESS);

    let content = std::fs::read_to_string(&file).unwrap();
    // Consecutive blank lines should be collapsed to at most one.
    assert_eq!(content, "a\n\nb\n");
}

/// Regression: `tidy check --normalize-eol lf` must detect files with
/// consistent CRLF line endings (not just mixed endings). Without this,
/// agents think CRLF files are clean when a LF target is specified.
#[test]
fn check_detects_crlf_when_eol_target_is_lf() {
    let tmp = TempDir::new().unwrap();
    let file = tmp.path().join("crlf.txt");
    std::fs::write(&file, b"line1\r\nline2\r\n").unwrap();

    // Without --normalize-eol: no EOL issue (consistent CRLF is fine).
    let issues = check_file(&file, true, None, true, crate::write::CharsetMode::Keep);
    assert!(
        !issues.iter().any(|i| i.issue.contains("normalization")),
        "no normalization issue without eol target: {issues:?}"
    );

    // With --normalize-eol lf: should detect CRLF as needing normalization.
    let issues = check_file(
        &file,
        true,
        Some(crate::write::EolMode::Lf),
        true,
        crate::write::CharsetMode::Keep,
    );
    assert!(
        issues
            .iter()
            .any(|i| i.issue.contains("normalization to LF")),
        "expected LF normalization issue, got: {issues:?}"
    );

    // End-to-end via run(): should return CHANGES_DETECTED.
    let mut global = GlobalFlags::test_with_cwd(tmp.path());
    global.normalize_eol = Some(crate::write::EolMode::Lf);
    let args = TidyArgs {
        action: TidyAction::Check {
            paths: vec![".".to_string()],
        },
        write: Default::default(),
    };
    let code = run(args, &global).unwrap();
    assert_eq!(
        code,
        exit::CHANGES_DETECTED,
        "tidy check --normalize-eol lf must return CHANGES_DETECTED for CRLF file"
    );
}

/// `tidy check --normalize-eol crlf` must detect files with bare LF.
#[test]
fn check_detects_lf_when_eol_target_is_crlf() {
    let tmp = TempDir::new().unwrap();
    let file = tmp.path().join("lf.txt");
    std::fs::write(&file, b"line1\nline2\n").unwrap();

    let issues = check_file(
        &file,
        true,
        Some(crate::write::EolMode::Crlf),
        true,
        crate::write::CharsetMode::Keep,
    );
    assert!(
        issues
            .iter()
            .any(|i| i.issue.contains("normalization to CRLF")),
        "expected CRLF normalization issue, got: {issues:?}"
    );
}

/// Files that already match the target EOL should not be flagged.
#[test]
fn check_no_eol_issue_when_already_matching() {
    let tmp = TempDir::new().unwrap();
    let file = tmp.path().join("lf.txt");
    std::fs::write(&file, b"line1\nline2\n").unwrap();

    let issues = check_file(
        &file,
        true,
        Some(crate::write::EolMode::Lf),
        true,
        crate::write::CharsetMode::Keep,
    );
    assert!(
        !issues.iter().any(|i| i.issue.contains("normalization")),
        "LF file with LF target should not be flagged: {issues:?}"
    );
}

/// Regression: `tidy check --respect-editorconfig` must detect EOL
/// mismatches defined in `.editorconfig`.  Without this fix,
/// `collect_issues()` only passed `global.normalize_eol` (which is
/// `None` without explicit `--normalize-eol`), so editorconfig's
/// `end_of_line` setting was silently ignored in check mode.
#[test]
fn check_respect_editorconfig_detects_eol_mismatch() {
    let tmp = TempDir::new().unwrap();

    // .editorconfig: *.txt must use CRLF
    std::fs::write(
        tmp.path().join(".editorconfig"),
        "root = true\n\n[*.txt]\nend_of_line = crlf\n",
    )
    .unwrap();

    // File has LF endings (mismatches editorconfig)
    let file = tmp.path().join("test.txt");
    std::fs::write(&file, b"line1\nline2\n").unwrap();

    let mut global = GlobalFlags::test_with_cwd(tmp.path());
    global.respect_editorconfig = true;

    let args = TidyArgs {
        action: TidyAction::Check {
            paths: vec![".".to_string()],
        },
        write: Default::default(),
    };
    let code = run(args, &global).unwrap();
    assert_eq!(
        code,
        exit::CHANGES_DETECTED,
        "tidy check --respect-editorconfig must detect LF when editorconfig says CRLF"
    );
}

/// Regression: `tidy check --respect-editorconfig` must suppress trailing
/// whitespace diagnostics for file types where `.editorconfig` declares
/// `trim_trailing_whitespace = false` (e.g. `[*.md]`).  Without this fix,
/// `check_file()` always flagged trailing whitespace regardless of the
/// editorconfig setting, causing false positives on Markdown files where
/// trailing spaces are intentional (e.g. hard line breaks).
#[test]
fn check_respect_editorconfig_suppresses_trailing_ws() {
    let tmp = TempDir::new().unwrap();

    // .editorconfig: *.md must NOT trim trailing whitespace
    std::fs::write(
        tmp.path().join(".editorconfig"),
        "root = true\n\n[*.md]\ntrim_trailing_whitespace = false\n",
    )
    .unwrap();

    // Markdown file with intentional trailing whitespace (hard line break)
    let file = tmp.path().join("readme.md");
    std::fs::write(&file, "Hello  \nWorld\n").unwrap();

    let mut global = GlobalFlags::test_with_cwd(tmp.path());
    global.respect_editorconfig = true;

    let issues = collect_issues(&[".".to_string()], &global).unwrap();
    assert!(
        !issues.iter().any(|i| i.issue == "trailing whitespace"),
        "trailing whitespace should not be reported when editorconfig says \
         trim_trailing_whitespace = false, got: {issues:?}"
    );

    // End-to-end: should return SUCCESS (no issues)
    let args = TidyArgs {
        action: TidyAction::Check {
            paths: vec![".".to_string()],
        },
        write: Default::default(),
    };
    let code = run(args, &global).unwrap();
    assert_eq!(
        code,
        exit::SUCCESS,
        "tidy check --respect-editorconfig must not flag trailing ws \
         when editorconfig says trim_trailing_whitespace = false"
    );
}

/// `tidy check --respect-editorconfig` still flags trailing whitespace
/// when editorconfig explicitly sets `trim_trailing_whitespace = true`.
#[test]
fn check_respect_editorconfig_flags_trailing_ws_when_true() {
    let tmp = TempDir::new().unwrap();

    std::fs::write(
        tmp.path().join(".editorconfig"),
        "root = true\n\n[*.rs]\ntrim_trailing_whitespace = true\n",
    )
    .unwrap();

    let file = tmp.path().join("main.rs");
    std::fs::write(&file, "fn main()  \n").unwrap();

    let mut global = GlobalFlags::test_with_cwd(tmp.path());
    global.respect_editorconfig = true;

    let issues = collect_issues(&[".".to_string()], &global).unwrap();
    assert!(
        issues.iter().any(|i| i.issue == "trailing whitespace"),
        "trailing whitespace should still be flagged when editorconfig says \
         trim_trailing_whitespace = true, got: {issues:?}"
    );
}

/// `check_file` with `check_trailing_ws = false` suppresses trailing ws.
#[test]
fn check_file_skips_trailing_ws_when_disabled() {
    let tmp = TempDir::new().unwrap();
    let file = tmp.path().join("test.txt");
    std::fs::write(&file, "hello   \nworld\n").unwrap();

    // With check_trailing_ws = true: should find trailing whitespace
    let issues = check_file(&file, true, None, true, crate::write::CharsetMode::Keep);
    assert!(
        issues.iter().any(|i| i.issue == "trailing whitespace"),
        "should find trailing ws with check_trailing_ws=true"
    );

    // With check_trailing_ws = false: should NOT find trailing whitespace
    let issues = check_file(&file, true, None, false, crate::write::CharsetMode::Keep);
    assert!(
        !issues.iter().any(|i| i.issue == "trailing whitespace"),
        "should not find trailing ws with check_trailing_ws=false"
    );
}

#[test]
fn check_file_utf8_bom_missing() {
    let tmp = TempDir::new().unwrap();
    let file = tmp.path().join("x.txt");
    std::fs::write(&file, "hello\n").unwrap();
    let issues = check_file(&file, true, None, true, crate::write::CharsetMode::Utf8Bom);
    assert!(
        issues.iter().any(|i| i.issue == "missing UTF-8 BOM"),
        "charset=utf-8-bom must flag a file without U+FEFF: {issues:?}"
    );
}

#[test]
fn check_file_utf8_unexpected_bom() {
    let tmp = TempDir::new().unwrap();
    let file = tmp.path().join("x.txt");
    std::fs::write(&file, "\u{feff}hello\n").unwrap();
    let issues = check_file(&file, true, None, true, crate::write::CharsetMode::Utf8);
    assert!(
        issues.iter().any(|i| i.issue == "unexpected UTF-8 BOM"),
        "charset=utf-8 must flag a leading BOM: {issues:?}"
    );
}

#[test]
fn check_respect_editorconfig_utf8_bom() {
    let tmp = TempDir::new().unwrap();
    std::fs::write(
        tmp.path().join(".editorconfig"),
        "root = true\n\n[*]\ncharset = utf-8-bom\nend_of_line = lf\n",
    )
    .unwrap();
    std::fs::write(tmp.path().join("x.txt"), "hello\n").unwrap();

    let mut global = GlobalFlags::test_with_cwd(tmp.path());
    global.respect_editorconfig = true;
    let args = TidyArgs {
        action: TidyAction::Check {
            paths: vec![".".to_string()],
        },
        write: Default::default(),
    };
    let code = run(args, &global).unwrap();
    assert_eq!(
        code,
        exit::CHANGES_DETECTED,
        "tidy check --respect-editorconfig must detect missing utf-8-bom"
    );
}

#[test]
fn check_respect_editorconfig_utf16le_is_invalid_input() {
    let tmp = TempDir::new().unwrap();
    std::fs::write(
        tmp.path().join(".editorconfig"),
        "root = true\n\n[*]\ncharset = utf-16le\n",
    )
    .unwrap();
    std::fs::write(tmp.path().join("x.txt"), "hello\n").unwrap();

    let mut global = GlobalFlags::test_with_cwd(tmp.path());
    global.respect_editorconfig = true;
    let args = TidyArgs {
        action: TidyAction::Check {
            paths: vec![".".to_string()],
        },
        write: Default::default(),
    };
    let code = run(args, &global).unwrap();
    assert_eq!(
        code,
        exit::FAILURE,
        "unsupported charset must be invalid_input (exit 1), not a silent no-op"
    );
}

#[test]
fn check_respect_editorconfig_utf16le_walk_keeps_clean_bom_file() {
    let tmp = TempDir::new().unwrap();
    std::fs::write(
        tmp.path().join(".editorconfig"),
        "root = true\n\n[*.txt]\ncharset = utf-16le\n",
    )
    .unwrap();
    // Real UTF-16 LE "hi\n" (BOM + h i LF). Soft-load would skip as binary.
    std::fs::write(
        tmp.path().join("x.txt"),
        [0xff, 0xfe, 0x68, 0x00, 0x69, 0x00, 0x0a, 0x00],
    )
    .unwrap();

    let mut global = GlobalFlags::test_with_cwd(tmp.path());
    global.respect_editorconfig = true;
    let args = TidyArgs {
        action: TidyAction::Check {
            paths: vec![".".to_string()],
        },
        write: Default::default(),
    };
    let code = run(args, &global).unwrap();
    assert_eq!(
        code,
        exit::SUCCESS,
        "a clean UTF-16LE file with a matching BOM is text, not invalid_input"
    );
    assert_eq!(
        std::fs::read(tmp.path().join("x.txt")).unwrap(),
        [0xff, 0xfe, 0x68, 0x00, 0x69, 0x00, 0x0a, 0x00]
    );
}

#[test]
fn fix_empty_utf8_bom_adds_bom_and_final_newline() {
    let tmp = TempDir::new().unwrap();
    std::fs::write(
        tmp.path().join(".editorconfig"),
        "root = true\n\n[*]\ncharset = utf-8-bom\ninsert_final_newline = true\nend_of_line = lf\n",
    )
    .unwrap();
    std::fs::write(tmp.path().join("x.txt"), b"").unwrap();

    let mut global = GlobalFlags::test_with_cwd(tmp.path());
    global.respect_editorconfig = true;
    global.apply = true;
    let args = TidyArgs {
        action: TidyAction::Fix {
            paths: vec!["x.txt".to_string()],
            dedent: None,
            indent: None,
            lines: None,
        },
        write: Default::default(),
    };
    let code = run(args, &global).unwrap();
    assert_eq!(code, exit::SUCCESS, "one-pass tidy fix must succeed");
    let got = std::fs::read(tmp.path().join("x.txt")).unwrap();
    assert_eq!(
        got,
        [0xef, 0xbb, 0xbf, b'\n'],
        "empty + utf-8-bom + insert_final_newline must be BOM then LF, got {got:?}"
    );
}

#[test]
fn fix_existing_utf8_bom_indent_stays_leading() {
    let tmp = TempDir::new().unwrap();
    std::fs::write(
        tmp.path().join(".editorconfig"),
        "root = true\n\n[*]\ncharset = utf-8-bom\nend_of_line = lf\n",
    )
    .unwrap();
    std::fs::write(tmp.path().join("x.txt"), "\u{feff}hello\n").unwrap();

    let mut global = GlobalFlags::test_with_cwd(tmp.path());
    global.respect_editorconfig = true;
    global.apply = true;
    let args = TidyArgs {
        action: TidyAction::Fix {
            paths: vec!["x.txt".to_string()],
            dedent: None,
            indent: Some("4".into()),
            lines: None,
        },
        write: Default::default(),
    };
    let code = run(args, &global).unwrap();
    assert_eq!(code, exit::SUCCESS, "indent of a BOM file must succeed");
    let got = std::fs::read_to_string(tmp.path().join("x.txt")).unwrap();
    assert_eq!(got, "\u{feff}    hello\n");
}

/// Empty-scan remask must reuse the first collect walk (search remask lock).
#[test]
fn collect_issues_with_list_returns_first_walk() {
    let tmp = TempDir::new().unwrap();
    std::fs::write(tmp.path().join("clean.txt"), b"hello\nworld\n").unwrap();
    let global = GlobalFlags::test_with_cwd(tmp.path());
    let paths = vec![".".to_string()];
    let collected = collect_issues_with_list(&paths, &global, None).unwrap();
    assert!(
        collected.issues.is_empty(),
        "clean tree must produce no issues: {:?}",
        collected.issues
    );
    let cwd = global.resolve_cwd().unwrap();
    let walked = crate::files::collect_file_paths_opts_with_list(
        &paths,
        &global,
        true,
        Some(&cwd),
        None,
        None,
    )
    .unwrap();
    let mut scanned = collected.scanned;
    let mut walked = walked;
    scanned.sort();
    walked.sort();
    assert_eq!(scanned, walked);
    assert!(
        !scanned.is_empty(),
        "clean tree walk must include clean.txt"
    );
    assert!(
        crate::ops::file::empty_scan_masked_by_unreadable(&scanned, &cwd).is_none(),
        "readable clean collect must not remask"
    );
}

/// Remask after a clean collect of unreadable files uses the first walk.
#[test]
#[cfg(unix)]
fn empty_scan_remask_reuses_first_walk() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = TempDir::new().unwrap();
    let locked = tmp.path().join("locked.txt");
    std::fs::write(&locked, "trail  \n").unwrap();
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read_to_string(&locked).is_ok() {
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o644)).unwrap();
        return;
    }
    let global = GlobalFlags::test_with_cwd(tmp.path());
    let paths = vec![".".to_string()];
    let collected = collect_issues_with_list(&paths, &global, None).unwrap();
    let cwd = global.resolve_cwd().unwrap();
    let masked = crate::ops::file::empty_scan_masked_by_unreadable(&collected.scanned, &cwd);
    let _ = std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o644));
    assert!(
        collected.issues.is_empty(),
        "unreadable file is soft-skipped as no issues"
    );
    assert!(
        masked.is_some(),
        "first-walk remask must fail closed after a clean unreadable collect"
    );
}

fn utf16_bytes(text: &str, le: bool) -> Vec<u8> {
    let mut bytes = if le {
        vec![0xff, 0xfe]
    } else {
        vec![0xfe, 0xff]
    };
    for unit in text.encode_utf16() {
        let raw = if le {
            unit.to_le_bytes()
        } else {
            unit.to_be_bytes()
        };
        bytes.extend_from_slice(&raw);
    }
    bytes
}

/// `tidy fix x.txt` rewrites a BOM-marked UTF-16LE file in that encoding.
#[test]
fn tidy_fix_keeps_utf16le_charset() {
    let tmp = TempDir::new().unwrap();
    std::fs::write(
        tmp.path().join(".editorconfig"),
        "root = true\n\n[*]\ncharset = utf-16le\ninsert_final_newline = true\nend_of_line = lf\n",
    )
    .unwrap();
    let file = tmp.path().join("x.txt");
    std::fs::write(&file, utf16_bytes("hello", true)).unwrap();

    let mut global = GlobalFlags::test_with_cwd(tmp.path());
    global.respect_editorconfig = true;
    global.apply = true;
    let args = TidyArgs {
        action: TidyAction::Fix {
            paths: vec!["x.txt".to_string()],
            dedent: None,
            indent: None,
            lines: None,
        },
        write: Default::default(),
    };
    let code = run(args, &global).unwrap();
    assert_eq!(code, exit::SUCCESS, "utf-16le tidy fix must succeed");
    let got = std::fs::read(&file).unwrap();
    assert_eq!(
        got,
        utf16_bytes("hello\n", true),
        "must stay UTF-16LE with BOM and a final newline, got {got:?}"
    );
}

/// Same rewrite for UTF-16BE.
#[test]
fn tidy_fix_keeps_utf16be_charset() {
    let tmp = TempDir::new().unwrap();
    std::fs::write(
        tmp.path().join(".editorconfig"),
        "root = true\n\n[*]\ncharset = utf-16be\ninsert_final_newline = true\nend_of_line = lf\n",
    )
    .unwrap();
    let file = tmp.path().join("x.txt");
    std::fs::write(&file, utf16_bytes("hello", false)).unwrap();

    let mut global = GlobalFlags::test_with_cwd(tmp.path());
    global.respect_editorconfig = true;
    global.apply = true;
    let args = TidyArgs {
        action: TidyAction::Fix {
            paths: vec!["x.txt".to_string()],
            dedent: None,
            indent: None,
            lines: None,
        },
        write: Default::default(),
    };
    let code = run(args, &global).unwrap();
    assert_eq!(code, exit::SUCCESS, "utf-16be tidy fix must succeed");
    let got = std::fs::read(&file).unwrap();
    assert_eq!(
        got,
        utf16_bytes("hello\n", false),
        "must stay UTF-16BE with BOM and a final newline, got {got:?}"
    );
}

#[test]
fn tidy_fix_utf16le_crlf_encodes_at_write() {
    let tmp = TempDir::new().unwrap();
    std::fs::write(
        tmp.path().join(".editorconfig"),
        "root = true\n\n[*]\ncharset = utf-16le\ninsert_final_newline = true\nend_of_line = crlf\n",
    )
    .unwrap();
    let file = tmp.path().join("x.txt");
    std::fs::write(&file, utf16_bytes("hello", true)).unwrap();

    let mut global = GlobalFlags::test_with_cwd(tmp.path());
    global.respect_editorconfig = true;
    global.apply = true;
    let code = run(tidy_fix_file(), &global).unwrap();
    assert_eq!(code, exit::SUCCESS);
    assert_eq!(
        std::fs::read(&file).unwrap(),
        utf16_bytes("hello\r\n", true)
    );
}

#[test]
fn tidy_fix_charset_unset_keeps_utf8() {
    let tmp = TempDir::new().unwrap();
    std::fs::write(
        tmp.path().join(".editorconfig"),
        "root = true\n\n[*]\ncharset = unset\ninsert_final_newline = true\n",
    )
    .unwrap();
    let file = tmp.path().join("x.txt");
    std::fs::write(&file, b"hello").unwrap();

    let mut global = GlobalFlags::test_with_cwd(tmp.path());
    global.respect_editorconfig = true;
    global.apply = true;
    let code = run(tidy_fix_file(), &global).unwrap();
    assert_eq!(code, exit::SUCCESS, "charset = unset must stay Keep");
    assert_eq!(std::fs::read(&file).unwrap(), b"hello\n");
}

#[test]
fn tidy_fix_utf32_names_token_and_leaves_bytes() {
    let tmp = TempDir::new().unwrap();
    std::fs::write(
        tmp.path().join(".editorconfig"),
        "root = true\n\n[*]\ncharset = utf-32\ninsert_final_newline = true\n",
    )
    .unwrap();
    let file = tmp.path().join("x.txt");
    std::fs::write(&file, b"hello").unwrap();

    let mut global = GlobalFlags::test_with_cwd(tmp.path());
    global.respect_editorconfig = true;
    global.apply = true;
    let code = run(tidy_fix_file(), &global).unwrap();
    assert_eq!(code, exit::FAILURE);
    assert_eq!(std::fs::read(&file).unwrap(), b"hello");
    let msg = crate::write::unsupported_charset_message("utf-32");
    assert!(msg.contains("utf-32"), "{msg}");
}

#[test]
fn tidy_fix_utf8_without_bom_is_not_transcoded() {
    let tmp = TempDir::new().unwrap();
    std::fs::write(
        tmp.path().join(".editorconfig"),
        "root = true\n\n[*]\ncharset = utf-16le\ninsert_final_newline = true\n",
    )
    .unwrap();
    let file = tmp.path().join("x.txt");
    std::fs::write(&file, b"hello\n").unwrap();

    let mut global = GlobalFlags::test_with_cwd(tmp.path());
    global.respect_editorconfig = true;
    global.apply = true;
    let code = run(tidy_fix_file(), &global).unwrap();
    assert_eq!(code, exit::FAILURE);
    assert_eq!(std::fs::read(&file).unwrap(), b"hello\n");
}

#[test]
fn tidy_check_walk_utf32_is_not_clean() {
    let tmp = TempDir::new().unwrap();
    std::fs::write(
        tmp.path().join(".editorconfig"),
        "root = true\n\n[*]\ncharset = utf-32\n",
    )
    .unwrap();
    let file = tmp.path().join("x.txt");
    let original = b"hello\n".to_vec();
    std::fs::write(&file, &original).unwrap();

    let mut global = GlobalFlags::test_with_cwd(tmp.path());
    global.respect_editorconfig = true;
    let code = run(tidy_check_dir(), &global).unwrap();
    assert_eq!(code, exit::FAILURE, "utf-32 walk must not report clean");
    assert_eq!(std::fs::read(&file).unwrap(), original);
}

#[test]
fn tidy_check_walk_utf16le_lone_surrogate_is_not_binary() {
    let tmp = TempDir::new().unwrap();
    std::fs::write(
        tmp.path().join(".editorconfig"),
        "root = true\n\n[*.txt]\ncharset = utf-16le\n",
    )
    .unwrap();
    let file = tmp.path().join("x.txt");
    let original = vec![0xff, 0xfe, 0x00, 0xd8];
    std::fs::write(&file, &original).unwrap();

    let mut global = GlobalFlags::test_with_cwd(tmp.path());
    global.respect_editorconfig = true;
    let code = run(tidy_check_dir(), &global).unwrap();
    assert_eq!(
        code,
        exit::FAILURE,
        "lone surrogate must fail the walk, not look like a skipped binary"
    );
    assert_eq!(std::fs::read(&file).unwrap(), original);
}

#[test]
fn tidy_fix_create_under_utf16le_creates_nothing() {
    let tmp = TempDir::new().unwrap();
    std::fs::write(
        tmp.path().join(".editorconfig"),
        "root = true\n\n[*]\ncharset = utf-16le\n",
    )
    .unwrap();
    let mut global = GlobalFlags::test_with_cwd(tmp.path());
    global.respect_editorconfig = true;
    global.apply = true;
    let code = crate::cmd::create::run(
        crate::cmd::create::CreateArgs {
            file: "new.txt".into(),
            content: Some("hello\n".into()),
            stdin: false,
            force: false,
            write: Default::default(),
        },
        &global,
    )
    .unwrap_or(exit::FAILURE);
    assert_eq!(code, exit::FAILURE);
    assert!(
        !tmp.path().join("new.txt").exists(),
        "create must not write a UTF-16 or UTF-8 file"
    );
}

#[test]
fn tidy_fix_replace_utf8_under_utf16le_leaves_bytes() {
    let tmp = TempDir::new().unwrap();
    std::fs::write(
        tmp.path().join(".editorconfig"),
        "root = true\n\n[*]\ncharset = utf-16le\n",
    )
    .unwrap();
    let file = tmp.path().join("x.txt");
    std::fs::write(&file, b"hello\n").unwrap();
    let mut global = GlobalFlags::test_with_cwd(tmp.path());
    global.respect_editorconfig = true;
    global.apply = true;
    let code = crate::cmd::replace::run(
        crate::cmd::replace::ReplaceArgs {
            old: "hello".into(),
            new: Some("bye".into()),
            insert_before: None,
            insert_after: None,
            paths: vec!["x.txt".into()],
            literal: true,
            regex: false,
            if_exists: false,
            multiline: false,
            nth: None,
            case_insensitive: false,
            whole_line: false,
            word_boundary: false,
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
        },
        &global,
    )
    .unwrap_or(exit::FAILURE);
    assert_ne!(code, exit::SUCCESS);
    assert_eq!(std::fs::read(&file).unwrap(), b"hello\n");
}

#[test]
fn decoded_utf16_is_not_listed_as_binary_refusal() {
    let tmp = TempDir::new().unwrap();
    let utf16 = tmp.path().join("a.txt");
    let mut decoded = std::collections::HashSet::new();
    decoded.insert(utf16);
    let refused = Some(vec![
        crate::ops::file::PathRefused {
            path: "a.txt".into(),
            reason: "binary",
        },
        crate::ops::file::PathRefused {
            path: "b.bin".into(),
            reason: "binary",
        },
    ]);
    let kept = super::charset::without_decoded_refusals(refused, &decoded, tmp.path());
    let kept = kept.expect("binary sibling stays refused");
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].path, "b.bin");
}

fn tidy_fix_file() -> TidyArgs {
    TidyArgs {
        action: TidyAction::Fix {
            paths: vec!["x.txt".to_string()],
            dedent: None,
            indent: None,
            lines: None,
        },
        write: Default::default(),
    }
}

fn tidy_check_dir() -> TidyArgs {
    TidyArgs {
        action: TidyAction::Check {
            paths: vec![".".to_string()],
        },
        write: Default::default(),
    }
}
