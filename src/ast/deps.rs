//! Dependency/import analysis using tree-sitter.
//!
//! size-waiver: accepted single-domain bulk (policy #1408). Multi-language
//! import extraction, including PHP use clauses; tests co-located; do not
//! split for LOC alone.

use std::path::Path;

use serde::Serialize;

use super::{Language, ParseFailure, try_parse_source};

/// A single import/dependency extracted from a file.
#[derive(Debug, Clone, Serialize)]
pub struct Import {
    /// The import path or module name.
    pub path: String,
    /// 1-based line number.
    pub line: usize,
    /// The raw import statement text.
    pub raw: String,
}

/// Extract imports from source code.
///
/// Returns an empty list if the language has no grammar, parsing fails,
/// or the parse deadline fires. Prefer [`extract_imports_or_timeout`] when
/// timeout must not look like "no imports".
pub fn extract_imports(source: &str, lang: Language) -> Vec<Import> {
    try_extract_imports(source, lang).unwrap_or_default()
}

/// Extract imports, mapping a parse deadline to [`crate::exit::ParseTimeoutError`].
///
/// Missing grammar is an empty list (same as [`extract_imports`]). Library
/// hosts that must distinguish a 5s parse deadline from "no imports"
/// should call this instead of [`extract_imports`] (#2445).
///
/// ```
/// use patchloom::ast::deps::extract_imports_or_timeout;
/// use patchloom::ast::Language;
///
/// let imports = extract_imports_or_timeout("use foo;", Language::Rust).unwrap();
/// assert_eq!(imports[0].path, "foo");
/// ```
pub fn extract_imports_or_timeout(source: &str, lang: Language) -> anyhow::Result<Vec<Import>> {
    match try_extract_imports(source, lang) {
        Ok(imports) => Ok(imports),
        Err(ParseFailure::DeadlineExceeded) => Err(crate::exit::ParseTimeoutError {
            msg: format!("parse deadline exceeded for {lang}"),
        }
        .into()),
        Err(ParseFailure::NoGrammar) => Ok(Vec::new()),
    }
}

/// Like [`extract_imports`], but distinguishes a parse deadline from
/// a missing grammar so sole-file callers can fail closed.
pub(crate) fn try_extract_imports(
    source: &str,
    lang: Language,
) -> Result<Vec<Import>, ParseFailure> {
    let (tree, _) = try_parse_source(source, lang)?;
    let mut imports = Vec::new();
    collect_imports(tree.root_node(), source, lang, &mut imports);
    Ok(imports)
}

/// Extract imports from a file.
///
/// Soft-skips missing grammar, binary, and invalid UTF-8 as an empty list.
/// Prefer [`extract_imports_from_file_or_timeout`] when a parse deadline
/// must not look like "no imports".
pub fn extract_imports_from_file(path: &Path, lang_hint: Option<Language>) -> Vec<Import> {
    try_extract_imports_from_file(path, lang_hint).unwrap_or_default()
}

/// Extract imports from a file, mapping a parse deadline to
/// [`crate::exit::ParseTimeoutError`].
///
/// Missing grammar, binary, and invalid UTF-8 stay an empty list (same
/// as [`extract_imports_from_file`]). Prefer this over
/// [`extract_imports_from_file`] when a host must not treat a parse
/// deadline as "no imports" (#2445).
pub fn extract_imports_from_file_or_timeout(
    path: &Path,
    lang_hint: Option<Language>,
) -> anyhow::Result<Vec<Import>> {
    match try_extract_imports_from_file(path, lang_hint) {
        Ok(imports) => Ok(imports),
        Err(ParseFailure::DeadlineExceeded) => Err(crate::exit::ParseTimeoutError {
            msg: format!("parse deadline exceeded for {}", path.display()),
        }
        .into()),
        Err(ParseFailure::NoGrammar) => Ok(Vec::new()),
    }
}

/// Like [`extract_imports_from_file`], but a parse deadline is
/// [`ParseFailure::DeadlineExceeded`] instead of an empty list.
pub(crate) fn try_extract_imports_from_file(
    path: &Path,
    lang_hint: Option<Language>,
) -> Result<Vec<Import>, ParseFailure> {
    let lang = lang_hint.unwrap_or_else(|| Language::from_path(path));
    if !lang.has_grammar() {
        return Ok(Vec::new());
    }
    // SoftSkip multi-path (#1894): binary / invalid UTF-8 → empty.
    let Some(source) = crate::files::read_text_file(path) else {
        return Ok(Vec::new());
    };
    try_extract_imports(&source, lang)
}

