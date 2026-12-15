//! Read-only `patchloom ast` subcommands (list, read, validate, search, refs, deps, map, impact, diff).
//! size-waiver: accepted single-domain bulk (policy #1408). Query CLI plus
//! parse-timeout fail-closed locks live in one command module.

use super::common::{
    collect_source_files, display_path, filter_symbols, get_git_file_content, parse_kind_filter,
    print_deps_human, print_line, print_symbol_items_json, print_symbols_compact,
    print_symbols_human, print_symbols_json, resolve_lang, resolve_target_paths, setup_multi_file,
    setup_single_file, symbol_to_json,
};
use crate::ast::parse_lang_hint;
use crate::ast::symbols::{self, SymbolDef};
use crate::cli::global::GlobalFlags;
use crate::exit;
use clap::Args;

#[derive(Debug, Args)]
pub struct ListArgs {
    /// File or directory to list symbols from.
    pub path: String,

    /// Filter by symbol kind (comma-separated: function,struct,enum,...).
    #[arg(long)]
    pub kind: Option<String>,

    /// Compact mode: definition names only (Cline-style, maximum token efficiency).
    #[arg(long)]
    pub compact: bool,

    /// Language hint (overrides extension detection).
    #[arg(long)]
    pub lang: Option<String>,
}

pub(super) fn run_list(args: ListArgs, global: &GlobalFlags) -> anyhow::Result<u8> {
    let cwd = global.resolve_cwd()?;
    // Match setup_multi_file / read-side commands: --contain must reject ../ escapes
    // before reading source outside the workspace (MPI 2026-07-07).
    global.check_paths_contained(&cwd, [args.path.as_str()])?;
    let target = cwd.join(&args.path);
    // Collapse `..` after a directory symlink before the read. The joined
    // spelling is not the file Windows opens.
    let target = crate::containment::path_for_io_entry(&target)
        .map_err(|err| anyhow::anyhow!("failed to resolve path {}: {err}", args.path))?;

    let kind_filter = parse_kind_filter(&args.kind)?;
    let lang_hint = args.lang.as_deref().map(parse_lang_hint).transpose()?;
    crate::verbose!(
        "ast list: target={}, kind_filter={:?}",
        args.path,
        kind_filter
    );

    let mut any_output = false;
    // Structured multi-file output must be one array (or one JSONL stream), not
    // one pretty document per file/symbol (fixrealloop 2026-07-15).
    let mut structured_items: Vec<serde_json::Value> = Vec::new();
    let structured = global.json || global.jsonl;

    if target.is_file() {
        // Strict sole-path (#1894): binary / invalid UTF-8 before language miss.
        let source = match crate::files::load_text_strict(&target, &args.path) {
            Ok(s) => s,
            Err(e) if crate::exit::is_load_text_strict_fail(&e) => {
                let kind = crate::fallback::error_kind_str(&e).unwrap_or("invalid_input");
                let msg = crate::exit::agent_error_message(&e);
                global.emit_error_json_kind(Some(kind), &msg)?;
                return Ok(exit::FAILURE);
            }
            Err(e) => return Err(e),
        };
        let lang = resolve_lang(lang_hint, &target);
        crate::verbose!("ast list: detected language={lang} for {}", args.path);
        if !lang.has_grammar() {
            let msg = format!(
                "Unsupported language: {} (detected from {}). \
                 Supported: Rust, Python, TypeScript, JavaScript, Go, Java, \
                 C#, Ruby, PHP, Swift, Kotlin, C, C++, HCL, XML, Protobuf, \
                 TOML, YAML, JSON, Shell, HTML, CSS.",
                lang, args.path,
            );
            // invalid_input: not an empty symbol set (agents must not widen search).
            global.emit_error_json_kind(Some("invalid_input"), &msg)?;
            return Ok(exit::FAILURE);
        }
        let symbols = match symbols::try_extract_symbols(&source, lang) {
            Ok(s) => s,
            Err(crate::ast::ParseFailure::DeadlineExceeded) => {
                return Err(crate::exit::ParseTimeoutError {
                    msg: format!("parse deadline exceeded for {}", args.path),
                }
                .into());
            }
            Err(crate::ast::ParseFailure::NoGrammar) => Vec::new(),
        };
        let filtered = filter_symbols(&symbols, &kind_filter);
        if !filtered.is_empty() {
            any_output = true;
            if structured {
                print_symbols_json(&args.path, &filtered, global)?;
            } else if !global.quiet && args.compact {
                print_symbols_compact(&args.path, &filtered)?;
            } else if !global.quiet {
                print_symbols_human(&args.path, &filtered)?;
            }
        }
    } else if target.is_dir() {
        let paths = collect_source_files(&target, global)?;
        let glob_matcher = crate::build_glob_matcher_from_global(global)?;
        let glob_roots = vec![target.clone()];
        crate::verbose!("ast list: scanning {} files in {}", paths.len(), args.path);

        struct ListFileResult {
            display: String,
            symbols: Vec<SymbolDef>,
        }

        let timeout: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
        let results: Vec<ListFileResult> =
            crate::par_process_files(&paths, glob_matcher.as_ref(), &glob_roots, |path| {
                let lang = resolve_lang(lang_hint, path);
                let symbols = match symbols::try_extract_symbols_from_file(path, Some(lang)) {
                    Ok(s) => s,
                    Err(crate::ast::ParseFailure::DeadlineExceeded) => {
                        let mut slot = timeout.lock().unwrap_or_else(|e| e.into_inner());
                        if slot.is_none() {
                            *slot = Some(path.display().to_string());
                        }
                        return None;
                    }
                    Err(crate::ast::ParseFailure::NoGrammar) => Vec::new(),
                };
                if symbols.is_empty() {
                    return None;
                }
                let display = display_path(path, &cwd);
                Some(ListFileResult { display, symbols })
            });
        if let Some(file) = timeout.into_inner().unwrap_or_else(|e| e.into_inner()) {
            return Err(crate::exit::ParseTimeoutError {
                msg: format!("parse deadline exceeded for {file}"),
            }
            .into());
        }

        for result in &results {
            let filtered = filter_symbols(&result.symbols, &kind_filter);
            if filtered.is_empty() {
                continue;
            }
            any_output = true;
            if structured {
                for sym in &filtered {
                    structured_items.push(symbol_to_json(sym, &result.display));
                }
            } else if !global.quiet && args.compact {
                if !print_symbols_compact(&result.display, &filtered)? {
                    break;
                }
            } else if !global.quiet && !print_symbols_human(&result.display, &filtered)? {
                break;
            }
        }
        if structured && !structured_items.is_empty() {
            print_symbol_items_json(&structured_items, global)?;
        }
        if !any_output {
            // Unreadable files soft-skip to empty; do not claim "no symbols".
            if let Some(err) = crate::ops::file::empty_scan_masked_by_unreadable(&paths, &cwd) {
                global.emit_error_json_kind(Some("invalid_input"), &err.msg)?;
                return Ok(exit::FAILURE);
            }
        }
    } else {
        let msg = format!("path not found: {}", args.path);
        global.emit_error_json_kind(Some("not_found"), &msg)?;
        return Ok(exit::FAILURE);
    }

    if any_output {
        Ok(exit::SUCCESS)
    } else {
        let msg = format!("no symbols found in {}", args.path);
        global.emit_error_json_kind(Some("no_matches"), &msg)?;
        Ok(exit::NO_MATCHES)
    }
}

#[derive(Debug, Args)]
pub struct ReadArgs {
    /// File to read from.
    pub path: String,

    /// Symbol name (e.g. "run" or "Server::start").
    pub symbol: String,

    /// Number of context lines before/after the symbol.
    #[arg(long, short, default_value = "0")]
    pub context: usize,

    /// Language hint.
    #[arg(long)]
    pub lang: Option<String>,
}

