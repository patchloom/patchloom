//! Mutating `patchloom ast` subcommands (rename, replace, replace-symbol, delete-symbol).

use super::common::setup_multi_file;
use crate::ast::parse_lang_hint;
use crate::cli::global::GlobalFlags;
use crate::cmd::output::{run_write_op, stage_for_write};
use crate::cmd::write_mode::{RenderPolicy, WriteMessages, finalize_execution_result};
use crate::exit;
use crate::plan::Operation;
use crate::tx::engine::WriteSource;
use clap::Args;
use serde::Serialize;

#[derive(Debug, Args)]
pub struct RenameArgs {
    /// File or directory to rename in (path-first, same as `ast replace` / batch / plan).
    pub path: String,

    /// The identifier to rename.
    #[arg(long)]
    pub old: String,

    /// The new identifier name.
    #[arg(long)]
    pub new: String,

    /// Language hint.
    #[arg(long)]
    pub lang: Option<String>,

    #[command(flatten)]
    pub write: crate::cli::global::WriteFlags,
}

pub(super) fn run_rename(args: RenameArgs, global: &GlobalFlags) -> anyhow::Result<u8> {
    let (cwd, paths) = setup_multi_file(&args.path, global)?;
    crate::verbose!(
        "ast rename: '{}' -> '{}' in {}",
        args.old,
        args.new,
        args.path
    );
    crate::verbose!("ast rename: scanning {} files", paths.len());

    crate::ast::rename::reject_empty_rename_names(&args.old, &args.new)?;

    // Sole non-text must not look like "symbol not found" (NUL is valid UTF-8).
    if let Err(err) = super::common::reject_sole_explicit_non_text(&paths, &args.path) {
        let kind = crate::fallback::error_kind_str(&err).unwrap_or("invalid_input");
        let msg = crate::exit::agent_error_message(&err);
        global.emit_error_json_kind(Some(kind), &msg)?;
        return Ok(exit::FAILURE);
    }

    // Pre-filter to files that have matches (parallel read+probe), then execute
    // as a batch through the tx engine. This gives backup, rollback, and format.
    // SoftSkip content kinds (binary/utf8); track Unreadable so empty results
    // are not reported as no_matches when IO may have masked the scan (#1894).
    let _lang_hint = args.lang.as_deref().map(parse_lang_hint).transpose()?;
    let old = args.old.as_str();
    let new = args.new.as_str();
    let lang_cli = args.lang.clone();
    let unreadable = std::sync::Mutex::new(Vec::<String>::new());
    let rename_op = |path: &std::path::Path| -> Operation {
        let rel = path
            .strip_prefix(&cwd)
            .unwrap_or(path)
            .to_string_lossy()
            .into_owned();
        Operation::AstRename {
            path: rel,
            old: old.to_string(),
            new: new.to_string(),
            lang: lang_cli.clone(),
        }
    };
    // Sole explicit file: cheap substring prefilter; the engine parses once.
    // A one-file directory stays on the walk so glob / soft-skip apply (#2431).
    let operations: Vec<Operation> = if super::common::is_sole_explicit_file(&paths, &args.path) {
        let path = &paths[0];
        match crate::files::try_read_text_file(path) {
            Ok(source) => {
                if crate::ast::rename::source_may_have_rename(
                    &source,
                    old,
                    crate::ast::Language::from_path(path),
                ) {
                    vec![rename_op(path)]
                } else {
                    Vec::new()
                }
            }
            Err(
                crate::files::SoftTextSkip::Binary
                | crate::files::SoftTextSkip::InvalidUtf8
                | crate::files::SoftTextSkip::NotRegularFile,
            ) => Vec::new(),
            Err(crate::files::SoftTextSkip::Unreadable) => {
                if let Ok(mut g) = unreadable.lock()
                    && g.len() < 8
                {
                    g.push(path.display().to_string());
                }
                Vec::new()
            }
        }
    } else {
        crate::par_process_files(&paths, None, &[], |path| {
            let source = match crate::files::try_read_text_file(path) {
                Ok(s) => s,
                Err(
                    crate::files::SoftTextSkip::Binary
                    | crate::files::SoftTextSkip::InvalidUtf8
                    | crate::files::SoftTextSkip::NotRegularFile,
                ) => {
                    return None;
                }
                Err(crate::files::SoftTextSkip::Unreadable) => {
                    if let Ok(mut g) = unreadable.lock()
                        && g.len() < 8
                    {
                        g.push(path.display().to_string());
                    }
                    return None;
                }
            };
            if !crate::ast::rename::source_may_have_rename(
                &source,
                old,
                crate::ast::Language::from_path(path),
            ) {
                return None;
            }
            Some(rename_op(path))
        })
    };

    if operations.is_empty() {
        let unread = unreadable.into_inner().unwrap_or_default();
        if !unread.is_empty() {
            let sample = unread.join(", ");
            let msg = format!(
                "could not read {} path(s) while scanning {} (e.g. {}); \
                 not reporting as symbol not found",
                unread.len(),
                args.path,
                sample
            );
            global.emit_error_json_kind(Some("invalid_input"), &msg)?;
            return Ok(exit::FAILURE);
        }
        let msg = format!("symbol '{}' not found in {}", args.old, args.path);
        global.emit_error_json_kind(Some("no_matches"), &msg)?;
        return Ok(exit::NO_MATCHES);
    }

    let (cwd, result) = match stage_for_write(WriteSource::Operations(operations), global) {
        Ok(v) => v,
        Err(e) if exit::is_no_match(&e) => {
            let msg = e.to_string();
            global.emit_error_json_kind(Some("no_matches"), &msg)?;
            return Ok(exit::NO_MATCHES);
        }
        Err(e) => return Err(e),
    };
    // Effective content changes only (identity rename old==new is 0).
    // Do not report operations.len() when commit would write nothing.
    let files_changed = result.build_diffs().len();

    #[derive(serde::Serialize)]
    struct RenameOut {
        ok: bool,
        files_changed: usize,
        #[serde(skip_serializing_if = "Option::is_none")]
        applied: Option<bool>,
        #[serde(skip_serializing_if = "Option::is_none")]
        backup_session: Option<String>,
    }

    let check_msg = format!("would rename in {files_changed} file(s)");
    let apply_msg = format!("renamed in {files_changed} file(s)");
    finalize_execution_result(
        global,
        &cwd,
        result,
        |phase, _diff, backup| RenameOut {
            ok: true,
            // Count of files with real content deltas (not identity renames).
            // Agents pair this with `applied` (#1812).
            files_changed,
            applied: phase.applied_flag(),
            backup_session: backup,
        },
        WriteMessages {
            check: &check_msg,
            apply: &apply_msg,
            post_confirm: None,
        },
        RenderPolicy::default(),
    )
}