/// True when any `/`, `.`, or `::` segment of `path` equals `stem`.
///
/// Empty `stem` is never a match (would otherwise hit every import).
/// Callers are CLI `ast deps --reverse` and MCP `ast_deps` reverse
/// (`cli` / `mcp`). Pure `ast,files` embedders do not call this.
#[cfg_attr(not(any(feature = "cli", feature = "mcp")), allow(dead_code))]
pub(crate) fn import_path_refers_to_stem(path: &str, stem: &str) -> bool {
    if stem.is_empty() {
        return false;
    }
    path.split(['/', '.'])
        .flat_map(|seg| seg.split("::"))
        .any(|seg| seg == stem)
}

fn collect_imports(
    node: tree_sitter_lib::Node,
    source: &str,
    lang: Language,
    imports: &mut Vec<Import>,
) {
    match lang {
        Language::Rust => collect_rust_imports(node, source, imports),
        Language::Python => collect_python_imports(node, source, imports),
        Language::JavaScript | Language::TypeScript => collect_js_imports(node, source, imports),
        Language::Go => collect_go_imports(node, source, imports),
        Language::Java => collect_java_imports(node, source, imports),
        Language::C | Language::Cpp => collect_c_imports(node, source, imports),
        Language::Ruby => collect_ruby_imports(node, source, imports),
        Language::Php => collect_php_imports(node, source, imports),
        Language::CSharp => collect_csharp_imports(node, source, imports),
        Language::Shell => collect_shell_imports(node, source, imports),
        Language::Hcl => collect_hcl_imports(node, source, imports),
        _ => collect_generic_imports(node, source, imports),
    }
}

// ---------------------------------------------------------------------------
// Language-specific import extractors
// ---------------------------------------------------------------------------

fn collect_rust_imports(node: tree_sitter_lib::Node, source: &str, imports: &mut Vec<Import>) {
    if node.kind() == "use_declaration" || node.kind() == "extern_crate_declaration" {
        if let Ok(text) = node.utf8_text(source.as_bytes()) {
            let path = extract_path_from_text(text, &["use ", "extern crate "], &[';']);
            imports.push(Import {
                path,
                line: node.start_position().row + 1,
                raw: text.trim().to_string(),
            });
        }
        return;
    }
    // mod declarations with a body are not imports; only `mod foo;` is
    if node.kind() == "mod_item" {
        if let Ok(text) = node.utf8_text(source.as_bytes())
            && text.trim().ends_with(';')
        {
            let path = extract_path_from_text(text, &["mod "], &[';']);
            imports.push(Import {
                path,
                line: node.start_position().row + 1,
                raw: text.trim().to_string(),
            });
        }
        return;
    }

    let mut cursor = node.walk();
    if cursor.goto_first_child() {
        loop {
            collect_rust_imports(cursor.node(), source, imports);
            if !cursor.goto_next_sibling() {
                break;
            }
        }
    }
}

fn collect_python_imports(node: tree_sitter_lib::Node, source: &str, imports: &mut Vec<Import>) {
    if node.kind() == "import_statement" || node.kind() == "import_from_statement" {
        if let Ok(text) = node.utf8_text(source.as_bytes()) {
            // `from X import Y` must extract only the module path `X`, not
            // `X import Y`.  Strip the `from ` prefix, then truncate at
            // ` import `.  Plain `import X` just strips `import `.
            let path = if node.kind() == "import_from_statement" {
                let raw = extract_path_from_text(text, &["from "], &[]);
                match raw.find(" import ") {
                    Some(pos) => raw[..pos].to_string(),
                    None => raw,
                }
            } else {
                extract_path_from_text(text, &["import "], &[])
            };
            imports.push(Import {
                path,
                line: node.start_position().row + 1,
                raw: text.trim().to_string(),
            });
        }
        return;
    }

    let mut cursor = node.walk();
    if cursor.goto_first_child() {
        loop {
            collect_python_imports(cursor.node(), source, imports);
            if !cursor.goto_next_sibling() {
                break;
            }
        }
    }
}

fn collect_js_imports(node: tree_sitter_lib::Node, source: &str, imports: &mut Vec<Import>) {
    if node.kind() == "import_statement" {
        if let Ok(text) = node.utf8_text(source.as_bytes()) {
            let path = extract_quoted_string(text).unwrap_or_else(|| text.trim().to_string());
            imports.push(Import {
                path,
                line: node.start_position().row + 1,
                raw: text.trim().to_string(),
            });
        }
        return;
    }

    // Also check for require() calls
    if node.kind() == "call_expression" {
        if let Ok(text) = node.utf8_text(source.as_bytes())
            && text.starts_with("require(")
        {
            let path = extract_quoted_string(text).unwrap_or_else(|| text.trim().to_string());
            imports.push(Import {
                path,
                line: node.start_position().row + 1,
                raw: text.trim().to_string(),
            });
        }
        return;
    }

    let mut cursor = node.walk();
    if cursor.goto_first_child() {
        loop {
            collect_js_imports(cursor.node(), source, imports);
            if !cursor.goto_next_sibling() {
                break;
            }
        }
    }
}