pub(super) fn run_read(args: ReadArgs, global: &GlobalFlags) -> anyhow::Result<u8> {
    let (_cwd, _target, lang, source) =
        setup_single_file(&args.path, args.lang.as_deref(), global)?;
    crate::verbose!(
        "ast read: file={}, symbol={}, lang={lang}",
        args.path,
        args.symbol
    );
    // Unsupported language is invalid_input (list/validate parity), not
    // "symbol not found" which sends agents hunting alternate spellings.
    if !lang.has_grammar() {
        let msg = format!(
            "Unsupported language: {} (detected from {}). \
             Supported: Rust, Python, TypeScript, JavaScript, Go, Java, \
             C#, Ruby, PHP, Swift, Kotlin, C, C++, HCL, XML, Protobuf, \
             TOML, YAML, JSON, Shell, HTML, CSS.",
            lang, args.path,
        );
        global.emit_error_json_kind(Some("invalid_input"), &msg)?;
        return Ok(exit::FAILURE);
    }
    let all_symbols = match symbols::try_extract_symbols(&source, lang) {
        Ok(s) => s,
        Err(crate::ast::ParseFailure::DeadlineExceeded) => {
            return Err(crate::exit::ParseTimeoutError {
                msg: format!("parse deadline exceeded for {}", args.path),
            }
            .into());
        }
        Err(crate::ast::ParseFailure::NoGrammar) => Vec::new(),
    };
    let sym = match symbols::find_symbol(&all_symbols, &args.symbol) {
        Some(s) => s,
        None => {
            let msg = format!("symbol '{}' not found in {}", args.symbol, args.path);
            global.emit_error_json_kind(Some("no_matches"), &msg)?;
            return Ok(exit::NO_MATCHES);
        }
    };

    let lines: Vec<&str> = crate::ops::file::text_lines(&source).collect();
    let start = sym
        .start_line
        .saturating_sub(args.context.saturating_add(1));
    let end = sym.end_line.saturating_add(args.context).min(lines.len());

    let content: String = lines[start..end].iter().map(|l| format!("{l}\n")).collect();
    if !global.emit_json(&serde_json::json!({
        "file": args.path,
        "symbol": sym.name,
        "kind": sym.kind.to_string(),
        "start_line": sym.start_line,
        "end_line": sym.end_line,
        "signature": sym.signature,
        "content": content,
    }))? && !global.quiet
    {
        for (i, line) in lines[start..end].iter().enumerate() {
            let line_num = start + i + 1;
            if !print_line(&format!("{line_num:>4} | {line}"))? {
                break;
            }
        }
    }

    Ok(exit::SUCCESS)
}

#[derive(Debug, Args)]
pub struct ValidateArgs {
    /// File or directory to validate.
    pub path: String,

    /// Language hint.
    #[arg(long)]
    pub lang: Option<String>,
}

/// Glob root for one AST target.
///
/// A file uses its parent. A directory uses the resolved directory.
/// `cwd.join` is not a prefix of that path when the spelling contains `..`.
fn resolved_glob_roots(
    cwd: &std::path::Path,
    path_arg: &str,
) -> anyhow::Result<Vec<std::path::PathBuf>> {
    let target = crate::containment::path_for_io_entry(&cwd.join(path_arg))
        .map_err(|err| anyhow::anyhow!("failed to resolve path {path_arg}: {err}"))?;
    let glob_root = if target.is_file() {
        target
            .parent()
            .map(std::path::Path::to_path_buf)
            .unwrap_or(target)
    } else {
        target
    };
    Ok(vec![glob_root])
}

pub(super) fn run_validate(args: ValidateArgs, global: &GlobalFlags) -> anyhow::Result<u8> {
    let (cwd, paths) = setup_multi_file(&args.path, global)?;
    let lang_hint = args.lang.as_deref().map(parse_lang_hint).transpose()?;
    crate::verbose!("ast validate: target={}", args.path);

    // Empty directory / no grammar files: fail closed (not vacuous success).
    if paths.is_empty() {
        let msg = format!("no source files to validate in {}", args.path);
        global.emit_error_json_kind(Some("no_matches"), &msg)?;
        return Ok(exit::NO_MATCHES);
    }

    if let Err(err) = super::common::reject_sole_explicit_non_text(&paths, &args.path) {
        let kind = crate::fallback::error_kind_str(&err).unwrap_or("invalid_input");
        let msg = crate::exit::agent_error_message(&err);
        global.emit_error_json_kind(Some(kind), &msg)?;
        return Ok(exit::FAILURE);
    }

    // Single explicit path with no grammar: same honesty as `ast list` so agents
    // do not treat `[]` + exit 0 as "validated OK".
    if paths.len() == 1 {
        let lang = resolve_lang(lang_hint, &paths[0]);
        if !lang.has_grammar() {
            let msg = format!(
                "Unsupported language: {} (detected from {}). \
                 Supported: Rust, Python, TypeScript, JavaScript, Go, Java, \
                 C#, Ruby, PHP, Swift, Kotlin, C, C++, HCL, XML, Protobuf, \
                 TOML, YAML, JSON, Shell, HTML, CSS.",
                lang, args.path,
            );
            // invalid_input: not an empty symbol set (agents must not widen search).
            global.emit_error_json_kind(Some("invalid_input"), &msg)?;
            return Ok(exit::FAILURE);
        }
    }

    let mut all_valid = true;
    crate::verbose!("ast validate: checking {} files", paths.len());

    // Preflight grammar paths: any binary/unreadable co-path fails closed.
    // Soft-dropping mid-walk would report partial trees as validated OK.
    for path in &paths {
        let lang = resolve_lang(lang_hint, path);
        if !lang.has_grammar() {
            continue;
        }
        let display = display_path(path, &cwd);
        if let Err(e) = crate::files::load_text_strict(path, &display)
            && crate::exit::is_load_text_strict_fail(&e)
        {
            let kind = crate::fallback::error_kind_str(&e).unwrap_or("invalid_input");
            let msg = crate::exit::agent_error_message(&e);
            global.emit_error_json_kind(Some(kind), &msg)?;
            return Ok(exit::FAILURE);
        }
    }

    struct ValidateFileResult {
        display: String,
        result: crate::ast::validate::ValidationResult,
    }

    let results: Vec<ValidateFileResult> = if paths.len() == 1 {
        // Sole explicit path: surface parse_timeout instead of walk-soft invalid.
        let path = &paths[0];
        let lang = resolve_lang(lang_hint, path);
        let result = crate::ast::validate::validate_file(path, Some(lang))?;
        vec![ValidateFileResult {
            display: display_path(path, &cwd),
            result,
        }]
    } else {
        let glob_matcher = crate::build_glob_matcher_from_global(global)?;
        let glob_roots = resolved_glob_roots(&cwd, &args.path)?;
        crate::par_process_files(&paths, glob_matcher.as_ref(), &glob_roots, |path| {
            let lang = resolve_lang(lang_hint, path);
            if !lang.has_grammar() {
                return None;
            }
            let result = crate::ast::validate::validate_file_for_walk(path, Some(lang))?;
            let display = display_path(path, &cwd);
            Some(ValidateFileResult { display, result })
        })
    };

    // Unreadable co-paths must not look like clean validate or empty grammar set.
    if let Some(err) = crate::ops::file::empty_scan_masked_by_unreadable(&paths, &cwd) {
        global.emit_error_json_kind(Some("invalid_input"), &err.msg)?;
        return Ok(exit::FAILURE);
    }

    // Directory walk can include only non-grammar files filtered inside the
    // loop, or every validate_file call can fail. Do not report success with
    // zero checks performed.
    if results.is_empty() {
        let msg = format!("no source files to validate in {}", args.path);
        global.emit_error_json_kind(Some("no_matches"), &msg)?;
        return Ok(exit::NO_MATCHES);
    }

    let structured = global.json || global.jsonl;
    let mut structured_items: Vec<serde_json::Value> = Vec::new();
    for vr in &results {
        if !vr.result.valid {
            all_valid = false;
        }
        if structured {
            structured_items.push(serde_json::json!({
                "file": vr.display,
                "valid": vr.result.valid,
                "language": vr.result.language,
                "errors": vr.result.errors,
            }));
        } else if !global.quiet {
            if !vr.result.valid {
                eprintln!("{}: INVALID ({})", vr.display, vr.result.language);
                for err in &vr.result.errors {
                    eprintln!("  line {}:{}: {}", err.line, err.column, err.text.trim());
                }
            } else {
                eprintln!("{}: OK ({})", vr.display, vr.result.language);
            }
        }
    }
    // One array for --json (agent-parseable); one line per file for --jsonl.
    if structured {
        global.emit_json_items(&structured_items)?;
        // JSONL file rows have no top-level error_kind. Tidy check streams a
        // summary trailer so agents can branch; --json stays a bare array.
        if global.jsonl {
            let invalid_count = results.iter().filter(|vr| !vr.result.valid).count();
            global.emit_json(&serde_json::json!({
                "type": "summary",
                "ok": all_valid,
                "file_count": results.len(),
                "invalid_count": invalid_count,
                "error_kind": if all_valid {
                    None
                } else {
                    Some("validation_failed")
                },
            }))?;
        }
    }

    if all_valid {
        Ok(exit::SUCCESS)
    } else {
        Ok(exit::FAILURE)
    }
}

#[derive(Debug, Args)]
pub struct SearchArgs {
    /// Tree-sitter S-expression query, or a code pattern (with --pattern).
    pub query: String,

    /// File or directory to search.
    pub path: String,

    /// Treat the query as a code pattern with `$VAR` meta-variables.
    /// The pattern must be valid source after substituting `$VAR` (use
    /// `fn $NAME() {}`, not `fn $NAME()`). Literal tokens match exactly.
    /// `$$$MULTI` is not implemented (use an S-expression query instead).
    #[arg(long)]
    pub pattern: bool,

