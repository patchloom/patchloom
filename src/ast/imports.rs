//! Import/use statement manipulation: add, remove, deduplicate.
//!
//! size-waiver: accepted single-domain bulk (policy #1408). Multi-language
//! import add/remove/dedupe plus empty-item peel; tests co-located; do not
//! split for LOC alone.

use super::Language;

/// Result of an imports operation.
#[derive(Debug)]
pub struct ImportsResult {
    /// The full file content after modification.
    pub content: String,
    /// Number of imports added.
    pub added: usize,
    /// Number of imports removed.
    pub removed: usize,
    /// Number of duplicates merged.
    pub deduped: usize,
}

/// An import statement found in source code.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ImportStatement {
    /// The full import text (e.g. "use std::io;").
    pub text: String,
    /// 1-based line number.
    pub line: usize,
}

/// List all import/use statements in source code.
///
/// Handles both single-line and multi-line import blocks. Multi-line imports
/// (e.g. `from x import (\n  A,\n  B\n)` or `use std::{A, B};`) are returned
/// as a single `ImportStatement` whose `text` is the joined block and whose
/// `line` is the first line of the block.
pub fn list_imports(source: &str, lang: Language) -> Vec<ImportStatement> {
    let lines: Vec<&str> = crate::ops::file::text_lines(source).collect();
    let mut imports = Vec::new();
    let mut i = 0;

    while i < lines.len() {
        let line = lines[i];
        if is_top_level_import(line, lang) {
            imports.push(ImportStatement {
                text: line.trim().to_string(),
                line: i + 1,
            });
            i += 1;
        } else if is_multiline_import_start(line, lang) {
            // Collect all lines until the closing delimiter
            let start = i;
            let mut block = String::from(line.trim());
            i += 1;
            while i < lines.len() {
                block.push('\n');
                block.push_str(lines[i].trim());
                if is_multiline_import_end(lines[i], lang) {
                    break;
                }
                i += 1;
            }
            imports.push(ImportStatement {
                text: block,
                line: start + 1,
            });
            i += 1;
        } else {
            i += 1;
        }
    }

    imports
}

/// Refuse empty / whitespace-only import items before `add_imports`.
/// Agents get `invalid_input` via the tx call site; library callers still
/// skip those items inside [`add_imports`] so a lone `;` is never written.
#[cfg_attr(
    not(any(feature = "cli", feature = "files", feature = "mcp")),
    allow(dead_code)
)]
pub(crate) fn reject_empty_import_items(items: &[String]) -> anyhow::Result<()> {
    if items.iter().any(|item| item.trim().is_empty()) {
        return Err(anyhow::Error::new(crate::exit::InvalidInputError {
            msg: "ast imports item must not be empty".into(),
        }));
    }
    Ok(())
}

/// Add import statements idempotently to source code.
///
/// Skips imports that already exist. A name already inside a multiline
/// `use`, a Go `import` block, or a parenthesized Python `from` counts
/// as existing. Inserts at the appropriate position (after existing
/// imports, or after module doc comments).
pub fn add_imports(source: &str, imports_to_add: &[String], lang: Language) -> ImportsResult {
    let eol = crate::write::detect_eol(source);
    let lines: Vec<&str> = crate::ops::file::text_lines(source).collect();
    let existing = list_imports(source, lang);
    let existing_texts: std::collections::HashSet<String> =
        existing.iter().map(|i| normalize_import(&i.text)).collect();
    let existing_names = import_keys_in(&existing, lang);

    let mut new_imports = Vec::new();
    for imp in imports_to_add {
        if imp.trim().is_empty() {
            continue;
        }
        let normalized = normalize_import(imp);
        if existing_texts.contains(&normalized)
            || names_already_present(&normalized, lang, &existing_names)
        {
            continue;
        }
        new_imports.push(format_import(imp, lang));
    }

    if new_imports.is_empty() {
        return ImportsResult {
            content: source.to_string(),
            added: 0,
            removed: 0,
            deduped: 0,
        };
    }

    let added = new_imports.len();

    // Find the insertion point: after the last existing import, or after
    // leading comments/doc attributes.
    let insert_after = find_import_insert_point(&lines, lang);

    let mut result = String::new();

    // None means "insert before the very first line"
    if insert_after.is_none() && !lines.is_empty() {
        for new_imp in &new_imports {
            result.push_str(new_imp);
            result.push_str(eol);
        }
        result.push_str(eol);
    }

    for (i, line) in lines.iter().enumerate() {
        result.push_str(line);
        result.push_str(eol);

        if insert_after == Some(i) {
            // If there were no imports before, add a blank line
            if existing.is_empty() && !line.is_empty() {
                result.push_str(eol);
            }
            for new_imp in &new_imports {
                result.push_str(new_imp);
                result.push_str(eol);
            }
        }
    }

    // Handle edge case: empty file
    if lines.is_empty() {
        for new_imp in &new_imports {
            result.push_str(new_imp);
            result.push_str(eol);
        }
    }

    // Preserve trailing newline behavior
    if !source.ends_with('\n') && result.ends_with('\n') {
        result.truncate(result.len() - eol.len());
    }

    ImportsResult {
        content: result,
        added,
        removed: 0,
        deduped: 0,
    }
}

/// Remove specific import statements from source code.
///
/// Handles both single-line imports and individual names within multi-line
/// import blocks. When all names in a multi-line block are removed, the
/// entire block is removed.
pub fn remove_imports(source: &str, imports_to_remove: &[String], lang: Language) -> ImportsResult {
    let eol = crate::write::detect_eol(source);
    let lines: Vec<&str> = crate::ops::file::text_lines(source).collect();
    let remove_set: std::collections::HashSet<String> = imports_to_remove
        .iter()
        .map(|i| normalize_import(i))
        .collect();
    // Also collect bare names for matching inside multi-line blocks
    let remove_names: std::collections::HashSet<&str> = imports_to_remove
        .iter()
        .map(|i| {
            let trimmed = i.trim().trim_end_matches(';').trim();
            // Extract just the name from "use std::io" -> "io", "import os" -> "os"
            trimmed
                .rsplit("::")
                .next()
                .or_else(|| trimmed.rsplit(' ').next())
                .or_else(|| trimmed.rsplit('.').next())
                .unwrap_or(trimmed)
        })
        .collect();

    let mut result = String::new();
    let mut removed = 0;
    let mut i = 0;

    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim();

        if is_top_level_import(line, lang) && remove_set.contains(&normalize_import(trimmed)) {
            removed += 1;
            i += 1;
            continue;
        }

        if is_multiline_import_start(line, lang) {
            // Collect the full block
            let block_start = i;
            let mut block_lines: Vec<&str> = vec![line];
            let mut terminated = false;
            i += 1;
            while i < lines.len() {
                block_lines.push(lines[i]);
                if is_multiline_import_end(lines[i], lang) {
                    terminated = true;
                    break;
                }
                i += 1;
            }
            i += 1;

            // If the block was never terminated, output all collected
            // lines without filtering to avoid silently dropping code.
            if !terminated {
                for bl in &block_lines {
                    result.push_str(bl);
                    result.push_str(eol);
                }
                continue;
            }

            // Check if any names in this block should be removed
            let block_text: String = block_lines
                .iter()
                .map(|l| l.trim())
                .collect::<Vec<_>>()
                .join("\n");
            let block_names = extract_names_from_block(&block_text);
            let names_to_remove: Vec<&str> = block_names
                .iter()
                .filter(|n| remove_names.contains(n.as_str()))
                .map(|n| n.as_str())
                .collect();

            if names_to_remove.is_empty() {
                // Keep entire block
                for bl in &block_lines {
                    result.push_str(bl);
                    result.push_str(eol);
                }
            } else if names_to_remove.len() == block_names.len() {
                // Remove entire block
                removed += names_to_remove.len();
            } else {
                // Remove individual names from the block
                let remove_name_set: std::collections::HashSet<&str> =
                    names_to_remove.iter().copied().collect();
                for bl in &block_lines {
                    let bt = bl.trim();
                    // Check if this line contains a name to remove
                    let line_name = bt.trim_end_matches(',').trim();
                    let base_name = line_name.split_whitespace().next().unwrap_or("");
                    let alias = line_name.split_whitespace().nth(2);
                    if (remove_name_set.contains(base_name)
                        || alias.is_some_and(|a| remove_name_set.contains(a)))
                        && bt != block_lines[0].trim()
                        && !is_multiline_import_end(bl, lang)
                    {
                        removed += 1;
                        continue;
                    }
                    result.push_str(bl);
                    result.push_str(eol);
                }
            }
            let _ = block_start; // suppress unused warning
            continue;
        }

        result.push_str(line);
        result.push_str(eol);
        i += 1;
    }

    // Preserve trailing newline behavior
    if !source.ends_with('\n') && result.ends_with('\n') {
        result.truncate(result.len() - eol.len());
    }

    ImportsResult {
        content: result,
        added: 0,
        removed,
        deduped: 0,
    }
}

