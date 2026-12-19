//! Pre/post-operation symbol count verification for structural safety.
//!
//! size-waiver: accepted single-domain bulk (policy #1408). Symbol snapshot,
//! unique_names/no_orphans, and count checks co-located; do not split for LOC.
//!
//! When `--verify` is used, the tx engine captures a symbol snapshot before
//! executing operations and compares it against a post-execution snapshot.
//! Mismatches trigger rollback with a descriptive error.

#[cfg(feature = "ast")]
use crate::ast::{Language, symbols};
use crate::plan::VerifyCheck;
#[cfg(feature = "ast")]
use std::collections::HashMap;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Snapshot of symbol counts per file, keyed by file path.
#[cfg(feature = "ast")]
#[derive(Debug, Clone)]
pub(crate) struct SymbolSnapshot {
    /// Per-file symbol lists (only files matching the criteria).
    pub(crate) files: HashMap<PathBuf, Vec<SnappedSymbol>>,
    /// Total count of matching symbols.
    pub(crate) total: usize,
}

/// A symbol captured in a snapshot.
#[cfg(feature = "ast")]
#[derive(Debug, Clone)]
pub(crate) struct SnappedSymbol {
    pub(crate) name: String,
    /// Used in `compare_snapshots` diagnostic messages to show which
    /// specific symbols were added or removed (e.g. "fn 'foo' removed").
    pub(crate) kind: symbols::SymbolKind,
}

/// Returns true when a path string contains glob metacharacters (`*`, `?`, `[`).
fn is_glob_pattern(s: &str) -> bool {
    s.contains('*') || s.contains('?') || s.contains('[')
}

/// Collect all file paths declared by operations in a plan.
///
/// Handles three cases for each declared path:
/// 1. Literal file path: include directly.
/// 2. Directory path: scan for source files (when `ast` + `cli` features).
/// 3. Glob pattern (contains `*`, `?`, `[`): expand against `cwd`.
pub(crate) fn affected_file_paths(
    plan: &crate::plan::Plan,
    cwd: &Path,
) -> anyhow::Result<Vec<PathBuf>> {
    let mut paths = HashSet::new();
    for op in &plan.operations {
        for p in op.declared_paths() {
            let joined = cwd.join(&p);
            // Pending and the hash check key the resolved path. A `..` join
            // misses that key, so symbol count would read pre-plan disk.
            let full = crate::containment::path_for_io_entry(&joined)
                .map_err(|err| anyhow::anyhow!("failed to resolve path {p}: {err}"))?;
            if full.is_file() {
                paths.insert(full);
            } else if !full.exists() && !is_glob_pattern(&p) {
                // Rename dest / create dest is not on disk yet. Still
                // include it so post-snapshot can read pending content (#2474).
                paths.insert(full);
            } else if full.is_dir() {
                // For directory targets (e.g. glob replace), scan for source files
                #[cfg(all(feature = "ast", feature = "cli"))]
                if let Ok(files) = crate::cmd::ast::collect_source_files(
                    &full,
                    &crate::cli::global::GlobalFlags::default(),
                ) {
                    for f in files {
                        paths.insert(f);
                    }
                }
            } else if is_glob_pattern(&p) {
                // Expand glob patterns against cwd so verification
                // covers files targeted by glob-based operations.
                // Shared walker: gitignore, prune .git/.patchloom, no dir-symlink follow.
                #[cfg(any(feature = "cli", feature = "files"))]
                if let Ok(glob) = crate::files::compile_user_glob(&p)
                    && let Ok(walked) =
                        crate::files::collect_file_paths_with_ignores(cwd, &[], &[], false)
                {
                    let matcher = glob.compile_matcher();
                    for file_path in walked {
                        if let Ok(rel) = file_path.strip_prefix(cwd)
                            && matcher.is_match(rel)
                        {
                            paths.insert(file_path);
                        }
                    }
                }
            }
        }
    }
    Ok(paths.into_iter().collect())
}

/// Paths to snapshot for a set of verify checks.
///
/// Named checks (`unique_names`, `no_orphans`) need a project-wide view so a
/// single-file rename cannot create a silent cross-file name collision
/// (runtime fixrealloop 2026-07-15). Symbol-count checks stay on declared
/// operation paths only for performance.
#[cfg(feature = "ast")]
pub(crate) fn scan_paths_for_checks(
    plan: &crate::plan::Plan,
    cwd: &Path,
    checks: &[VerifyCheck],
) -> anyhow::Result<Vec<PathBuf>> {
    let needs_project = checks.iter().any(|c| {
        matches!(
            c,
            VerifyCheck::Named { check }
                if check == "unique_names" || check == "no_orphans"
        )
    });
    // `mut` needed when `cli` extends the set for unique_names/no_orphans.
    #[allow(unused_mut)]
    let mut paths: HashSet<PathBuf> = affected_file_paths(plan, cwd)?.into_iter().collect();
    if needs_project {
        #[cfg(feature = "cli")]
        if let Ok(files) =
            crate::cmd::ast::collect_source_files(cwd, &crate::cli::global::GlobalFlags::default())
        {
            paths.extend(files);
        }
    }
    Ok(paths.into_iter().collect())
}