    /// Language hint (required for pattern mode; detected from extension otherwise).
    #[arg(long)]
    pub lang: Option<String>,

    /// Maximum number of results.
    #[arg(long)]
    pub max_results: Option<usize>,
}

pub(super) fn run_search(args: SearchArgs, global: &GlobalFlags) -> anyhow::Result<u8> {
    let (cwd, paths) = setup_multi_file(&args.path, global)?;
    if let Err(err) = super::common::reject_sole_explicit_non_text(&paths, &args.path) {
        let kind = crate::fallback::error_kind_str(&err).unwrap_or("invalid_input");
        let msg = crate::exit::agent_error_message(&err);
        global.emit_error_json_kind(Some(kind), &msg)?;
        return Ok(exit::FAILURE);
    }
    let lang_hint = args.lang.as_deref().map(parse_lang_hint).transpose()?;
    crate::verbose!(
        "ast search: query={}, pattern={}, target={}",
        args.query,
        args.pattern,
        args.path
    );

    let mut total_matches = 0usize;
    crate::verbose!("ast search: scanning {} files", paths.len());

    struct SearchFileResult {
        display: String,
        matches: Vec<crate::ast::search::SearchMatch>,
    }

    // Fail closed on invalid S-expression / pattern compile before the walk
    // soft-drops ParseError into no_matches.
    if let Some(sample) = paths
        .iter()
        .find(|p| resolve_lang(lang_hint, p).has_grammar())
    {
        let lang = resolve_lang(lang_hint, sample);
        let query_str = if args.pattern {
            match crate::ast::search::compile_pattern_query(&args.query, lang) {
                Ok(q) => q,
                Err(e) => {
                    let msg = crate::exit::agent_error_message(&e);
                    if let Some((kind, code)) = crate::exit::classify_typed_error(&e) {
                        global.emit_error_json_kind(Some(kind), &msg)?;
                        return Ok(code);
                    }
                    global.emit_error_json_kind(Some("parse_error"), &msg)?;
                    return Ok(exit::PARSE_ERROR);
                }
            }
        } else {
            args.query.clone()
        };
        if let Err(e) = crate::ast::search::search_file(sample, &query_str, Some(lang), Some(1)) {
            if crate::exit::is_parse_timeout(&e) {
                return Err(e);
            }
            if crate::exit::is_parse_error(&e) {
                let msg = crate::exit::agent_error_message(&e);
                global.emit_error_json_kind(Some("parse_error"), &msg)?;
                return Ok(exit::PARSE_ERROR);
            }
        }
    }

    let glob_matcher = crate::build_glob_matcher_from_global(global)?;
    let glob_roots = resolved_glob_roots(&cwd, &args.path)?;
    let file_results: Vec<SearchFileResult> =
        crate::par_process_files(&paths, glob_matcher.as_ref(), &glob_roots, |path| {
            let lang = resolve_lang(lang_hint, path);
            let query_str = if args.pattern {
                match crate::ast::search::compile_pattern_query(&args.query, lang) {
                    Ok(q) => q,
                    Err(e) => {
                        if !global.quiet && !global.json && !global.jsonl {
                            eprintln!(
                                "patchloom: pattern compile error for {}: {e}",
                                path.display()
                            );
                        }
                        return None;
                    }
                }
            } else {
                args.query.clone()
            };
            let matches =
                crate::ast::search::search_file(path, &query_str, Some(lang), args.max_results)
                    .ok()?;
            if matches.is_empty() {
                return None;
            }
            let display = display_path(path, &cwd);
            Some(SearchFileResult { display, matches })
        });

    let structured = global.json || global.jsonl;
    let mut structured_items: Vec<serde_json::Value> = Vec::new();
    'outer: for result in &file_results {
        for m in &result.matches {
            total_matches += 1;
            if structured {
                structured_items.push(serde_json::json!({
                    "file": result.display,
                    "line": m.line,
                    "column": m.column,
                    "text": m.text,
                    "captures": m.captures,
                }));
            } else if !global.quiet {
                if !print_line(&format!(
                    "{}:{}:{}: {}",
                    result.display,
                    m.line,
                    m.column,
                    m.text.lines().next().unwrap_or("")
                ))? {
                    break 'outer;
                }
                for cap in &m.captures {
                    if !print_line(&format!("  @{} = \"{}\"", cap.name, cap.text))? {
                        break 'outer;
                    }
                }
            }
            if let Some(max) = args.max_results
                && total_matches >= max
            {
                break 'outer;
            }
        }
    }

    if total_matches == 0 {
        // Unreadable-masked walks must not look like pattern miss.
        if let Some(err) = crate::ops::file::empty_scan_masked_by_unreadable(&paths, &cwd) {
            global.emit_error_json_kind(Some("invalid_input"), &err.msg)?;
            return Ok(exit::FAILURE);
        }
        let msg = format!("no matches for pattern in {}", args.path);
        global.emit_error_json_kind(Some("no_matches"), &msg)?;
        Ok(exit::NO_MATCHES)
    } else {
        if structured {
            global.emit_json_items(&structured_items)?;
        }
        Ok(exit::SUCCESS)
    }
}

#[derive(Debug, Args)]
pub struct RefsArgs {
    /// Symbol name to find references for.
    pub symbol: String,

    /// File or directory to search.
    pub path: String,

    /// Include the definition site in results.
    #[arg(long)]
    pub include_def: bool,

    /// Language hint.
    #[arg(long)]
    pub lang: Option<String>,
}

pub(super) fn run_refs(args: RefsArgs, global: &GlobalFlags) -> anyhow::Result<u8> {
    let (cwd, paths) = setup_multi_file(&args.path, global)?;
    if let Err(err) = super::common::reject_sole_explicit_non_text(&paths, &args.path) {
        let kind = crate::fallback::error_kind_str(&err).unwrap_or("invalid_input");
        let msg = crate::exit::agent_error_message(&err);
        global.emit_error_json_kind(Some(kind), &msg)?;
        return Ok(exit::FAILURE);
    }
    let lang_hint = args.lang.as_deref().map(parse_lang_hint).transpose()?;
    crate::verbose!("ast refs: symbol={}, target={}", args.symbol, args.path);
    crate::verbose!("ast refs: scanning {} files", paths.len());

    let mut all_refs = if super::common::is_sole_explicit_file(&paths, &args.path) {
        let path = &paths[0];
        let display = display_path(path, &cwd);
        let lang = resolve_lang(lang_hint, path);
        let source = crate::files::load_text_strict(path, &args.path)?;
        match crate::ast::refs::try_find_refs_in_source(&source, &args.symbol, lang, &display) {
            Ok(refs) => refs,
            Err(crate::ast::ParseFailure::DeadlineExceeded) => {
                return Err(crate::exit::ParseTimeoutError {
                    msg: format!("parse deadline exceeded for {}", args.path),
                }
                .into());
            }
            Err(crate::ast::ParseFailure::NoGrammar) => Vec::new(),
        }
    } else {
        let glob_matcher = crate::build_glob_matcher_from_global(global)?;
        let glob_roots = resolved_glob_roots(&cwd, &args.path)?;
        let timeout: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
        let per_file_refs: Vec<Vec<crate::ast::refs::SymbolRef>> =
            crate::par_process_files(&paths, glob_matcher.as_ref(), &glob_roots, |path| {
                let display = display_path(path, &cwd);
                let refs = match crate::ast::refs::try_find_refs_in_file(
                    path,
                    &args.symbol,
                    lang_hint,
                    &display,
                ) {
                    Ok(refs) => refs,
                    Err(crate::ast::ParseFailure::DeadlineExceeded) => {
                        let mut slot = timeout.lock().unwrap_or_else(|e| e.into_inner());
                        if slot.is_none() {
                            *slot = Some(path.display().to_string());
                        }
                        return None;
                    }
                    Err(crate::ast::ParseFailure::NoGrammar) => Vec::new(),
                };
                if refs.is_empty() { None } else { Some(refs) }
            });
        if let Some(file) = timeout.into_inner().unwrap_or_else(|e| e.into_inner()) {
            return Err(crate::exit::ParseTimeoutError {
                msg: format!("parse deadline exceeded for {file}"),
            }
            .into());
        }
        per_file_refs.into_iter().flatten().collect()
    };

    if !args.include_def {
        all_refs.retain(|r| r.kind != crate::ast::refs::RefKind::Definition);
    }

    if all_refs.is_empty() {
        if let Some(err) = crate::ops::file::empty_scan_masked_by_unreadable(&paths, &cwd) {
            global.emit_error_json_kind(Some("invalid_input"), &err.msg)?;
            return Ok(exit::FAILURE);
        }
        let msg = format!("no references found for '{}' in {}", args.symbol, args.path);
        global.emit_error_json_kind(Some("no_matches"), &msg)?;
        return Ok(exit::NO_MATCHES);
    }

    if !global.emit_json(&serde_json::json!({
        "symbol": args.symbol,
        "references": all_refs,
        "count": all_refs.len(),
    }))? && !global.quiet
    {
        for r in &all_refs {
            let kind_label = match r.kind {
                crate::ast::refs::RefKind::Definition => "def",
                crate::ast::refs::RefKind::Reference => "ref",
            };
            if !print_line(&format!(
                "{}:{}: [{}] {}",
                r.file, r.line, kind_label, r.context
            ))? {
                break;
            }
        }
    }

    Ok(exit::SUCCESS)
}