/// Deduplicate import statements in source code.
pub fn dedupe_imports(source: &str, lang: Language) -> ImportsResult {
    let eol = crate::write::detect_eol(source);
    let lines: Vec<&str> = crate::ops::file::text_lines(source).collect();
    let mut seen = std::collections::HashSet::new();
    let mut result = String::new();
    let mut deduped = 0;

    for line in &lines {
        let trimmed = line.trim();
        if is_top_level_import(line, lang) {
            let normalized = normalize_import(trimmed);
            if seen.contains(&normalized) {
                deduped += 1;
                continue;
            }
            seen.insert(normalized);
        }
        result.push_str(line);
        result.push_str(eol);
    }

    // Preserve trailing newline behavior
    if !source.ends_with('\n') && result.ends_with('\n') {
        result.truncate(result.len() - eol.len());
    }

    ImportsResult {
        content: result,
        added: 0,
        removed: 0,
        deduped,
    }
}

/// Check if a line is a top-level import (no leading whitespace).
///
/// Scoped imports inside function bodies, impl blocks, or modules are
/// indented and should not be treated as top-level imports.
fn is_top_level_import(line: &str, lang: Language) -> bool {
    let first = line.as_bytes().first().copied().unwrap_or(b' ');
    if first == b' ' || first == b'\t' {
        return false;
    }
    is_import_line(line.trim(), lang)
}

/// Check if a line is a complete single-line import/use statement.
fn is_import_line(trimmed: &str, lang: Language) -> bool {
    match lang {
        Language::Rust => {
            (trimmed.starts_with("use ")
                || trimmed.starts_with("pub use ")
                || trimmed.starts_with("pub(crate) use ")
                || trimmed.starts_with("pub(super) use "))
                && trimmed.ends_with(';')
        }
        Language::Python => {
            // Single-line only: `import x` or `from x import y` (no trailing paren)
            (trimmed.starts_with("import ") || trimmed.starts_with("from "))
                && !trimmed.ends_with('(')
        }
        Language::TypeScript | Language::JavaScript => {
            trimmed.starts_with("import ") && !trimmed.ends_with('{')
        }
        Language::Go => {
            // Only `import "path"` or `import name "path"`, NOT bare quoted strings
            trimmed.starts_with("import ") && !trimmed.ends_with('(')
        }
        Language::Java | Language::Kotlin => trimmed.starts_with("import "),
        _ => trimmed.starts_with("import ") || trimmed.starts_with("use "),
    }
}

/// Check if a line starts a multi-line import block (opening delimiter present,
/// closing delimiter absent). Only matches top-level lines (no leading whitespace).
fn is_multiline_import_start(line: &str, lang: Language) -> bool {
    let first = line.as_bytes().first().copied().unwrap_or(b' ');
    if first == b' ' || first == b'\t' {
        return false;
    }
    let trimmed = line.trim();
    match lang {
        Language::Python => {
            // `from x import (` without closing `)`
            trimmed.starts_with("from ") && trimmed.ends_with('(') && !trimmed.contains(')')
        }
        Language::Rust => {
            // `use std::{` or `pub use x::{` without closing `};`
            (trimmed.starts_with("use ")
                || trimmed.starts_with("pub use ")
                || trimmed.starts_with("pub(crate) use ")
                || trimmed.starts_with("pub(super) use "))
                && trimmed.contains('{')
                && !trimmed.ends_with(';')
        }
        Language::TypeScript | Language::JavaScript => {
            // `import {` or `import type {` without closing `}`
            trimmed.starts_with("import ") && trimmed.ends_with('{')
        }
        Language::Go => {
            // `import (` without closing `)`
            trimmed == "import (" || (trimmed.starts_with("import") && trimmed.ends_with('('))
        }
        _ => false,
    }
}

/// Check if a line closes a multi-line import block.
///
/// Uses `starts_with` instead of exact/ends_with so trailing comments
/// (e.g. `} // end imports`) are not missed (#1181).
fn is_multiline_import_end(line: &str, lang: Language) -> bool {
    let trimmed = line.trim();
    match lang {
        Language::Python => trimmed.starts_with(')'),
        Language::Rust => trimmed.starts_with("};"),
        Language::TypeScript | Language::JavaScript => {
            trimmed.starts_with('}') || trimmed.contains("} from")
        }
        Language::Go => trimmed.starts_with(')'),
        _ => false,
    }
}

/// Normalize an import statement for comparison (strip trailing semicolons, whitespace).
fn normalize_import(import: &str) -> String {
    import.trim().trim_end_matches(';').trim().to_string()
}

/// One imported name. `alias` is empty when `as` was absent or equaled `leaf`.
/// Go and Python `import` store an empty leaf. Rust never does.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct ImportKey {
    kind: String,
    path: Vec<String>,
    leaf: String,
    alias: String,
}

fn import_keys_in(
    existing: &[ImportStatement],
    lang: Language,
) -> std::collections::HashSet<ImportKey> {
    let mut keys = std::collections::HashSet::new();
    for imp in existing {
        let Some(found) = import_keys(&normalize_import(&imp.text), lang) else {
            continue;
        };
        keys.extend(found);
    }
    keys
}

fn names_already_present(
    import: &str,
    lang: Language,
    existing: &std::collections::HashSet<ImportKey>,
) -> bool {
    match import_keys(import, lang) {
        Some(keys) if !keys.is_empty() => keys.iter().all(|key| existing.contains(key)),
        _ => false,
    }
}

/// Block comments and unbalanced delimiters fall back to full-text equality.
///
/// Line comments are removed first. A `{` or `"` inside `//` or `#` must not
/// make a real import look unbalanced.
fn import_keys(import: &str, lang: Language) -> Option<Vec<ImportKey>> {
    let stripped = match lang {
        Language::Python => strip_python_comments(import),
        Language::Rust | Language::Go => strip_line_comments(import),
        _ => return None,
    };
    if stripped.contains("/*") || stripped.contains("*/") || !delimiters_balanced(&stripped) {
        return None;
    }
    match lang {
        Language::Rust => rust_use_keys(&stripped),
        Language::Go => go_import_keys(&stripped),
        Language::Python => python_import_keys(&stripped),
        _ => None,
    }
}