/// Flatten a symbol tree into a single list, recursing into children.
///
/// Verify checks need to count symbols at all nesting levels (e.g. `#[test]`
/// functions inside `mod tests {}`). The AST extractor returns a tree where
/// nested symbols are children; `filter_symbols` only searches top-level.
#[cfg(feature = "ast")]
fn flatten_symbols(symbols: &[symbols::SymbolDef]) -> Vec<&symbols::SymbolDef> {
    let mut out = Vec::new();
    for sym in symbols {
        out.push(sym);
        if !sym.children.is_empty() {
            out.extend(flatten_symbols(&sym.children));
        }
    }
    out
}

/// Take a symbol snapshot of the given files for a specific verify check.
#[cfg(feature = "ast")]
pub(crate) fn snapshot_symbols(
    files: &[PathBuf],
    check: &VerifyCheck,
) -> anyhow::Result<SymbolSnapshot> {
    use symbols::parse_kind_filter;

    let mut result = SymbolSnapshot {
        files: HashMap::new(),
        total: 0,
    };

    let (kind_filter, attr_filter) = match check {
        VerifyCheck::SymbolCount { kind, attr } => {
            // Unknown kinds must not become an empty filter (empty = all symbols).
            // Fail closed: return empty snapshot (total 0) instead of fail-open.
            match parse_kind_filter(&Some(kind.clone())) {
                Ok(f) => (f, attr.clone()),
                Err(_) => return Ok(result),
            }
        }
        VerifyCheck::Named { check } if check == "unique_names" || check == "no_orphans" => {
            // For named checks, capture all symbols
            (Vec::new(), None)
        }
        _ => return Ok(result),
    };

    for path in files {
        let lang = Language::from_path(path);
        if !lang.has_grammar() {
            continue;
        }
        // Single read: extract + attr filter share the same source so a failed
        // second open cannot zero out attrs while symbols still appear (TOCTOU /
        // unwrap_or_default soft-fail). Matches snapshot_symbols_from_pending.
        // SoftSkip multi-path (#1894): binary / invalid UTF-8 → skip file.
        let Some(source) = crate::files::read_text_file(path) else {
            continue;
        };
        let all_symbols = match symbols::try_extract_symbols(&source, lang) {
            Ok(s) => s,
            Err(crate::ast::ParseFailure::DeadlineExceeded) => {
                return Err(crate::exit::ParseTimeoutError {
                    msg: format!("parse deadline exceeded for {}", path.display()),
                }
                .into());
            }
            Err(crate::ast::ParseFailure::NoGrammar) => continue,
        };
        let flat = flatten_symbols(&all_symbols);
        let filtered: Vec<&symbols::SymbolDef> = if kind_filter.is_empty() {
            flat
        } else {
            flat.into_iter()
                .filter(|s| kind_filter.contains(&s.kind))
                .collect()
        };

        let matched: Vec<SnappedSymbol> = if let Some(ref attr) = attr_filter {
            filtered
                .into_iter()
                .filter(|sym| symbol_has_attr(&source, sym, attr))
                .map(|sym| SnappedSymbol {
                    name: sym.name.clone(),
                    kind: sym.kind,
                })
                .collect()
        } else {
            filtered
                .into_iter()
                .map(|sym| SnappedSymbol {
                    name: sym.name.clone(),
                    kind: sym.kind,
                })
                .collect()
        };

        result.total += matched.len();
        if !matched.is_empty() {
            result.files.insert(path.clone(), matched);
        }
    }

    Ok(result)
}

/// Take a snapshot from in-memory pending content (post-execution, before commit).
#[cfg(feature = "ast")]
pub(crate) fn snapshot_symbols_from_pending(
    files: &[PathBuf],
    pending: &HashMap<PathBuf, (String, String)>,
    check: &VerifyCheck,
) -> anyhow::Result<SymbolSnapshot> {
    use symbols::parse_kind_filter;

    let mut result = SymbolSnapshot {
        files: HashMap::new(),
        total: 0,
    };

    let (kind_filter, attr_filter) = match check {
        VerifyCheck::SymbolCount { kind, attr } => {
            // Unknown kinds must not become an empty filter (empty = all symbols).
            match parse_kind_filter(&Some(kind.clone())) {
                Ok(f) => (f, attr.clone()),
                Err(_) => return Ok(result),
            }
        }
        VerifyCheck::Named { check } if check == "unique_names" || check == "no_orphans" => {
            (Vec::new(), None)
        }
        _ => return Ok(result),
    };

    for path in files {
        let lang = Language::from_path(path);
        if !lang.has_grammar() {
            continue;
        }

        // Use pending content (post-edit) if available, otherwise SoftSkip disk.
        let pending_key = super::execute::same_file_pending_key(pending, path);
        let source = if let Some((_, current)) = pending.get(&pending_key) {
            current.clone()
        } else if let Some(s) = crate::files::read_text_file(path) {
            s
        } else {
            continue;
        };

        let all_symbols = match symbols::try_extract_symbols(&source, lang) {
            Ok(s) => s,
            Err(crate::ast::ParseFailure::DeadlineExceeded) => {
                return Err(crate::exit::ParseTimeoutError {
                    msg: format!("parse deadline exceeded for {}", path.display()),
                }
                .into());
            }
            Err(crate::ast::ParseFailure::NoGrammar) => continue,
        };
        let flat = flatten_symbols(&all_symbols);
        let filtered: Vec<&symbols::SymbolDef> = if kind_filter.is_empty() {
            flat
        } else {
            flat.into_iter()
                .filter(|s| kind_filter.contains(&s.kind))
                .collect()
        };

        let matched: Vec<SnappedSymbol> = if let Some(ref attr) = attr_filter {
            filtered
                .into_iter()
                .filter(|sym| symbol_has_attr(&source, sym, attr))
                .map(|sym| SnappedSymbol {
                    name: sym.name.clone(),
                    kind: sym.kind,
                })
                .collect()
        } else {
            filtered
                .into_iter()
                .map(|sym| SnappedSymbol {
                    name: sym.name.clone(),
                    kind: sym.kind,
                })
                .collect()
        };

        result.total += matched.len();
        if !matched.is_empty() {
            result.files.insert(path.clone(), matched);
        }
    }

    Ok(result)
}