#[derive(Debug, Args)]
pub struct ReplaceArgs {
    /// File containing the symbol.
    pub path: String,

    /// Symbol name. Omit it when `--kind` covers the whole file.
    pub symbol: Option<String>,

    /// Tree-sitter node type (`line_comment`). Only those nodes are edited.
    #[arg(long)]
    pub kind: Option<String>,

    /// Text or regex pattern to find.
    #[arg(long)]
    pub old: String,

    /// Replacement text.
    #[arg(long = "new")]
    pub new_text: String,

    /// Treat --old as a regex pattern.
    #[arg(long)]
    pub regex: bool,

    /// Language hint.
    #[arg(long)]
    pub lang: Option<String>,

    #[command(flatten)]
    pub write: crate::cli::global::WriteFlags,
}

fn ast_replace_scope(symbol: &str, kind: Option<&str>) -> String {
    match (symbol.is_empty(), kind.filter(|k| !k.is_empty())) {
        (false, Some(kind_name)) => format!("kind '{kind_name}' in symbol '{symbol}'"),
        (true, Some(kind_name)) => format!("kind '{kind_name}'"),
        _ => format!("symbol '{symbol}'"),
    }
}

#[derive(Debug, Serialize)]
struct AstReplaceOutput {
    ok: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    symbol: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    replacements: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    diff: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    applied: Option<bool>,
    /// Backup session id after a successful apply (#1802).
    #[serde(skip_serializing_if = "Option::is_none")]
    backup_session: Option<String>,
}