fn delimiters_balanced(s: &str) -> bool {
    let mut brace = 0i32;
    let mut paren = 0i32;
    let mut bracket = 0i32;
    let mut quote: Option<char> = None;
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if let Some(q) = quote {
            if q == '"' && c == '\\' {
                chars.next();
                continue;
            }
            if c == q {
                quote = None;
            }
            continue;
        }
        match c {
            '"' | '`' => quote = Some(c),
            '{' => brace += 1,
            '}' => {
                brace -= 1;
                if brace < 0 {
                    return false;
                }
            }
            '(' => paren += 1,
            ')' => {
                paren -= 1;
                if paren < 0 {
                    return false;
                }
            }
            '[' => bracket += 1,
            ']' => {
                bracket -= 1;
                if bracket < 0 {
                    return false;
                }
            }
            _ => {}
        }
    }
    quote.is_none() && brace == 0 && paren == 0 && bracket == 0
}

fn rust_use_keys(import: &str) -> Option<Vec<ImportKey>> {
    let import = strip_line_comments(import);
    let import = import.trim().trim_end_matches(';').trim();
    let (vis, rest) = split_rust_vis(import)?;
    let tree = rest.trim().trim_end_matches(';').trim();
    let tree = tree.strip_prefix("use ")?.trim();
    if tree.is_empty() {
        return None;
    }
    let kind = if vis.is_empty() {
        "rust".to_string()
    } else {
        format!("rust:{vis}")
    };
    let mut keys = Vec::new();
    parse_use_tree(tree, &[], &kind, &mut keys)?;
    if keys.is_empty() { None } else { Some(keys) }
}

fn split_rust_vis(text: &str) -> Option<(String, &str)> {
    let text = text.trim();
    if let Some(rest) = text.strip_prefix("pub(") {
        let end = rest.find(')')?;
        let inside = &rest[..end];
        if inside.is_empty()
            || !inside
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == ':' || c == ' ')
        {
            return None;
        }
        let after = rest[end + 1..].trim_start();
        if !after.starts_with("use ") {
            return None;
        }
        return Some((format!("pub({inside})"), after));
    }
    if let Some(rest) = text.strip_prefix("pub ") {
        if rest.starts_with("use ") {
            return Some(("pub".to_string(), rest));
        }
        return None;
    }
    if text.starts_with("use ") {
        return Some((String::new(), text));
    }
    None
}

enum UseShape<'a> {
    Plain,
    Grouped { before: &'a str, inner: &'a str },
}

fn use_shape(s: &str) -> Option<UseShape<'_>> {
    let mut depth = 0i32;
    let mut open = None;
    for (i, c) in s.char_indices() {
        match c {
            '{' => {
                if depth == 0 {
                    open = Some(i);
                }
                depth += 1;
            }
            '}' => {
                depth -= 1;
                if depth < 0 {
                    return None;
                }
                if depth == 0 {
                    let start = open?;
                    if !s[i + 1..].trim().is_empty() {
                        return None;
                    }
                    return Some(UseShape::Grouped {
                        before: s[..start].trim(),
                        inner: &s[start + 1..i],
                    });
                }
            }
            _ => {}
        }
    }
    if depth == 0 {
        Some(UseShape::Plain)
    } else {
        None
    }
}

fn parse_use_tree(
    input: &str,
    prefix: &[String],
    kind: &str,
    out: &mut Vec<ImportKey>,
) -> Option<()> {
    let input = input.trim();
    if input.is_empty() {
        return Some(());
    }
    match use_shape(input)? {
        UseShape::Grouped { before, inner } => {
            let before = before.trim().trim_end_matches("::").trim();
            let mut path = prefix.to_vec();
            if !before.is_empty() {
                path.extend(split_rust_path(before)?);
            }
            let mut any = false;
            for part in split_top_level(inner, ',')? {
                let part = part.trim();
                if part.is_empty() {
                    continue;
                }
                any = true;
                parse_use_tree(part, &path, kind, out)?;
            }
            if any { Some(()) } else { None }
        }
        UseShape::Plain => {
            if let Some(path) = glob_path(input) {
                return push_rust_glob(path, prefix, kind, out);
            }
            if let Some((name, alias)) = split_as(input) {
                return push_rust_name(name, alias, prefix, kind, out);
            }
            push_rust_name(input, "", prefix, kind, out)
        }
    }
}

fn glob_path(s: &str) -> Option<&str> {
    let s = s.trim();
    if s == "*" {
        return Some("");
    }
    let path = s.strip_suffix("::*")?.trim();
    if path.is_empty() { None } else { Some(path) }
}

fn push_rust_glob(
    path: &str,
    prefix: &[String],
    kind: &str,
    out: &mut Vec<ImportKey>,
) -> Option<()> {
    let mut segs = prefix.to_vec();
    if !path.is_empty() {
        segs.extend(split_rust_path(path)?);
    }
    if segs.is_empty() {
        return None;
    }
    out.push(ImportKey {
        kind: kind.to_string(),
        path: segs,
        leaf: "*".to_string(),
        alias: String::new(),
    });
    Some(())
}

/// `foo::self` is the same name as `foo`. Drop a trailing `self`, then the
/// last segment is the leaf.
fn push_rust_name(
    name: &str,
    alias: &str,
    prefix: &[String],
    kind: &str,
    out: &mut Vec<ImportKey>,
) -> Option<()> {
    let mut segs = prefix.to_vec();
    segs.extend(split_rust_path(name)?);
    if segs.len() > 1 && segs.last().is_some_and(|seg| seg == "self") {
        segs.pop();
    }
    let leaf = segs.pop()?;
    if leaf.is_empty() {
        return None;
    }
    let alias = alias.trim();
    let alias = if alias.is_empty() || alias == leaf {
        String::new()
    } else if is_ident(alias) {
        alias.to_string()
    } else {
        return None;
    };
    out.push(ImportKey {
        kind: kind.to_string(),
        path: segs,
        leaf,
        alias,
    });
    Some(())
}

fn split_rust_path(path: &str) -> Option<Vec<String>> {
    let path = path.trim();
    if path.is_empty() {
        return None;
    }
    let mut segs = Vec::new();
    for seg in path.split("::") {
        let seg = seg.trim();
        if !is_ident(seg) {
            return None;
        }
        segs.push(seg.to_string());
    }
    Some(segs)
}

fn split_as(s: &str) -> Option<(&str, &str)> {
    let (name, alias) = s.trim().split_once(" as ")?;
    let name = name.trim();
    let alias = alias.trim();
    if name.is_empty() || alias.is_empty() || alias.contains(" as ") {
        return None;
    }
    Some((name, alias))
}

fn go_import_keys(import: &str) -> Option<Vec<ImportKey>> {
    let import = import.trim().trim_end_matches(';').trim();
    let rest = import.strip_prefix("import")?.trim_start();
    let owned;
    let body = if let Some(inner) = rest.strip_prefix('(') {
        let end = inner.rfind(')')?;
        if !inner[end + 1..].trim().is_empty() {
            return None;
        }
        owned = inner[..end].to_string();
        owned.as_str()
    } else {
        rest
    };
    let mut keys = Vec::new();
    for line in body.split([';', '\n']) {
        let line = strip_unquoted_line_comment(line)
            .trim()
            .trim_end_matches(',')
            .trim();
        if line.is_empty() {
            continue;
        }
        keys.push(parse_go_spec(line)?);
    }
    if keys.is_empty() { None } else { Some(keys) }
}