/// Check if a symbol has a specific attribute (e.g., `#[test]` for Rust).
///
/// Only contiguous annotation / doc lines **immediately** above the symbol
/// count. A fixed N-line lookback is wrong: a prior item's `#[test]` would
/// falsely attach to the next function when they sit within 10 lines.
#[cfg(feature = "ast")]
fn symbol_has_attr(source: &str, sym: &symbols::SymbolDef, attr: &str) -> bool {
    let lines: Vec<&str> = source.lines().collect();
    if sym.start_line == 0 || sym.start_line > lines.len() {
        return false;
    }
    // Walk backward from the line above the definition (start_line is 1-based).
    // Skip blank lines: hand-edited / some formatters leave a blank between
    // `#[test]` and `fn` without attaching a prior item's attrs.
    let mut idx = sym.start_line; // 1-based cursor; first decrement lands on line above
    while idx > 1 {
        idx -= 1;
        let trimmed = lines[idx - 1].trim();
        if trimmed.is_empty() {
            continue;
        }
        let is_rust_attr = trimmed.starts_with("#[") || trimmed.ends_with(']');
        let is_doc = trimmed.starts_with("///") || trimmed.starts_with("//!");
        let is_decorator = trimmed.starts_with('@');
        if !(is_rust_attr || is_doc || is_decorator) {
            // Hit real code (previous item body / signature): stop.
            break;
        }
        // Match #[test], #[test(...)], #[tokio::test], @test, @Test, etc.
        if trimmed.contains(&format!("#[{attr}]"))
            || trimmed.contains(&format!("#[{attr}("))
            || trimmed.contains(&format!("#[tokio::{attr}]"))
            || trimmed.contains(&format!("@{attr}"))
            || trimmed.contains(&format!("@{}", capitalize(attr)))
        {
            return true;
        }
    }
    false
}

#[cfg(feature = "ast")]
fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        None => String::new(),
        Some(c) => c.to_uppercase().to_string() + chars.as_str(),
    }
}

/// Result of a verification comparison.
#[cfg(feature = "ast")]
#[derive(Debug)]
pub(crate) struct VerifyResult {
    pub(crate) passed: bool,
    pub(crate) message: String,
}

/// Compare pre and post snapshots for a SymbolCount check.
#[cfg(feature = "ast")]
pub(crate) fn compare_snapshots(
    before: &SymbolSnapshot,
    after: &SymbolSnapshot,
    check: &VerifyCheck,
    cwd: &Path,
) -> VerifyResult {
    match check {
        VerifyCheck::SymbolCount { kind, attr } => {
            // Unknown kinds produce empty snapshots (0==0 would pass). Fail closed.
            if symbols::parse_kind_filter(&Some(kind.clone())).is_err() {
                return VerifyResult {
                    passed: false,
                    message: format!(
                        "verify: unknown symbol kind '{kind}' (use function, method, class, struct, enum, interface, trait, type, const, impl, or module)"
                    ),
                };
            }
            let label = if let Some(a) = attr {
                format!("{kind} (attr={a})")
            } else {
                kind.clone()
            };

            if before.total == after.total {
                VerifyResult {
                    passed: true,
                    message: format!(
                        "verify {label}: before={}, after={} \u{2713}",
                        before.total, after.total
                    ),
                }
            } else {
                // Find which files lost or gained symbols
                let mut details = Vec::new();
                let all_files: HashSet<&PathBuf> =
                    before.files.keys().chain(after.files.keys()).collect();

                for path in all_files {
                    let before_syms = before.files.get(path);
                    let after_syms = after.files.get(path);
                    let b = before_syms.map_or(0, |v| v.len());
                    let a = after_syms.map_or(0, |v| v.len());
                    if b != a {
                        let display = path.strip_prefix(cwd).unwrap_or(path).display();
                        let diff = a as isize - b as isize;
                        let mut line = format!("  {display}: {b} -> {a} ({diff:+})");

                        // Show which specific symbols were added or removed
                        let before_names: HashSet<&str> = before_syms
                            .map(|v| v.iter().map(|s| s.name.as_str()).collect())
                            .unwrap_or_default();
                        let after_names: HashSet<&str> = after_syms
                            .map(|v| v.iter().map(|s| s.name.as_str()).collect())
                            .unwrap_or_default();

                        let removed: Vec<_> = before_syms
                            .into_iter()
                            .flat_map(|v| v.iter())
                            .filter(|s| !after_names.contains(s.name.as_str()))
                            .map(|s| format!("{} '{}'", s.kind, s.name))
                            .collect();
                        let added: Vec<_> = after_syms
                            .into_iter()
                            .flat_map(|v| v.iter())
                            .filter(|s| !before_names.contains(s.name.as_str()))
                            .map(|s| format!("{} '{}'", s.kind, s.name))
                            .collect();

                        if !removed.is_empty() {
                            line.push_str(&format!(" removed: {}", removed.join(", ")));
                        }
                        if !added.is_empty() {
                            line.push_str(&format!(" added: {}", added.join(", ")));
                        }

                        details.push(line);
                    }
                }

                let detail_str = if details.is_empty() {
                    String::new()
                } else {
                    format!("\n{}", details.join("\n"))
                };

                let diff = after.total as isize - before.total as isize;
                VerifyResult {
                    passed: false,
                    message: format!(
                        "verify {label}: before={}, after={} ({diff:+}) \u{2717}{detail_str}",
                        before.total, after.total
                    ),
                }
            }
        }
        VerifyCheck::Named { check } if check == "unique_names" => check_unique_names(after, cwd),
        VerifyCheck::Named { check } if check == "no_orphans" => {
            check_no_orphans(before, after, cwd)
        }
        VerifyCheck::Named { check } => VerifyResult {
            passed: false,
            message: format!(
                "unknown verify check '{check}' (supported: unique_names, no_orphans)"
            ),
        },
    }
}