fn collect_go_imports(node: tree_sitter_lib::Node, source: &str, imports: &mut Vec<Import>) {
    if node.kind() == "import_declaration" {
        // Go imports can have a single spec or multiple in parens
        let mut cursor = node.walk();
        if cursor.goto_first_child() {
            loop {
                let child = cursor.node();
                if child.kind() == "import_spec" || child.kind() == "import_spec_list" {
                    collect_go_import_specs(child, source, imports);
                } else if child.kind() == "interpreted_string_literal"
                    && let Ok(text) = child.utf8_text(source.as_bytes())
                {
                    let path = text.trim_matches('"').to_string();
                    imports.push(Import {
                        path,
                        line: child.start_position().row + 1,
                        raw: text.to_string(),
                    });
                }
                if !cursor.goto_next_sibling() {
                    break;
                }
            }
        }
        return;
    }

    let mut cursor = node.walk();
    if cursor.goto_first_child() {
        loop {
            collect_go_imports(cursor.node(), source, imports);
            if !cursor.goto_next_sibling() {
                break;
            }
        }
    }
}

fn collect_go_import_specs(node: tree_sitter_lib::Node, source: &str, imports: &mut Vec<Import>) {
    if node.kind() == "import_spec" {
        // Find the string literal child
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if child.kind() == "interpreted_string_literal"
                && let Ok(text) = child.utf8_text(source.as_bytes())
            {
                let path = text.trim_matches('"').to_string();
                imports.push(Import {
                    path,
                    line: child.start_position().row + 1,
                    raw: node
                        .utf8_text(source.as_bytes())
                        .unwrap_or_default()
                        .trim()
                        .to_string(),
                });
            }
        }
    } else {
        let mut cursor = node.walk();
        if cursor.goto_first_child() {
            loop {
                collect_go_import_specs(cursor.node(), source, imports);
                if !cursor.goto_next_sibling() {
                    break;
                }
            }
        }
    }
}

fn collect_java_imports(node: tree_sitter_lib::Node, source: &str, imports: &mut Vec<Import>) {
    if node.kind() == "import_declaration" {
        if let Ok(text) = node.utf8_text(source.as_bytes()) {
            let path = extract_path_from_text(text, &["import static ", "import "], &[';']);
            imports.push(Import {
                path,
                line: node.start_position().row + 1,
                raw: text.trim().to_string(),
            });
        }
        return;
    }

    let mut cursor = node.walk();
    if cursor.goto_first_child() {
        loop {
            collect_java_imports(cursor.node(), source, imports);
            if !cursor.goto_next_sibling() {
                break;
            }
        }
    }
}

fn collect_c_imports(node: tree_sitter_lib::Node, source: &str, imports: &mut Vec<Import>) {
    if node.kind() == "preproc_include" {
        if let Ok(text) = node.utf8_text(source.as_bytes()) {
            let path = if let Some(p) = extract_angle_bracket_path(text) {
                p
            } else {
                extract_quoted_string(text).unwrap_or_else(|| text.trim().to_string())
            };
            imports.push(Import {
                path,
                line: node.start_position().row + 1,
                raw: text.trim().to_string(),
            });
        }
        return;
    }

    let mut cursor = node.walk();
    if cursor.goto_first_child() {
        loop {
            collect_c_imports(cursor.node(), source, imports);
            if !cursor.goto_next_sibling() {
                break;
            }
        }
    }
}

fn collect_ruby_imports(node: tree_sitter_lib::Node, source: &str, imports: &mut Vec<Import>) {
    if node.kind() == "call"
        && let Ok(text) = node.utf8_text(source.as_bytes())
        && (text.starts_with("require ") || text.starts_with("require_relative "))
    {
        let path = extract_quoted_string(text).unwrap_or_else(|| text.trim().to_string());
        imports.push(Import {
            path,
            line: node.start_position().row + 1,
            raw: text.trim().to_string(),
        });
        return; // Don't recurse into children of a matched require call
    }

    let mut cursor = node.walk();
    if cursor.goto_first_child() {
        loop {
            collect_ruby_imports(cursor.node(), source, imports);
            if !cursor.goto_next_sibling() {
                break;
            }
        }
    }
}