#[derive(Debug, Args)]
pub struct DepsArgs {
    /// File or directory to analyze.
    pub path: String,

    /// Show reverse dependencies (what imports this file).
    #[arg(long)]
    pub reverse: bool,

    /// Language hint.
    #[arg(long)]
    pub lang: Option<String>,
}

pub(super) fn run_deps(args: DepsArgs, global: &GlobalFlags) -> anyhow::Result<u8> {
    let cwd = global.resolve_cwd()?;
    global.check_paths_contained(&cwd, [args.path.as_str()])?;
    let target = cwd.join(&args.path);
    // Collapse `..` after a directory symlink before the read. The joined
    // spelling is not the file Windows opens.
    let target = crate::containment::path_for_io_entry(&target)
        .map_err(|err| anyhow::anyhow!("failed to resolve path {}: {err}", args.path))?;
    let lang_hint = args.lang.as_deref().map(parse_lang_hint).transpose()?;
    crate::verbose!("ast deps: target={}, reverse={}", args.path, args.reverse);

    let paths = resolve_target_paths(&target, &args.path, global)?;
    crate::verbose!("ast deps: scanning {} files", paths.len());

    if let Err(err) = super::common::reject_sole_explicit_non_text(&paths, &args.path) {
        let kind = crate::fallback::error_kind_str(&err).unwrap_or("invalid_input");
        let msg = crate::exit::agent_error_message(&err);
        global.emit_error_json_kind(Some(kind), &msg)?;
        return Ok(exit::FAILURE);
    }

    let mut any_output = false;
    let structured = global.json || global.jsonl;
    let mut structured_items: Vec<serde_json::Value> = Vec::new();
    // Reverse deps scan cwd; empty-mask must use that scan set, not only `paths`.
    let mut reverse_scan_files: Option<Vec<std::path::PathBuf>> = None;

    if !args.reverse && super::common::is_sole_explicit_file(&paths, &args.path) {
        let path = &paths[0];
        let lang = resolve_lang(lang_hint, path);
        let source = crate::files::load_text_strict(path, &args.path)?;
        let imports = match crate::ast::deps::try_extract_imports(&source, lang) {
            Ok(i) => i,
            Err(crate::ast::ParseFailure::DeadlineExceeded) => {
                return Err(crate::exit::ParseTimeoutError {
                    msg: format!("parse deadline exceeded for {}", args.path),
                }
                .into());
            }
            Err(crate::ast::ParseFailure::NoGrammar) => Vec::new(),
        };
        if imports.is_empty() {
            let msg = format!("no imports found in {}", args.path);
            global.emit_error_json_kind(Some("no_matches"), &msg)?;
            return Ok(exit::NO_MATCHES);
        }
        let display = display_path(path, &cwd);
        if structured {
            structured_items.push(serde_json::json!({
                "file": display,
                "imports": imports,
            }));
            global.emit_json_items(&structured_items)?;
        } else if !global.quiet {
            print_deps_human(&display, &imports)?;
        }
        return Ok(exit::SUCCESS);
    }

    if args.reverse {
        // For reverse deps, scan all files and find which ones import
        // anything matching the target file's module path
        let target_name = target
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_string();

        // Scan from the project root (cwd), not just the target's parent
        // directory, to find importers anywhere in the project.
        let all_files = collect_source_files(&cwd, global)?;
        reverse_scan_files = Some(all_files.clone());

        struct ReverseHit {
            display: String,
            matching: Vec<crate::ast::deps::Import>,
        }

        let timeout: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
        let hits: Vec<ReverseHit> = crate::par_process_files(&all_files, None, &[], |path| {
            let imports = match crate::ast::deps::try_extract_imports_from_file(path, lang_hint) {
                Ok(i) => i,
                Err(crate::ast::ParseFailure::DeadlineExceeded) => {
                    let mut slot = timeout.lock().unwrap_or_else(|e| e.into_inner());
                    if slot.is_none() {
                        *slot = Some(path.display().to_string());
                    }
                    return None;
                }
                Err(crate::ast::ParseFailure::NoGrammar) => Vec::new(),
            };
            // Use segment-boundary matching to avoid substring false positives.
            // Split import paths on common separators (::, /, .) and check if
            // any segment exactly equals the target file stem.
            let matching: Vec<_> = imports
                .into_iter()
                .filter(|i| crate::ast::deps::import_path_refers_to_stem(&i.path, &target_name))
                .collect();
            if matching.is_empty() {
                return None;
            }
            Some(ReverseHit {
                display: display_path(path, &cwd),
                matching,
            })
        });
        if let Some(file) = timeout.into_inner().unwrap_or_else(|e| e.into_inner()) {
            return Err(crate::exit::ParseTimeoutError {
                msg: format!("parse deadline exceeded for {file}"),
            }
            .into());
        }

        'hits: for hit in &hits {
            any_output = true;
            if structured {
                for imp in &hit.matching {
                    structured_items.push(serde_json::json!({
                        "file": hit.display,
                        "imports": imp.path,
                        "line": imp.line,
                        "raw": imp.raw,
                    }));
                }
            } else if !global.quiet {
                for imp in &hit.matching {
                    if !print_line(&format!("{}:{}: {}", hit.display, imp.line, imp.raw))? {
                        break 'hits;
                    }
                }
            }
        }
    } else {
        struct DepsFileResult {
            display: String,
            imports: Vec<crate::ast::deps::Import>,
        }

        let glob_matcher = crate::build_glob_matcher_from_global(global)?;
        // Roots follow the resolved target, same as `ast list`. The lexical
        // join is not a prefix of that path, so a directory glob drops the
        // file (#2814).
        let glob_roots = resolved_glob_roots(&cwd, &args.path)?;
        let timeout: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
        let results: Vec<DepsFileResult> =
            crate::par_process_files(&paths, glob_matcher.as_ref(), &glob_roots, |path| {
                let imports = match crate::ast::deps::try_extract_imports_from_file(path, lang_hint)
                {
                    Ok(i) => i,
                    Err(crate::ast::ParseFailure::DeadlineExceeded) => {
                        let mut slot = timeout.lock().unwrap_or_else(|e| e.into_inner());
                        if slot.is_none() {
                            *slot = Some(path.display().to_string());
                        }
                        return None;
                    }
                    Err(crate::ast::ParseFailure::NoGrammar) => Vec::new(),
                };
                if imports.is_empty() {
                    return None;
                }
                let display = display_path(path, &cwd);
                Some(DepsFileResult { display, imports })
            });
        if let Some(file) = timeout.into_inner().unwrap_or_else(|e| e.into_inner()) {
            return Err(crate::exit::ParseTimeoutError {
                msg: format!("parse deadline exceeded for {file}"),
            }
            .into());
        }

        for result in &results {
            any_output = true;
            if structured {
                structured_items.push(serde_json::json!({
                    "file": result.display,
                    "imports": result.imports,
                }));
            } else if !global.quiet && !print_deps_human(&result.display, &result.imports)? {
                break;
            }
        }
    }

    if any_output {
        if structured {
            global.emit_json_items(&structured_items)?;
        }
        Ok(exit::SUCCESS)
    } else {
        let mask_paths = reverse_scan_files.as_deref().unwrap_or(&paths);
        if let Some(err) = crate::ops::file::empty_scan_masked_by_unreadable(mask_paths, &cwd) {
            global.emit_error_json_kind(Some("invalid_input"), &err.msg)?;
            return Ok(exit::FAILURE);
        }
        let msg = format!("no imports found in {}", args.path);
        global.emit_error_json_kind(Some("no_matches"), &msg)?;
        Ok(exit::NO_MATCHES)
    }
}

#[derive(Debug, Args)]
pub struct MapArgs {
    /// Directory to map.
    pub path: String,

    /// Maximum approximate token count for output.
    #[arg(long, default_value = "1024")]
    pub max_tokens: usize,

    /// Boost symbols from these files (comma-separated paths).
    #[arg(long, value_delimiter = ',')]
    pub focus: Vec<String>,