/// Check that symbol names are unique within each file and across the snapshot.
///
/// Cross-file uniqueness matters for renames: `foo` → `bar` in one file must
/// fail when another scanned file already defines `bar`.
#[cfg(feature = "ast")]
fn check_unique_names(snapshot: &SymbolSnapshot, cwd: &Path) -> VerifyResult {
    let mut duplicates = Vec::new();
    // Per-file duplicates.
    for (path, syms) in &snapshot.files {
        let mut seen = HashMap::new();
        for sym in syms {
            *seen.entry(sym.name.as_str()).or_insert(0usize) += 1;
        }
        for (name, count) in &seen {
            if *count > 1 {
                let display = path.strip_prefix(cwd).unwrap_or(path).display();
                duplicates.push(format!("  {display}: '{name}' appears {count} times"));
            }
        }
    }
    // Cross-file: same name in two or more files (count each file once).
    let mut by_name: HashMap<&str, Vec<&Path>> = HashMap::new();
    for (path, syms) in &snapshot.files {
        let mut names_in_file = HashSet::new();
        for sym in syms {
            if names_in_file.insert(sym.name.as_str()) {
                by_name.entry(sym.name.as_str()).or_default().push(path);
            }
        }
    }
    for (name, paths) in &by_name {
        if paths.len() > 1 {
            let mut displays: Vec<String> = paths
                .iter()
                .map(|p| p.strip_prefix(cwd).unwrap_or(p).display().to_string())
                .collect();
            displays.sort();
            duplicates.push(format!(
                "  '{name}' appears in multiple files: {}",
                displays.join(", ")
            ));
        }
    }

    if duplicates.is_empty() {
        VerifyResult {
            passed: true,
            message: "verify unique_names: no duplicates found \u{2713}".to_string(),
        }
    } else {
        // Stable order for agent-facing diagnostics.
        duplicates.sort();
        VerifyResult {
            passed: false,
            message: format!(
                "verify unique_names: duplicate symbols found \u{2717}\n{}",
                duplicates.join("\n")
            ),
        }
    }
}