pub(super) fn run_replace(args: ReplaceArgs, global: &GlobalFlags) -> anyhow::Result<u8> {
    crate::verbose!(
        "ast replace: symbol={}, from={}, regex={}",
        args.symbol.as_deref().unwrap_or(""),
        args.old,
        args.regex
    );

    let cwd = global.resolve_cwd()?;
    global.check_paths_contained(&cwd, [&args.path])?;
    let target = cwd.join(&args.path);
    // Strict sole-path preflight (#1894); engine also loads via load_text_strict.
    if let Err(e) = crate::files::load_text_strict(&target, &args.path) {
        if crate::exit::is_load_text_strict_fail(&e) {
            let kind = crate::fallback::error_kind_str(&e).unwrap_or("invalid_input");
            let msg = crate::exit::agent_error_message(&e);
            global.emit_error_json_kind(Some(kind), &msg)?;
            return Ok(exit::FAILURE);
        }
        return Err(e);
    }
    if let Some(s) = args.lang.as_deref() {
        let _ = parse_lang_hint(s)?;
    }

    let symbol = args.symbol.clone().unwrap_or_default();
    let kind = args.kind.clone().filter(|k| !k.is_empty());
    if symbol.is_empty() && kind.is_none() {
        let msg = "ast replace needs a symbol or --kind";
        global.emit_error_json_kind(Some("invalid_input"), msg)?;
        return Ok(exit::FAILURE);
    }
    let op = Operation::AstReplace {
        path: args.path.clone(),
        symbol,
        old: args.old.clone(),
        new_text: args.new_text.clone(),
        regex: args.regex,
        lang: args.lang.clone(),
        kind: kind.clone(),
    };

    let symbol = args.symbol.clone().unwrap_or_default();
    let scope = ast_replace_scope(&symbol, kind.as_deref());
    let check_msg = format!("would replace in {scope} in {}", args.path);
    let apply_msg = format!("replaced in {scope} in {}", args.path);
    let kind_for_out = kind;

    match run_write_op(
        op,
        global,
        |phase, diff, _backup| AstReplaceOutput {
            ok: true,
            symbol: symbol.clone(),
            kind: kind_for_out.clone(),
            replacements: None, // tx engine doesn't expose count
            diff,
            applied: phase.applied_flag(),
            backup_session: _backup,
        },
        &check_msg,
        &apply_msg,
    ) {
        Ok(code) => Ok(code),
        Err(e) => {
            if exit::is_no_match(&e) {
                global.emit_error_json_kind(Some("no_matches"), &e.to_string())?;
                Ok(exit::NO_MATCHES)
            } else {
                Err(e)
            }
        }
    }
}

#[derive(Debug, Args)]
pub struct ReplaceSymbolArgs {
    /// File containing the symbol.
    pub path: String,

    /// Symbol name to replace.
    #[arg(long)]
    pub symbol: String,

    /// Replacement source for the full symbol span.
    #[arg(long)]
    pub content: String,

    /// Language hint.
    #[arg(long)]
    pub lang: Option<String>,

    #[command(flatten)]
    pub write: crate::cli::global::WriteFlags,
}

#[derive(Debug, Serialize)]
struct AstReplaceSymbolOutput {
    ok: bool,
    symbol: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    diff: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    applied: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    backup_session: Option<String>,
}

pub(super) fn run_replace_symbol(
    args: ReplaceSymbolArgs,
    global: &GlobalFlags,
) -> anyhow::Result<u8> {
    crate::verbose!(
        "ast replace-symbol: symbol={} path={}",
        args.symbol,
        args.path
    );

    let cwd = global.resolve_cwd()?;
    global.check_paths_contained(&cwd, [&args.path])?;
    let target = cwd.join(&args.path);
    if let Err(e) = crate::files::load_text_strict(&target, &args.path) {
        if crate::exit::is_load_text_strict_fail(&e) {
            let kind = crate::fallback::error_kind_str(&e).unwrap_or("invalid_input");
            let msg = crate::exit::agent_error_message(&e);
            global.emit_error_json_kind(Some(kind), &msg)?;
            return Ok(exit::FAILURE);
        }
        return Err(e);
    }
    if let Some(s) = args.lang.as_deref() {
        let _ = parse_lang_hint(s)?;
    }

    let op = Operation::AstReplaceSymbol {
        path: args.path.clone(),
        symbol: args.symbol.clone(),
        content: args.content.clone(),
        lang: args.lang.clone(),
    };

    let symbol = args.symbol.clone();
    let check_msg = format!("would replace symbol '{symbol}' in {}", args.path);
    let apply_msg = format!("replaced symbol '{symbol}' in {}", args.path);

    match run_write_op(
        op,
        global,
        |phase, diff, backup| AstReplaceSymbolOutput {
            ok: true,
            symbol: symbol.clone(),
            diff,
            applied: phase.applied_flag(),
            backup_session: backup,
        },
        &check_msg,
        &apply_msg,
    ) {
        Ok(code) => Ok(code),
        Err(e) => {
            if exit::is_no_match(&e) {
                global.emit_error_json_kind(Some("no_matches"), &e.to_string())?;
                Ok(exit::NO_MATCHES)
            } else {
                Err(e)
            }
        }
    }
}

#[derive(Debug, Args)]
pub struct DeleteSymbolArgs {
    /// File containing the symbol.
    pub path: String,