    /// Boost these symbol names (comma-separated).
    #[arg(long, value_delimiter = ',')]
    pub boost: Vec<String>,
}

pub(super) fn run_map(args: MapArgs, global: &GlobalFlags) -> anyhow::Result<u8> {
    let cwd = global.resolve_cwd()?;
    global.check_paths_contained(&cwd, [args.path.as_str()])?;
    let target = cwd.join(&args.path);
    // Collapse `..` after a directory symlink before the walk (#2819).
    let target = crate::containment::path_for_io_entry(&target)
        .map_err(|err| anyhow::anyhow!("failed to resolve path {}: {err}", args.path))?;
    crate::verbose!(
        "ast map: target={}, max_tokens={}",
        args.path,
        args.max_tokens
    );

    if !target.is_dir() {
        let msg = format!("path must be a directory: {}", args.path);
        global.emit_error_json_kind(Some("invalid_input"), &msg)?;
        return Ok(exit::FAILURE);
    }

    let paths = collect_source_files(&target, global)?;
    crate::verbose!("ast map: collected {} source files", paths.len());
    let file_pairs: Vec<(std::path::PathBuf, String)> = paths
        .iter()
        .map(|p| {
            let display = display_path(p, &cwd);
            (p.clone(), display)
        })
        .collect();

    let opts = crate::ast::map::MapOptions {
        max_tokens: args.max_tokens,
        focus: &args.focus,
        boost: &args.boost,
    };

    let entries = crate::ast::map::try_generate_map(&file_pairs, &opts)?;

    if entries.is_empty() {
        if let Some(err) = crate::ops::file::empty_scan_masked_by_unreadable(&paths, &cwd) {
            global.emit_error_json_kind(Some("invalid_input"), &err.msg)?;
            return Ok(exit::FAILURE);
        }
        let msg = format!("no symbols found in {}", args.path);
        global.emit_error_json_kind(Some("no_matches"), &msg)?;
        return Ok(exit::NO_MATCHES);
    }

    if !global.emit_json_items(&entries)? && !global.quiet {
        crate::json_emit::write_stdout_ignore_epipe(
            crate::ast::map::render_tree(&entries).as_bytes(),
            false,
        )?;
    }

    Ok(exit::SUCCESS)
}

#[derive(Debug, Args)]
pub struct ImpactArgs {
    /// Symbol name to analyze.
    pub symbol: String,

    /// Directory to scan for references.
    pub path: String,

    /// Maximum traversal depth (1 = direct refs only).
    #[arg(long, default_value = "3")]
    pub depth: usize,

    /// Language hint.
    #[arg(long)]
    pub lang: Option<String>,
}

pub(super) fn run_impact(args: ImpactArgs, global: &GlobalFlags) -> anyhow::Result<u8> {
    let (cwd, paths) = setup_multi_file(&args.path, global)?;
    if let Err(err) = super::common::reject_sole_explicit_non_text(&paths, &args.path) {
        let kind = crate::fallback::error_kind_str(&err).unwrap_or("invalid_input");
        let msg = crate::exit::agent_error_message(&err);
        global.emit_error_json_kind(Some(kind), &msg)?;
        return Ok(exit::FAILURE);
    }
    // Validate the token even though impact analysis takes no language hint.
    args.lang.as_deref().map(parse_lang_hint).transpose()?;
    crate::verbose!("ast impact: symbol={}, depth={}", args.symbol, args.depth);
    crate::verbose!("ast impact: scanning {} files", paths.len());

    let file_pairs: Vec<(std::path::PathBuf, String)> = paths
        .iter()
        .map(|p| {
            let display = display_path(p, &cwd);
            (p.clone(), display)
        })
        .collect();

    let nodes = match crate::ast::impact::try_compute_impact(&args.symbol, &file_pairs, args.depth)
    {
        Ok(n) => n,
        Err(crate::ast::ParseFailure::DeadlineExceeded) => {
            return Err(crate::exit::ParseTimeoutError {
                msg: format!("parse deadline exceeded for {}", args.path),
            }
            .into());
        }
        Err(crate::ast::ParseFailure::NoGrammar) => Vec::new(),
    };

    if nodes.is_empty() {
        if let Some(err) = crate::ops::file::empty_scan_masked_by_unreadable(&paths, &cwd) {
            global.emit_error_json_kind(Some("invalid_input"), &err.msg)?;
            return Ok(exit::FAILURE);
        }
        global.emit_error_json_kind(
            Some("no_matches"),
            &format!("no references found for '{}'", args.symbol),
        )?;
        return Ok(exit::NO_MATCHES);
    }

    if !global.emit_json(&serde_json::json!({
        "symbol": args.symbol,
        "depth": args.depth,
        "impact": nodes,
        "direct_count": nodes.len(),
    }))? && !global.quiet
    {
        crate::json_emit::write_stdout_ignore_epipe(
            crate::ast::impact::render_impact_tree(&args.symbol, &nodes, 0).as_bytes(),
            false,
        )?;
    }

    Ok(exit::SUCCESS)
}

#[derive(Debug, Args)]
pub struct DiffArgs {
    /// File to diff.
    pub path: String,

    /// Git ref for the "old" version (default: HEAD).
    #[arg(long, default_value = "HEAD")]
    pub from: String,

    /// Git ref for the "new" version (default: working tree).
    #[arg(long)]
    pub to: Option<String>,

    /// Language hint.
    #[arg(long)]
    pub lang: Option<String>,
}

/// Path of `target` relative to `cwd`, for git paths.
///
/// A lexical prefix wins, including when the leaf is missing and the
/// spelling has no `..`. If that misses, canonicalize. A missing leaf
/// is `NotFound` from `safe_canonicalize`; keep the nearest existing
/// ancestor plus the leaf name instead of treating it as an escape.
pub(crate) fn repo_relative_path(
    cwd: &std::path::Path,
    target: &std::path::Path,
) -> Option<String> {
    fn rel_string(rel: &std::path::Path) -> Option<String> {
        if rel.as_os_str().is_empty() {
            return None;
        }
        Some(rel.to_string_lossy().replace('\\', "/"))
    }
    if let Ok(rel) = target.strip_prefix(cwd)
        && let Some(text) = rel_string(rel)
    {
        return Some(text);
    }
    let cwd_real = crate::containment::safe_canonicalize(cwd).ok()?;
    let target_real = match crate::containment::safe_canonicalize(target) {
        Ok(path) => path,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            crate::containment::canonicalize_or_ancestor(target).ok()?
        }
        Err(_) => return None,
    };
    rel_string(target_real.strip_prefix(&cwd_real).ok()?)
}