fn collect_php_imports(node: tree_sitter_lib::Node, source: &str, imports: &mut Vec<Import>) {
    if node.kind() == "namespace_use_declaration" {
        push_php_use_declaration(node, source, imports);
        return;
    }

    let mut cursor = node.walk();
    if cursor.goto_first_child() {
        loop {
            collect_php_imports(cursor.node(), source, imports);
            if !cursor.goto_next_sibling() {
                break;
            }
        }
    }
}

fn push_php_use_declaration(node: tree_sitter_lib::Node, source: &str, imports: &mut Vec<Import>) {
    let Ok(text) = node.utf8_text(source.as_bytes()) else {
        return;
    };
    let raw = text.trim().to_string();
    let prefix = php_use_prefix(node, source);
    let mut clauses = Vec::new();
    collect_php_use_clauses(node, source, &prefix, &mut clauses);
    if clauses.is_empty() {
        imports.push(Import {
            path: normalize_php_import_path(&extract_path_from_text(&raw, &["use "], &[';'])),
            line: node.start_position().row + 1,
            raw,
        });
        return;
    }
    for (path, line) in clauses {
        imports.push(Import {
            path,
            line,
            raw: raw.clone(),
        });
    }
}

fn php_use_prefix(node: tree_sitter_lib::Node, source: &str) -> String {
    let mut cursor = node.walk();
    if !cursor.goto_first_child() {
        return String::new();
    }
    loop {
        let child = cursor.node();
        if child.kind() == "namespace_name"
            && let Ok(text) = child.utf8_text(source.as_bytes())
        {
            return normalize_php_import_path(text);
        }
        if !cursor.goto_next_sibling() {
            break;
        }
    }
    String::new()
}

fn collect_php_use_clauses(
    node: tree_sitter_lib::Node,
    source: &str,
    prefix: &str,
    out: &mut Vec<(String, usize)>,
) {
    let mut cursor = node.walk();
    if !cursor.goto_first_child() {
        return;
    }
    loop {
        let child = cursor.node();
        match child.kind() {
            "namespace_use_clause" => {
                if let Some(path) = php_clause_path(child, source, prefix) {
                    out.push((path, child.start_position().row + 1));
                }
            }
            "namespace_use_group" => collect_php_use_clauses(child, source, prefix, out),
            _ => {}
        }
        if !cursor.goto_next_sibling() {
            break;
        }
    }
}

fn php_clause_path(clause: tree_sitter_lib::Node, source: &str, prefix: &str) -> Option<String> {
    let name = normalize_php_import_path(php_clause_name(clause, source)?);
    Some(join_php_import_path(prefix, &name))
}

fn php_clause_name<'a>(clause: tree_sitter_lib::Node<'a>, source: &'a str) -> Option<&'a str> {
    let alias_id = clause.child_by_field_name("alias").map(|node| node.id());
    let mut cursor = clause.walk();
    if !cursor.goto_first_child() {
        return None;
    }
    loop {
        let child = cursor.node();
        if Some(child.id()) != alias_id
            && matches!(child.kind(), "name" | "qualified_name")
            && let Ok(text) = child.utf8_text(source.as_bytes())
        {
            return Some(text);
        }
        if !cursor.goto_next_sibling() {
            break;
        }
    }
    None
}

fn join_php_import_path(prefix: &str, name: &str) -> String {
    let prefix = match prefix.strip_suffix('\\') {
        Some(rest) => rest,
        None => prefix,
    };
    if prefix.is_empty() {
        name.to_string()
    } else if name.is_empty() {
        prefix.to_string()
    } else {
        format!("{prefix}\\{name}")
    }
}

fn normalize_php_import_path(text: &str) -> String {
    let mut s = text.trim();
    if let Some(rest) = s.strip_prefix("function ") {
        s = rest.trim_start();
    } else if let Some(rest) = s.strip_prefix("const ") {
        s = rest.trim_start();
    }
    if let Some(rest) = s.strip_prefix('\\') {
        s = rest;
    }
    if let Some((path, alias)) = s.rsplit_once(" as ") {
        let alias = alias.trim();
        if !alias.is_empty() && !alias.contains(['\\', '{', '}', ',', ';', ' ']) {
            s = path.trim_end();
        }
    }
    s.trim().to_string()
}