/// Check that every symbol from `before` appears in `after` (no orphans).
#[cfg(feature = "ast")]
fn check_no_orphans(before: &SymbolSnapshot, after: &SymbolSnapshot, cwd: &Path) -> VerifyResult {
    let after_names: HashSet<&str> = after
        .files
        .values()
        .flat_map(|syms| syms.iter().map(|s| s.name.as_str()))
        .collect();

    let mut orphans = Vec::new();
    for (path, syms) in &before.files {
        for sym in syms {
            if !after_names.contains(sym.name.as_str()) {
                let display = path.strip_prefix(cwd).unwrap_or(path).display();
                orphans.push(format!(
                    "  {display}: '{}' not found in any target",
                    sym.name
                ));
            }
        }
    }

    if orphans.is_empty() {
        VerifyResult {
            passed: true,
            message: "verify no_orphans: all symbols preserved \u{2713}".to_string(),
        }
    } else {
        VerifyResult {
            passed: false,
            message: format!(
                "verify no_orphans: {} symbol(s) lost \u{2717}\n{}",
                orphans.len(),
                orphans.join("\n")
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Regression: affected_file_paths must expand glob patterns instead
    /// of silently skipping them (which would cause --verify to miss files).
    #[test]
    fn affected_file_paths_expands_globs() {
        use tempfile::TempDir;

        let dir = TempDir::new().unwrap();
        let src = dir.path().join("src");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(src.join("main.rs"), "fn main() {}\n").unwrap();
        std::fs::write(src.join("lib.rs"), "pub fn lib() {}\n").unwrap();
        std::fs::write(dir.path().join("README.md"), "# Hello\n").unwrap();

        let plan = crate::plan::Plan {
            version: 1,
            cwd: None,
            strict: None,
            operations: vec![crate::plan::Operation::Replace {
                glob: Some("src/*.rs".into()),
                path: None,
                regex: false,
                old: "old".into(),
                new_text: Some("new".into()),
                nth: None,
                insert_before: None,
                insert_after: None,
                case_insensitive: false,
                multiline: false,
                if_exists: false,
                whole_line: false,
                range: None,
                word_boundary: false,
                before_context: None,
                after_context: None,
                unique: false,
                require_change: false,
                command_position: false,
                fuzzy: false,
                min_fuzzy_score: None,
                allow_absent_old: false,
            }],
            write_policy: None,
            format: None,
            validate: None,
            verify: None,
            for_each: None,
            agent_preset: false,
            expected_sha256: None,
        };

        let affected = affected_file_paths(&plan, dir.path()).unwrap();
        let names: Vec<String> = affected
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();

        assert!(
            names.contains(&"main.rs".to_string()),
            "glob should match main.rs, got: {names:?}"
        );
        assert!(
            names.contains(&"lib.rs".to_string()),
            "glob should match lib.rs, got: {names:?}"
        );
        assert!(
            !names.contains(&"README.md".to_string()),
            "glob should not match README.md"
        );
    }

    fn replace_glob_plan(glob: &str) -> crate::plan::Plan {
        crate::plan::parse_plan(&format!(
            r#"{{"version":1,"operations":[{{"op":"replace","glob":"{glob}","old":"old","new":"new"}}]}}"#
        ))
        .unwrap()
    }

    /// Shared walker must prune `.git` so `--verify` globs skip VCS objects.
    #[test]
    #[cfg(any(feature = "cli", feature = "files"))]
    fn affected_file_paths_glob_skips_dot_git() {
        use tempfile::TempDir;

        let dir = TempDir::new().unwrap();
        let src = dir.path().join("src");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(src.join("main.rs"), "fn main() {}\n").unwrap();
        let git_obj = dir.path().join(".git/objects");
        std::fs::create_dir_all(&git_obj).unwrap();
        std::fs::write(git_obj.join("hidden.rs"), "fn hidden() {}\n").unwrap();

        let affected = affected_file_paths(&replace_glob_plan("**/*.rs"), dir.path()).unwrap();
        let names: Vec<String> = affected
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();

        assert!(
            names.contains(&"main.rs".to_string()),
            "glob should match src/main.rs, got: {names:?}"
        );
        assert!(
            !names.contains(&"hidden.rs".to_string()),
            ".git file must not be in affected paths, got: {names:?}"
        );
        assert!(
            affected
                .iter()
                .all(|p| !p.components().any(|c| c.as_os_str() == ".git")),
            "no affected path should be under .git, got: {affected:?}"
        );
    }

    /// WalkBuilder default: do not follow a directory symlink out of cwd.
    #[test]
    #[cfg(any(feature = "cli", feature = "files"))]
    fn affected_file_paths_glob_does_not_follow_dir_symlink() {
        use tempfile::TempDir;

        let dir = TempDir::new().unwrap();
        std::fs::write(dir.path().join("inside.rs"), "fn inside() {}\n").unwrap();

        let outside = TempDir::new().unwrap();
        let outside_file = outside.path().join("secret.rs");
        std::fs::write(&outside_file, "fn secret() {}\n").unwrap();

        let link = dir.path().join("link");
        #[cfg(unix)]
        let link_result = std::os::unix::fs::symlink(outside.path(), &link);
        #[cfg(windows)]
        let link_result = std::os::windows::fs::symlink_dir(outside.path(), &link);
        #[cfg(not(any(unix, windows)))]
        let link_result: std::io::Result<()> = Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "no directory symlink API on this platform",
        ));
        if let Err(e) = link_result {
            eprintln!("skip directory symlink test: {e}");
            return;
        }

        let affected = affected_file_paths(&replace_glob_plan("**/*.rs"), dir.path()).unwrap();
        assert!(
            affected
                .iter()
                .any(|p| p.file_name().is_some_and(|n| n == "inside.rs")),
            "glob should match inside.rs, got: {affected:?}"
        );
        assert!(
            affected
                .iter()
                .all(|p| p != &outside_file && !p.starts_with(outside.path())),
            "must not descend dir symlink to outside file, got: {affected:?}"
        );
        assert!(
            affected
                .iter()
                .all(|p| p.file_name().is_none_or(|n| n != "secret.rs")),
            "outside secret.rs must not appear, got: {affected:?}"
        );
    }

    /// FileRename dest is not on disk yet; verify must still snapshot it (#2474).
    #[test]
    fn affected_file_paths_includes_rename_dest() {
        use tempfile::TempDir;

        let dir = TempDir::new().unwrap();
        std::fs::write(dir.path().join("from.rs"), "fn foo() {}\n").unwrap();
        let plan = crate::plan::Plan {
            version: crate::plan::SCHEMA_VERSION,
            cwd: None,
            operations: vec![crate::plan::Operation::FileRename {
                from: "from.rs".into(),
                to: "to.rs".into(),
                force: false,
            }],
            write_policy: None,
            strict: None,
            format: None,
            validate: None,
            verify: None,
            for_each: None,
            agent_preset: false,
            expected_sha256: None,
        };
        let affected = affected_file_paths(&plan, dir.path()).unwrap();
        let names: Vec<String> = affected
            .iter()
            .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            .collect();
        assert!(
            names.contains(&"from.rs".to_string()),
            "source must be listed: {names:?}"
        );
        assert!(
            names.contains(&"to.rs".to_string()),
            "rename dest must be listed even when not on disk: {names:?}"
        );
    }

    #[cfg(feature = "ast")]
    #[test]
    fn dotdot_symbol_count_sees_resolved_pending() {
        use std::path::Component;

        let sandbox = tempfile::TempDir::new().unwrap();
        let mut proj = sandbox.path().to_path_buf();
        for part in ["d1", "d2", "d3", "d4", "d5", "d6"] {
            proj.push(part);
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
            eprintln!("skip dir symlink test: could not create sub");
            return;
        }
        let mut rel_buf = std::path::PathBuf::from("sub");
        for _ in 0..5 {
            rel_buf.push("..");
        }
        rel_buf.push("inside.rs");
        let rel = rel_buf.to_string_lossy().replace('\\', "/");
        let lexical = {
            let mut out = std::path::PathBuf::new();
            for component in proj.join(&rel).components() {
                match component {
                    Component::ParentDir => {
                        out.pop();
                    }
                    Component::CurDir => {}
                    other => out.push(other),
                }
            }
            out
        };
        assert!(lexical.starts_with(sandbox.path()) && !lexical.starts_with(&proj));
        if let Some(parent) = lexical.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(&lexical, "fn decoy() {}\n").unwrap();
        let inside = proj.join("inside.rs");
        std::fs::write(&inside, "fn kept() {}\n").unwrap();
        let plan = crate::plan::Plan {
            version: crate::plan::SCHEMA_VERSION,
            cwd: None,
            operations: vec![crate::plan::Operation::Replace {
                glob: None,
                path: Some(rel),
                regex: false,
                old: "fn kept() {}\n".into(),
                new_text: Some("fn kept() {}\nfn extra() {}\n".into()),
                nth: None,
                insert_before: None,
                insert_after: None,
                case_insensitive: false,
                multiline: false,
                if_exists: false,
                whole_line: false,
                range: None,
                word_boundary: false,
                before_context: None,
                after_context: None,
                unique: false,
                require_change: true,
                command_position: false,
                fuzzy: false,
                min_fuzzy_score: None,
                allow_absent_old: false,
            }],
            write_policy: None,
            strict: None,
            format: None,
            validate: None,
            verify: Some(vec![crate::plan::VerifyCheck::SymbolCount {
                kind: "function".into(),
                attr: None,
            }]),
            for_each: None,
            agent_preset: false,
            expected_sha256: None,
        };
        let report = crate::tx::execute_plan_direct(plan, &proj, None).expect("plan report");
        assert_eq!(
            report.error_kind.as_deref(),
            Some("verification_failed"),
            "{report:?}"
        );
        assert!(!report.ok, "{report:?}");
        assert_eq!(std::fs::read_to_string(&inside).unwrap(), "fn kept() {}\n");
        assert_eq!(
            std::fs::read_to_string(&lexical).unwrap(),
            "fn decoy() {}\n"
        );
    }

    /// Lossless FileRename must not fail symbol-count verify (#2474).
    #[test]
    fn lossless_rename_passes_function_verify() {
        use tempfile::TempDir;

        let dir = TempDir::new().unwrap();
        std::fs::write(dir.path().join("from.rs"), "fn foo() {}\n").unwrap();
        let plan = crate::plan::Plan {
            version: crate::plan::SCHEMA_VERSION,
            cwd: None,
            operations: vec![crate::plan::Operation::FileRename {
                from: "from.rs".into(),
                to: "to.rs".into(),
                force: false,
            }],
            write_policy: None,
            strict: None,
            format: None,
            validate: None,
            verify: Some(vec![crate::plan::VerifyCheck::SymbolCount {
                kind: "function".into(),
                attr: None,
            }]),
            for_each: None,
            agent_preset: false,
            expected_sha256: None,
        };
        let report = crate::tx::execute_plan_direct(plan, dir.path(), None).expect("plan ok");
        assert!(
            report.ok,
            "lossless rename must not fail verify: {report:?}"
        );
        assert_ne!(
            report.error_kind.as_deref(),
            Some("verification_failed"),
            "rename dest must be in the post-snapshot: {report:?}"
        );
        assert!(dir.path().join("to.rs").is_file());
        assert!(!dir.path().join("from.rs").exists());
    }

    #[test]
    #[cfg(feature = "cli")]
    fn parse_verify_kind_only() {
        let check = VerifyCheck::parse("kind=function").unwrap();
        match check {
            VerifyCheck::SymbolCount { kind, attr } => {
                assert_eq!(kind, "function");
                assert!(attr.is_none());
            }
            _ => panic!("expected SymbolCount"),
        }
    }

    #[test]
    #[cfg(feature = "cli")]
    fn parse_verify_kind_and_attr() {
        let check = VerifyCheck::parse("kind=function,attr=test").unwrap();
        match check {
            VerifyCheck::SymbolCount { kind, attr } => {
                assert_eq!(kind, "function");
                assert_eq!(attr.as_deref(), Some("test"));
            }
            _ => panic!("expected SymbolCount"),
        }
    }

    #[test]
    #[cfg(feature = "cli")]
    fn parse_verify_named_check() {
        let check = VerifyCheck::parse("unique_names").unwrap();
        match check {
            VerifyCheck::Named { check } => assert_eq!(check, "unique_names"),
            _ => panic!("expected Named"),
        }
    }

    #[test]
    #[cfg(feature = "cli")]
    fn parse_verify_bare_kind() {
        let check = VerifyCheck::parse("function").unwrap();
        match check {
            VerifyCheck::SymbolCount { kind, attr } => {
                assert_eq!(kind, "function");
                assert!(attr.is_none());
            }
            _ => panic!("expected SymbolCount"),
        }
    }

    #[test]
    #[cfg(feature = "cli")]
    fn parse_verify_unknown_key_errors() {
        let err = VerifyCheck::parse("foo=bar").expect_err("expected error");
        let msg = err.to_string();
        assert!(msg.contains("unknown verify key: foo"), "{msg}");
        assert!(msg.contains("kind"), "{msg}");
        assert!(msg.contains("attr"), "{msg}");
        assert!(msg.contains("unique_names"), "{msg}");
        assert!(msg.contains("no_orphans"), "{msg}");
        assert_eq!(
            crate::exit::classify_typed_error(&err),
            Some(("invalid_input", crate::exit::FAILURE)),
            "{err:?}"
        );
    }

    #[test]
    #[cfg(feature = "ast")]
    fn symbol_has_test_attr() {
        let source = r#"
#[test]
fn my_test() {
    assert!(true);
}
"#;
        let syms = symbols::extract_symbols(source, Language::Rust);
        assert!(!syms.is_empty());
        assert!(symbol_has_attr(source, &syms[0], "test"));
    }

    #[test]
    #[cfg(feature = "ast")]
    fn symbol_without_attr() {
        let source = "fn normal() { }\n";
        let syms = symbols::extract_symbols(source, Language::Rust);
        assert!(!syms.is_empty());
        assert!(!symbol_has_attr(source, &syms[0], "test"));
    }

    /// Regression: a fixed lookback used to attribute a prior item's
    /// `#[test]` to the next function within 10 lines.
    #[test]
    #[cfg(feature = "ast")]
    fn symbol_has_attr_does_not_steal_neighbor() {
        let source = r#"
#[test]
fn my_test() {
    assert!(true);
}

fn not_a_test() {}
"#;
        let syms = symbols::extract_symbols(source, Language::Rust);
        let my_test = syms.iter().find(|s| s.name == "my_test").expect("my_test");
        let not_a_test = syms
            .iter()
            .find(|s| s.name == "not_a_test")
            .expect("not_a_test");
        assert!(symbol_has_attr(source, my_test, "test"));
        assert!(
            !symbol_has_attr(source, not_a_test, "test"),
            "neighbor must not inherit #[test] from my_test"
        );
    }

    /// Blank line between attr and item is common in hand-edited sources.
    #[test]
    #[cfg(feature = "ast")]
    fn symbol_has_attr_skips_blank_between_attr_and_item() {
        let source = r#"
#[test]

fn spaced_test() {
    assert!(true);
}
"#;
        let syms = symbols::extract_symbols(source, Language::Rust);
        let spaced = syms
            .iter()
            .find(|s| s.name == "spaced_test")
            .expect("spaced_test");
        assert!(
            symbol_has_attr(source, spaced, "test"),
            "blank line must not drop #[test] for attr= filter"
        );
    }

    /// Disk snapshot must count attr-filtered symbols from one read (not a
    /// second `read_to_string` that can soft-fail to empty).
    #[test]
    #[cfg(feature = "ast")]
    fn snapshot_symbols_attr_filter_from_disk() {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("t.rs");
        std::fs::write(
            &path,
            r#"
#[test]
fn my_test() {
    assert!(true);
}

fn not_a_test() {}
"#,
        )
        .unwrap();
        let check = VerifyCheck::SymbolCount {
            kind: "function".into(),
            attr: Some("test".into()),
        };
        let snap = snapshot_symbols(&[path], &check).expect("readable rust source");
        assert_eq!(
            snap.total, 1,
            "exactly one #[test] function expected, got {snap:?}"
        );
    }

    #[test]
    #[cfg(feature = "ast")]
    fn snapshot_symbols_skips_unreadable_path() {
        let missing = PathBuf::from("/nonexistent/patchloom_verify_missing.rs");
        let check = VerifyCheck::SymbolCount {
            kind: "function".into(),
            attr: Some("test".into()),
        };
        let snap = snapshot_symbols(&[missing], &check).expect("missing path is skip");
        assert_eq!(snap.total, 0);
        assert!(snap.files.is_empty());
    }

    #[test]
    #[cfg(feature = "ast")]
    fn compare_snapshots_equal() {
        let check = VerifyCheck::SymbolCount {
            kind: "function".to_string(),
            attr: None,
        };
        let before = SymbolSnapshot {
            files: HashMap::new(),
            total: 5,
        };
        let after = SymbolSnapshot {
            files: HashMap::new(),
            total: 5,
        };
        let result = compare_snapshots(&before, &after, &check, Path::new("/tmp"));
        assert!(result.passed);
    }

    #[test]
    #[cfg(feature = "ast")]
    fn compare_snapshots_mismatch() {
        let check = VerifyCheck::SymbolCount {
            kind: "function".to_string(),
            attr: Some("test".to_string()),
        };
        let before = SymbolSnapshot {
            files: HashMap::new(),
            total: 10,
        };
        let after = SymbolSnapshot {
            files: HashMap::new(),
            total: 8,
        };
        let result = compare_snapshots(&before, &after, &check, Path::new("/tmp"));
        assert!(!result.passed);
        assert!(
            result.message.contains("before=10, after=8 (-2)"),
            "should show exact before/after and signed delta: {}",
            result.message
        );
        assert!(
            result.message.contains("function (attr=test)"),
            "should include kind label with attr: {}",
            result.message
        );
    }

    #[test]
    #[cfg(feature = "ast")]
    fn compare_snapshots_mismatch_shows_symbol_names_and_kinds() {
        let check = VerifyCheck::SymbolCount {
            kind: "function".to_string(),
            attr: None,
        };
        let before = SymbolSnapshot {
            files: HashMap::from([(
                PathBuf::from("/tmp/lib.rs"),
                vec![
                    SnappedSymbol {
                        name: "alpha".into(),
                        kind: symbols::SymbolKind::Function,
                    },
                    SnappedSymbol {
                        name: "beta".into(),
                        kind: symbols::SymbolKind::Function,
                    },
                ],
            )]),
            total: 2,
        };
        let after = SymbolSnapshot {
            files: HashMap::from([(
                PathBuf::from("/tmp/lib.rs"),
                vec![SnappedSymbol {
                    name: "alpha".into(),
                    kind: symbols::SymbolKind::Function,
                }],
            )]),
            total: 1,
        };
        let result = compare_snapshots(&before, &after, &check, Path::new("/tmp"));
        assert!(!result.passed);
        assert!(
            result.message.contains("fn 'beta'"),
            "should name the removed symbol with its kind: {}",
            result.message
        );
        assert!(
            result.message.contains("removed:"),
            "should label the removed symbols: {}",
            result.message
        );
    }

    #[test]
    #[cfg(feature = "ast")]
    fn unique_names_no_duplicates() {
        let snapshot = SymbolSnapshot {
            files: HashMap::from([(
                PathBuf::from("/tmp/test.rs"),
                vec![
                    SnappedSymbol {
                        name: "a".into(),
                        kind: symbols::SymbolKind::Function,
                    },
                    SnappedSymbol {
                        name: "b".into(),
                        kind: symbols::SymbolKind::Function,
                    },
                ],
            )]),
            total: 2,
        };
        let result = check_unique_names(&snapshot, Path::new("/tmp"));
        assert!(result.passed);
    }

    #[test]
    #[cfg(feature = "ast")]
    fn unique_names_with_duplicates() {
        let snapshot = SymbolSnapshot {
            files: HashMap::from([(
                PathBuf::from("/tmp/test.rs"),
                vec![
                    SnappedSymbol {
                        name: "foo".into(),
                        kind: symbols::SymbolKind::Function,
                    },
                    SnappedSymbol {
                        name: "foo".into(),
                        kind: symbols::SymbolKind::Function,
                    },
                ],
            )]),
            total: 2,
        };
        let result = check_unique_names(&snapshot, Path::new("/tmp"));
        assert!(!result.passed);
        assert!(result.message.contains("'foo' appears 2 times"));
    }

    #[test]
    #[cfg(feature = "ast")]
    fn unique_names_cross_file_duplicates() {
        let snapshot = SymbolSnapshot {
            files: HashMap::from([
                (
                    PathBuf::from("/tmp/a.rs"),
                    vec![SnappedSymbol {
                        name: "bar".into(),
                        kind: symbols::SymbolKind::Function,
                    }],
                ),
                (
                    PathBuf::from("/tmp/b.rs"),
                    vec![SnappedSymbol {
                        name: "bar".into(),
                        kind: symbols::SymbolKind::Function,
                    }],
                ),
            ]),
            total: 2,
        };
        let result = check_unique_names(&snapshot, Path::new("/tmp"));
        assert!(!result.passed, "{}", result.message);
        assert!(
            result.message.contains("multiple files") && result.message.contains("'bar'"),
            "cross-file collision must be reported: {}",
            result.message
        );
    }

    #[test]
    #[cfg(feature = "ast")]
    fn no_orphans_all_present() {
        let syms = vec![
            SnappedSymbol {
                name: "a".into(),
                kind: symbols::SymbolKind::Function,
            },
            SnappedSymbol {
                name: "b".into(),
                kind: symbols::SymbolKind::Function,
            },
        ];
        let before = SymbolSnapshot {
            files: HashMap::from([(PathBuf::from("/tmp/old.rs"), syms.clone())]),
            total: 2,
        };
        let after = SymbolSnapshot {
            files: HashMap::from([(PathBuf::from("/tmp/new.rs"), syms)]),
            total: 2,
        };
        let result = check_no_orphans(&before, &after, Path::new("/tmp"));
        assert!(result.passed);
    }

    #[test]
    #[cfg(feature = "ast")]
    fn no_orphans_missing_symbol() {
        let before = SymbolSnapshot {
            files: HashMap::from([(
                PathBuf::from("/tmp/old.rs"),
                vec![
                    SnappedSymbol {
                        name: "a".into(),
                        kind: symbols::SymbolKind::Function,
                    },
                    SnappedSymbol {
                        name: "b".into(),
                        kind: symbols::SymbolKind::Function,
                    },
                ],
            )]),
            total: 2,
        };
        let after = SymbolSnapshot {
            files: HashMap::from([(
                PathBuf::from("/tmp/new.rs"),
                vec![SnappedSymbol {
                    name: "a".into(),
                    kind: symbols::SymbolKind::Function,
                }],
            )]),
            total: 1,
        };
        let result = check_no_orphans(&before, &after, Path::new("/tmp"));
        assert!(!result.passed);
        assert!(result.message.contains("'b' not found"));
    }
}