pub(super) fn run_diff(args: DiffArgs, global: &GlobalFlags) -> anyhow::Result<u8> {
    let cwd = global.resolve_cwd()?;
    global.check_paths_contained(&cwd, [args.path.as_str()])?;
    let target = cwd.join(&args.path);
    // Collapse `..` after a directory symlink before git lookup and the
    // worktree read. Git stores the resolved name, not the spelling.
    let target = crate::containment::path_for_io_entry(&target)
        .map_err(|err| anyhow::anyhow!("failed to resolve path {}: {err}", args.path))?;
    // The resolved path may be canonical (/private/var, a simplified
    // Windows path) while cwd is the temp path the process was given.
    let git_path = repo_relative_path(&cwd, &target).ok_or_else(|| {
        anyhow::anyhow!(
            "failed to resolve path {}: outside the working directory",
            args.path
        )
    })?;
    let lang = resolve_lang(
        args.lang.as_deref().map(parse_lang_hint).transpose()?,
        &target,
    );
    crate::verbose!(
        "ast diff: file={}, from={}, lang={lang}, git={git_path}",
        args.path,
        args.from
    );

    // Get old version from git
    let old_source = get_git_file_content(&cwd, &git_path, &args.from)?;

    // Get new version
    let new_source = if let Some(ref to_ref) = args.to {
        get_git_file_content(&cwd, &git_path, to_ref)?
    } else {
        // Strict sole-path working tree (#1894).
        crate::files::load_text_strict(&target, &args.path)?
    };

    let changes = match crate::ast::diff::try_structural_diff(&old_source, &new_source, lang) {
        Ok(c) => c,
        Err(crate::ast::ParseFailure::DeadlineExceeded) => {
            return Err(crate::exit::ParseTimeoutError {
                msg: format!("parse deadline exceeded for {}", args.path),
            }
            .into());
        }
        Err(crate::ast::ParseFailure::NoGrammar) => Vec::new(),
    };

    if changes.is_empty() {
        global.emit_error_json_kind(Some("no_matches"), "no structural changes")?;
        return Ok(exit::NO_MATCHES);
    }

    if !global.emit_json(&serde_json::json!({
        "file": args.path,
        "from": args.from,
        "to": args.to.as_deref().unwrap_or("working tree"),
        "changes": changes,
    }))? && !global.quiet
    {
        crate::json_emit::write_stdout_ignore_epipe(
            crate::ast::diff::render_changes(&args.path, &changes).as_bytes(),
            false,
        )?;
    }

    Ok(exit::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::global::GlobalFlags;
    use std::fs;
    use std::path::{Path, PathBuf};
    use tempfile::TempDir;

    /// Five-dot sandbox from the ast `..` tests: `sub` -> `a/b/c/d/e`,
    /// relative spelling `sub/../../../../../inside.rs`. Lexical collapse
    /// leaves `proj`. `None` when the directory symlink cannot be created.
    fn dotdot_inside_fixture(file_name: &str) -> Option<(TempDir, PathBuf, PathBuf, String)> {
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
        let mut rel = PathBuf::from("sub");
        for _ in 0..5 {
            rel.push("..");
        }
        rel.push(file_name);
        let lexical = lexical_parent_collapse(&proj.join(&rel));
        assert!(lexical.starts_with(sandbox.path()) && !lexical.starts_with(&proj));
        assert!(!lexical.exists(), "lexical collapse must be absent");
        let spelling = rel.to_string_lossy().replace('\\', "/");
        Some((sandbox, proj, rel, spelling))
    }

    fn lexical_parent_collapse(path: &Path) -> PathBuf {
        let mut out = PathBuf::new();
        for component in path.components() {
            match component {
                std::path::Component::ParentDir => {
                    out.pop();
                }
                std::path::Component::CurDir => {}
                other => out.push(other),
            }
        }
        out
    }

    #[test]
    fn read_dotdot_through_dir_symlink_reads_resolved_file() {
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
        rel.push("inside.rs");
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
        fs::write(proj.join("inside.rs"), "fn marker() {}\n").unwrap();
        let mut global = GlobalFlags::test_with_cwd(&proj);
        global.quiet = true;
        let code = run_read(
            ReadArgs {
                path: rel.to_string_lossy().replace('\\', "/"),
                symbol: "marker".into(),
                context: 0,
                lang: Some("rust".into()),
            },
            &global,
        )
        .unwrap();
        assert_eq!(code, exit::SUCCESS, "ast read must open the resolved file");
    }

    #[test]
    fn list_dotdot_through_dir_symlink_reads_resolved_file() {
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
        rel.push("inside.rs");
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
        fs::write(proj.join("inside.rs"), "fn marker() {}\n").unwrap();
        let mut global = GlobalFlags::test_with_cwd(&proj);
        global.quiet = true;
        let code = run_list(
            ListArgs {
                path: rel.to_string_lossy().replace('\\', "/"),
                kind: None,
                compact: false,
                lang: Some("rust".into()),
            },
            &global,
        )
        .unwrap();
        assert_eq!(code, exit::SUCCESS, "ast list must open the resolved file");
    }

    #[test]
    fn deps_dotdot_through_dir_symlink_reads_resolved_file() {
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
        rel.push("inside.rs");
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
        fs::write(proj.join("inside.rs"), "fn marker() {}\n").unwrap();
        let mut global = GlobalFlags::test_with_cwd(&proj);
        global.quiet = true;
        let code = run_deps(
            DepsArgs {
                path: rel.to_string_lossy().replace('\\', "/"),
                reverse: false,
                lang: Some("rust".into()),
            },
            &global,
        )
        .unwrap();
        assert_eq!(
            code,
            exit::NO_MATCHES,
            "ast deps must open the resolved file and report no imports"
        );
    }

    #[test]
    fn deps_dotdot_glob_uses_resolved_root() {
        let Some((_sandbox, proj, _rel, _spelling)) = dotdot_inside_fixture("inside.rs") else {
            return;
        };
        let nested = proj.join("nested");
        fs::create_dir_all(&nested).unwrap();
        fs::write(nested.join("inside.rs"), "use std::fs;\n").unwrap();
        // Six `..` then `proj`: lexical collapse is absent. The resolved
        // directory is `proj`, so the glob is relative to that root.
        let mut dir_rel = PathBuf::from("sub");
        for _ in 0..6 {
            dir_rel.push("..");
        }
        dir_rel.push("proj");
        let dir_spelling = dir_rel.to_string_lossy().replace('\\', "/");
        let lexical = lexical_parent_collapse(&proj.join(&dir_rel));
        assert!(
            !lexical.exists(),
            "lexical directory must be absent: {lexical:?}"
        );
        let mut global = GlobalFlags {
            quiet: true,
            ..GlobalFlags::test_with_cwd(&proj)
        };
        // `*.rs` also matches the bare file name. This pattern matches only
        // the path relative to the resolved directory.
        global.glob = vec!["nested/*.rs".into()];
        let code = run_deps(
            DepsArgs {
                path: dir_spelling,
                reverse: false,
                lang: Some("rust".into()),
            },
            &global,
        )
        .expect("ast deps must open the resolved directory");
        assert_eq!(
            code,
            exit::SUCCESS,
            "deps --glob must keep nested/inside.rs under the resolved root, not no_matches"
        );
    }

    #[test]
    fn search_dotdot_glob_uses_resolved_root() {
        let Some((_sandbox, proj, _rel, _spelling)) = dotdot_inside_fixture("inside.rs") else {
            return;
        };
        let nested = proj.join("nested");
        fs::create_dir_all(&nested).unwrap();
        fs::write(nested.join("inside.rs"), "fn marker() {}\n").unwrap();
        let mut dir_rel = PathBuf::from("sub");
        for _ in 0..6 {
            dir_rel.push("..");
        }
        dir_rel.push("proj");
        let dir_spelling = dir_rel.to_string_lossy().replace('\\', "/");
        let mut global = GlobalFlags {
            quiet: true,
            ..GlobalFlags::test_with_cwd(&proj)
        };
        global.glob = vec!["nested/*.rs".into()];
        let code = run_search(
            SearchArgs {
                query: "fn marker() {}".into(),
                path: dir_spelling,
                pattern: true,
                lang: Some("rust".into()),
                max_results: None,
            },
            &global,
        )
        .expect("ast search must open the resolved directory");
        assert_eq!(
            code,
            exit::SUCCESS,
            "search --glob must keep nested/inside.rs under the resolved root, not no_matches"
        );
    }

    /// `sub/../../../../../inside.rs` is not a suffix of the resolved file.
    /// A sole explicit binary (or invalid UTF-8) path must still fail closed
    /// (#2815), not soft-skip as a one-file directory walk.
    #[test]
    fn deps_dotdot_binary_file_is_binary() {
        let Some((_sandbox, proj, rel, spelling)) = dotdot_inside_fixture("inside.rs") else {
            return;
        };
        fs::write(proj.join("inside.rs"), b"fn marker() {}\0").unwrap();
        let global = GlobalFlags {
            json: true,
            quiet: true,
            ..GlobalFlags::test_with_cwd(&proj)
        };
        let code = run_deps(
            DepsArgs {
                path: spelling.clone(),
                reverse: false,
                lang: Some("rust".into()),
            },
            &global,
        )
        .unwrap();
        assert_eq!(
            code,
            exit::FAILURE,
            "sole dotdot binary file must be binary (exit {}), not no_matches ({})",
            exit::FAILURE,
            exit::NO_MATCHES
        );
        let resolved = crate::containment::path_for_io_entry(&proj.join(&rel)).unwrap();
        let err = super::super::common::reject_sole_explicit_non_text(
            std::slice::from_ref(&resolved),
            &spelling,
        )
        .expect_err("resolved dotdot file must count as the sole explicit path");
        assert_eq!(
            crate::fallback::error_kind_str(&err),
            Some("binary"),
            "NUL file must be binary, got {err}"
        );

        fs::write(proj.join("inside.rs"), b"fn \xff marker() {}\n").unwrap();
        let code = run_deps(
            DepsArgs {
                path: spelling.clone(),
                reverse: false,
                lang: Some("rust".into()),
            },
            &global,
        )
        .unwrap();
        assert_eq!(
            code,
            exit::FAILURE,
            "sole dotdot invalid UTF-8 must be invalid_encoding (exit {}), not no_matches",
            exit::FAILURE
        );
        let err = super::super::common::reject_sole_explicit_non_text(
            std::slice::from_ref(&resolved),
            &spelling,
        )
        .expect_err("resolved dotdot file must count as the sole explicit path");
        assert_eq!(
            crate::fallback::error_kind_str(&err),
            Some("invalid_encoding"),
            "non-NUL invalid UTF-8 must be invalid_encoding, got {err}"
        );
    }

    fn assert_dotdot_reader_opened(result: anyhow::Result<u8>, command: &str) {
        match result {
            Ok(_) => {}
            Err(err) => {
                panic!("{command} must open the resolved file, not return not found: {err}")
            }
        }
    }

    #[test]
    fn validate_dotdot_through_dir_symlink_reads_resolved_file() {
        let Some((_sandbox, proj, _rel, spelling)) = dotdot_inside_fixture("inside.rs") else {
            return;
        };
        fs::write(proj.join("inside.rs"), "fn marker() {}\n").unwrap();
        let global = GlobalFlags {
            quiet: true,
            ..GlobalFlags::test_with_cwd(&proj)
        };
        let result = run_validate(
            ValidateArgs {
                path: spelling,
                lang: Some("rust".into()),
            },
            &global,
        );
        assert_dotdot_reader_opened(result, "ast validate");
    }

    #[test]
    fn search_dotdot_through_dir_symlink_reads_resolved_file() {
        let Some((_sandbox, proj, _rel, spelling)) = dotdot_inside_fixture("inside.rs") else {
            return;
        };
        fs::write(proj.join("inside.rs"), "fn marker() {}\n").unwrap();
        let global = GlobalFlags {
            quiet: true,
            ..GlobalFlags::test_with_cwd(&proj)
        };
        let result = run_search(
            SearchArgs {
                query: "fn marker() {}".into(),
                path: spelling,
                pattern: true,
                lang: Some("rust".into()),
                max_results: None,
            },
            &global,
        );
        assert_dotdot_reader_opened(result, "ast search");
    }

    #[test]
    fn refs_dotdot_through_dir_symlink_reads_resolved_file() {
        let Some((_sandbox, proj, _rel, spelling)) = dotdot_inside_fixture("inside.rs") else {
            return;
        };
        fs::write(proj.join("inside.rs"), "fn marker() {}\n").unwrap();
        let global = GlobalFlags {
            quiet: true,
            ..GlobalFlags::test_with_cwd(&proj)
        };
        let result = run_refs(
            RefsArgs {
                symbol: "marker".into(),
                path: spelling,
                include_def: true,
                lang: Some("rust".into()),
            },
            &global,
        );
        assert_dotdot_reader_opened(result, "ast refs");
    }

    #[test]
    fn impact_dotdot_through_dir_symlink_reads_resolved_file() {
        let Some((_sandbox, proj, _rel, spelling)) = dotdot_inside_fixture("inside.rs") else {
            return;
        };
        fs::write(proj.join("inside.rs"), "fn marker() {}\n").unwrap();
        let global = GlobalFlags {
            quiet: true,
            ..GlobalFlags::test_with_cwd(&proj)
        };
        let result = run_impact(
            ImpactArgs {
                symbol: "marker".into(),
                path: spelling,
                depth: 1,
                lang: Some("rust".into()),
            },
            &global,
        );
        assert_dotdot_reader_opened(result, "ast impact");
    }

    #[test]
    fn map_dotdot_directory_lists_resolved_file() {
        let Some((_sandbox, proj, _rel, _spelling)) = dotdot_inside_fixture("inside.rs") else {
            return;
        };
        fs::write(proj.join("inside.rs"), "fn marker() {}\n").unwrap();
        // Six `..` then `proj`: lexical collapse is `d1/proj` (absent).
        // Following `sub` lands on the real project directory.
        let mut dir_rel = PathBuf::from("sub");
        for _ in 0..6 {
            dir_rel.push("..");
        }
        dir_rel.push("proj");
        let dir_spelling = dir_rel.to_string_lossy().replace('\\', "/");
        let lexical = lexical_parent_collapse(&proj.join(&dir_rel));
        assert!(
            !lexical.exists(),
            "lexical directory must be absent: {lexical:?}"
        );
        assert_ne!(lexical, proj);
        let global = GlobalFlags {
            quiet: true,
            ..GlobalFlags::test_with_cwd(&proj)
        };
        let code = run_map(
            MapArgs {
                path: dir_spelling,
                max_tokens: 1024,
                focus: Vec::new(),
                boost: Vec::new(),
            },
            &global,
        )
        .expect("ast map must open the resolved directory");
        assert_eq!(
            code,
            exit::SUCCESS,
            "map of the resolved project must list inside.rs"
        );
    }

    #[test]
    fn diff_dotdot_through_dir_symlink_reads_resolved_file() {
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
        rel.push("inside.rs");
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
        fs::write(proj.join("inside.rs"), "fn marker() {}\n").unwrap();
        let git = |args: &[&str]| {
            std::process::Command::new("git")
                .args(args)
                .current_dir(&proj)
                .env("GIT_AUTHOR_NAME", "CI")
                .env("GIT_AUTHOR_EMAIL", "ci@example.com")
                .env("GIT_COMMITTER_NAME", "CI")
                .env("GIT_COMMITTER_EMAIL", "ci@example.com")
                .output()
                .expect("git command failed to spawn")
        };
        let init = git(&["init", "-q"]);
        assert!(
            init.status.success(),
            "git init failed: {}",
            String::from_utf8_lossy(&init.stderr)
        );
        let add = git(&["add", "-A"]);
        assert!(
            add.status.success(),
            "git add failed: {}",
            String::from_utf8_lossy(&add.stderr)
        );
        let commit = git(&["commit", "-q", "-m", "init"]);
        assert!(
            commit.status.success(),
            "git commit failed: {}",
            String::from_utf8_lossy(&commit.stderr)
        );
        let mut global = GlobalFlags::test_with_cwd(&proj);
        global.quiet = true;
        let spelling = rel.to_string_lossy().replace('\\', "/");
        let result = run_diff(
            DiffArgs {
                path: spelling,
                from: "HEAD".into(),
                to: None,
                lang: Some("rust".into()),
            },
            &global,
        );
        let code = result.expect("ast diff must open the resolved file");
        assert_eq!(
            code,
            exit::NO_MATCHES,
            "same bytes at HEAD and in the worktree must report no structural changes"
        );
    }

    #[test]
    fn ast_diff_dotdot_missing_leaf_uses_git() {
        let Some((sandbox, proj, _rel, spelling)) = dotdot_inside_fixture("inside.rs") else {
            return;
        };
        fs::write(proj.join("inside.rs"), "fn old_name() {}\n").unwrap();
        let git = |args: &[&str]| {
            std::process::Command::new("git")
                .args(args)
                .current_dir(&proj)
                .env("GIT_AUTHOR_NAME", "CI")
                .env("GIT_AUTHOR_EMAIL", "ci@example.com")
                .env("GIT_COMMITTER_NAME", "CI")
                .env("GIT_COMMITTER_EMAIL", "ci@example.com")
                .output()
                .expect("git command failed to spawn")
        };
        let init = git(&["init", "-q"]);
        assert!(
            init.status.success(),
            "git init failed: {}",
            String::from_utf8_lossy(&init.stderr)
        );
        let add = git(&["add", "inside.rs"]);
        assert!(
            add.status.success(),
            "git add failed: {}",
            String::from_utf8_lossy(&add.stderr)
        );
        let commit = git(&["commit", "-q", "-m", "old"]);
        assert!(
            commit.status.success(),
            "git commit failed: {}",
            String::from_utf8_lossy(&commit.stderr)
        );
        fs::write(proj.join("inside.rs"), "fn new_name() {}\n").unwrap();
        let add = git(&["add", "inside.rs"]);
        assert!(
            add.status.success(),
            "git add failed: {}",
            String::from_utf8_lossy(&add.stderr)
        );
        let commit = git(&["commit", "-q", "-m", "new"]);
        assert!(
            commit.status.success(),
            "git commit failed: {}",
            String::from_utf8_lossy(&commit.stderr)
        );
        fs::remove_file(proj.join("inside.rs")).unwrap();
        assert!(
            !proj.join("inside.rs").exists(),
            "worktree leaf must be gone"
        );

        let link_dir = TempDir::new().unwrap();
        let cwd_link = link_dir.path().join("cwd");
        #[cfg(unix)]
        let linked = std::os::unix::fs::symlink(&proj, &cwd_link).is_ok();
        #[cfg(windows)]
        let linked = std::os::windows::fs::symlink_dir(&proj, &cwd_link).is_ok();
        #[cfg(not(any(unix, windows)))]
        let linked = false;
        if !linked {
            return;
        }

        let mut global = GlobalFlags::test_with_cwd(&cwd_link);
        global.quiet = true;
        let cwd = global.resolve_cwd().unwrap();
        let resolved = crate::containment::path_for_io_entry(&cwd.join(&spelling)).unwrap();
        assert!(!resolved.exists(), "worktree leaf must be missing");
        assert!(
            resolved.strip_prefix(&cwd).is_err(),
            "resolved leaf must not be a lexical prefix of cwd"
        );
        let result = run_diff(
            DiffArgs {
                path: spelling,
                from: "HEAD~1".into(),
                to: Some("HEAD".into()),
                lang: Some("rust".into()),
            },
            &global,
        );
        let code = result.expect("ast diff must ask git for the missing leaf");
        assert_eq!(code, exit::SUCCESS);
        let _ = sandbox;
        let _ = link_dir;
    }

    fn assert_search_timeout(result: anyhow::Result<u8>) {
        match result {
            Ok(code) => {
                panic!("sole-file timeout must return Err(ParseTimeoutError), got Ok({code})")
            }
            Err(e) => assert!(
                crate::exit::is_parse_timeout(&e),
                "expected parse_timeout, got {e}"
            ),
        }
    }

    #[test]
    fn search_empty_pattern_is_invalid_input() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("t.rs"), "fn foo() {}\n").unwrap();
        let global = GlobalFlags {
            json: true,
            quiet: true,
            ..GlobalFlags::test_with_cwd(dir.path())
        };
        for query in ["", "   "] {
            let code = run_search(
                SearchArgs {
                    query: query.into(),
                    path: "t.rs".into(),
                    pattern: true,
                    lang: None,
                    max_results: None,
                },
                &global,
            )
            .expect("empty pattern is a typed exit");
            assert_eq!(
                code,
                exit::FAILURE,
                "empty --pattern {query:?} must be invalid_input exit 1, not success/no_matches"
            );
        }
        let ok = run_search(
            SearchArgs {
                query: "fn foo() {}".into(),
                path: "t.rs".into(),
                pattern: true,
                lang: None,
                max_results: None,
            },
            &global,
        )
        .expect("non-empty pattern");
        assert_eq!(ok, exit::SUCCESS);
    }

    #[test]
    // Unique: CLI query remapper; sole-file search is Err(parse_timeout), not Ok(no_matches).
    fn search_sole_file_timeout_is_parse_timeout() {
        let dir = TempDir::new().unwrap();
        fs::write(
            dir.path().join("deep.rs"),
            crate::ast::nested_rust_source_for_timeout(80_000),
        )
        .unwrap();
        let global = GlobalFlags::test_with_cwd(dir.path());
        let _guard = crate::ast::ParseTimeoutGuard::set(std::time::Duration::from_millis(1));
        let result = run_search(
            SearchArgs {
                query: "(function_item) @fn".into(),
                path: "deep.rs".into(),
                pattern: false,
                lang: None,
                max_results: None,
            },
            &global,
        );
        assert_search_timeout(result);
    }

    #[test]
    fn list_unknown_lang_hint_is_invalid_input() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("mod.py"), "def x():\n    pass\n").unwrap();
        let global = GlobalFlags::test_with_cwd(dir.path());
        let err = run_list(
            ListArgs {
                path: "mod.py".into(),
                kind: None,
                compact: false,
                lang: Some("python3".into()),
            },
            &global,
        )
        .unwrap_err();
        assert!(
            crate::exit::is_invalid_input(&err),
            "explicit unknown lang must be invalid_input, got: {err}"
        );
        let msg = err.to_string();
        assert!(msg.contains("python3"), "must name the token: {msg}");
        assert!(
            !msg.to_lowercase().contains("detected from"),
            "must not blame the file path: {msg}"
        );
        assert!(msg.contains("python"), "must suggest python: {msg}");
    }

    #[test]
    // Unique: CLI dir-walk remapper (mutex + par_process) must not become no_matches.
    fn list_dir_timeout_is_parse_timeout() {
        let dir = TempDir::new().unwrap();
        fs::write(
            dir.path().join("deep.rs"),
            crate::ast::nested_rust_source_for_timeout(80_000),
        )
        .unwrap();
        let global = GlobalFlags::test_with_cwd(dir.path());
        let _guard = crate::ast::ParseTimeoutGuard::set(std::time::Duration::from_millis(1));
        let result = run_list(
            ListArgs {
                path: ".".into(),
                kind: None,
                compact: false,
                lang: None,
            },
            &global,
        );
        match result {
            Ok(code) => {
                panic!("dir list timeout must return Err(ParseTimeoutError), got Ok({code})")
            }
            Err(e) => assert!(
                crate::exit::is_parse_timeout(&e),
                "expected parse_timeout, not no_matches: {e}"
            ),
        }
    }

    #[test]
    fn deps_reverse_unreadable_sibling_is_invalid_input() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("target.rs"), "fn foo() {}\n").unwrap();
        let locked = dir.path().join("locked.rs");
        fs::write(&locked, "fn bar() {}\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
            // Root (common in Docker) can still read mode-000 files. Skip when
            // permissions do not actually block reading.
            if fs::read_to_string(&locked).is_ok() {
                fs::set_permissions(&locked, fs::Permissions::from_mode(0o644)).unwrap();
                return;
            }
            let global = GlobalFlags {
                json: true,
                quiet: true,
                ..GlobalFlags::test_with_cwd(dir.path())
            };
            let result = run_deps(
                DepsArgs {
                    path: "target.rs".into(),
                    reverse: true,
                    lang: None,
                },
                &global,
            );
            match result {
                Ok(code) => {
                    assert_eq!(
                        code,
                        exit::FAILURE,
                        "reverse scan must surface invalid_input (exit {}), not no_matches ({})",
                        exit::FAILURE,
                        exit::NO_MATCHES
                    );
                    assert_ne!(
                        code,
                        exit::NO_MATCHES,
                        "must not report no_matches when a scanned sibling is unreadable"
                    );
                }
                Err(e) => {
                    panic!("unreadable sibling must be Ok(FAILURE) invalid_input, not Err({e})")
                }
            }
            fs::set_permissions(&locked, fs::Permissions::from_mode(0o644)).unwrap();
        }
        #[cfg(not(unix))]
        {
            let _ = locked;
        }
    }

    #[test]
    fn deps_one_file_dir_binary_is_no_matches() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("only.rs"), b"fn main() {}\0").unwrap();
        let global = GlobalFlags {
            json: true,
            quiet: true,
            ..GlobalFlags::test_with_cwd(dir.path())
        };
        let code = run_deps(
            DepsArgs {
                path: ".".into(),
                reverse: false,
                lang: None,
            },
            &global,
        )
        .expect("one-file dir must not hard-fail");
        assert_eq!(
            code,
            exit::NO_MATCHES,
            "binary in a dir walk is a soft skip"
        );
    }

    #[test]
    fn refs_one_file_dir_binary_is_no_matches() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("only.rs"), b"fn main() {}\0").unwrap();
        let global = GlobalFlags {
            json: true,
            quiet: true,
            ..GlobalFlags::test_with_cwd(dir.path())
        };
        let code = run_refs(
            RefsArgs {
                symbol: "main".into(),
                path: ".".into(),
                include_def: true,
                lang: None,
            },
            &global,
        )
        .expect("one-file dir must not hard-fail");
        assert_eq!(
            code,
            exit::NO_MATCHES,
            "binary in a dir walk is a soft skip"
        );
    }

    #[test]
    fn deps_one_file_dir_honors_glob() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("only.rs"), "use foo::Bar;\n").unwrap();
        let mut global = GlobalFlags {
            json: true,
            quiet: true,
            ..GlobalFlags::test_with_cwd(dir.path())
        };
        global.glob = vec!["*.py".into()];
        let code = run_deps(
            DepsArgs {
                path: ".".into(),
                reverse: false,
                lang: None,
            },
            &global,
        )
        .expect("glob-filtered one-file dir is no_matches");
        assert_eq!(code, exit::NO_MATCHES, "--glob must drop the only .rs file");
    }

    #[test]
    fn refs_one_file_dir_honors_glob() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("only.rs"), "fn main() {}\n").unwrap();
        let mut global = GlobalFlags {
            json: true,
            quiet: true,
            ..GlobalFlags::test_with_cwd(dir.path())
        };
        global.glob = vec!["*.py".into()];
        let code = run_refs(
            RefsArgs {
                symbol: "main".into(),
                path: ".".into(),
                include_def: true,
                lang: None,
            },
            &global,
        )
        .expect("glob-filtered one-file dir is no_matches");
        assert_eq!(code, exit::NO_MATCHES, "--glob must drop the only .rs file");
    }

    #[test]
    fn deps_explicit_file_binary_still_fails_closed() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("only.rs"), b"fn main() {}\0").unwrap();
        let global = GlobalFlags {
            json: true,
            quiet: true,
            ..GlobalFlags::test_with_cwd(dir.path())
        };
        let result = run_deps(
            DepsArgs {
                path: "only.rs".into(),
                reverse: false,
                lang: None,
            },
            &global,
        );
        match result {
            Ok(code) => assert_eq!(code, exit::FAILURE, "sole file binary is fail-closed"),
            Err(e) => assert!(
                crate::exit::is_load_text_strict_fail(&e),
                "sole file binary must be Binary/InvalidEncoding, got {e}"
            ),
        }
    }
}