fn collect_csharp_imports(node: tree_sitter_lib::Node, source: &str, imports: &mut Vec<Import>) {
    if node.kind() == "using_directive" {
        if let Ok(text) = node.utf8_text(source.as_bytes()) {
            let path = extract_path_from_text(text, &["using static ", "using "], &[';']);
            imports.push(Import {
                path,
                line: node.start_position().row + 1,
                raw: text.trim().to_string(),
            });
        }
        return;
    }
    let mut cursor = node.walk();
    if cursor.goto_first_child() {
        loop {
            collect_csharp_imports(cursor.node(), source, imports);
            if !cursor.goto_next_sibling() {
                break;
            }
        }
    }
}

fn collect_shell_imports(node: tree_sitter_lib::Node, source: &str, imports: &mut Vec<Import>) {
    if node.kind() == "command"
        && let Ok(text) = node.utf8_text(source.as_bytes())
    {
        let trimmed = text.trim();
        if trimmed.starts_with("source ") || trimmed.starts_with(". ") {
            let path = extract_quoted_string(trimmed).unwrap_or_else(|| {
                trimmed
                    .split_whitespace()
                    .nth(1)
                    .unwrap_or(trimmed)
                    .to_string()
            });
            imports.push(Import {
                path,
                line: node.start_position().row + 1,
                raw: trimmed.to_string(),
            });
            return;
        }
    }
    let mut cursor = node.walk();
    if cursor.goto_first_child() {
        loop {
            collect_shell_imports(cursor.node(), source, imports);
            if !cursor.goto_next_sibling() {
                break;
            }
        }
    }
}

fn collect_hcl_imports(node: tree_sitter_lib::Node, source: &str, imports: &mut Vec<Import>) {
    if node.kind() == "attribute"
        && let Ok(text) = node.utf8_text(source.as_bytes())
    {
        let trimmed = text.trim();
        if trimmed.starts_with("source ") || trimmed.starts_with("source=") {
            let path = extract_quoted_string(trimmed).unwrap_or_else(|| trimmed.to_string());
            imports.push(Import {
                path,
                line: node.start_position().row + 1,
                raw: trimmed.to_string(),
            });
            return;
        }
    }
    let mut cursor = node.walk();
    if cursor.goto_first_child() {
        loop {
            collect_hcl_imports(cursor.node(), source, imports);
            if !cursor.goto_next_sibling() {
                break;
            }
        }
    }
}