/// The quoted path is one segment. `.` and `_` are aliases, not the bare import.
fn parse_go_spec(spec: &str) -> Option<ImportKey> {
    let spec = spec.trim();
    let (alias, quoted) = if spec.starts_with('"') || spec.starts_with('`') {
        ("", spec)
    } else {
        let mut parts = spec.split_whitespace();
        let alias = parts.next()?;
        let quoted = parts.next()?;
        if parts.next().is_some() {
            return None;
        }
        if alias != "." && alias != "_" && !is_ident(alias) {
            return None;
        }
        (alias, quoted)
    };
    let path = unquote(quoted)?;
    if path.is_empty() {
        return None;
    }
    Some(ImportKey {
        kind: "go".to_string(),
        path: vec![path],
        leaf: String::new(),
        alias: alias.to_string(),
    })
}

fn unquote(s: &str) -> Option<String> {
    let s = s.trim();
    let q = s.chars().next()?;
    if q != '"' && q != '`' {
        return None;
    }
    let inner = s[q.len_utf8()..].strip_suffix(q)?;
    if inner.contains(q) {
        return None;
    }
    Some(inner.to_string())
}

fn python_import_keys(import: &str) -> Option<Vec<ImportKey>> {
    let import = strip_python_comments(import);
    let import = import.trim().trim_end_matches(';').trim();
    if let Some(rest) = import.strip_prefix("import ") {
        return python_plain_imports(rest.trim());
    }
    if let Some(rest) = import.strip_prefix("from ") {
        return python_from_imports(rest.trim());
    }
    None
}

fn python_plain_imports(rest: &str) -> Option<Vec<ImportKey>> {
    let mut keys = Vec::new();
    for part in split_top_level(rest, ',')? {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let (name, alias) = match split_as(part) {
            Some(pair) => pair,
            None => (part, ""),
        };
        if !alias.is_empty() && !is_ident(alias) {
            return None;
        }
        keys.push(ImportKey {
            kind: "py-import".to_string(),
            path: split_py_module(name)?,
            leaf: String::new(),
            alias: alias.to_string(),
        });
    }
    if keys.is_empty() { None } else { Some(keys) }
}

fn python_from_imports(rest: &str) -> Option<Vec<ImportKey>> {
    let (module, names) = rest.split_once(" import ")?;
    let path = split_py_module(module)?;
    let inner = paren_list(names.trim())?;
    let mut keys = Vec::new();
    for part in split_top_level(inner, ',')? {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let (name, alias) = match split_as(part) {
            Some(pair) => pair,
            None => (part, ""),
        };
        if name == "*" {
            if !alias.is_empty() {
                return None;
            }
            keys.push(ImportKey {
                kind: "py-from".to_string(),
                path: path.clone(),
                leaf: "*".to_string(),
                alias: String::new(),
            });
            continue;
        }
        if !is_ident(name) || (!alias.is_empty() && !is_ident(alias)) {
            return None;
        }
        let alias = if alias.is_empty() || alias == name {
            String::new()
        } else {
            alias.to_string()
        };
        keys.push(ImportKey {
            kind: "py-from".to_string(),
            path: path.clone(),
            leaf: name.to_string(),
            alias,
        });
    }
    if keys.is_empty() { None } else { Some(keys) }
}

fn paren_list(names: &str) -> Option<&str> {
    if let Some(rest) = names.strip_prefix('(') {
        let end = rest.rfind(')')?;
        if rest[end + 1..].trim().is_empty() {
            Some(rest[..end].trim())
        } else {
            None
        }
    } else if names.contains('(') || names.contains(')') {
        None
    } else {
        Some(names)
    }
}

fn split_py_module(module: &str) -> Option<Vec<String>> {
    let module = module.trim();
    if module.is_empty() {
        return None;
    }
    let mut segs = Vec::new();
    let mut rest = module;
    while let Some(next) = rest.strip_prefix('.') {
        segs.push(".".to_string());
        rest = next;
    }
    if rest.is_empty() {
        return if segs.is_empty() { None } else { Some(segs) };
    }
    for part in rest.split('.') {
        if !is_ident(part) {
            return None;
        }
        segs.push(part.to_string());
    }
    Some(segs)
}

fn split_top_level(s: &str, sep: char) -> Option<Vec<&str>> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut brace = 0i32;
    let mut paren = 0i32;
    let mut bracket = 0i32;
    let mut quote: Option<char> = None;
    for (i, c) in s.char_indices() {
        if let Some(q) = quote {
            if c == q {
                quote = None;
            }
            continue;
        }
        match c {
            '"' | '`' => quote = Some(c),
            '{' => brace += 1,
            '}' => brace -= 1,
            '(' => paren += 1,
            ')' => paren -= 1,
            '[' => bracket += 1,
            ']' => bracket -= 1,
            c if c == sep && brace == 0 && paren == 0 && bracket == 0 => {
                parts.push(&s[start..i]);
                start = i + c.len_utf8();
            }
            _ => {}
        }
        if brace < 0 || paren < 0 || bracket < 0 {
            return None;
        }
    }
    if quote.is_some() {
        return None;
    }
    parts.push(&s[start..]);
    Some(parts)
}

fn is_ident(seg: &str) -> bool {
    let seg = match seg.strip_prefix("r#") {
        Some(rest) => rest,
        None => seg,
    };
    let mut chars = seg.chars();
    match chars.next() {
        Some(c) if c == '_' || c.is_ascii_alphabetic() => {}
        _ => return false,
    }
    chars.all(|c| c == '_' || c.is_ascii_alphanumeric())
}

fn strip_line_comments(s: &str) -> String {
    let mut out = String::new();
    for line in s.split_inclusive('\n') {
        let (body, newline) = line_body(line);
        out.push_str(strip_unquoted_line_comment(body));
        if newline {
            out.push('\n');
        }
    }
    out
}

fn strip_python_comments(s: &str) -> String {
    let mut out = String::new();
    for line in s.split_inclusive('\n') {
        let (body, newline) = line_body(line);
        let code = match body.find('#') {
            Some(i) => body[..i].trim_end(),
            None => body.trim_end(),
        };
        out.push_str(code);
        if newline {
            out.push('\n');
        }
    }
    out
}

fn line_body(line: &str) -> (&str, bool) {
    match line.strip_suffix('\n') {
        Some(body) => (body, true),
        None => (line, false),
    }
}

fn strip_unquoted_line_comment(line: &str) -> &str {
    let mut quote: Option<char> = None;
    let mut chars = line.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if let Some(q) = quote {
            if c == q {
                quote = None;
            }
            continue;
        }
        if c == '"' || c == '`' {
            quote = Some(c);
            continue;
        }
        if c == '/' && chars.peek().is_some_and(|(_, next)| *next == '/') {
            return line[..i].trim_end();
        }
    }
    line
}