    /// Symbol name to delete.
    #[arg(long)]
    pub symbol: String,

    /// Language hint.
    #[arg(long)]
    pub lang: Option<String>,

    #[command(flatten)]
    pub write: crate::cli::global::WriteFlags,
}

#[derive(Debug, Serialize)]
struct AstDeleteSymbolOutput {
    ok: bool,
    symbol: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    diff: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    applied: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    backup_session: Option<String>,
}

pub(super) fn run_delete_symbol(
    args: DeleteSymbolArgs,
    global: &GlobalFlags,
) -> anyhow::Result<u8> {
    crate::verbose!(
        "ast delete-symbol: symbol={} path={}",
        args.symbol,
        args.path
    );

    let cwd = global.resolve_cwd()?;
    global.check_paths_contained(&cwd, [&args.path])?;
    let target = cwd.join(&args.path);
    if let Err(e) = crate::files::load_text_strict(&target, &args.path) {
        if crate::exit::is_load_text_strict_fail(&e) {
            let kind = crate::fallback::error_kind_str(&e).unwrap_or("invalid_input");
            let msg = crate::exit::agent_error_message(&e);
            global.emit_error_json_kind(Some(kind), &msg)?;
            return Ok(exit::FAILURE);
        }
        return Err(e);
    }
    if let Some(s) = args.lang.as_deref() {
        let _ = parse_lang_hint(s)?;
    }

    let op = Operation::AstDeleteSymbol {
        path: args.path.clone(),
        symbol: args.symbol.clone(),
        lang: args.lang.clone(),
    };

    let symbol = args.symbol.clone();
    let check_msg = format!("would delete symbol '{symbol}' in {}", args.path);
    let apply_msg = format!("deleted symbol '{symbol}' in {}", args.path);

    match run_write_op(
        op,
        global,
        |phase, diff, backup| AstDeleteSymbolOutput {
            ok: true,
            symbol: symbol.clone(),
            diff,
            applied: phase.applied_flag(),
            backup_session: backup,
        },
        &check_msg,
        &apply_msg,
    ) {
        Ok(code) => Ok(code),
        Err(e) => {
            if exit::is_no_match(&e) {
                global.emit_error_json_kind(Some("no_matches"), &e.to_string())?;
                Ok(exit::NO_MATCHES)
            } else {
                Err(e)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::global::GlobalFlags;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn rename_empty_new_is_invalid_input() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("mod.rs"), "fn alpha() {}\n").unwrap();
        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;
        let err = run_rename(
            RenameArgs {
                path: "mod.rs".into(),
                old: "alpha".into(),
                new: String::new(),
                lang: None,
                write: Default::default(),
            },
            &global,
        )
        .expect_err("empty --new must not apply");
        assert!(
            crate::exit::is_invalid_input(&err),
            "empty --new must be invalid_input, got {err}"
        );
        let content = fs::read_to_string(dir.path().join("mod.rs")).unwrap();
        assert_eq!(content, "fn alpha() {}\n");
    }

    #[test]
    fn rename_path_first_with_old_new_flags_applies() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("mod.rs"), "fn alpha() {}\n").unwrap();
        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;
        let code = run_rename(
            RenameArgs {
                path: "mod.rs".into(),
                old: "alpha".into(),
                new: "beta".into(),
                lang: None,
                write: Default::default(),
            },
            &global,
        )
        .unwrap();
        assert_eq!(code, exit::SUCCESS);
        let content = fs::read_to_string(dir.path().join("mod.rs")).unwrap();
        assert!(
            content.contains("fn beta()"),
            "expected rename, got: {content}"
        );
        assert!(!content.contains("fn alpha()"), "old name should be gone");
    }

    #[test]
    fn rename_unknown_lang_hint_does_not_word_boundary_write() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("mod.rs");
        let original = "fn main() {\n    // x is mentioned\n}\n";
        fs::write(&path, original).unwrap();
        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;
        let err = run_rename(
            RenameArgs {
                path: "mod.rs".into(),
                old: "x".into(),
                new: "y".into(),
                lang: Some("python3".into()),
                write: Default::default(),
            },
            &global,
        )
        .unwrap_err();
        assert!(
            crate::exit::is_invalid_input(&err),
            "explicit unknown lang must be invalid_input, got: {err}"
        );
        let after = fs::read_to_string(&path).unwrap();
        assert_eq!(after, original, "must not word-boundary-write on bad lang");
    }

    #[test]
    // Unique: CLI mutate remapper; sole-file rename is parse_timeout, not a write.
    fn rename_sole_file_timeout_is_parse_timeout() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("deep.rs");
        let original = crate::ast::nested_rust_source_for_timeout(80_000);
        fs::write(&path, &original).unwrap();
        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;
        let _guard = crate::ast::ParseTimeoutGuard::set(std::time::Duration::from_millis(1));
        let result = run_rename(
            RenameArgs {
                path: "deep.rs".into(),
                old: "x".into(),
                new: "y".into(),
                lang: None,
                write: Default::default(),
            },
            &global,
        );
        match result {
            Ok(code) => panic!(
                "sole-file rename timeout must return Err(ParseTimeoutError), got Ok({code})"
            ),
            Err(e) => assert!(
                crate::exit::is_parse_timeout(&e),
                "expected parse_timeout, got {e}"
            ),
        }
        let after = fs::read_to_string(&path).unwrap();
        assert_eq!(after, original, "timeout must not word-boundary-write");
    }

    #[test]
    fn rename_sole_file_parses_at_most_twice() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("mod.rs");
        fs::write(&path, "fn foo() {}\n").unwrap();
        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;
        crate::ast::reset_parse_count();
        let code = run_rename(
            RenameArgs {
                path: "mod.rs".into(),
                old: "foo".into(),
                new: "bar".into(),
                lang: None,
                write: Default::default(),
            },
            &global,
        )
        .expect("rename applies");
        assert_eq!(code, exit::SUCCESS);
        let n = crate::ast::take_parse_count();
        assert_eq!(
            n, 1,
            "sole-file rename must parse once (cheap prefilter, one execute), got {n}"
        );
        let after = fs::read_to_string(&path).unwrap();
        assert!(after.contains("fn bar()"), "rename must apply: {after}");
    }

    #[test]
    fn replace_symbol_applies_full_span() {
        let dir = TempDir::new().unwrap();
        fs::write(
            dir.path().join("mod.rs"),
            "fn victim() { let x = 1; }\nfn keep() {}\n",
        )
        .unwrap();
        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;
        let code = run_replace_symbol(
            ReplaceSymbolArgs {
                path: "mod.rs".into(),
                symbol: "victim".into(),
                content: "fn victim() { let x = 2; }".into(),
                lang: None,
                write: Default::default(),
            },
            &global,
        )
        .unwrap();
        assert_eq!(code, exit::SUCCESS);
        let content = fs::read_to_string(dir.path().join("mod.rs")).unwrap();
        assert!(content.contains("let x = 2"), "got: {content}");
        assert!(!content.contains("let x = 1"));
        assert!(content.contains("fn keep() {}"));
    }

    #[test]
    fn replace_symbol_missing_is_no_matches() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("mod.rs"), "fn real() {}\n").unwrap();
        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;
        let code = run_replace_symbol(
            ReplaceSymbolArgs {
                path: "mod.rs".into(),
                symbol: "missing".into(),
                content: "fn missing() {}".into(),
                lang: None,
                write: Default::default(),
            },
            &global,
        )
        .unwrap();
        assert_eq!(code, exit::NO_MATCHES);
        let content = fs::read_to_string(dir.path().join("mod.rs")).unwrap();
        assert_eq!(content, "fn real() {}\n");
    }

    #[test]
    fn delete_symbol_applies() {
        let dir = TempDir::new().unwrap();
        fs::write(
            dir.path().join("mod.rs"),
            "fn keep() {}\n\nfn victim() {}\n\nfn other() {}\n",
        )
        .unwrap();
        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;
        let code = run_delete_symbol(
            DeleteSymbolArgs {
                path: "mod.rs".into(),
                symbol: "victim".into(),
                lang: None,
                write: Default::default(),
            },
            &global,
        )
        .unwrap();
        assert_eq!(code, exit::SUCCESS);
        let content = fs::read_to_string(dir.path().join("mod.rs")).unwrap();
        assert!(!content.contains("fn victim"));
        assert!(content.contains("fn keep() {}"));
        assert!(content.contains("fn other() {}"));
    }

    #[test]
    fn delete_symbol_missing_is_no_matches() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("mod.rs"), "fn real() {}\n").unwrap();
        let mut global = GlobalFlags::test_with_cwd(dir.path());
        global.apply = true;
        let code = run_delete_symbol(
            DeleteSymbolArgs {
                path: "mod.rs".into(),
                symbol: "missing".into(),
                lang: None,
                write: Default::default(),
            },
            &global,
        )
        .unwrap();
        assert_eq!(code, exit::NO_MATCHES);
    }
}