fn collect_generic_imports(node: tree_sitter_lib::Node, source: &str, imports: &mut Vec<Import>) {
    let kind = node.kind();
    if kind.contains("import") || kind.contains("include") || kind == "use_declaration" {
        if let Ok(text) = node.utf8_text(source.as_bytes()) {
            imports.push(Import {
                path: text.trim().to_string(),
                line: node.start_position().row + 1,
                raw: text.trim().to_string(),
            });
        }
        return;
    }

    let mut cursor = node.walk();
    if cursor.goto_first_child() {
        loop {
            collect_generic_imports(cursor.node(), source, imports);
            if !cursor.goto_next_sibling() {
                break;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn extract_path_from_text(text: &str, prefixes: &[&str], suffixes: &[char]) -> String {
    let mut s = text.trim();
    for prefix in prefixes {
        if let Some(rest) = s.strip_prefix(prefix) {
            s = rest;
            break;
        }
    }
    let mut result = s.trim().to_string();
    for suffix in suffixes {
        if result.ends_with(*suffix) {
            result.pop();
        }
    }
    result.trim().to_string()
}

fn extract_quoted_string(text: &str) -> Option<String> {
    // Find content between quotes (single or double)
    for quote in ['"', '\''] {
        if let Some(start) = text.find(quote)
            && let Some(end) = text[start + 1..].find(quote)
        {
            return Some(text[start + 1..start + 1 + end].to_string());
        }
    }
    None
}

fn extract_angle_bracket_path(text: &str) -> Option<String> {
    let start = text.find('<')?;
    let end = text.find('>')?;
    if start < end {
        Some(text[start + 1..end].to_string())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rust_imports() {
        let source = r#"
use std::path::Path;
use crate::ast::Language;
extern crate serde;
mod helpers;
"#;
        let imports = extract_imports(source, Language::Rust);
        assert!(imports.len() >= 3);
        let paths: Vec<&str> = imports.iter().map(|i| i.path.as_str()).collect();
        assert!(paths.iter().any(|p| p.contains("std::path::Path")));
        assert!(paths.iter().any(|p| p.contains("crate::ast::Language")));
    }

    #[test]
    fn python_imports() {
        let source = r#"
import os
from pathlib import Path
import sys
"#;
        let imports = extract_imports(source, Language::Python);
        assert!(imports.len() >= 3);
    }

    #[test]
    fn js_imports() {
        let source = r#"
import React from 'react';
import { useState } from 'react';
const fs = require('fs');
"#;
        let imports = extract_imports(source, Language::JavaScript);
        assert!(imports.len() >= 2); // import statements
    }

    #[test]
    fn go_imports() {
        let source = r#"
package main

import (
    "fmt"
    "os"
)
"#;
        let imports = extract_imports(source, Language::Go);
        assert!(imports.len() >= 2);
        let paths: Vec<&str> = imports.iter().map(|i| i.path.as_str()).collect();
        assert!(paths.contains(&"fmt"));
        assert!(paths.contains(&"os"));
    }

    #[test]
    fn java_imports() {
        let source = r#"
import java.util.List;
import java.io.File;
"#;
        let imports = extract_imports(source, Language::Java);
        assert_eq!(imports.len(), 2);
    }

    #[test]
    fn php_imports() {
        let source = r#"<?php
use Foo\Bar;
echo "please use this string";
"#;
        let imports = extract_imports(source, Language::Php);
        assert_eq!(imports.len(), 1);
        assert_eq!(imports[0].path, "Foo\\Bar");
    }

    #[test]
    fn php_imports_group_use() {
        let source = "<?php\nuse Foo\\{Bar, Baz};\n";
        let imports = extract_imports(source, Language::Php);
        let paths: Vec<&str> = imports.iter().map(|i| i.path.as_str()).collect();
        assert_eq!(paths, vec!["Foo\\Bar", "Foo\\Baz"]);
    }

    #[test]
    fn php_imports_leading_slash() {
        let source = "<?php\nuse \\Foo\\Bar;\n";
        let imports = extract_imports(source, Language::Php);
        assert_eq!(imports.len(), 1);
        assert_eq!(imports[0].path, "Foo\\Bar");
    }

    #[test]
    fn php_imports_function_use() {
        let source = "<?php\nuse function Foo\\Bar;\n";
        let imports = extract_imports(source, Language::Php);
        assert_eq!(imports.len(), 1);
        assert_eq!(imports[0].path, "Foo\\Bar");
    }

    #[test]
    fn php_imports_alias() {
        let source = "<?php\nuse Foo\\Bar as Baz;\n";
        let imports = extract_imports(source, Language::Php);
        assert_eq!(imports.len(), 1);
        assert_eq!(imports[0].path, "Foo\\Bar");
    }

    #[test]
    fn php_imports_group_alias() {
        let source = "<?php\nuse Foo\\{Bar as B, Baz};\n";
        let imports = extract_imports(source, Language::Php);
        let paths: Vec<&str> = imports.iter().map(|i| i.path.as_str()).collect();
        assert_eq!(paths, vec!["Foo\\Bar", "Foo\\Baz"]);
    }

    #[test]
    fn c_includes() {
        let source = "#include <stdio.h>\n#include \"myheader.h\"\n";
        let imports = extract_imports(source, Language::C);
        assert_eq!(imports.len(), 2);
        assert_eq!(imports[0].path, "stdio.h");
        assert_eq!(imports[1].path, "myheader.h");
    }

    #[test]
    fn typescript_imports() {
        let source = r#"
import { useState, useEffect } from 'react';
import axios from 'axios';
import type { Config } from './config';

const fs = require('fs');
const path = require('path');

function main() {
    const [state, setState] = useState(0);
    axios.get('/api/data');
}
"#;
        let imports = extract_imports(source, Language::TypeScript);
        assert!(
            imports.len() >= 3,
            "should find at least 3 imports, got {}",
            imports.len()
        );
        let paths: Vec<&str> = imports.iter().map(|i| i.path.as_str()).collect();
        assert!(paths.contains(&"react"), "should find react import");
        assert!(paths.contains(&"axios"), "should find axios import");
        // require() calls
        assert!(paths.contains(&"fs"), "should find fs require");
    }

    #[test]
    fn typescript_import_lines() {
        let source = r#"
import { Router } from 'express';
import helmet from 'helmet';
"#;
        let imports = extract_imports(source, Language::TypeScript);
        assert_eq!(imports.len(), 2);
        // Verify line numbers are correct (1-based)
        assert_eq!(imports[0].line, 2);
        assert_eq!(imports[1].line, 3);
    }

    #[test]
    fn java_imports_regular_and_static() {
        let source = r#"
package com.example.app;

import java.util.List;
import java.util.Map;
import java.io.IOException;
import static org.junit.Assert.*;

public class App {
    public void run() {
        List<String> items = List.of("a", "b");
    }
}
"#;
        let imports = extract_imports(source, Language::Java);
        assert!(
            imports.len() >= 4,
            "should find at least 4 imports, got {}",
            imports.len()
        );
        let paths: Vec<&str> = imports.iter().map(|i| i.path.as_str()).collect();
        assert!(
            paths.iter().any(|p| p.contains("java.util.List")),
            "should find java.util.List import"
        );
        assert!(
            paths.iter().any(|p| p.contains("java.util.Map")),
            "should find java.util.Map import"
        );
        assert!(
            paths.iter().any(|p| p.contains("java.io.IOException")),
            "should find java.io.IOException import"
        );
        assert!(
            paths.iter().any(|p| p.contains("org.junit.Assert")),
            "should find static org.junit.Assert import"
        );
    }

    #[test]
    fn java_import_raw_text() {
        let source = r#"
import java.util.ArrayList;
import static java.lang.Math.PI;
"#;
        let imports = extract_imports(source, Language::Java);
        assert_eq!(imports.len(), 2);
        assert!(imports[0].raw.contains("import java.util.ArrayList"));
        assert!(imports[1].raw.contains("import static java.lang.Math.PI"));
    }

    #[test]
    fn c_includes_system_and_local() {
        let source = r#"
#include <stdlib.h>
#include <string.h>
#include "config.h"
#include "utils/helpers.h"

void init() {
    char* buf = malloc(256);
    memset(buf, 0, 256);
}
"#;
        let imports = extract_imports(source, Language::C);
        assert_eq!(imports.len(), 4);
        let paths: Vec<&str> = imports.iter().map(|i| i.path.as_str()).collect();
        assert!(paths.contains(&"stdlib.h"));
        assert!(paths.contains(&"string.h"));
        assert!(paths.contains(&"config.h"));
        assert!(paths.contains(&"utils/helpers.h"));
    }

    #[test]
    fn cpp_includes() {
        let source = r#"
#include <iostream>
#include <vector>
#include <string>
#include "engine.hpp"

namespace app {
    class Runner {
    public:
        void run() {
            std::vector<std::string> items;
            std::cout << items.size() << std::endl;
        }
    };
}
"#;
        let imports = extract_imports(source, Language::Cpp);
        assert_eq!(imports.len(), 4);
        let paths: Vec<&str> = imports.iter().map(|i| i.path.as_str()).collect();
        assert!(paths.contains(&"iostream"));
        assert!(paths.contains(&"vector"));
        assert!(paths.contains(&"string"));
        assert!(paths.contains(&"engine.hpp"));
    }

    #[test]
    fn unknown_language_returns_empty() {
        let imports = extract_imports("anything", Language::Unknown);
        assert!(imports.is_empty());
    }

    #[test]
    fn extract_quoted_string_works() {
        assert_eq!(
            extract_quoted_string("require('fs')"),
            Some("fs".to_string())
        );
        assert_eq!(
            extract_quoted_string("import \"react\""),
            Some("react".to_string())
        );
        assert_eq!(extract_quoted_string("no quotes"), None);
    }

    #[test]
    fn java_static_import_path_strips_static_keyword() {
        // Regression: prefix order ["import ", "import static "] matched
        // "import " first, leaving "static org.junit..." in the path.
        let source = "import static org.junit.Assert.*;\n";
        let imports = extract_imports(source, Language::Java);
        assert_eq!(imports.len(), 1);
        assert_eq!(
            imports[0].path, "org.junit.Assert.*",
            "static import path should not contain 'static '"
        );
    }

    #[test]
    fn python_from_import_extracts_module_only() {
        // Regression: `from pathlib import Path` returned path
        // "pathlib import Path" instead of "pathlib".
        let source = "from pathlib import Path\nimport os\n";
        let imports = extract_imports(source, Language::Python);
        let paths: Vec<&str> = imports.iter().map(|i| i.path.as_str()).collect();
        assert!(
            paths.contains(&"pathlib"),
            "from-import should extract 'pathlib', got {:?}",
            paths
        );
        assert!(
            paths.contains(&"os"),
            "plain import should extract 'os', got {:?}",
            paths
        );
    }

    #[test]
    fn csharp_using_directives() {
        let source = "using System;\nusing System.IO;\nusing static System.Math;\n";
        let imports = extract_imports(source, Language::CSharp);
        let paths: Vec<&str> = imports.iter().map(|i| i.path.as_str()).collect();
        assert!(
            paths
                .iter()
                .any(|p| p.contains("System") && !p.contains("IO")),
            "using System: {paths:?}"
        );
        assert!(
            paths.iter().any(|p| p.contains("System.IO")),
            "using System.IO: {paths:?}"
        );
        assert!(
            paths.iter().any(|p| p.contains("System.Math")),
            "using static System.Math: {paths:?}"
        );
    }

    #[test]
    fn shell_source_and_dot() {
        let source = "source ./lib.sh\n. /etc/profile\n";
        let imports = extract_imports(source, Language::Shell);
        let paths: Vec<&str> = imports.iter().map(|i| i.path.as_str()).collect();
        assert!(
            paths.iter().any(|p| p.contains("lib.sh")),
            "source ./lib.sh: {paths:?}"
        );
        assert!(
            paths.iter().any(|p| p.contains("/etc/profile")),
            ". /etc/profile: {paths:?}"
        );
    }

    #[test]
    fn hcl_module_source() {
        let source = "module \"vpc\" {\n  source = \"./modules/vpc\"\n}\n";
        let imports = extract_imports(source, Language::Hcl);
        let paths: Vec<&str> = imports.iter().map(|i| i.path.as_str()).collect();
        assert!(
            paths.iter().any(|p| p.contains("./modules/vpc")),
            "module source: {paths:?}"
        );
    }

    #[test]
    fn import_path_refers_to_stem_dotted_pkg_foo() {
        assert!(import_path_refers_to_stem("pkg.foo", "foo"));
    }

    #[test]
    fn import_path_refers_to_stem_crate_foo() {
        assert!(import_path_refers_to_stem("crate::foo", "foo"));
    }

    #[test]
    fn import_path_refers_to_stem_stdlib_not_lib() {
        assert!(!import_path_refers_to_stem("stdlib", "lib"));
    }

    #[test]
    fn import_path_refers_to_stem_empty_stem_is_false() {
        assert!(!import_path_refers_to_stem("pkg.foo", ""));
        assert!(!import_path_refers_to_stem("crate::foo", ""));
        assert!(!import_path_refers_to_stem("", ""));
    }

    // Unique: public or_timeout twin peels parse_timeout; empty-vec API stays empty (#2445).
    #[test]
    fn extract_imports_or_timeout_deadline_is_parse_timeout() {
        let source = crate::ast::nested_rust_source_for_timeout(80_000);
        let _guard = crate::ast::ParseTimeoutGuard::set(std::time::Duration::from_millis(1));
        let err = extract_imports_or_timeout(&source, Language::Rust).unwrap_err();
        assert_eq!(
            crate::fallback::error_kind_str(&err),
            Some("parse_timeout"),
            "expected parse_timeout, got {err}"
        );
    }

    #[test]
    fn extract_imports_deadline_stays_empty() {
        let source = crate::ast::nested_rust_source_for_timeout(80_000);
        let _guard = crate::ast::ParseTimeoutGuard::set(std::time::Duration::from_millis(1));
        let imports = extract_imports(&source, Language::Rust);
        assert!(
            imports.is_empty(),
            "empty-vec extract_imports must stay empty on deadline"
        );
    }

    #[test]
    fn extract_imports_or_timeout_unknown_lang_is_empty() {
        let imports = extract_imports_or_timeout("anything", Language::Unknown).unwrap();
        assert!(
            imports.is_empty(),
            "missing grammar must stay empty, not parse_timeout"
        );
    }

    #[test]
    fn extract_imports_from_file_or_timeout_binary_is_empty() {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("bin.rs");
        std::fs::write(&path, b"use foo;\0").unwrap();
        let imports = extract_imports_from_file_or_timeout(&path, None).unwrap();
        assert!(
            imports.is_empty(),
            "binary must stay empty, not parse_timeout"
        );
    }

    #[test]
    fn extract_imports_from_file_or_timeout_invalid_utf8_is_empty() {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("bad.rs");
        std::fs::write(&path, [0xff, 0xfe, b'u', b's', b'e']).unwrap();
        let imports = extract_imports_from_file_or_timeout(&path, None).unwrap();
        assert!(
            imports.is_empty(),
            "invalid UTF-8 must stay empty, not parse_timeout"
        );
    }

    #[test]
    fn extract_imports_from_file_or_timeout_deadline_is_parse_timeout() {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("deep.rs");
        std::fs::write(&path, crate::ast::nested_rust_source_for_timeout(80_000)).unwrap();
        let _guard = crate::ast::ParseTimeoutGuard::set(std::time::Duration::from_millis(1));
        let err = extract_imports_from_file_or_timeout(&path, None).unwrap_err();
        assert_eq!(
            crate::fallback::error_kind_str(&err),
            Some("parse_timeout"),
            "expected parse_timeout, got {err}"
        );
    }
}