/// Extract individual imported names from a multi-line import block.
///
/// For `from x import (\n  A,\n  B\n)` returns `["A", "B"]`.
/// For `use std::{HashMap, HashSet};` returns `["HashMap", "HashSet"]`.
fn extract_names_from_block(block: &str) -> Vec<String> {
    let mut names = Vec::new();
    // Find content between delimiters: ( ), { }
    let inner = if let Some(start) = block.find('(') {
        let end = block.rfind(')').unwrap_or(block.len());
        &block[start + 1..end]
    } else if let Some(start) = block.find('{') {
        let end = block.rfind('}').unwrap_or(block.len());
        &block[start + 1..end]
    } else {
        return names;
    };
    // Split on commas and newlines to handle both styles
    for part in inner.split([',', '\n']) {
        let name = part.trim();
        if name.is_empty() {
            continue;
        }
        // Handle `Name as Alias` or just `Name`
        let base = name.split_whitespace().next().unwrap_or("");
        // Strip surrounding quotes (Go import paths: "fmt")
        let base = base.trim_matches('"').trim_matches('\'');
        if !base.is_empty() {
            names.push(base.to_string());
        }
        // Also include aliases so removal by alias name works (e.g. "ClassA as A" → also push "A")
        let mut words = name.split_whitespace();
        if let (Some(_), Some(kw), Some(alias)) = (words.next(), words.next(), words.next())
            && kw.eq_ignore_ascii_case("as")
        {
            names.push(alias.to_string());
        }
    }
    names
}

/// Format an import for insertion, ensuring it has proper syntax.
fn format_import(import: &str, lang: Language) -> String {
    let trimmed = import.trim();
    match lang {
        Language::Rust => {
            if trimmed.ends_with(';') {
                trimmed.to_string()
            } else {
                format!("{trimmed};")
            }
        }
        _ => trimmed.to_string(),
    }
}

/// Find the 0-based line index after which new imports should be inserted.
///
/// Returns `None` when imports should go before the very first line
/// (e.g. file starts directly with code, no leading comments).
fn find_import_insert_point(lines: &[&str], lang: Language) -> Option<usize> {
    // Strategy: find the last import line. If none, find the end of leading
    // comments/doc attributes.
    let mut last_import_line = None;

    let mut i = 0;
    while i < lines.len() {
        if is_top_level_import(lines[i], lang) {
            last_import_line = Some(i);
            i += 1;
        } else if is_multiline_import_start(lines[i], lang) {
            // Scan forward to find the end of the multi-line block
            i += 1;
            while i < lines.len() {
                if is_multiline_import_end(lines[i], lang) {
                    last_import_line = Some(i);
                    break;
                }
                i += 1;
            }
            i += 1;
        } else {
            i += 1;
        }
    }

    if let Some(idx) = last_import_line {
        return Some(idx);
    }

    // No existing imports: insert after leading comments, doc strings, shebang,
    // blank lines, and module-level attributes.
    for (i, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty()
            || trimmed.starts_with("//")
            || (trimmed.starts_with('#')
                && (trimmed.starts_with("#!/")  // shebang (all languages)
                    || trimmed.starts_with("#!["  ) // Rust inner/crate attributes
                    || matches!(lang, Language::Python | Language::Ruby | Language::Shell)))
            || trimmed.starts_with("/*")
            || trimmed.starts_with('*')
            || trimmed.starts_with("*/")
            || trimmed.starts_with("\"\"\"")
            || trimmed.starts_with("'''")
        {
            continue;
        }
        // First non-comment, non-blank line: insert before it.
        // When i == 0 (file starts directly with code), return None
        // to signal "insert before the first line".
        return if i > 0 { Some(i - 1) } else { None };
    }

    // All comments/blank lines: insert at end
    Some(if lines.is_empty() { 0 } else { lines.len() - 1 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_rust_imports() {
        let source = "use std::io;\nuse std::fs;\n\nfn main() {}\n";
        let imports = list_imports(source, Language::Rust);
        assert_eq!(imports.len(), 2);
        assert_eq!(imports[0].text, "use std::io;");
        assert_eq!(imports[0].line, 1);
        assert_eq!(imports[1].text, "use std::fs;");
    }

    #[test]
    fn add_rust_import() {
        let source = "use std::io;\n\nfn main() {}\n";
        let result = add_imports(source, &["use std::fs".into()], Language::Rust);
        assert_eq!(result.added, 1);
        assert!(result.content.contains("use std::fs;"));
        assert!(result.content.contains("use std::io;"));
    }

    #[test]
    fn add_import_idempotent() {
        let source = "use std::io;\n\nfn main() {}\n";
        let result = add_imports(source, &["use std::io;".into()], Language::Rust);
        assert_eq!(result.added, 0);
        assert_eq!(result.content, source);
    }

    #[test]
    fn remove_rust_import() {
        let source = "use std::io;\nuse std::fs;\n\nfn main() {}\n";
        let result = remove_imports(source, &["use std::io".into()], Language::Rust);
        assert_eq!(result.removed, 1);
        assert!(!result.content.contains("use std::io"));
        assert!(result.content.contains("use std::fs;"));
    }

    #[test]
    fn dedupe_rust_imports() {
        let source = "use std::io;\nuse std::fs;\nuse std::io;\n\nfn main() {}\n";
        let result = dedupe_imports(source, Language::Rust);
        assert_eq!(result.deduped, 1);
        let count = result.content.matches("use std::io;").count();
        assert_eq!(count, 1);
    }

    #[test]
    fn add_python_import() {
        let source = "import os\n\ndef main():\n    pass\n";
        let result = add_imports(source, &["import sys".into()], Language::Python);
        assert_eq!(result.added, 1);
        assert!(result.content.contains("import sys"));
    }

    #[test]
    fn add_typescript_import() {
        let source = "import { foo } from 'bar';\n\nconst x = 1;\n";
        let result = add_imports(
            source,
            &["import { baz } from 'qux';".into()],
            Language::TypeScript,
        );
        assert_eq!(result.added, 1);
        assert!(result.content.contains("import { baz } from 'qux'"));
    }

    #[test]
    fn add_import_to_empty_file() {
        let source = "";
        let result = add_imports(source, &["use std::io;".into()], Language::Rust);
        assert_eq!(result.added, 1);
        assert!(result.content.contains("use std::io;"));
    }

    #[test]
    fn add_import_file_starts_with_code_no_comments() {
        // When a file starts directly with code (no comments, blanks, or
        // existing imports), the new import must be placed BEFORE the code.
        let source = "fn main() {}\n";
        let result = add_imports(source, &["use std::io".into()], Language::Rust);
        assert_eq!(result.added, 1);
        let lines: Vec<&str> = result.content.lines().collect();
        let import_pos = lines
            .iter()
            .position(|l| l.contains("use std::io"))
            .unwrap();
        let code_pos = lines.iter().position(|l| l.contains("fn main")).unwrap();
        assert!(
            import_pos < code_pos,
            "import (line {import_pos}) must appear before code (line {code_pos}): {:?}",
            lines,
        );
    }

    #[test]
    fn list_python_imports() {
        let source = "import os\nfrom pathlib import Path\n\ndef main():\n    pass\n";
        let imports = list_imports(source, Language::Python);
        assert_eq!(imports.len(), 2);
    }

    #[test]
    fn scoped_use_not_treated_as_top_level() {
        // Scoped `use` inside a function body should be ignored by all import functions
        let source =
            "use std::io;\n\nfn main() {\n    use std::fmt;\n    println!(\"hello\");\n}\n";
        let imports = list_imports(source, Language::Rust);
        assert_eq!(imports.len(), 1, "scoped use should not be listed");
        assert_eq!(imports[0].text, "use std::io;");
    }

    #[test]
    fn add_import_not_inside_function() {
        // New imports must be inserted at the top level, not inside a function body
        let source =
            "use std::io;\n\nfn main() {\n    use std::fmt;\n    println!(\"hello\");\n}\n";
        let result = add_imports(source, &["use std::fs".into()], Language::Rust);
        assert_eq!(result.added, 1);
        // The new import should appear after the existing top-level import (line 1),
        // not after the scoped import inside main()
        let lines: Vec<&str> = result.content.lines().collect();
        let fs_line = lines
            .iter()
            .position(|l| l.trim() == "use std::fs;")
            .expect("use std::fs; should be present");
        let fn_line = lines
            .iter()
            .position(|l| l.trim().starts_with("fn main"))
            .expect("fn main should be present");
        assert!(
            fs_line < fn_line,
            "new import at line {} should be before fn main at line {}",
            fs_line,
            fn_line
        );
    }

    #[test]
    fn remove_import_ignores_scoped_use() {
        // remove_imports should not remove scoped `use` inside function bodies
        let source =
            "use std::fmt;\n\nfn main() {\n    use std::fmt;\n    println!(\"hello\");\n}\n";
        let result = remove_imports(source, &["use std::fmt".into()], Language::Rust);
        assert_eq!(result.removed, 1);
        // The scoped `use std::fmt;` inside main() should remain
        assert!(
            result.content.contains("    use std::fmt;"),
            "scoped use should be preserved: {}",
            result.content
        );
    }

    #[test]
    fn add_import_preserves_crlf() {
        let source = "use std::io;\r\n\r\nfn main() {}\r\n";
        let result = add_imports(source, &["use std::fs".into()], Language::Rust);
        assert_eq!(result.added, 1);
        let bytes = result.content.as_bytes();
        for (i, &b) in bytes.iter().enumerate() {
            if b == b'\n' {
                assert!(
                    i > 0 && bytes[i - 1] == b'\r',
                    "bare LF at byte {i} in: {:?}",
                    result.content
                );
            }
        }
    }

    #[test]
    fn remove_import_preserves_crlf() {
        let source = "use std::io;\r\nuse std::fs;\r\n\r\nfn main() {}\r\n";
        let result = remove_imports(source, &["use std::io".into()], Language::Rust);
        assert_eq!(result.removed, 1);
        let bytes = result.content.as_bytes();
        for (i, &b) in bytes.iter().enumerate() {
            if b == b'\n' {
                assert!(
                    i > 0 && bytes[i - 1] == b'\r',
                    "bare LF at byte {i} in: {:?}",
                    result.content
                );
            }
        }
    }

    #[test]
    fn dedupe_import_preserves_crlf() {
        let source = "use std::io;\r\nuse std::fs;\r\nuse std::io;\r\n\r\nfn main() {}\r\n";
        let result = dedupe_imports(source, Language::Rust);
        assert_eq!(result.deduped, 1);
        let bytes = result.content.as_bytes();
        for (i, &b) in bytes.iter().enumerate() {
            if b == b'\n' {
                assert!(
                    i > 0 && bytes[i - 1] == b'\r',
                    "bare LF at byte {i} in: {:?}",
                    result.content
                );
            }
        }
    }

    // ── multi-line import tests ──────────────────────────────────

    #[test]
    fn list_python_multiline_import() {
        let source = "from module import (\n    ClassA,\n    ClassB,\n    ClassC\n)\n\ndef main():\n    pass\n";
        let imports = list_imports(source, Language::Python);
        assert_eq!(imports.len(), 1, "multi-line import should be one entry");
        assert!(imports[0].text.contains("ClassA"));
        assert!(imports[0].text.contains("ClassC"));
        assert_eq!(imports[0].line, 1);
    }

    #[test]
    fn list_rust_multiline_use() {
        let source = "use std::collections::{\n    HashMap,\n    HashSet,\n    BTreeMap,\n};\n\nfn main() {}\n";
        let imports = list_imports(source, Language::Rust);
        assert_eq!(imports.len(), 1, "multi-line use should be one entry");
        assert!(imports[0].text.contains("HashMap"));
        assert!(imports[0].text.contains("BTreeMap"));
    }

    #[test]
    fn list_typescript_multiline_import() {
        let source = "import {\n    useState,\n    useEffect,\n    useCallback\n} from 'react';\n\nconst x = 1;\n";
        let imports = list_imports(source, Language::TypeScript);
        assert_eq!(imports.len(), 1, "multi-line import should be one entry");
        assert!(imports[0].text.contains("useState"));
        assert!(imports[0].text.contains("useCallback"));
    }

    #[test]
    fn list_go_import_block() {
        let source = "import (\n\t\"fmt\"\n\t\"os\"\n)\n\nfunc main() {}\n";
        let imports = list_imports(source, Language::Go);
        assert_eq!(imports.len(), 1, "Go import block should be one entry");
        assert!(imports[0].text.contains("fmt"));
        assert!(imports[0].text.contains("\"os\""));
    }

    #[test]
    fn go_string_literal_not_import() {
        // Go string literals inside function bodies should NOT be detected as imports
        let source =
            "package main\n\nimport \"fmt\"\n\nfunc main() {\n\tfmt.Println(\"hello\")\n}\n";
        let imports = list_imports(source, Language::Go);
        assert_eq!(imports.len(), 1, "only the real import should be listed");
        assert!(imports[0].text.contains("fmt"));
    }

    #[test]
    fn add_import_skips_existing_in_multiline_block() {
        // If `HashMap` is already in a multi-line use block, don't add it again
        let source = "use std::collections::{\n    HashMap,\n    HashSet,\n};\n\nfn main() {}\n";
        let _result = add_imports(
            source,
            &["use std::collections::HashMap".into()],
            Language::Rust,
        );
        // The existing import covers HashMap, so added should be 0 or the block should not be duplicated
        // Note: the current implementation checks normalized text, which won't match multi-line blocks
        // against single-line requests. This is a known limitation.
        // At minimum, adding a completely new import should work:
        let result2 = add_imports(source, &["use std::io".into()], Language::Rust);
        assert_eq!(result2.added, 1);
        assert!(result2.content.contains("use std::io;"));
    }

    #[test]
    fn remove_name_from_multiline_python() {
        let source = "from module import (\n    ClassA,\n    ClassB,\n    ClassC\n)\n\ndef main():\n    pass\n";
        let result = remove_imports(source, &["ClassB".into()], Language::Python);
        assert_eq!(result.removed, 1);
        assert!(!result.content.contains("ClassB"));
        assert!(result.content.contains("ClassA"));
        assert!(result.content.contains("ClassC"));
    }

    #[test]
    fn remove_entire_multiline_go_block() {
        let source = "import (\n\t\"fmt\"\n\t\"os\"\n)\n\nfunc main() {}\n";
        let result = remove_imports(source, &["fmt".into(), "os".into()], Language::Go);
        assert_eq!(result.removed, 2);
        assert!(!result.content.contains("import ("));
    }

    #[test]
    fn dedupe_ignores_scoped_use() {
        // A scoped `use` that duplicates a top-level `use` should NOT be removed
        let source =
            "use std::fmt;\n\nfn main() {\n    use std::fmt;\n    println!(\"hello\");\n}\n";
        let result = dedupe_imports(source, Language::Rust);
        assert_eq!(result.deduped, 0, "scoped use is not a duplicate");
        assert_eq!(result.content, source);
    }

    // ── bug-fix regression tests ─────────────────────────────────

    #[test]
    fn remove_imports_unterminated_block_preserves_code() {
        // A1: An opening `use std::collections::{` with no closing `};`
        // must not cause later code to be silently dropped.
        let source =
            "use std::collections::{\n    HashMap,\nfn main() {\n    let x = HashMap::new();\n}\n";
        let result = remove_imports(source, &["HashMap".into()], Language::Rust);
        assert!(
            result.content.contains("fn main()"),
            "code after unterminated block must be preserved: {}",
            result.content,
        );
        assert!(
            result.content.contains("HashMap"),
            "content inside unterminated block must not be filtered: {}",
            result.content,
        );
    }

    #[test]
    fn add_import_rust_attribute_not_separated() {
        // A2: A new import must NOT be inserted between #[cfg(test)] and its target.
        let source = "#[cfg(test)]\nmod tests {\n    fn test() {}\n}\n";
        let result = add_imports(source, &["use std::io".into()], Language::Rust);
        assert_eq!(result.added, 1);
        let lines: Vec<&str> = result.content.lines().collect();
        let import_pos = lines
            .iter()
            .position(|l| l.contains("use std::io"))
            .expect("import should be present");
        let attr_pos = lines
            .iter()
            .position(|l| l.contains("#[cfg(test)]"))
            .expect("attribute should be present");
        let mod_pos = lines
            .iter()
            .position(|l| l.contains("mod tests"))
            .expect("mod tests should be present");
        assert!(
            import_pos < attr_pos,
            "import (line {import_pos}) must be before attribute (line {attr_pos})",
        );
        assert!(
            attr_pos < mod_pos,
            "attribute (line {attr_pos}) must be directly before mod (line {mod_pos})",
        );
    }

    #[test]
    fn add_import_rust_inner_attribute_preserved() {
        // Rust inner attributes (#![...]) must be skipped when finding the insert
        // point, so imports go after them, not before.
        let source = "#![allow(dead_code)]\n\nfn main() {}\n";
        let result = add_imports(source, &["use std::io".into()], Language::Rust);
        assert_eq!(result.added, 1);
        let lines: Vec<&str> = result.content.lines().collect();
        let import_pos = lines
            .iter()
            .position(|l| l.contains("use std::io"))
            .expect("import should be present");
        let attr_pos = lines
            .iter()
            .position(|l| l.contains("#![allow(dead_code)]"))
            .expect("inner attribute should be present");
        assert!(
            import_pos > attr_pos,
            "import (line {import_pos}) must be after inner attribute (line {attr_pos})",
        );
    }

    #[test]
    fn ts_multiline_import_end_type_annotation() {
        // A3: A `}` inside a type annotation must not prematurely end the import.
        let source = "import {\n    useState,\n    Component, // has { props: {} } shape\n    useEffect\n} from 'react';\n\nconst x = 1;\n";
        let imports = list_imports(source, Language::TypeScript);
        assert_eq!(
            imports.len(),
            1,
            "multi-line import should be a single entry, not split by embedded braces: {imports:?}",
        );
        assert!(imports[0].text.contains("useEffect"));
    }

    #[test]
    fn add_import_after_multiline_block() {
        // A4: New imports must be placed after existing multi-line blocks.
        let source = "use std::collections::{\n    HashMap,\n    HashSet,\n};\n\nfn main() {}\n";
        let result = add_imports(source, &["use std::io".into()], Language::Rust);
        assert_eq!(result.added, 1);
        let lines: Vec<&str> = result.content.lines().collect();
        let block_end = lines
            .iter()
            .position(|l| l.trim() == "};")
            .expect("closing }; should be present");
        let new_import = lines
            .iter()
            .position(|l| l.contains("use std::io"))
            .expect("new import should be present");
        assert!(
            new_import > block_end,
            "new import (line {new_import}) must be after multi-line block end (line {block_end})",
        );
    }

    #[test]
    fn remove_imports_aliased_python() {
        // A5: Removing by alias name should work for `Name as Alias` imports.
        let source =
            "from module import (\n    ClassA as A,\n    ClassB,\n)\n\ndef main():\n    pass\n";
        let result = remove_imports(source, &["A".into()], Language::Python);
        assert_eq!(result.removed, 1);
        assert!(
            !result.content.contains("ClassA"),
            "ClassA as A should be removed: {}",
            result.content,
        );
        assert!(
            result.content.contains("ClassB"),
            "ClassB should be preserved: {}",
            result.content,
        );
    }

    #[test]
    fn multiline_import_end_with_trailing_comment_go() {
        // #1181: Closing `) // end` must be recognized as block end.
        let source = "import (\n\t\"fmt\"\n\t\"os\"\n) // end imports\n\nfunc main() {}\n";
        let imports = list_imports(source, Language::Go);
        // Go multi-line block is one import entry.
        assert_eq!(
            imports.len(),
            1,
            "should find 1 import block, got: {imports:?}"
        );
        // `func main()` must NOT be part of the import block.
        assert!(
            !imports[0].text.contains("func"),
            "function should not be treated as part of import block: {}",
            imports[0].text
        );
    }

    #[test]
    fn multiline_import_end_with_trailing_comment_rust() {
        // #1181: Closing `}; // collections` must be recognized as block end.
        let source = "use std::collections::{\n    HashMap,\n    HashSet,\n}; // collections\n\nfn main() {}\n";
        let imports = list_imports(source, Language::Rust);
        assert_eq!(imports.len(), 1, "should find 1 import block: {imports:?}");
        assert!(
            !imports[0].text.contains("fn main"),
            "function should not be part of import block: {}",
            imports[0].text
        );
    }

    #[test]
    fn add_imports_empty_item_does_not_insert_semicolon() {
        let source = "fn foo() { let x = 1; }\n";
        let result = add_imports(source, &[String::new()], Language::Rust);
        assert_eq!(result.added, 0, "empty item must not count as added");
        assert_eq!(
            result.content, source,
            "empty item must not insert a lone semicolon: {}",
            result.content
        );
    }

    #[test]
    fn reject_empty_import_items_is_invalid_input() {
        let err = reject_empty_import_items(&[String::new()])
            .expect_err("empty import item must be invalid_input");
        assert!(
            crate::exit::is_invalid_input(&err),
            "empty import item must classify as invalid_input: {err}"
        );
        assert!(
            err.to_string().contains("must not be empty"),
            "message must say must not be empty: {err}"
        );
        let err = reject_empty_import_items(&["   ".into()])
            .expect_err("whitespace-only import item must be invalid_input");
        assert!(
            crate::exit::is_invalid_input(&err),
            "whitespace-only import item must classify as invalid_input: {err}"
        );
        reject_empty_import_items(&["use std::io;".into()]).expect("non-empty item");
    }

    #[test]
    fn add_import_skips_name_already_in_multiline_block() {
        let source = "use std::collections::{\n    HashMap,\n    HashSet,\n};\n";
        let result = add_imports(
            source,
            &["use std::collections::HashMap".into()],
            Language::Rust,
        );
        assert_eq!(result.added, 0);
        assert_eq!(result.content, source);
        assert!(
            !result.content.contains("use std::collections::HashMap;"),
            "must not append a duplicate single-line import: {}",
            result.content
        );

        let result = add_imports(source, &["use std::io".into()], Language::Rust);
        assert_eq!(result.added, 1);
        assert!(result.content.contains("use std::io;"));
    }

    #[test]
    fn add_import_skips_name_when_comment_has_a_quote() {
        let source = "use std::collections::{\n    HashMap, // {\n    HashSet,\n};\n";
        let result = add_imports(
            source,
            &["use std::collections::HashMap".into()],
            Language::Rust,
        );
        assert_eq!(result.added, 0);
        assert_eq!(result.content, source);
    }

    #[test]
    fn add_import_name_match_rules() {
        let go = "import (\n\t\"fmt\"\n\t\"os\"\n)\n\nfunc main() {}\n";
        let result = add_imports(go, &["import \"fmt\"".into()], Language::Go);
        assert_eq!(result.added, 0);
        assert_eq!(result.content, go);
        let result = add_imports(go, &["import \"net\"".into()], Language::Go);
        assert_eq!(result.added, 1);
        assert!(result.content.contains("import \"net\""));

        let go_path = "import (\n\t\"net/http\"\n)\n";
        let result = add_imports(go_path, &["import \"net/http\"".into()], Language::Go);
        assert_eq!(result.added, 0);
        assert_eq!(result.content, go_path);
        let result = add_imports(go_path, &["import \"net\"".into()], Language::Go);
        assert_eq!(result.added, 1);

        let go_dot = "import (\n\t. \"fmt\"\n)\n";
        let result = add_imports(go_dot, &["import \"fmt\"".into()], Language::Go);
        assert_eq!(result.added, 1, "dot import is not the bare path");
        let result = add_imports(go_dot, &["import . \"fmt\"".into()], Language::Go);
        assert_eq!(result.added, 0);

        let go_blank = "import (\n\t_ \"fmt\"\n)\n";
        let result = add_imports(go_blank, &["import \"fmt\"".into()], Language::Go);
        assert_eq!(result.added, 1, "blank import is not the bare path");
        let result = add_imports(go_blank, &["import _ \"fmt\"".into()], Language::Go);
        assert_eq!(result.added, 0);

        let py = "from module import (\n    ClassA,\n    ClassB,\n)\n";
        let result = add_imports(py, &["from module import ClassA".into()], Language::Python);
        assert_eq!(result.added, 0);
        assert_eq!(result.content, py);
        let result = add_imports(py, &["from module import ClassD".into()], Language::Python);
        assert_eq!(result.added, 1);
        assert!(result.content.contains("from module import ClassD"));
        assert!(
            result
                .content
                .contains("from module import (\n    ClassA,\n    ClassB,\n)")
        );

        let py_alias = "from module import (\n    ClassA as A,\n)\n";
        let result = add_imports(
            py_alias,
            &["from module import ClassA".into()],
            Language::Python,
        );
        assert_eq!(result.added, 1, "aliased from-name is not the bare name");
        let result = add_imports(
            py_alias,
            &["from module import ClassA as A".into()],
            Language::Python,
        );
        assert_eq!(result.added, 0);

        let py_import = "import os\n";
        let result = add_imports(py_import, &["from os import path".into()], Language::Python);
        assert_eq!(result.added, 1, "import and from are different kinds");
        let result = add_imports(py, &["import module".into()], Language::Python);
        assert_eq!(result.added, 1, "from does not cover import");

        let aliased = "use std::collections::{HashMap as Map};\n";
        let result = add_imports(
            aliased,
            &["use std::collections::HashMap".into()],
            Language::Rust,
        );
        assert_eq!(result.added, 1, "HashMap as Map is not bare HashMap");
        let bare = "use std::collections::{HashMap};\n";
        let result = add_imports(
            bare,
            &["use std::collections::HashMap as Map".into()],
            Language::Rust,
        );
        assert_eq!(result.added, 1, "bare HashMap is not HashMap as Map");
        assert!(
            result
                .content
                .contains("use std::collections::HashMap as Map;")
        );
        assert!(result.content.contains("use std::collections::{HashMap};"));

        let same_alias = "use std::collections::HashMap as HashMap;\n";
        let result = add_imports(
            same_alias,
            &["use std::collections::HashMap".into()],
            Language::Rust,
        );
        assert_eq!(result.added, 0, "alias equal to the leaf is the bare name");

        let group = "use std::collections::{self, HashMap};\n";
        let result = add_imports(group, &["use std::collections".into()], Language::Rust);
        assert_eq!(result.added, 0);
        assert_eq!(result.content, group);
        let result = add_imports(
            group,
            &["use std::collections::self".into()],
            Language::Rust,
        );
        assert_eq!(result.added, 0);
        let result = add_imports(
            group,
            &["use std::collections::HashMap".into()],
            Language::Rust,
        );
        assert_eq!(result.added, 0);
        let result = add_imports(
            group,
            &["use std::collections::HashSet".into()],
            Language::Rust,
        );
        assert_eq!(result.added, 1);
        assert!(result.content.contains("use std::collections::HashSet;"));
        assert!(
            result
                .content
                .contains("use std::collections::{self, HashMap};")
        );

        let both = "use std::collections::{\n    HashMap,\n    HashSet,\n};\n";
        let result = add_imports(
            both,
            &["use std::collections::{HashMap, HashSet}".into()],
            Language::Rust,
        );
        assert_eq!(result.added, 0);
        let partial = "use std::collections::{\n    HashMap,\n};\n";
        let result = add_imports(
            partial,
            &["use std::collections::{HashMap, HashSet}".into()],
            Language::Rust,
        );
        assert_eq!(
            result.added, 1,
            "a missing name appends the whole statement"
        );
        assert!(
            result
                .content
                .contains("use std::collections::{HashMap, HashSet};")
        );
        assert!(
            result
                .content
                .contains("use std::collections::{\n    HashMap,\n};")
        );

        let renamed = "use std::collections::{self as coll};\n";
        let result = add_imports(renamed, &["use std::collections".into()], Language::Rust);
        assert_eq!(result.added, 1, "self as coll is not bare collections");
        let renamed_same = "use std::collections::{self as collections};\n";
        let result = add_imports(
            renamed_same,
            &["use std::collections".into()],
            Language::Rust,
        );
        assert_eq!(result.added, 0, "self as collections matches the bare path");
        assert_eq!(result.content, renamed_same);

        let glob = "use std::collections::{*};\n";
        let result = add_imports(glob, &["use std::collections::*".into()], Language::Rust);
        assert_eq!(result.added, 0, "the same glob is already present");
        let result = add_imports(
            glob,
            &["use std::collections::HashMap".into()],
            Language::Rust,
        );
        assert_eq!(result.added, 1, "a glob does not cover a named import");
        let result = add_imports(glob, &["use std::collections".into()], Language::Rust);
        assert_eq!(result.added, 1, "a glob does not cover the path itself");
        let result = add_imports(glob, &["use std::io::*".into()], Language::Rust);
        assert_eq!(result.added, 1, "a glob covers only that same glob");
        let named = "use std::collections::HashMap;\n";
        let result = add_imports(named, &["use std::collections::*".into()], Language::Rust);
        assert_eq!(result.added, 1, "a name does not cover a glob");

        let plain = "use std::io;\n";
        let result = add_imports(plain, &["use std::io".into()], Language::Rust);
        assert_eq!(result.added, 0, "identical single-line import still skips");
        assert_eq!(result.content, plain);

        let commented = "use std::collections::{\n    HashMap, /* keep */\n};\n";
        let result = add_imports(
            commented,
            &["use std::collections::HashMap".into()],
            Language::Rust,
        );
        assert_eq!(
            result.added, 1,
            "a block comment falls back to full-text equality"
        );

        let open = "use std::collections::{\n    HashMap,\nfn main() {\n    let x = 1;\n}\n";
        let result = add_imports(open, &["use std::io".into()], Language::Rust);
        assert_eq!(result.added, 1);
        assert!(result.content.contains("use std::io;"));
        assert!(result.content.contains("fn main()"));
        let result = add_imports(
            open,
            &["use std::collections::HashMap".into()],
            Language::Rust,
        );
        assert_eq!(
            result.added, 1,
            "an unterminated block does not count later lines as imports"
        );
        assert!(result.content.contains("fn main()"));
    }
}
