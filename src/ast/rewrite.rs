//! Function signature rewriting using tree-sitter AST analysis.
//!
//! Provides [`find_function_span`] for locating function signatures,
//! [`replace_function_signature`] for simple Rust-only replacement, and
//! [`rewrite_function_signature`] with [`FunctionSigEdit`] for structured
//! multi-language edits (visibility, parameters, return type).
//!
//! # Body-gap invariant (#1503 / #1661)
//!
//! Full-string and structured rewrites **never** glue a type or `)` to the body
//! brace for Rust (and other brace languages). A single Apply write is
//! sufficient; hosts must not run a second spacing post-pass or rewrite.
//!
//! Guarantees enforced by [`splice_function_signature`]:
//!
//! - Logical signatures without trailing space produce `-> T {` / `) {`, never
//!   `T{` / `){`
//! - Original newline-before-brace style is preserved when present
//! - Missing gaps on already-glued sources get a conventional space
//! - Semicolon-terminated decls do not get a spurious space before `;`
//!
//! size-waiver: accepted single-domain bulk (policy #1408). Multi-language function signature rewrite; tests co-located; do not split for LOC alone.

use super::symbol_extract::innermost_qualified_name;
use super::{Language, ParseFailure, child_text_by_kind, child_text_by_kinds, try_parse_source};

/// Located function signature with byte offsets into the source.
///
/// Returned by [`find_function_span`] to let callers splice in replacement
/// signatures without understanding language-specific syntax.
#[derive(Debug, Clone)]
pub struct FunctionSpan {
    /// Full byte range of the function node (including body).
    pub full_range: std::ops::Range<usize>,
    /// Byte range of just the signature (up to but not including the body).
    ///
    /// May include trailing whitespace before the body brace (or colon).
    /// Prefer [`splice_function_signature`] (or high-level rewrite helpers)
    /// over a naive splice so the body gap is preserved. See #1503.
    /// [`signature_text`](Self::signature_text) is the trimmed form.
    pub signature_range: std::ops::Range<usize>,
    /// The signature text (trailing whitespace stripped).
    pub signature_text: String,
    /// Function name.
    pub name: String,
    /// 1-based start line.
    pub start_line: usize,
    /// 1-based end line of the signature (not the body).
    pub signature_end_line: usize,
}

/// Splice a logical signature string into source at `sig_range`.
///
/// High-level rewrite APIs must use this (not a raw `before + new + after`
/// on the full [`FunctionSpan::signature_range`]). The raw range ends at the
/// body start and **includes** trailing whitespace (e.g. the space in
/// `-> i32 `). Callers and LLMs pass signatures **without** that trailing
/// space; a naive splice produces `-> i32{`.
///
/// Behavior (#1503):
///
/// 1. Replace only the **trimmed** portion of the old signature so the
///    original gap before the body (space or newline) is kept.
/// 2. If there is no gap and the remainder starts with `{`, insert a
///    conventional space (does **not** insert before `;`).
/// 3. Trailing whitespace on `new_sig` is stripped.
///
/// ```rust
/// use patchloom::ast::rewrite::{find_function_span, splice_function_signature};
/// use patchloom::ast::Language;
///
/// let source = "fn add(a: i32) -> i32 {\n    a\n}\n";
/// let span = find_function_span(source, "add", Language::Rust).unwrap();
/// let out = splice_function_signature(
///     source,
///     span.signature_range,
///     "fn add(a: i32, b: i32) -> i32", // no trailing space
/// );
/// assert!(out.contains("-> i32 {"), "got: {out}");
/// assert!(!out.contains("i32{"), "got: {out}");
/// ```
pub fn splice_function_signature(
    source: &str,
    sig_range: std::ops::Range<usize>,
    new_sig: &str,
) -> String {
    let new_sig = new_sig.trim_end();
    let start = sig_range.start.min(source.len());
    let end = sig_range.end.min(source.len()).max(start);
    let old_sig = &source[start..end];
    let trimmed = old_sig.trim_end();
    // Byte end of the logical signature (exclude trailing whitespace in range).
    let logical_end = end - (old_sig.len() - trimmed.len());
    let before = &source[..start];
    let after = &source[logical_end..];

    // Glued body brace with no preserved gap: add a conventional space.
    // Do not add space before `;` (trait/extern decls) or other tails.
    if after.starts_with('{')
        && !new_sig.is_empty()
        && !new_sig
            .chars()
            .last()
            .map(|c| c.is_whitespace())
            .unwrap_or(false)
    {
        format!("{before}{new_sig} {after}")
    } else {
        format!("{before}{new_sig}{after}")
    }
}

/// Parse for rewrite helpers. Deadline is [`crate::exit::ParseTimeoutError`];
/// missing grammar is `Ok(None)` so public `Option` APIs stay a miss.
fn parse_or_timeout(
    source: &str,
    lang: Language,
) -> anyhow::Result<Option<(tree_sitter_lib::Tree, tree_sitter_lib::Language)>> {
    match try_parse_source(source, lang) {
        Ok(parsed) => Ok(Some(parsed)),
        Err(ParseFailure::DeadlineExceeded) => Err(crate::exit::ParseTimeoutError {
            msg: format!("parse deadline exceeded for {lang}"),
        }
        .into()),
        Err(ParseFailure::NoGrammar) => Ok(None),
    }
}

/// Find a function by name and return its signature span.
///
/// Works for any language with a tree-sitter grammar. Returns `None` if
/// the language has no grammar support, the function is not found, or
/// parsing fails.
///
/// Prefer high-level helpers ([`replace_function_signature`],
/// [`rewrite_function_signature`], `api::ast_rewrite_signature`) which
/// preserve the body gap. For a custom splice, use
/// [`splice_function_signature`]:
///
/// ```rust
/// use patchloom::ast::rewrite::{find_function_span, splice_function_signature};
/// use patchloom::ast::Language;
///
/// let source = "fn old_name(x: i32) -> bool {\n    true\n}\n";
/// let span = find_function_span(source, "old_name", Language::Rust).unwrap();
/// let result = splice_function_signature(
///     source,
///     span.signature_range,
///     "fn new_name(x: i32, y: bool) -> bool",
/// );
/// assert!(result.contains("fn new_name"));
/// assert!(result.contains("true"));
/// assert!(result.contains("-> bool {"));
/// ```
pub fn find_function_span(
    source: &str,
    function_name: &str,
    lang: Language,
) -> Option<FunctionSpan> {
    try_find_function_span(source, function_name, lang)
        .ok()
        .flatten()
}

/// Like [`find_function_span`], but a parse deadline is
/// [`crate::exit::ParseTimeoutError`] instead of `None`.
///
/// Missing grammar, unknown language, and no matching name stay `None`
/// (same as [`find_function_span`]). Library hosts that must distinguish
/// a 5s parse deadline from "function not found" should call this
/// instead (#2449).
///
/// ```
/// use patchloom::ast::rewrite::find_function_span_or_timeout;
/// use patchloom::ast::Language;
///
/// let span = find_function_span_or_timeout("fn main() {}", "main", Language::Rust).unwrap();
/// assert!(span.is_some());
/// ```
pub fn find_function_span_or_timeout(
    source: &str,
    function_name: &str,
    lang: Language,
) -> anyhow::Result<Option<FunctionSpan>> {
    try_find_function_span(source, function_name, lang)
}

/// Like [`find_function_span`], but a parse deadline is
/// [`crate::exit::ParseTimeoutError`] instead of `None`.
pub(crate) fn try_find_function_span(
    source: &str,
    function_name: &str,
    lang: Language,
) -> anyhow::Result<Option<FunctionSpan>> {
    let Some((tree, _)) = parse_or_timeout(source, lang)? else {
        return Ok(None);
    };
    Ok(function_span_in_tree(source, &tree, function_name))
}

/// Like [`try_find_function_span`] using a pre-parsed tree (tx tree cache).
pub(crate) fn function_span_in_tree(
    source: &str,
    tree: &tree_sitter_lib::Tree,
    function_name: &str,
) -> Option<FunctionSpan> {
    let root = tree.root_node();

    let fn_node = find_function_node(root, source, function_name, false)?;

    let start = fn_node.start_byte();
    let end = fn_node.end_byte();
    let sig_end = find_body_start(fn_node).unwrap_or(end);

    let signature_text = source[start..sig_end].trim_end().to_string();
    let start_line = crate::ast::symbol_extract::node_source_lines(source, fn_node).0;
    let sig_end_line = if sig_end == 0 {
        1
    } else {
        crate::ops::file::text_line_index(source, sig_end.saturating_sub(1)) + 1
    };

    Some(FunctionSpan {
        full_range: start..end,
        signature_range: start..sig_end,
        signature_text,
        name: function_name.to_string(),
        start_line,
        signature_end_line: sig_end_line,
    })
}

/// Node kinds that represent function/method definitions per language.
const FUNCTION_NODE_KINDS: &[&str] = &[
    "function_item",                 // Rust
    "function_definition",           // Python, C, C++, PHP
    "function_declaration",          // TypeScript, JavaScript, Go, Swift, Kotlin
    "protocol_function_declaration", // Swift protocol requirement
    "method_declaration",            // Go, Java, PHP, C#
    "method_definition",             // TypeScript, JavaScript
    "method",                        // Ruby; C# anonymous token has no name and is skipped
    "singleton_method",              // Ruby
    "local_function_statement",      // C#
    "constructor_declaration",       // Java and C#
];

/// Node kinds that represent a function body (block of code).
const BODY_NODE_KINDS: &[&str] = &[
    "block",              // Rust, Python, Go
    "statement_block",    // TypeScript, JavaScript
    "compound_statement", // C, C++
];

/// Recursively find a function/method node by name across any supported language.
pub(crate) fn find_function_node<'a>(
    node: tree_sitter_lib::Node<'a>,
    source: &str,
    name: &str,
    skip_constructors: bool,
) -> Option<tree_sitter_lib::Node<'a>> {
    if FUNCTION_NODE_KINDS.contains(&node.kind())
        && function_node_has_name(node, source, name)
        && !(skip_constructors && node.kind() == "constructor_declaration")
    {
        return Some(node);
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if let Some(found) = find_function_node(child, source, name, skip_constructors) {
            return Some(found);
        }
    }
    None
}

/// Check if a function/method node has the given name.
///
/// Handles multiple naming strategies:
/// 1. Direct identifier child (Rust, Python, Go, TypeScript, Java)
/// 2. Name nested inside a declarator child (C, C++)
fn function_node_has_name(node: tree_sitter_lib::Node, source: &str, name: &str) -> bool {
    // Field `name` is the function, not an earlier receiver (`def obj.bar`).
    // Do not fall through: Swift's return type is a later sibling also named `name`.
    if let Some(name_node) = node.child_by_field_name("name") {
        return name_node.utf8_text(source.as_bytes()).ok() == Some(name);
    }
    // Strategy 1: direct identifier child
    let name_kinds = &[
        "identifier",
        "name",
        "property_identifier",
        "field_identifier",
        "word",
        "simple_identifier",
    ];
    if child_text_by_kinds(node, name_kinds, source) == Some(name) {
        return true;
    }
    // Strategy 2: C-family declarator nesting (function_declarator -> identifier)
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.kind().contains("declarator") {
            if check_declarator_for_name(child, name_kinds, source, name) {
                return true;
            }
            // One more level: function_declarator -> declarator -> identifier
            let mut inner = child.walk();
            for grandchild in child.children(&mut inner) {
                if grandchild.kind().contains("declarator") || grandchild.kind() == "identifier" {
                    if grandchild.kind() == "identifier" {
                        if grandchild.utf8_text(source.as_bytes()).ok() == Some(name) {
                            return true;
                        }
                    } else if check_declarator_for_name(grandchild, name_kinds, source, name) {
                        return true;
                    }
                }
            }
        }
    }
    false
}

/// Check a declarator node for a matching name, including inside
/// `qualified_identifier` / `scoped_identifier` nodes (C++ `MyClass::method`).
fn check_declarator_for_name(
    node: tree_sitter_lib::Node,
    name_kinds: &[&str],
    source: &str,
    name: &str,
) -> bool {
    // Direct identifier child
    if child_text_by_kinds(node, name_kinds, source) == Some(name) {
        return true;
    }
    // Check inside qualified_identifier / scoped_identifier for nested name.
    // Recurse because nested namespaces produce chains:
    //   qualified_identifier -> name: qualified_identifier -> name: identifier
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if (child.kind() == "qualified_identifier" || child.kind() == "scoped_identifier")
            && qualified_identifier_has_name(child, name_kinds, source, name)
        {
            return true;
        }
    }
    false
}

/// Recursively check a `qualified_identifier` / `scoped_identifier` for the
/// innermost identifier matching `name`. Handles arbitrary nesting depth
/// (e.g. `ns::MyClass::method`).
fn qualified_identifier_has_name(
    node: tree_sitter_lib::Node,
    name_kinds: &[&str],
    source: &str,
    name: &str,
) -> bool {
    innermost_qualified_name(node, name_kinds, source) == Some(name)
}

/// Find the byte offset where the body starts within a function node.
///
/// Scans children for known body node kinds, returning the start byte of the
/// body. For Python, the body is the indented `block` after the colon.
fn find_body_start(fn_node: tree_sitter_lib::Node) -> Option<usize> {
    if let Some(body) = fn_node.child_by_field_name("body") {
        return Some(body.start_byte());
    }
    let mut cursor = fn_node.walk();
    for child in fn_node.children(&mut cursor) {
        if BODY_NODE_KINDS.contains(&child.kind())
            || matches!(
                child.kind(),
                "function_body" | "body_statement" | "arrow_expression_clause"
            )
        {
            return Some(child.start_byte());
        }
    }
    None
}

/// Tree-sitter based helper for function signature updates (Rust focus for now).
/// Locates the exact `function_item` node by identifier, replaces only the signature
/// portion (up to body or semicolon) with `new_sig`.
/// Preserves the rest of the source exactly. This is much safer than line-scan.
/// For other languages or full attrs/generics/docs, extend with queries.
pub fn replace_function_signature(source: &str, old_name: &str, new_sig: &str) -> Option<String> {
    try_replace_function_signature(source, old_name, new_sig)
        .ok()
        .flatten()
}

/// Like [`replace_function_signature`], but a parse deadline is
/// [`crate::exit::ParseTimeoutError`] instead of `None`.
///
/// No matching name stays `None`. Empty `new_sig` is still
/// `invalid_input`. Prefer this when a host must not treat a parse
/// deadline as "function not found" (#2449).
pub fn replace_function_signature_or_timeout(
    source: &str,
    old_name: &str,
    new_sig: &str,
) -> anyhow::Result<Option<String>> {
    try_replace_function_signature(source, old_name, new_sig)
}

/// Refuse empty / whitespace-only `new_signature` before a splice that would
/// delete `fn name(...)` and leave a dangling body (` { ... }`).
pub(crate) fn reject_empty_new_signature(new_sig: &str) -> anyhow::Result<()> {
    if new_sig.trim().is_empty() {
        return Err(anyhow::Error::new(crate::exit::InvalidInputError {
            msg: "ast rewrite new_signature must not be empty".into(),
        }));
    }
    Ok(())
}

/// Refuse whitespace-only `visibility`. Empty `""` stays documented private.
pub(crate) fn reject_whitespace_only_visibility(vis: &str) -> anyhow::Result<()> {
    if !vis.is_empty() && vis.trim().is_empty() {
        return Err(anyhow::Error::new(crate::exit::InvalidInputError {
            msg: "ast rewrite visibility must not be empty".into(),
        }));
    }
    Ok(())
}

/// Refuse empty / whitespace-only `parameters`. Valid no-params is `"()"`.
pub(crate) fn reject_empty_parameters(params: &str) -> anyhow::Result<()> {
    if params.trim().is_empty() {
        return Err(anyhow::Error::new(crate::exit::InvalidInputError {
            msg: "ast rewrite parameters must not be empty".into(),
        }));
    }
    Ok(())
}

/// Like [`replace_function_signature`], but a parse deadline is
/// [`crate::exit::ParseTimeoutError`] instead of `None`.
pub(crate) fn try_replace_function_signature(
    source: &str,
    old_name: &str,
    new_sig: &str,
) -> anyhow::Result<Option<String>> {
    reject_empty_new_signature(new_sig)?;
    let Some((tree, _)) = parse_or_timeout(source, Language::Rust)? else {
        return Ok(None);
    };
    let root = tree.root_node();

    // Find function_item whose identifier matches
    fn find_fn<'a>(
        node: tree_sitter_lib::Node<'a>,
        source: &str,
        old_name: &str,
    ) -> Option<tree_sitter_lib::Node<'a>> {
        if node.kind() == "function_item"
            && let Some(id) = child_text_by_kind(node, "identifier", source)
            && id == old_name
        {
            return Some(node);
        }
        let mut c = node.walk();
        for child in node.children(&mut c) {
            if let Some(found) = find_fn(child, source, old_name) {
                return Some(found);
            }
        }
        None
    }

    let Some(fn_node) = find_fn(root, source, old_name) else {
        return Ok(None);
    };

    // Signature is from start of node to start of body (or end if no body, e.g. decl).
    // Use splice_function_signature so logical new_sig without trailing space
    // does not glue the type to `{` (#1503).
    let sig_end = find_body_start(fn_node).unwrap_or(fn_node.end_byte());
    let start = fn_node.start_byte();
    Ok(Some(splice_function_signature(
        source,
        start..sig_end,
        new_sig,
    )))
}

/// Structured edits for parts of a function signature.
#[derive(Debug, Clone, Default)]
pub struct FunctionSigEdit {
    /// New visibility (e.g. "pub", "pub(crate)", or "" for private).
    pub visibility: Option<String>,
    /// New parameter list including parens (e.g. "(x: i32, y: &str)").
    pub parameters: Option<String>,
    /// New return type including arrow if present (e.g. "-> String").
    pub return_type: Option<String>,
}

/// Error from [`FunctionSigEdit::parse_rust`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseSigError {
    pub message: String,
}

impl std::fmt::Display for ParseSigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for ParseSigError {}

impl FunctionSigEdit {
    /// Parse a Rust-like signature fragment or full line into structured fields.
    ///
    /// Accepts forms such as:
    /// - `pub fn foo(x: i32) -> T`
    /// - `pub(crate) async fn bar(...)`
    /// - `(x: i32) -> bool` (params-only)
    /// - `fn name(a: Fn(i32) -> bool, b: Vec<(u8, u8)>) -> R`
    ///
    /// Nested parens inside params are handled. When only a full free-form
    /// string is reliable, callers should prefer `new_signature` on
    /// `ast_rewrite_signature` instead. See #1493.
    pub fn parse_rust(sig: &str) -> Result<Self, ParseSigError> {
        let s = sig.trim();
        if s.is_empty() {
            return Err(ParseSigError {
                message: "empty signature".into(),
            });
        }

        // Params-only form: starts with `(`
        if s.starts_with('(') {
            return parse_params_and_return(s);
        }

        let mut rest = s;
        let mut visibility = None;

        // Visibility
        if rest.starts_with("pub(") {
            if let Some(end) = rest.find(')') {
                visibility = Some(rest[..=end].to_string());
                rest = rest[end + 1..].trim_start();
            }
        } else if rest.starts_with("pub")
            && rest
                .chars()
                .nth(3)
                .map(|c| c.is_whitespace())
                .unwrap_or(false)
        {
            visibility = Some("pub".into());
            rest = rest[3..].trim_start();
        }

        // Skip common qualifiers
        for q in ["async ", "const ", "unsafe ", "extern "] {
            if rest.starts_with(q) {
                rest = rest[q.len()..].trim_start();
                // extern "C" form
                if q.starts_with("extern")
                    && rest.starts_with('"')
                    && let Some(end) = rest[1..].find('"')
                {
                    rest = rest[end + 2..].trim_start();
                }
            }
        }

        // Optional `fn name`
        if rest.starts_with("fn ") {
            rest = rest[3..].trim_start();
            // skip name until `(`
            if let Some(paren) = rest.find('(') {
                rest = &rest[paren..];
            } else {
                return Err(ParseSigError {
                    message: format!("expected parameters after function name in `{sig}`"),
                });
            }
        } else if rest.starts_with("fn(") {
            rest = &rest[2..]; // keep `(`
        }

        if !rest.starts_with('(') {
            return Err(ParseSigError {
                message: format!("could not find parameter list in `{sig}`"),
            });
        }

        let mut parsed = parse_params_and_return(rest)?;
        if visibility.is_some() {
            parsed.visibility = visibility;
        }
        Ok(parsed)
    }
}

fn parse_params_and_return(s: &str) -> Result<FunctionSigEdit, ParseSigError> {
    let mut depth = 0i32;
    let mut params_end = None;
    for (i, ch) in s.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    params_end = Some(i + 1);
                    break;
                }
            }
            _ => {}
        }
    }
    let end = params_end.ok_or_else(|| ParseSigError {
        message: format!("unbalanced parentheses in `{s}`"),
    })?;
    let parameters = Some(s[..end].to_string());
    let after = s[end..].trim_start();
    let return_type = if after.starts_with("->") {
        Some(after.to_string())
    } else if after.is_empty() {
        None
    } else {
        // Tolerate trailing `{` body start
        let cleaned = after.trim_end_matches('{').trim();
        if cleaned.starts_with("->") {
            Some(cleaned.to_string())
        } else {
            None
        }
    };
    Ok(FunctionSigEdit {
        visibility: None,
        parameters,
        return_type,
    })
}

/// Per-language structured rewrite capabilities (#2542).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SigRewriteCaps {
    pub parameters: bool,
    pub return_type: bool,
    pub visibility: bool,
    pub generics: bool,
}

/// Fields `ast.rewrite_signature` can apply for `lang` without inventing syntax.
pub fn signature_rewrite_caps(lang: Language) -> SigRewriteCaps {
    match lang {
        Language::Rust => SigRewriteCaps {
            parameters: true,
            return_type: true,
            visibility: true,
            generics: true,
        },
        Language::Python
        | Language::TypeScript
        | Language::JavaScript
        | Language::Go
        | Language::C
        | Language::Cpp => SigRewriteCaps {
            parameters: true,
            return_type: true,
            visibility: false,
            generics: false,
        },
        Language::Java => SigRewriteCaps {
            parameters: true,
            return_type: true,
            visibility: true,
            generics: false,
        },
        Language::CSharp | Language::Php => SigRewriteCaps {
            parameters: true,
            return_type: true,
            visibility: false,
            generics: false,
        },
        Language::Ruby => SigRewriteCaps {
            parameters: true,
            return_type: false,
            visibility: false,
            generics: false,
        },
        Language::Swift | Language::Kotlin => SigRewriteCaps {
            parameters: true,
            return_type: true,
            visibility: false,
            generics: false,
        },
        _ => SigRewriteCaps {
            parameters: false,
            return_type: false,
            visibility: false,
            generics: false,
        },
    }
}

/// String checks shared by the library helper and the plan path.
/// A refused field returns before any parse.
pub(crate) fn reject_sig_edit_strings(
    lang: Language,
    edit: &FunctionSigEdit,
) -> anyhow::Result<()> {
    if let Some(params) = edit.parameters.as_deref() {
        reject_empty_parameters(params)?;
    }
    if let Some(vis) = edit.visibility.as_deref() {
        reject_whitespace_only_visibility(vis)?;
    }
    reject_unsupported_sig_edit(lang, edit)?;
    if let Some(ret) = edit.return_type.as_deref() {
        reject_return_shape(lang, ret)?;
    }
    Ok(())
}

fn reject_return_shape(lang: Language, ret: &str) -> anyhow::Result<()> {
    let trimmed = ret.trim();
    if trimmed.is_empty() {
        if lang == Language::CSharp {
            return Err(sig_invalid(format!(
                "ast.rewrite_signature return_type for {lang} is required"
            )));
        }
        return Ok(());
    }
    let ok = match lang {
        Language::Swift => trimmed.starts_with("->"),
        Language::Kotlin | Language::Php => trimmed.starts_with(':'),
        Language::CSharp => !trimmed.starts_with("->") && !trimmed.starts_with(':'),
        _ => true,
    };
    if ok {
        return Ok(());
    }
    let detail = match lang {
        Language::CSharp => "must be the type, with no -> or : prefix",
        Language::Swift => "must start with \"->\"",
        Language::Kotlin | Language::Php => "must start with ':'",
        _ => "is not valid",
    };
    Err(sig_invalid(format!(
        "ast.rewrite_signature return_type for {lang} {detail}"
    )))
}

fn sig_invalid(msg: String) -> anyhow::Error {
    anyhow::Error::new(crate::exit::InvalidInputError { msg })
}

fn reject_unsupported_sig_edit(lang: Language, edit: &FunctionSigEdit) -> anyhow::Result<()> {
    let caps = signature_rewrite_caps(lang);
    let mut bad = Vec::new();
    if edit.parameters.is_some() && !caps.parameters {
        bad.push("parameters");
    }
    if edit.return_type.is_some() && !caps.return_type {
        bad.push("return_type");
    }
    if edit.visibility.is_some() && !caps.visibility {
        bad.push("visibility");
    }
    if !bad.is_empty() {
        return Err(anyhow::Error::new(crate::exit::InvalidInputError {
            msg: format!(
                "ast.rewrite_signature does not support {} for {lang}",
                bad.join(", ")
            ),
        }));
    }
    Ok(())
}

/// Rewrite function signature with structured changes for visibility, parameters, return type.
/// Preserves function name, body, and other source exactly. Uses tree-sitter for location.
///
/// Supports all languages with tree-sitter grammars. For Rust, uses full reconstruction
/// (preserving async/unsafe/const/extern qualifiers). For other languages, uses surgical
/// node replacement: each `FunctionSigEdit` field replaces the corresponding AST node
/// in-place, preserving everything else.
///
/// The `return_type` value should use the target language's native syntax:
/// - Rust: `"-> String"`
/// - Python: `"-> dict"` (the `-> ` prefix is part of the value)
/// - TypeScript: `": Promise<Response>"` (the `: ` prefix is part of the value)
/// - Go: `"error"` or `"(*Response, error)"` (no prefix)
/// - Java: `"Response"` (placed before the method name)
/// - Swift: `"-> Int"` (arrow included). Ruby has parameters and no return type.
/// - Kotlin and PHP: `": Int"` / `": string"` (colon included)
/// - C#: `"Task<string>"` (the type only, before the name)
/// - Shell has neither parameters nor a return type.
///
/// Plan op `ast.rewrite_signature`, library `api::ast_rewrite_signature`, and MCP
/// `ast_rewrite_signature` wrap this helper for on-disk / agent use (#1459).
/// See #797, #1266, #821.
pub fn rewrite_function_signature(
    source: &str,
    old_name: &str,
    edit: &FunctionSigEdit,
    lang: Language,
) -> Option<String> {
    try_rewrite_function_signature(source, old_name, edit, lang)
        .ok()
        .flatten()
}

/// Like [`rewrite_function_signature`], but a parse deadline is
/// [`crate::exit::ParseTimeoutError`] instead of `None`.
///
/// Missing grammar, unknown language, and no matching name stay `None`.
/// Prefer this when a host must not treat a parse deadline as
/// "function not found" (#2449).
///
/// ```
/// use patchloom::ast::rewrite::{rewrite_function_signature_or_timeout, FunctionSigEdit};
/// use patchloom::ast::Language;
///
/// let edit = FunctionSigEdit {
///     parameters: Some("()".into()),
///     ..Default::default()
/// };
/// let out = rewrite_function_signature_or_timeout(
///     "fn foo(x: i32) { 1 }",
///     "foo",
///     &edit,
///     Language::Rust,
/// )
/// .unwrap()
/// .unwrap();
/// assert!(out.contains("fn foo()"));
/// ```
pub fn rewrite_function_signature_or_timeout(
    source: &str,
    old_name: &str,
    edit: &FunctionSigEdit,
    lang: Language,
) -> anyhow::Result<Option<String>> {
    try_rewrite_function_signature(source, old_name, edit, lang)
}

/// Like [`rewrite_function_signature`], but a parse deadline is
/// [`crate::exit::ParseTimeoutError`] instead of `None`.
pub(crate) fn try_rewrite_function_signature(
    source: &str,
    old_name: &str,
    edit: &FunctionSigEdit,
    lang: Language,
) -> anyhow::Result<Option<String>> {
    reject_sig_edit_strings(lang, edit)?;
    try_rewrite_function_signature_in_tree(source, None, old_name, edit, lang)
}

/// Like [`try_rewrite_function_signature`] using a pre-parsed tree (tx tree cache).
pub(crate) fn try_rewrite_function_signature_in_tree(
    source: &str,
    tree: Option<&tree_sitter_lib::Tree>,
    old_name: &str,
    edit: &FunctionSigEdit,
    lang: Language,
) -> anyhow::Result<Option<String>> {
    reject_sig_edit_strings(lang, edit)?;
    if lang == Language::Rust {
        return rewrite_rust_sig(source, tree, old_name, edit);
    }
    rewrite_sig_generic(source, tree, old_name, edit, lang)
}

/// Rust-specific full reconstruction: extracts visibility, qualifiers, params,
/// return type from tree-sitter nodes and rebuilds the signature.
fn rewrite_rust_sig(
    source: &str,
    tree: Option<&tree_sitter_lib::Tree>,
    old_name: &str,
    edit: &FunctionSigEdit,
) -> anyhow::Result<Option<String>> {
    let owned;
    let tree = if let Some(t) = tree {
        t
    } else {
        let Some((parsed, _)) = parse_or_timeout(source, Language::Rust)? else {
            return Ok(None);
        };
        owned = parsed;
        &owned
    };
    let root = tree.root_node();

    let Some(fn_node) = find_fn_for_rewrite(root, source, old_name) else {
        return Ok(None);
    };

    let vis = edit.visibility.as_deref().unwrap_or_else(|| {
        child_text_by_kind(fn_node, "visibility_modifier", source).unwrap_or("")
    });
    let params = edit
        .parameters
        .as_deref()
        .unwrap_or_else(|| child_text_by_kind(fn_node, "parameters", source).unwrap_or("()"));
    let ret = edit
        .return_type
        .as_deref()
        .map(str::trim)
        .unwrap_or_else(|| extract_return_type(fn_node, source).unwrap_or(""));

    let qualifiers = extract_fn_qualifiers(fn_node, source);
    let generics = child_text_by_kind(fn_node, "type_parameters", source).unwrap_or("");
    let where_clause = child_text_by_kind(fn_node, "where_clause", source).unwrap_or("");

    let vis_part = if vis.is_empty() {
        String::new()
    } else {
        format!("{} ", vis)
    };
    let qual_part = if qualifiers.is_empty() {
        String::new()
    } else {
        format!("{} ", qualifiers)
    };
    let ret_part = if ret.is_empty() {
        String::new()
    } else if ret.starts_with("->") {
        format!(" {ret}")
    } else {
        format!(" -> {ret}")
    };
    let where_part = if where_clause.is_empty() {
        String::new()
    } else {
        format!(" {where_clause}")
    };
    let new_sig = format!(
        "{}{}fn {}{}{}{}{}",
        vis_part, qual_part, old_name, generics, params, ret_part, where_part
    );

    // Preserve body gap via shared splice (#1503).
    let sig_end = find_body_start(fn_node).unwrap_or(fn_node.end_byte());
    let start = fn_node.start_byte();
    Ok(Some(splice_function_signature(
        source,
        start..sig_end,
        &new_sig,
    )))
}

/// Node kinds that represent function parameters across languages.
const PARAM_NODE_KINDS: &[&str] = &[
    "parameters",                // Rust, Python
    "formal_parameters",         // TypeScript, JavaScript, Java, PHP
    "parameter_list",            // Go, C, C++, C#
    "method_parameters",         // Ruby
    "function_value_parameters", // Kotlin
];

/// Generic multi-language rewrite: surgical node replacement within the
/// signature span. Finds the function via language-agnostic `find_function_node`,
/// then replaces individual sub-nodes (parameters, return type, visibility)
/// in right-to-left order to avoid offset invalidation.
fn rewrite_sig_generic(
    source: &str,
    tree: Option<&tree_sitter_lib::Tree>,
    old_name: &str,
    edit: &FunctionSigEdit,
    lang: Language,
) -> anyhow::Result<Option<String>> {
    let owned;
    let tree = if let Some(t) = tree {
        t
    } else {
        let Some((parsed, _)) = parse_or_timeout(source, lang)? else {
            return Ok(None);
        };
        owned = parsed;
        &owned
    };
    let root = tree.root_node();
    let skip_constructors = edit.return_type.is_some();
    let Some(fn_node) = find_function_node(root, source, old_name, skip_constructors) else {
        return Ok(None);
    };
    let sig_end = find_body_start(fn_node).unwrap_or(fn_node.end_byte());
    let sig_start = fn_node.start_byte();

    let mut edits: Vec<(std::ops::Range<usize>, String)> = Vec::new();

    // -- Visibility / modifiers --
    if let Some(new_vis) = &edit.visibility {
        if let Some(node) = find_modifier_node(fn_node, lang) {
            let end = node.end_byte();
            // Consume trailing whitespace so we don't leave a double space
            let ws_end = if source.as_bytes().get(end) == Some(&b' ') {
                end + 1
            } else {
                end
            };
            if new_vis.is_empty() {
                edits.push((node.start_byte()..ws_end, String::new()));
            } else {
                edits.push((node.start_byte()..end, new_vis.clone()));
            }
        } else if !new_vis.is_empty() {
            // Insert at the start of the signature
            edits.push((sig_start..sig_start, format!("{} ", new_vis)));
        }
    }

    // -- Parameters --
    if let Some(new_params) = &edit.parameters {
        if let Some(range) = parameter_replace_span(fn_node, lang, source) {
            edits.push((range, new_params.clone()));
        } else if lang == Language::Ruby {
            let Some(name_node) = fn_node.child_by_field_name("name") else {
                return Err(sig_invalid(format!(
                    "ast.rewrite_signature could not locate parameters for {lang}"
                )));
            };
            let at = name_node.end_byte();
            edits.push((at..at, new_params.clone()));
        } else {
            return Err(sig_invalid(format!(
                "ast.rewrite_signature could not locate parameters for {lang}"
            )));
        }
    }

    // -- Return type --
    if let Some(new_ret) = &edit.return_type {
        let ret_empty = new_ret.trim().is_empty();
        if lang == Language::Swift {
            if let Some(swift_edits) = swift_return_edits(fn_node, source, new_ret, ret_empty) {
                edits.extend(swift_edits);
            } else if !ret_empty {
                edits.push(swift_return_insert(fn_node, source, new_ret));
            }
        } else if lang == Language::Kotlin {
            if let Some(kotlin_edits) = kotlin_return_edits(fn_node, source, new_ret, ret_empty) {
                edits.extend(kotlin_edits);
            } else if !ret_empty {
                let insert_pos = parameter_node(fn_node)
                    .map(|n| n.end_byte())
                    .unwrap_or(sig_end);
                edits.push((insert_pos..insert_pos, format!(" {new_ret}")));
            }
        } else if let Some(range) = return_replace_span(fn_node, lang, sig_end, source) {
            if ret_empty {
                let trimmed_start = source[..range.start].trim_end().len();
                edits.push((trimmed_start..range.end, String::new()));
            } else {
                edits.push((range, new_ret.clone()));
            }
        } else if ret_empty {
            // Optional annotation already absent. C# empty return is rejected earlier.
        } else if lang == Language::CSharp {
            return Err(sig_invalid(format!(
                "ast.rewrite_signature could not locate return_type for {lang}"
            )));
        } else {
            let insert_pos = parameter_node(fn_node)
                .map(|n| n.end_byte())
                .unwrap_or(sig_end);
            edits.push((insert_pos..insert_pos, format!(" {new_ret}")));
        }
    }

    // Sort right-to-left by start position so earlier splices don't shift later ones
    edits.sort_by_key(|e| std::cmp::Reverse(e.0.start));
    let mut result = source.to_string();
    for (range, text) in edits {
        result.replace_range(range, &text);
    }
    Ok(Some(result))
}

/// Find the first child node matching any of the given kinds.
/// Also searches one level inside declarator nodes (C/C++ nesting).
fn find_first_child_of_kinds<'a>(
    node: tree_sitter_lib::Node<'a>,
    kinds: &[&str],
) -> Option<tree_sitter_lib::Node<'a>> {
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if kinds.contains(&child.kind()) {
            return Some(child);
        }
        // C/C++: parameters live inside function_declarator, not as direct children
        if child.kind().contains("declarator") {
            let mut inner = child.walk();
            for grandchild in child.children(&mut inner) {
                if kinds.contains(&grandchild.kind()) {
                    return Some(grandchild);
                }
            }
        }
    }
    None
}

/// Find the Nth (0-based) child node matching any of the given kinds.
fn find_nth_child_of_kinds<'a>(
    node: tree_sitter_lib::Node<'a>,
    kinds: &[&str],
    n: usize,
) -> Option<tree_sitter_lib::Node<'a>> {
    let mut cursor = node.walk();
    let mut count = 0;
    for child in node.children(&mut cursor) {
        if kinds.contains(&child.kind()) {
            if count == n {
                return Some(child);
            }
            count += 1;
        }
    }
    None
}

fn parameter_node(fn_node: tree_sitter_lib::Node) -> Option<tree_sitter_lib::Node> {
    if fn_node.kind() == "method_declaration" {
        // Go's first parameter_list is the receiver. C# and PHP hit field `parameters`.
        fn_node
            .child_by_field_name("parameters")
            .or_else(|| find_nth_child_of_kinds(fn_node, PARAM_NODE_KINDS, 1))
    } else {
        find_first_child_of_kinds(fn_node, PARAM_NODE_KINDS)
    }
}

fn parameter_replace_span(
    fn_node: tree_sitter_lib::Node,
    lang: Language,
    source: &str,
) -> Option<std::ops::Range<usize>> {
    if lang == Language::Swift {
        return swift_parameter_span(fn_node);
    }
    let node = parameter_node(fn_node)?;
    let mut start = node.start_byte();
    // Bare Ruby params (`def process data`) have no parentheses. The caller
    // string includes them, so drop the space that separated the name.
    if lang == Language::Ruby
        && !source[start..node.end_byte()].starts_with('(')
        && let Some(name) = fn_node.child_by_field_name("name")
    {
        let gap = &source[name.end_byte()..start];
        if !gap.is_empty() && gap.chars().all(|ch| ch == ' ' || ch == '\t') {
            start = name.end_byte();
        }
    }
    Some(start..node.end_byte())
}

fn return_replace_span(
    fn_node: tree_sitter_lib::Node,
    lang: Language,
    sig_end: usize,
    source: &str,
) -> Option<std::ops::Range<usize>> {
    match lang {
        Language::Swift => swift_return_span(fn_node),
        Language::CSharp => csharp_return_span(fn_node),
        Language::Php => php_return_span(fn_node),
        _ => find_return_type_range(fn_node, lang, sig_end, source),
    }
}

fn direct_child_kind<'a>(
    node: tree_sitter_lib::Node<'a>,
    kind: &str,
) -> Option<tree_sitter_lib::Node<'a>> {
    let mut cursor = node.walk();
    node.children(&mut cursor)
        .find(|child| child.kind() == kind)
}

/// Swift parameter clauses are an inlined `(` `)` repeat, not a named node.
fn swift_parameter_span(fn_node: tree_sitter_lib::Node) -> Option<std::ops::Range<usize>> {
    let name_end = fn_node.child_by_field_name("name")?.end_byte();
    let mut open = None;
    let mut close = None;
    let mut cursor = fn_node.walk();
    for child in fn_node.children(&mut cursor) {
        if child.start_byte() < name_end {
            continue;
        }
        if matches!(
            child.kind(),
            "async" | "throws" | "throws_clause" | "->" | "type_constraints" | "function_body"
        ) {
            break;
        }
        if child.kind() == "(" && open.is_none() {
            open = Some(child.start_byte());
        }
        if child.kind() == ")" {
            close = Some(child.end_byte());
        }
    }
    Some(open?..close?)
}

/// Replace or remove a Swift `->` production.
///
/// A comment between `->` and the type is not one range with both, so the
/// arrow and the type are separate edits and the comment bytes stay.
fn swift_return_edits(
    fn_node: tree_sitter_lib::Node,
    source: &str,
    new_ret: &str,
    remove: bool,
) -> Option<Vec<(std::ops::Range<usize>, String)>> {
    let mut cursor = fn_node.walk();
    let children: Vec<_> = fn_node.children(&mut cursor).collect();
    let arrow_idx = children.iter().position(|child| child.kind() == "->")?;
    let arrow = children[arrow_idx];
    let mut saw_type = false;
    let mut skipped_comment = false;
    let mut parts = Vec::new();
    for child in children.iter().skip(arrow_idx + 1) {
        let kind = child.kind();
        if matches!(kind, "type_constraints" | "function_body") {
            break;
        }
        if matches!(kind, "comment" | "multiline_comment") {
            if saw_type {
                break;
            }
            skipped_comment = true;
            continue;
        }
        if kind == "!" && !saw_type {
            break;
        }
        if kind != "parameter_modifiers" && kind != "!" {
            saw_type = true;
        }
        parts.push(*child);
        if kind == "!" {
            break;
        }
    }
    let replacement = if remove {
        String::new()
    } else {
        new_ret.to_string()
    };
    let arrow_start = if remove {
        source[..arrow.start_byte()].trim_end().len()
    } else {
        arrow.start_byte()
    };
    if parts.is_empty() {
        return Some(vec![(arrow_start..arrow.end_byte(), replacement)]);
    }
    if !skipped_comment {
        let end = parts.last()?.end_byte();
        return Some(vec![(arrow_start..end, replacement)]);
    }
    let mut edits = vec![(arrow_start..arrow.end_byte(), replacement)];
    for part in &parts {
        let mut start = part.start_byte();
        while start > arrow.end_byte() {
            let prev = source.as_bytes()[start - 1];
            if prev == b' ' || prev == b'\t' {
                start -= 1;
            } else {
                break;
            }
        }
        edits.push((start..part.end_byte(), String::new()));
    }
    Some(edits)
}

/// `->` through modifiers, the type, and an immediate `!`. Stops before a comment.
fn swift_return_span(fn_node: tree_sitter_lib::Node) -> Option<std::ops::Range<usize>> {
    let mut cursor = fn_node.walk();
    let children: Vec<_> = fn_node.children(&mut cursor).collect();
    let arrow = children.iter().position(|child| child.kind() == "->")?;
    let start = children[arrow].start_byte();
    let mut end = children[arrow].end_byte();
    for child in children.iter().skip(arrow + 1) {
        if matches!(
            child.kind(),
            "comment" | "multiline_comment" | "type_constraints" | "function_body"
        ) {
            break;
        }
        end = child.end_byte();
    }
    Some(start..end)
}

fn swift_return_insert(
    fn_node: tree_sitter_lib::Node,
    source: &str,
    value: &str,
) -> (std::ops::Range<usize>, String) {
    let anchor = direct_child_kind(fn_node, "type_constraints")
        .or_else(|| direct_child_kind(fn_node, "function_body"))
        .map(|node| node.start_byte())
        .unwrap_or_else(|| fn_node.end_byte());
    let mut text = String::new();
    if anchor > 0
        && source.is_char_boundary(anchor)
        && source[..anchor]
            .chars()
            .next_back()
            .is_some_and(|ch| !ch.is_whitespace())
    {
        text.push(' ');
    }
    text.push_str(value.trim());
    if source.is_char_boundary(anchor)
        && source[anchor..]
            .chars()
            .next()
            .is_some_and(|ch| !ch.is_whitespace())
    {
        text.push(' ');
    }
    (anchor..anchor, text)
}

fn kotlin_gap_comment(kind: &str) -> bool {
    matches!(kind, "line_comment" | "multiline_comment" | "comment")
}

/// Replace or remove a Kotlin `:` return. Comments before the colon, or
/// between the colon and the type, stay outside the replaced bytes.
fn kotlin_return_edits(
    fn_node: tree_sitter_lib::Node,
    source: &str,
    new_ret: &str,
    remove: bool,
) -> Option<Vec<(std::ops::Range<usize>, String)>> {
    let params_end = direct_child_kind(fn_node, "function_value_parameters")?.end_byte();
    let mut cursor = fn_node.walk();
    let children: Vec<_> = fn_node.children(&mut cursor).collect();
    let mut colon = None;
    let mut parts = Vec::new();
    let mut comment_inside = false;
    for child in children {
        if child.start_byte() < params_end {
            continue;
        }
        let kind = child.kind();
        if matches!(kind, "type_constraints" | "function_body") {
            break;
        }
        if kotlin_gap_comment(kind) {
            if colon.is_some() {
                comment_inside = true;
            }
            continue;
        }
        if colon.is_none() {
            if kind == ":" {
                colon = Some(child);
            }
            continue;
        }
        if kind == "type_modifiers" {
            parts.push(child);
            continue;
        }
        parts.push(child);
        break;
    }
    let colon = colon?;
    let replacement = if remove {
        String::new()
    } else {
        new_ret.to_string()
    };
    let colon_start = if remove {
        source[..colon.start_byte()].trim_end().len()
    } else {
        colon.start_byte()
    };
    if parts.is_empty() {
        return Some(vec![(colon_start..colon.end_byte(), replacement)]);
    }
    if !comment_inside {
        let end = parts.last()?.end_byte();
        return Some(vec![(colon_start..end, replacement)]);
    }
    if remove {
        let mut edits = vec![(colon_start..colon.end_byte(), String::new())];
        for part in &parts {
            edits.push((part.start_byte()..part.end_byte(), String::new()));
        }
        return Some(edits);
    }
    // The colon and the comment stay. Only the type node changes, so
    // `/* keep */` remains between `:` and the new type.
    let type_text = new_ret.trim().trim_start_matches(':').trim().to_string();
    let type_node = parts.last()?;
    let mut edits = vec![(type_node.start_byte()..type_node.end_byte(), type_text)];
    for part in &parts[..parts.len() - 1] {
        edits.push((part.start_byte()..part.end_byte(), String::new()));
    }
    Some(edits)
}

fn csharp_return_span(fn_node: tree_sitter_lib::Node) -> Option<std::ops::Range<usize>> {
    let field = if fn_node.kind() == "local_function_statement" {
        "type"
    } else {
        "returns"
    };
    let node = fn_node.child_by_field_name(field)?;
    Some(node.start_byte()..node.end_byte())
}

fn php_return_span(fn_node: tree_sitter_lib::Node) -> Option<std::ops::Range<usize>> {
    let ty = fn_node.child_by_field_name("return_type")?;
    let mut colon_start = None;
    let mut cursor = fn_node.walk();
    for child in fn_node.children(&mut cursor) {
        if child.kind() == ":" && child.end_byte() <= ty.start_byte() {
            colon_start = Some(child.start_byte());
        }
    }
    Some(colon_start.unwrap_or_else(|| ty.start_byte())..ty.end_byte())
}

/// Find the visibility/modifier node for a function definition.
fn find_modifier_node(
    fn_node: tree_sitter_lib::Node,
    lang: Language,
) -> Option<tree_sitter_lib::Node> {
    match lang {
        Language::Java => {
            let mods = find_first_child_of_kinds(fn_node, &["modifiers"])?;
            let mut cursor = mods.walk();
            mods.children(&mut cursor)
                .find(|c| matches!(c.kind(), "public" | "protected" | "private"))
        }
        _ => find_first_child_of_kinds(fn_node, &["visibility_modifier", "visibility"]),
    }
}

/// Find the byte range of the return type in a function signature.
/// Returns the range that should be replaced (includes language-specific prefix like `-> ` or `: `).
fn find_return_type_range(
    fn_node: tree_sitter_lib::Node,
    lang: Language,
    sig_end: usize,
    source: &str,
) -> Option<std::ops::Range<usize>> {
    match lang {
        Language::Python => {
            // Python: `-> type` after parameters, before the colon.
            // tree-sitter-python: "->" child followed by a "type" child.
            let mut cursor = fn_node.walk();
            let mut arrow_start = None;
            for child in fn_node.children(&mut cursor) {
                if child.kind() == "->" {
                    arrow_start = Some(child.start_byte());
                    continue;
                }
                if let Some(a) = arrow_start
                    && child.kind() == "type"
                {
                    return Some(a..child.end_byte());
                }
            }
            None
        }
        Language::Go => {
            // Go: "result" field after parameters (single type or parenthesized list).
            fn_node
                .child_by_field_name("result")
                .map(|n| n.start_byte()..n.end_byte())
        }
        Language::TypeScript | Language::JavaScript => {
            // TS/JS: "return_type" or "type_annotation" child.
            find_first_child_of_kinds(fn_node, &["return_type", "type_annotation"])
                .map(|n| n.start_byte()..n.end_byte())
        }
        Language::Java => {
            // Java: return type node appears before the name. It's a direct child
            // with a type kind (void_type, type_identifier, generic_type, etc.).
            // We find it by looking for type-like children that come before the
            // function name identifier.
            let name_start = fn_node
                .child_by_field_name("name")
                .map(|n| n.start_byte())
                .unwrap_or(sig_end);
            let type_kinds = [
                "void_type",
                "type_identifier",
                "generic_type",
                "integral_type",
                "boolean_type",
                "floating_point_type",
                "array_type",
                "scoped_type_identifier",
            ];
            let mut cursor = fn_node.walk();
            for child in fn_node.children(&mut cursor) {
                if child.start_byte() < name_start && type_kinds.contains(&child.kind()) {
                    return Some(child.start_byte()..child.end_byte());
                }
            }
            None
        }
        Language::C | Language::Cpp => {
            // C/C++: return type is a type specifier before the declarator.
            let decl_start =
                find_first_child_of_kinds(fn_node, &["declarator", "function_declarator"])
                    .map(|n| n.start_byte())
                    .unwrap_or(sig_end);
            let type_kinds = [
                "primitive_type",
                "type_identifier",
                "sized_type_specifier",
                "struct_specifier",
                "enum_specifier",
                "union_specifier",
                "template_type",
                "qualified_identifier",
                "placeholder_type_specifier",
                "decltype",
            ];
            let mut cursor = fn_node.walk();
            for child in fn_node.children(&mut cursor) {
                if child.start_byte() < decl_start && type_kinds.contains(&child.kind()) {
                    let mut start = child.start_byte();
                    let mut end = child.end_byte();
                    // Pull in every adjacent type_qualifier (`const volatile int`
                    // and postfix `int const`). One pass only sees the nearest
                    // qualifier, because the next one is separated by that text.
                    loop {
                        let mut moved = false;
                        let mut qual = fn_node.walk();
                        for sib in fn_node.children(&mut qual) {
                            if sib.kind() != "type_qualifier" {
                                continue;
                            }
                            if sib.end_byte() <= start {
                                let between = &source[sib.end_byte()..start];
                                if between.chars().all(|ch| ch.is_whitespace()) {
                                    start = sib.start_byte();
                                    moved = true;
                                }
                            } else if sib.start_byte() >= end {
                                let between = &source[end..sib.start_byte()];
                                if between.chars().all(|ch| ch.is_whitespace()) {
                                    end = sib.end_byte();
                                    moved = true;
                                }
                            }
                        }
                        if !moved {
                            break;
                        }
                    }
                    return Some(start..end);
                }
            }
            None
        }
        _ => None,
    }
}

/// Extract the return type from a function_item node. tree-sitter-rust has no
/// "return_type" wrapper; the return type is a `->` child followed by a type
/// child (e.g. `generic_type`). Returns `"-> Type"` including the arrow.
fn extract_return_type<'a>(fn_node: tree_sitter_lib::Node, source: &'a str) -> Option<&'a str> {
    let mut cursor = fn_node.walk();
    let mut arrow_start = None;
    for child in fn_node.children(&mut cursor) {
        if child.kind() == "->" {
            arrow_start = Some(child.start_byte());
            continue;
        }
        if let Some(a) = arrow_start {
            // The child right after "->" is the type node.
            return Some(source[a..child.end_byte()].trim_end());
        }
    }
    None
}

/// Extract function qualifiers (async, unsafe, const, extern "C") from a
/// function_item node by scanning the source text between the visibility
/// (or node start) and the "fn" keyword. This is more robust than matching
/// tree-sitter node kinds, which vary across grammar versions.
fn extract_fn_qualifiers(fn_node: tree_sitter_lib::Node, source: &str) -> String {
    let node_text = &source[fn_node.start_byte()..fn_node.end_byte()];
    // Find "fn " (with trailing space) in the node text.
    // Everything between the visibility and "fn " consists of qualifiers.
    let fn_pos = match node_text.find("fn ") {
        Some(pos) => pos,
        None => return String::new(),
    };
    let prefix = &node_text[..fn_pos];
    // Strip the visibility part (e.g., "pub ", "pub(crate) ") if present.
    let vis = child_text_by_kind(fn_node, "visibility_modifier", source)
        .or_else(|| child_text_by_kind(fn_node, "visibility", source));
    let quals = if let Some(v) = vis {
        // Remove the visibility and any trailing whitespace
        let after_vis = prefix.strip_prefix(v).unwrap_or(prefix);
        after_vis.trim()
    } else {
        prefix.trim()
    };
    quals.to_string()
}

// Small helper duplicated from internal for rewrite (to avoid exposing private).
fn find_fn_for_rewrite<'a>(
    node: tree_sitter_lib::Node<'a>,
    source: &str,
    old_name: &str,
) -> Option<tree_sitter_lib::Node<'a>> {
    if node.kind() == "function_item"
        && let Some(id) = child_text_by_kind(node, "identifier", source)
        && id == old_name
    {
        return Some(node);
    }
    let mut c = node.walk();
    for child in node.children(&mut c) {
        if let Some(found) = find_fn_for_rewrite(child, source, old_name) {
            return Some(found);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewrite_function_signature_structured() {
        let src = "fn old(a: i32) -> i32 { a }\nfn other() {}";
        let edit = FunctionSigEdit {
            visibility: Some("pub(crate)".to_string()),
            parameters: Some("(x: u32, y: &str)".to_string()),
            return_type: Some("-> String".to_string()),
        };
        let res = rewrite_function_signature(src, "old", &edit, Language::Rust);
        let out = res.expect("rewrite_function_signature should succeed for matching name");
        assert!(out.contains("pub(crate) fn old(x: u32, y: &str) -> String"));
        assert!(out.contains("fn other"));
        assert!(!out.contains("fn old(a: i32)"));
    }

    // Regression: rewrite_function_signature must preserve qualifiers
    // (async, unsafe, const, extern) from the original function.
    #[test]
    fn rewrite_function_signature_preserves_async() {
        let src = "pub async fn process(data: &[u8]) -> Result<()> { Ok(()) }";
        let edit = FunctionSigEdit {
            visibility: None,
            parameters: Some("(input: &str)".to_string()),
            return_type: None,
        };
        let res = rewrite_function_signature(src, "process", &edit, Language::Rust);
        let out = res.expect("rewrite should succeed");
        assert!(
            out.contains("pub async fn process(input: &str) -> Result<()>"),
            "async qualifier should be preserved: {out}"
        );
    }

    /// Generics, `->`, and where-clause must survive a param-only rewrite (#2477).
    #[test]
    fn rewrite_rust_sig_keeps_generics_where_and_arrow() {
        let src = "fn foo<T: Clone>(x: T) -> T where T: Default { x }";
        let edit = FunctionSigEdit {
            visibility: None,
            parameters: Some("(y: T)".to_string()),
            return_type: None,
        };
        let out = rewrite_function_signature(src, "foo", &edit, Language::Rust)
            .expect("rewrite should succeed");
        assert!(
            out.contains("fn foo<T: Clone>(y: T) -> T where T: Default"),
            "generics, arrow, and where must be kept: {out}"
        );
        assert!(
            !out.contains("fn foo(y: T) T") && !out.contains("fn foo(x: T) T"),
            "must not drop -> or generics: {out}"
        );
    }

    #[test]
    fn rewrite_function_signature_preserves_unsafe() {
        let src = "pub unsafe fn dangerous(ptr: *const u8) {}";
        let edit = FunctionSigEdit {
            visibility: None,
            parameters: Some("(ptr: *mut u8)".to_string()),
            return_type: None,
        };
        let res = rewrite_function_signature(src, "dangerous", &edit, Language::Rust);
        let out = res.expect("rewrite should succeed");
        assert!(
            out.contains("pub unsafe fn dangerous(ptr: *mut u8)"),
            "unsafe qualifier should be preserved: {out}"
        );
    }

    // ── multi-language rewrite_function_signature tests (#1266) ──

    #[test]
    fn rewrite_python_params() {
        let src = "def process(data: list) -> dict:\n    return {}\n";
        let edit = FunctionSigEdit {
            parameters: Some("(data: list, validate: bool = True)".to_string()),
            ..Default::default()
        };
        let out = rewrite_function_signature(src, "process", &edit, Language::Python).unwrap();
        assert!(
            out.contains("def process(data: list, validate: bool = True) -> dict:"),
            "should replace params: {out}"
        );
        assert!(out.contains("return {}"), "body preserved");
    }

    #[test]
    fn rewrite_python_return_type() {
        let src = "def process(data: list) -> dict:\n    return {}\n";
        let edit = FunctionSigEdit {
            return_type: Some("-> list".to_string()),
            ..Default::default()
        };
        let out = rewrite_function_signature(src, "process", &edit, Language::Python).unwrap();
        assert!(
            out.contains("def process(data: list) -> list:"),
            "should replace return type: {out}"
        );
    }

    #[test]
    fn rewrite_python_add_return_type() {
        let src = "def process(data):\n    pass\n";
        let edit = FunctionSigEdit {
            return_type: Some("-> dict".to_string()),
            ..Default::default()
        };
        let out = rewrite_function_signature(src, "process", &edit, Language::Python).unwrap();
        assert!(out.contains("-> dict"), "should add return type: {out}");
    }

    #[test]
    fn rewrite_python_async_preserved() {
        let src = "async def fetch(url: str) -> bytes:\n    pass\n";
        let edit = FunctionSigEdit {
            parameters: Some("(url: str, timeout: int = 30)".to_string()),
            ..Default::default()
        };
        let out = rewrite_function_signature(src, "fetch", &edit, Language::Python).unwrap();
        assert!(
            out.contains("async def fetch(url: str, timeout: int = 30)"),
            "async should be preserved: {out}"
        );
    }

    #[test]
    fn rewrite_typescript_params() {
        let src = "function fetchData(url: string): Promise<Response> {\n  return fetch(url);\n}\n";
        let edit = FunctionSigEdit {
            parameters: Some("(url: string, options?: RequestInit)".to_string()),
            ..Default::default()
        };
        let out =
            rewrite_function_signature(src, "fetchData", &edit, Language::TypeScript).unwrap();
        assert!(
            out.contains("function fetchData(url: string, options?: RequestInit)"),
            "should replace params: {out}"
        );
        assert!(out.contains("return fetch(url)"), "body preserved");
    }

    #[test]
    fn rewrite_typescript_return_type() {
        let src = "function fetchData(url: string): Promise<Response> {\n  return fetch(url);\n}\n";
        let edit = FunctionSigEdit {
            return_type: Some(": Promise<Result[]>".to_string()),
            ..Default::default()
        };
        let out =
            rewrite_function_signature(src, "fetchData", &edit, Language::TypeScript).unwrap();
        assert!(
            out.contains(": Promise<Result[]>"),
            "should replace return type: {out}"
        );
    }

    #[test]
    fn rewrite_go_function_params() {
        let src =
            "func HandleRequest(w http.ResponseWriter, r *http.Request) error {\n\treturn nil\n}\n";
        let edit = FunctionSigEdit {
            parameters: Some(
                "(ctx context.Context, w http.ResponseWriter, r *http.Request)".to_string(),
            ),
            ..Default::default()
        };
        let out = rewrite_function_signature(src, "HandleRequest", &edit, Language::Go).unwrap();
        assert!(
            out.contains(
                "func HandleRequest(ctx context.Context, w http.ResponseWriter, r *http.Request)"
            ),
            "should replace params: {out}"
        );
        assert!(out.contains("return nil"), "body preserved");
    }

    #[test]
    fn rewrite_go_function_return_type() {
        let src =
            "func HandleRequest(w http.ResponseWriter, r *http.Request) error {\n\treturn nil\n}\n";
        let edit = FunctionSigEdit {
            return_type: Some("(*Response, error)".to_string()),
            ..Default::default()
        };
        let out = rewrite_function_signature(src, "HandleRequest", &edit, Language::Go).unwrap();
        assert!(
            out.contains("(*Response, error)"),
            "should replace return type: {out}"
        );
    }

    #[test]
    fn rewrite_go_method_params() {
        let src = "func (s *Server) HandleRequest(w http.ResponseWriter, r *http.Request) error {\n\treturn nil\n}\n";
        let edit = FunctionSigEdit {
            parameters: Some("(ctx context.Context, r *http.Request)".to_string()),
            ..Default::default()
        };
        let out = rewrite_function_signature(src, "HandleRequest", &edit, Language::Go).unwrap();
        assert!(
            out.contains("func (s *Server) HandleRequest(ctx context.Context, r *http.Request)"),
            "should replace method params without touching receiver: {out}"
        );
    }

    #[test]
    fn rewrite_java_params() {
        let src = "public class Foo {\n    public void processEvent(Event e) {\n        // body\n    }\n}\n";
        let edit = FunctionSigEdit {
            parameters: Some("(Event e, Config config)".to_string()),
            ..Default::default()
        };
        let out = rewrite_function_signature(src, "processEvent", &edit, Language::Java).unwrap();
        assert!(
            out.contains("processEvent(Event e, Config config)"),
            "should replace params: {out}"
        );
    }

    #[test]
    fn rewrite_java_return_type() {
        let src = "public class Foo {\n    public void processEvent(Event e) {\n        // body\n    }\n}\n";
        let edit = FunctionSigEdit {
            return_type: Some("Response".to_string()),
            ..Default::default()
        };
        let out = rewrite_function_signature(src, "processEvent", &edit, Language::Java).unwrap();
        assert!(
            out.contains("public Response processEvent"),
            "should replace return type: {out}"
        );
    }

    #[test]
    fn rewrite_java_visibility() {
        let src = "public class Foo {\n    public void processEvent(Event e) {\n        // body\n    }\n}\n";
        let edit = FunctionSigEdit {
            visibility: Some("protected".to_string()),
            ..Default::default()
        };
        let out = rewrite_function_signature(src, "processEvent", &edit, Language::Java).unwrap();
        assert!(
            out.contains("protected void processEvent"),
            "should replace visibility: {out}"
        );
    }

    #[test]
    fn java_visibility_keeps_static_and_annotations() {
        let src = "public class Foo {\n    @Override\n    public static void processEvent(Event e) {\n        // body\n    }\n}\n";
        let edit = FunctionSigEdit {
            visibility: Some("protected".to_string()),
            ..Default::default()
        };
        let out = rewrite_function_signature(src, "processEvent", &edit, Language::Java).unwrap();
        assert!(out.contains("@Override"), "annotation must stay: {out}");
        assert!(out.contains("static"), "static must stay: {out}");
        assert!(
            out.contains("protected") && !out.contains("public static"),
            "only the access keyword changes: {out}"
        );
    }

    #[test]
    fn cpp_return_type_includes_const_and_auto() {
        let const_src = "const int process(int x) {\n    return 0;\n}\n";
        let edit = FunctionSigEdit {
            return_type: Some("void".to_string()),
            ..Default::default()
        };
        let out = rewrite_function_signature(const_src, "process", &edit, Language::Cpp).unwrap();
        assert!(out.contains("void process"), "{out}");
        assert!(
            !out.contains("const"),
            "const must move with the type: {out}"
        );

        let auto_src = "auto process(int x) {\n    return 0;\n}\n";
        let edit = FunctionSigEdit {
            return_type: Some("int".to_string()),
            ..Default::default()
        };
        let out = rewrite_function_signature(auto_src, "process", &edit, Language::Cpp).unwrap();
        assert!(out.contains("int process"), "{out}");
        assert!(!out.contains("auto"), "auto must be replaced: {out}");

        let stacked = "const volatile int process(int x) {\n    return 0;\n}\n";
        let edit = FunctionSigEdit {
            return_type: Some("void".to_string()),
            ..Default::default()
        };
        let out = rewrite_function_signature(stacked, "process", &edit, Language::Cpp).unwrap();
        assert!(out.contains("void process"), "{out}");
        assert!(
            !out.contains("const") && !out.contains("volatile"),
            "every adjacent qualifier must move with the type: {out}"
        );

        let postfix = "int const process(int x) {\n    return 0;\n}\n";
        let edit = FunctionSigEdit {
            return_type: Some("void".to_string()),
            ..Default::default()
        };
        let out = rewrite_function_signature(postfix, "process", &edit, Language::Cpp).unwrap();
        assert!(out.contains("void process"), "{out}");
        assert!(
            !out.contains("const"),
            "postfix const must move with the type: {out}"
        );
    }

    #[test]
    fn rewrite_c_params() {
        let src = "int process(const char *input) {\n    return 0;\n}\n";
        let edit = FunctionSigEdit {
            parameters: Some("(const char *input, size_t len, int flags)".to_string()),
            ..Default::default()
        };
        let out = rewrite_function_signature(src, "process", &edit, Language::C).unwrap();
        assert!(
            out.contains("int process(const char *input, size_t len, int flags)"),
            "should replace params: {out}"
        );
        assert!(out.contains("return 0"), "body preserved");
    }

    #[test]
    fn rewrite_c_return_type() {
        let src = "int process(const char *input) {\n    return 0;\n}\n";
        let edit = FunctionSigEdit {
            return_type: Some("void".to_string()),
            ..Default::default()
        };
        let out = rewrite_function_signature(src, "process", &edit, Language::C).unwrap();
        assert!(
            out.contains("void process(const char *input)"),
            "should replace return type: {out}"
        );
    }

    #[test]
    fn rewrite_cpp_params() {
        let src = "void MyClass::process(int x) {\n    // body\n}\n";
        let edit = FunctionSigEdit {
            parameters: Some("(int x, double y)".to_string()),
            ..Default::default()
        };
        let out = rewrite_function_signature(src, "process", &edit, Language::Cpp).unwrap();
        assert!(
            out.contains("void MyClass::process(int x, double y)"),
            "should replace C++ method params: {out}"
        );
    }

    /// #2542: each (language, field) pair either applies or is invalid_input.
    #[test]
    fn rewrite_signature_capability_matrix() {
        #[derive(Clone, Copy)]
        struct Case {
            lang: Language,
            source: &'static str,
            parameters: bool,
            return_type: bool,
            visibility: bool,
            generics: bool,
        }
        let cases = [
            Case {
                lang: Language::Rust,
                source: "fn bar() {}\n",
                parameters: true,
                return_type: true,
                visibility: true,
                generics: true,
            },
            Case {
                lang: Language::Python,
                source: "def bar():\n    return 1\n",
                parameters: true,
                return_type: true,
                visibility: false,
                generics: false,
            },
            Case {
                lang: Language::TypeScript,
                source: "function bar() {}\n",
                parameters: true,
                return_type: true,
                visibility: false,
                generics: false,
            },
            Case {
                lang: Language::JavaScript,
                source: "function bar() {}\n",
                parameters: true,
                return_type: true,
                visibility: false,
                generics: false,
            },
            Case {
                lang: Language::Go,
                source: "func bar() {}\n",
                parameters: true,
                return_type: true,
                visibility: false,
                generics: false,
            },
            Case {
                lang: Language::Java,
                source: "class C { void bar() {} }\n",
                parameters: true,
                return_type: true,
                visibility: true,
                generics: false,
            },
            Case {
                lang: Language::C,
                source: "void bar(void) {}\n",
                parameters: true,
                return_type: true,
                visibility: false,
                generics: false,
            },
            Case {
                lang: Language::Cpp,
                source: "void bar() {}\n",
                parameters: true,
                return_type: true,
                visibility: false,
                generics: false,
            },
            Case {
                lang: Language::CSharp,
                source: "class C { void bar() {} }\n",
                parameters: true,
                return_type: true,
                visibility: false,
                generics: false,
            },
            Case {
                lang: Language::Php,
                source: "<?php function bar() {}\n",
                parameters: true,
                return_type: true,
                visibility: false,
                generics: false,
            },
            Case {
                lang: Language::Ruby,
                source: "def bar\n  1\nend\n",
                parameters: true,
                return_type: false,
                visibility: false,
                generics: false,
            },
            Case {
                lang: Language::Shell,
                source: "bar() { echo 1; }\n",
                parameters: false,
                return_type: false,
                visibility: false,
                generics: false,
            },
            Case {
                lang: Language::Hcl,
                source: "variable \"bar\" {}\n",
                parameters: false,
                return_type: false,
                visibility: false,
                generics: false,
            },
            Case {
                lang: Language::Protobuf,
                source: "message Bar {}\n",
                parameters: false,
                return_type: false,
                visibility: false,
                generics: false,
            },
            Case {
                lang: Language::Swift,
                source: "func bar() {}\n",
                parameters: true,
                return_type: true,
                visibility: false,
                generics: false,
            },
            Case {
                lang: Language::Kotlin,
                source: "fun bar() {}\n",
                parameters: true,
                return_type: true,
                visibility: false,
                generics: false,
            },
        ];
        for case in cases {
            let caps = signature_rewrite_caps(case.lang);
            assert_eq!(caps.parameters, case.parameters, "params cap {}", case.lang);
            assert_eq!(
                caps.return_type, case.return_type,
                "return cap {}",
                case.lang
            );
            assert_eq!(caps.visibility, case.visibility, "vis cap {}", case.lang);
            assert_eq!(caps.generics, case.generics, "generics cap {}", case.lang);

            let return_probe = match case.lang {
                Language::Swift => "-> i32",
                Language::Kotlin | Language::Php => ": i32",
                _ => "i32",
            };
            let fields: [(&str, FunctionSigEdit, bool); 3] = [
                (
                    "parameters",
                    FunctionSigEdit {
                        parameters: Some("()".into()),
                        ..Default::default()
                    },
                    case.parameters,
                ),
                (
                    "return_type",
                    FunctionSigEdit {
                        return_type: Some(return_probe.into()),
                        ..Default::default()
                    },
                    case.return_type,
                ),
                (
                    "visibility",
                    FunctionSigEdit {
                        visibility: Some("private".into()),
                        ..Default::default()
                    },
                    case.visibility,
                ),
            ];
            for (field, edit, supported) in fields {
                let result = try_rewrite_function_signature(case.source, "bar", &edit, case.lang);
                if supported {
                    let out = result
                        .unwrap_or_else(|e| panic!("{} {field} must not refuse: {e}", case.lang));
                    assert!(
                        out.is_some(),
                        "{} {field} must find bar and rewrite: {out:?}",
                        case.lang
                    );
                } else {
                    let err = result.expect_err(&format!(
                        "{} {field} must be invalid_input, got Ok",
                        case.lang
                    ));
                    assert!(
                        crate::exit::is_invalid_input(&err),
                        "{} {field} must classify as invalid_input: {err}",
                        case.lang
                    );
                    assert!(
                        err.to_string().contains(field),
                        "{} refusal must name {field}: {err}",
                        case.lang
                    );
                }
            }
        }
    }

    #[test]
    fn rewrite_unsupported_language_returns_none() {
        let src = "whatever";
        let edit = FunctionSigEdit::default();
        assert!(rewrite_function_signature(src, "foo", &edit, Language::Unknown).is_none());
    }

    #[test]
    fn rewrite_function_not_found_returns_none() {
        let src = "def process(data):\n    pass\n";
        let edit = FunctionSigEdit {
            parameters: Some("(x)".to_string()),
            ..Default::default()
        };
        assert!(rewrite_function_signature(src, "nonexistent", &edit, Language::Python).is_none());
    }

    // ── FunctionSigEdit::parse_rust (#1493) ───────────────────────────

    #[test]
    fn parse_rust_pub_fn_with_return() {
        let e = FunctionSigEdit::parse_rust("pub fn foo(x: i32) -> String").unwrap();
        assert_eq!(e.visibility.as_deref(), Some("pub"));
        assert_eq!(e.parameters.as_deref(), Some("(x: i32)"));
        assert_eq!(e.return_type.as_deref(), Some("-> String"));
    }

    #[test]
    fn parse_rust_pub_crate() {
        let e = FunctionSigEdit::parse_rust("pub(crate) fn bar(a: u8)").unwrap();
        assert_eq!(e.visibility.as_deref(), Some("pub(crate)"));
        assert_eq!(e.parameters.as_deref(), Some("(a: u8)"));
        assert!(e.return_type.is_none());
    }

    #[test]
    fn parse_rust_params_only() {
        let e = FunctionSigEdit::parse_rust("(x: i32) -> bool").unwrap();
        assert!(e.visibility.is_none());
        assert_eq!(e.parameters.as_deref(), Some("(x: i32)"));
        assert_eq!(e.return_type.as_deref(), Some("-> bool"));
    }

    #[test]
    fn parse_rust_nested_parens_in_params() {
        let e = FunctionSigEdit::parse_rust("fn name(a: Fn(i32) -> bool, b: Vec<(u8, u8)>) -> R")
            .unwrap();
        assert_eq!(
            e.parameters.as_deref(),
            Some("(a: Fn(i32) -> bool, b: Vec<(u8, u8)>)")
        );
        assert_eq!(e.return_type.as_deref(), Some("-> R"));
    }

    #[test]
    fn parse_rust_empty_is_err() {
        let err = FunctionSigEdit::parse_rust("").expect_err("empty");
        assert!(
            err.message.contains("empty"),
            "expected empty-signature error, got: {}",
            err.message
        );
        let err2 = FunctionSigEdit::parse_rust("   ").expect_err("whitespace-only");
        assert!(
            err2.message.contains("empty"),
            "expected empty-signature error, got: {}",
            err2.message
        );
    }

    #[test]
    fn splice_function_signature_empty_new_sig_does_not_panic() {
        let source = "fn f() -> i32 {\n    0\n}\n";
        let span = find_function_span(source, "f", Language::Rust).unwrap();
        let out = splice_function_signature(source, span.signature_range, "   ");
        // Empty after trim: keep original gap + body; do not invent brace glue.
        assert!(
            out.contains("{\n    0\n}"),
            "body brace + body must remain intact: {out}"
        );
        assert!(!out.contains("i32{"), "must not invent brace glue: {out}");
    }

    #[test]
    fn reject_empty_new_signature_is_invalid_input() {
        for sig in ["", "   ", "\n", "\t"] {
            let err = reject_empty_new_signature(sig).expect_err("empty new_signature must fail");
            assert!(
                crate::exit::is_invalid_input(&err),
                "empty new_signature must be invalid_input, got {err}"
            );
            assert!(
                err.to_string().contains("must not be empty"),
                "message must say must not be empty: {err}"
            );
        }
        reject_empty_new_signature("fn foo()").expect("non-empty signature");
    }

    #[test]
    fn try_replace_function_signature_empty_is_invalid_input() {
        let source = "fn foo() { let x = 1; }\nfn bar() {}\n";
        for sig in ["", "   "] {
            let err = try_replace_function_signature(source, "foo", sig)
                .expect_err("empty new_signature must be invalid_input");
            assert!(
                crate::exit::is_invalid_input(&err),
                "empty new_signature must classify as invalid_input: {err}"
            );
        }
    }

    #[test]
    fn reject_empty_parameters_is_invalid_input() {
        for params in ["", "   ", "\t"] {
            let err = reject_empty_parameters(params).expect_err("empty parameters must fail");
            assert!(
                crate::exit::is_invalid_input(&err),
                "empty parameters must be invalid_input, got {err}"
            );
            assert!(
                err.to_string().contains("must not be empty"),
                "message must say must not be empty: {err}"
            );
        }
        reject_empty_parameters("()").expect("empty-parens is a valid no-params list");
        reject_empty_parameters("(x: i32)").expect("non-empty parameter list");
    }

    #[test]
    fn reject_whitespace_only_visibility_is_invalid_input() {
        for vis in ["   ", "\t", " \t "] {
            let err = reject_whitespace_only_visibility(vis)
                .expect_err("whitespace-only visibility must fail");
            assert!(
                crate::exit::is_invalid_input(&err),
                "whitespace visibility must be invalid_input, got {err}"
            );
            assert!(
                err.to_string().contains("must not be empty"),
                "message must say must not be empty: {err}"
            );
        }
        reject_whitespace_only_visibility("").expect("empty visibility is documented private");
        reject_whitespace_only_visibility("pub").expect("non-empty visibility");
    }

    #[test]
    fn try_rewrite_whitespace_visibility_is_invalid_input() {
        let source = "fn foo() { let x = 1; }\n";
        let edit = FunctionSigEdit {
            visibility: Some("   ".into()),
            ..Default::default()
        };
        let err = try_rewrite_function_signature(source, "foo", &edit, Language::Rust)
            .expect_err("whitespace visibility must be invalid_input");
        assert!(
            crate::exit::is_invalid_input(&err),
            "whitespace visibility must classify as invalid_input: {err}"
        );
        assert_eq!(
            rewrite_function_signature(source, "foo", &edit, Language::Rust),
            None,
            "whitespace visibility must not rewrite"
        );
    }

    #[test]
    fn try_rewrite_function_signature_empty_parameters_is_invalid_input() {
        let source = "fn foo(x: i32) { let x = 1; }\n";
        for params in ["", "   "] {
            let edit = FunctionSigEdit {
                parameters: Some(params.into()),
                ..Default::default()
            };
            let err = try_rewrite_function_signature(source, "foo", &edit, Language::Rust)
                .expect_err("empty parameters must be invalid_input");
            assert!(
                crate::exit::is_invalid_input(&err),
                "empty parameters must classify as invalid_input: {err}"
            );
        }
    }

    #[test]
    fn try_rewrite_function_signature_empty_parens_still_rewrites() {
        let source = "fn foo(x: i32) { let x = 1; }\n";
        let edit = FunctionSigEdit {
            parameters: Some("()".into()),
            ..Default::default()
        };
        let out = try_rewrite_function_signature(source, "foo", &edit, Language::Rust)
            .expect("() is a valid no-params list")
            .expect("function found");
        assert!(
            out.contains("fn foo()"),
            "() must rewrite to no-params: {out}"
        );
        assert!(
            !out.contains("fn foo(x: i32)"),
            "old params must be gone: {out}"
        );
    }

    #[test]
    fn try_rewrite_function_signature_empty_return_type_still_applies() {
        let source = "fn foo() -> i32 { 1 }\n";
        let edit = FunctionSigEdit {
            return_type: Some(String::new()),
            ..Default::default()
        };
        let out = try_rewrite_function_signature(source, "foo", &edit, Language::Rust)
            .expect("empty return_type is a valid remove-return edit")
            .expect("function found");
        assert!(out.contains("fn foo()"), "signature must remain: {out}");
        assert!(
            !out.contains("-> i32"),
            "empty return_type must remove the return: {out}"
        );
    }

    #[test]
    fn rewrite_whitespace_return_type_is_remove_return() {
        let rust_src = "fn foo() -> i32 { 1 }\n";
        let rust_edit = FunctionSigEdit {
            return_type: Some("   ".into()),
            ..Default::default()
        };
        let rust_out = rewrite_function_signature(rust_src, "foo", &rust_edit, Language::Rust)
            .expect("rust whitespace return_type");
        assert_eq!(
            rust_out, "fn foo() { 1 }\n",
            "whitespace return_type must remove return, not leave padded spaces"
        );

        let rust_bare =
            rewrite_function_signature("fn foo() { 1 }\n", "foo", &rust_edit, Language::Rust)
                .expect("rust whitespace return_type on bare fn");
        assert_eq!(
            rust_bare, "fn foo() { 1 }\n",
            "whitespace return_type must not insert spaces before the brace"
        );

        let py_src = "def foo() -> int:\n    return 1\n";
        let py_edit = FunctionSigEdit {
            return_type: Some("   ".into()),
            ..Default::default()
        };
        let py_out = rewrite_function_signature(py_src, "foo", &py_edit, Language::Python)
            .expect("python whitespace return_type");
        assert!(
            py_out.contains("def foo():"),
            "whitespace return_type must remove return: {py_out}"
        );
        assert!(!py_out.contains("->"), "got: {py_out}");

        let py_add_src = "def foo():\n    return 1\n";
        let py_add = rewrite_function_signature(py_add_src, "foo", &py_edit, Language::Python)
            .expect("python whitespace return_type on bare def");
        assert_eq!(
            py_add, py_add_src,
            "whitespace return_type must not insert spaces before ':'"
        );
    }

    // ── find_function_span tests ──────────────────────────────────

    #[test]
    fn find_function_span_rust() {
        let source = "fn hello(x: i32) -> String {\n    x.to_string()\n}\n";
        let span = find_function_span(source, "hello", Language::Rust).unwrap();
        assert_eq!(span.name, "hello");
        assert!(span.signature_text.contains("fn hello(x: i32) -> String"));
        assert!(!span.signature_text.contains("x.to_string()"));
        assert_eq!(span.start_line, 1);
    }

    #[test]
    fn find_function_span_python() {
        let source = "class Foo:\n    def process(self, data: list) -> dict:\n        return {}\n";
        let span = find_function_span(source, "process", Language::Python).unwrap();
        assert_eq!(span.name, "process");
        assert!(span.signature_text.contains("def process"));
        assert!(span.signature_text.contains("-> dict"));
    }

    #[test]
    fn find_function_span_typescript() {
        let source = "export async function fetchData(url: string): Promise<Response> {\n  return fetch(url);\n}\n";
        let span = find_function_span(source, "fetchData", Language::TypeScript).unwrap();
        assert_eq!(span.name, "fetchData");
        assert!(span.signature_text.contains("function fetchData"));
    }

    #[test]
    fn find_function_span_go_function() {
        let source =
            "func HandleRequest(w http.ResponseWriter, r *http.Request) error {\n\treturn nil\n}\n";
        let span = find_function_span(source, "HandleRequest", Language::Go).unwrap();
        assert_eq!(span.name, "HandleRequest");
        assert!(span.signature_text.contains("func HandleRequest"));
    }

    #[test]
    fn find_function_span_go_method() {
        let source = "func (s *Server) HandleRequest(w http.ResponseWriter, r *http.Request) error {\n\treturn nil\n}\n";
        let span = find_function_span(source, "HandleRequest", Language::Go).unwrap();
        assert_eq!(span.name, "HandleRequest");
        assert!(
            span.signature_text
                .contains("func (s *Server) HandleRequest")
        );
    }

    #[test]
    fn find_function_span_java() {
        let source = "public class Foo {\n    public void processEvent(Event e) {\n        // ...\n    }\n}\n";
        let span = find_function_span(source, "processEvent", Language::Java).unwrap();
        assert_eq!(span.name, "processEvent");
        assert!(span.signature_text.contains("public void processEvent"));
    }

    #[test]
    fn find_function_span_not_found() {
        let source = "fn hello() {}\n";
        let result = find_function_span(source, "nonexistent", Language::Rust);
        assert!(result.is_none());
    }

    #[test]
    fn find_function_span_no_grammar() {
        let source = "whatever";
        let result = find_function_span(source, "foo", Language::Unknown);
        assert!(result.is_none());
    }

    #[test]
    fn find_function_span_multiline_python() {
        let source = "def long_function(\n    param1: str,\n    param2: int,\n    param3: bool = False,\n) -> dict:\n    return {}\n";
        let span = find_function_span(source, "long_function", Language::Python).unwrap();
        assert_eq!(span.name, "long_function");
        assert!(span.signature_text.contains("param1: str"));
        assert!(span.signature_text.contains("-> dict"));
        assert_eq!(span.start_line, 1);
        assert!(span.signature_end_line >= 5);
    }

    #[test]
    fn find_function_span_can_splice_replacement() {
        let source = "fn old_name(x: i32) -> bool {\n    true\n}\n";
        let span = find_function_span(source, "old_name", Language::Rust).unwrap();
        // Logical signature without trailing space (#1503).
        let result = splice_function_signature(
            source,
            span.signature_range,
            "fn new_name(x: i32, y: bool) -> bool",
        );
        assert!(result.contains("fn new_name(x: i32, y: bool) -> bool {"));
        assert!(!result.contains("bool{"));
        assert!(result.contains("true")); // body preserved
    }

    // ── #1503 body-gap preservation ───────────────────────────────────

    #[test]
    fn replace_function_signature_preserves_space_before_brace() {
        let source = "pub fn add(a: i32, b: i32) -> i32 {\n    a + b\n}\n";
        // Agent-style logical signature: no trailing space.
        let out =
            replace_function_signature(source, "add", "pub fn add(a: i32, b: i32, c: i32) -> i32")
                .expect("replace");
        assert!(
            out.contains("-> i32 {"),
            "must keep space before body brace, got: {out}"
        );
        assert!(
            !out.contains("i32{"),
            "must not glue return type to brace, got: {out}"
        );
        assert!(out.contains("a + b"), "body preserved: {out}");
    }

    #[test]
    fn replace_function_signature_preserves_newline_before_brace() {
        let source = "fn wrapped(x: i32) -> i32\n{\n    x\n}\n";
        let out =
            replace_function_signature(source, "wrapped", "fn wrapped(x: i32, y: i32) -> i32")
                .expect("replace");
        // Original used )\n{ style — keep the newline gap.
        assert!(
            out.contains("-> i32\n{") || out.contains("-> i32 \n{"),
            "must preserve newline before brace, got: {out}"
        );
        assert!(!out.contains("i32{"), "got: {out}");
    }

    #[test]
    fn replace_function_signature_inserts_space_when_already_glued() {
        // Malformed original already missing the space.
        let source = "fn glued(x: i32) -> i32{\n    x\n}\n";
        let out = replace_function_signature(source, "glued", "fn glued(x: i32) -> u64")
            .expect("replace");
        assert!(
            out.contains("-> u64 {"),
            "must insert conventional space when gap missing, got: {out}"
        );
        assert!(!out.contains("u64{"), "got: {out}");
    }

    #[test]
    fn rewrite_function_signature_structured_keeps_space_before_brace() {
        let src = "pub fn process(x: i32) -> i32 {\n    x\n}\n";
        let edit = FunctionSigEdit {
            parameters: Some("(x: i32, y: i32)".into()),
            return_type: Some("-> i64".into()),
            ..Default::default()
        };
        let out = rewrite_function_signature(src, "process", &edit, Language::Rust)
            .expect("structured rewrite");
        assert!(
            out.contains("-> i64 {"),
            "structured path must keep space before brace, got: {out}"
        );
        assert!(!out.contains("i64{"), "got: {out}");
    }

    #[test]
    fn splice_function_signature_no_spurious_space_before_semicolon() {
        // Range ends before `;` so after is `;` — must not insert space.
        let source = "fn foo();";
        let out = splice_function_signature(source, 0..source.len() - 1, "fn foo(x: i32)");
        assert_eq!(
            out, "fn foo(x: i32);",
            "must not insert space before semicolon"
        );
        assert!(!out.contains(") ;"));
    }

    #[test]
    fn find_function_span_cpp() {
        let source = "void process(int x, double y) {\n    // body\n}\n";
        let span = find_function_span(source, "process", Language::Cpp).unwrap();
        assert_eq!(span.name, "process");
        assert!(
            span.signature_text
                .contains("void process(int x, double y)")
        );
        assert!(!span.signature_text.contains("// body"));
    }

    #[test]
    fn find_function_span_cpp_qualified_name() {
        let source = "void MyClass::process(int x) {\n    // body\n}\n";
        let span = find_function_span(source, "process", Language::Cpp).unwrap();
        assert_eq!(span.name, "process");
        assert!(span.signature_text.contains("void MyClass::process(int x)"));
    }

    #[test]
    fn find_function_span_cpp_nested_namespace_qualified() {
        let source = "int ns::MyClass::deep() {\n    return 0;\n}\n";
        let span = find_function_span(source, "deep", Language::Cpp).unwrap();
        assert_eq!(span.name, "deep");
        assert!(span.signature_text.contains("ns::MyClass::deep()"));
    }

    #[test]
    fn find_function_span_cpp_triple_nested_namespace() {
        let source = "int outer::inner::MyClass::compute(int x) {\n    return x;\n}\n";
        let span = find_function_span(source, "compute", Language::Cpp).unwrap();
        assert_eq!(span.name, "compute");
        assert!(
            span.signature_text
                .contains("outer::inner::MyClass::compute(int x)")
        );
    }

    #[test]
    fn find_function_span_cpp_qualified_no_false_positive() {
        let source = "void MyClass::alpha(int x) {\n}\nvoid MyClass::beta() {\n}\n";
        let span = find_function_span(source, "beta", Language::Cpp).unwrap();
        assert_eq!(span.name, "beta");
        assert!(span.signature_text.contains("beta"));
        assert!(!span.signature_text.contains("alpha"));
    }

    #[test]
    fn find_function_span_c() {
        let source = "int main(int argc, char *argv[]) {\n    return 0;\n}\n";
        let span = find_function_span(source, "main", Language::C).unwrap();
        assert_eq!(span.name, "main");
        assert!(span.signature_text.contains("int main"));
        assert!(!span.signature_text.contains("return 0"));
    }

    // Unique: public or_timeout twins peel parse_timeout; Option APIs stay None (#2449).
    #[test]
    fn find_function_span_or_timeout_deadline_is_parse_timeout() {
        let source = crate::ast::nested_rust_source_for_timeout(80_000);
        let _guard = crate::ast::ParseTimeoutGuard::set(std::time::Duration::from_millis(1));
        let err = find_function_span_or_timeout(&source, "main", Language::Rust).unwrap_err();
        assert_eq!(
            crate::fallback::error_kind_str(&err),
            Some("parse_timeout"),
            "expected parse_timeout, got {err}"
        );
    }

    #[test]
    fn find_function_span_deadline_stays_none() {
        let source = crate::ast::nested_rust_source_for_timeout(80_000);
        let _guard = crate::ast::ParseTimeoutGuard::set(std::time::Duration::from_millis(1));
        assert!(
            find_function_span(&source, "main", Language::Rust).is_none(),
            "Option find_function_span must stay None on deadline"
        );
    }

    #[test]
    fn find_function_span_or_timeout_unknown_lang_is_none() {
        let span =
            find_function_span_or_timeout("fn main() {}", "main", Language::Unknown).unwrap();
        assert!(
            span.is_none(),
            "missing grammar must stay None, not parse_timeout"
        );
    }

    #[test]
    fn find_function_span_or_timeout_missing_name_is_none() {
        let span = find_function_span_or_timeout("fn main() {}", "absent", Language::Rust).unwrap();
        assert!(
            span.is_none(),
            "no matching name must stay None, not parse_timeout"
        );
    }

    #[test]
    fn replace_function_signature_or_timeout_deadline_is_parse_timeout() {
        let source = crate::ast::nested_rust_source_for_timeout(80_000);
        let _guard = crate::ast::ParseTimeoutGuard::set(std::time::Duration::from_millis(1));
        let err = replace_function_signature_or_timeout(&source, "main", "fn main()").unwrap_err();
        assert_eq!(
            crate::fallback::error_kind_str(&err),
            Some("parse_timeout"),
            "expected parse_timeout, got {err}"
        );
    }

    #[test]
    fn replace_function_signature_deadline_stays_none() {
        let source = crate::ast::nested_rust_source_for_timeout(80_000);
        let _guard = crate::ast::ParseTimeoutGuard::set(std::time::Duration::from_millis(1));
        assert!(
            replace_function_signature(&source, "main", "fn main()").is_none(),
            "Option replace_function_signature must stay None on deadline"
        );
    }

    #[test]
    fn rewrite_function_signature_or_timeout_deadline_is_parse_timeout() {
        let source = crate::ast::nested_rust_source_for_timeout(80_000);
        let edit = FunctionSigEdit {
            parameters: Some("()".into()),
            ..Default::default()
        };
        let _guard = crate::ast::ParseTimeoutGuard::set(std::time::Duration::from_millis(1));
        let err = rewrite_function_signature_or_timeout(&source, "main", &edit, Language::Rust)
            .unwrap_err();
        assert_eq!(
            crate::fallback::error_kind_str(&err),
            Some("parse_timeout"),
            "expected parse_timeout, got {err}"
        );
    }

    #[test]
    fn rewrite_function_signature_deadline_stays_none() {
        let source = crate::ast::nested_rust_source_for_timeout(80_000);
        let edit = FunctionSigEdit {
            parameters: Some("()".into()),
            ..Default::default()
        };
        let _guard = crate::ast::ParseTimeoutGuard::set(std::time::Duration::from_millis(1));
        assert!(
            rewrite_function_signature(&source, "main", &edit, Language::Rust).is_none(),
            "Option rewrite_function_signature must stay None on deadline"
        );
    }

    fn sig_edit(parameters: Option<&str>, return_type: Option<&str>) -> FunctionSigEdit {
        FunctionSigEdit {
            parameters: parameters.map(str::to_string),
            return_type: return_type.map(str::to_string),
            ..Default::default()
        }
    }

    fn must_rewrite(src: &str, name: &str, edit: FunctionSigEdit, lang: Language) -> String {
        try_rewrite_function_signature(src, name, &edit, lang)
            .unwrap_or_else(|err| panic!("{lang} rewrite failed: {err}"))
            .unwrap_or_else(|| panic!("{lang} {name} not found in {src}"))
    }

    #[test]
    fn rewrite_ruby_parameters_and_refusals() {
        let src = "def process(data)\n  data\nend\n";
        let out = must_rewrite(
            src,
            "process",
            sig_edit(Some("(data, flag = true)"), None),
            Language::Ruby,
        );
        assert!(out.contains("def process(data, flag = true)"), "{out}");
        assert!(out.contains("data\nend"), "{out}");

        let singleton = "def self.process(data)\n  data\nend\n";
        let out = must_rewrite(
            singleton,
            "process",
            sig_edit(Some("(data, flag = true)"), None),
            Language::Ruby,
        );
        assert!(out.contains("def self.process(data, flag = true)"), "{out}");
        assert!(out.contains("self"), "{out}");

        let bare_fn = "def process\n  1\nend\n";
        let out = must_rewrite(
            bare_fn,
            "process",
            sig_edit(Some("(data)"), None),
            Language::Ruby,
        );
        assert!(out.contains("def process(data)"), "{out}");
        assert!(out.contains("end"), "{out}");

        let bare_list = "def process data, flag\n  1\nend\n";
        let out = must_rewrite(
            bare_list,
            "process",
            sig_edit(Some("(data)"), None),
            Language::Ruby,
        );
        assert!(out.contains("def process(data)"), "{out}");
        assert!(!out.contains("flag"), "{out}");

        let endless = "def process(data) = data\n";
        let out = must_rewrite(
            endless,
            "process",
            sig_edit(Some("(data, flag = true)"), None),
            Language::Ruby,
        );
        assert!(
            out.contains("def process(data, flag = true) = data"),
            "{out}"
        );

        let lookalike =
            "# def process(old)\ndef process(data)\n  s = \"def process(old)\"\n  data\nend\n";
        let out = must_rewrite(
            lookalike,
            "process",
            sig_edit(Some("(data, flag)"), None),
            Language::Ruby,
        );
        assert!(out.contains("# def process(old)"), "{out}");
        assert!(out.contains("\"def process(old)\""), "{out}");
        assert!(out.contains("def process(data, flag)"), "{out}");

        let receiver = "def obj.bar(data)\n  data\nend\n";
        let out = must_rewrite(
            receiver,
            "bar",
            sig_edit(Some("(data, flag)"), None),
            Language::Ruby,
        );
        assert!(out.contains("def obj.bar(data, flag)"), "{out}");
        assert!(
            try_rewrite_function_signature(
                receiver,
                "obj",
                &sig_edit(Some("(x)"), None),
                Language::Ruby
            )
            .unwrap()
            .is_none(),
            "receiver identifier is not the method name"
        );

        assert!(
            try_rewrite_function_signature(
                "define_method(:process) { |x| x }\n",
                "process",
                &sig_edit(Some("(x)"), None),
                Language::Ruby,
            )
            .unwrap()
            .is_none()
        );

        let err = try_rewrite_function_signature(
            src,
            "process",
            &sig_edit(None, Some("-> Integer")),
            Language::Ruby,
        )
        .unwrap_err();
        assert!(crate::exit::is_invalid_input(&err), "{err}");
        assert!(err.to_string().contains("return_type"), "{err}");

        let err = try_rewrite_function_signature(
            src,
            "process",
            &FunctionSigEdit {
                visibility: Some("private".into()),
                ..Default::default()
            },
            Language::Ruby,
        )
        .unwrap_err();
        assert!(err.to_string().contains("visibility"), "{err}");
    }

    #[test]
    fn rewrite_swift_signature_preserves_modifiers_and_comments() {
        let src = "public func process<T>(x: T) async throws -> Int where T: Equatable {\n    return 1\n}\n";
        let out = must_rewrite(
            src,
            "process",
            sig_edit(Some("(x: T, y: Int)"), Some("-> String")),
            Language::Swift,
        );
        assert!(
            out.contains(
                "public func process<T>(x: T, y: Int) async throws -> String where T: Equatable"
            ),
            "{out}"
        );
        assert!(out.contains("return 1"), "{out}");
        assert!(!out.contains("-> Int"), "{out}");

        let async_fn = "func process(x: Int) async throws { return x }\n";
        let out = must_rewrite(
            async_fn,
            "process",
            sig_edit(None, Some("-> Int")),
            Language::Swift,
        );
        assert!(out.contains("async throws -> Int {"), "{out}");
        assert!(!out.contains("-> Int{"), "{out}");
        assert!(!out.contains("-> Int async"), "{out}");

        let where_fn = "func process<T>(x: T) where T: Equatable {\n    return x\n}\n";
        let out = must_rewrite(
            where_fn,
            "process",
            sig_edit(None, Some("-> Int")),
            Language::Swift,
        );
        assert!(out.contains("-> Int where"), "{out}");
        assert!(!out.contains("Intwhere"), "{out}");

        let bang = "func process() -> Int! { return 1 }\n";
        let out = must_rewrite(
            bang,
            "process",
            sig_edit(None, Some("-> String")),
            Language::Swift,
        );
        assert!(out.contains("-> String"), "{out}");
        assert!(!out.contains('!'), "{out}");

        let sending = "func process() -> sending String { return \"\" }\n";
        let out = must_rewrite(
            sending,
            "process",
            sig_edit(None, Some("-> Int")),
            Language::Swift,
        );
        assert!(out.contains("-> Int"), "{out}");
        assert!(!out.contains("sending"), "{out}");

        let comment = "func process() -> Int /* keep */ { return 1 }\n";
        let out = must_rewrite(
            comment,
            "process",
            sig_edit(None, Some("-> String")),
            Language::Swift,
        );
        assert!(out.contains("-> String"), "{out}");
        assert!(out.contains("/* keep */"), "{out}");
        assert!(out.contains("return 1"), "{out}");
        assert!(!out.contains("Int"), "{out}");

        let comment_before = "func process() -> /* keep */ Int { return 1 }\n";
        let out = must_rewrite(
            comment_before,
            "process",
            sig_edit(None, Some("-> String")),
            Language::Swift,
        );
        assert!(
            out.contains("func process() -> String /* keep */ { return 1 }"),
            "{out}"
        );
        assert!(!out.contains("Int"), "{out}");

        let protocol = "protocol P {\n    func process(x: Int) -> Int\n}\n";
        let out = must_rewrite(
            protocol,
            "process",
            sig_edit(Some("(x: Int, y: Int)"), Some("-> String")),
            Language::Swift,
        );
        assert!(
            out.contains("func process(x: Int, y: Int) -> String"),
            "{out}"
        );

        let protocol_comment = "protocol P {\n    func process() -> Int /* keep */\n}\n";
        let out = must_rewrite(
            protocol_comment,
            "process",
            sig_edit(None, Some("-> String")),
            Language::Swift,
        );
        assert!(out.contains("-> String"), "{out}");
        assert!(out.contains("/* keep */"), "{out}");

        let lookalike = "func process(x: Int) -> Int { return 1 }\nlet s = \"func process(x: Int) -> Int\"\n// func process(x: Int) -> Int\n";
        let out = must_rewrite(
            lookalike,
            "process",
            sig_edit(Some("(y: Int)"), Some("-> String")),
            Language::Swift,
        );
        assert!(out.contains("func process(y: Int) -> String"), "{out}");
        assert!(out.contains("\"func process(x: Int) -> Int\""), "{out}");
        assert!(out.contains("// func process(x: Int) -> Int"), "{out}");

        assert!(
            try_rewrite_function_signature(
                "// func process(x: Int) -> Int\n",
                "process",
                &sig_edit(Some("(y: Int)"), None),
                Language::Swift,
            )
            .unwrap()
            .is_none()
        );

        let err = try_rewrite_function_signature(
            src,
            "process",
            &FunctionSigEdit {
                visibility: Some("private".into()),
                ..Default::default()
            },
            Language::Swift,
        )
        .unwrap_err();
        assert!(err.to_string().contains("visibility"), "{err}");
        let err = try_rewrite_function_signature(
            "func process() -> Int { return 1 }\n",
            "process",
            &sig_edit(None, Some("Int")),
            Language::Swift,
        )
        .unwrap_err();
        assert!(crate::exit::is_invalid_input(&err), "{err}");
        assert!(err.to_string().contains("return_type"), "{err}");
    }

    #[test]
    fn rewrite_kotlin_signature_preserves_receiver() {
        let src = "suspend fun <T> List<T>.process(x: T): T where T : Any {\n    return x\n}\n";
        let out = must_rewrite(
            src,
            "process",
            sig_edit(Some("(x: T, y: Int)"), Some(": List<T>")),
            Language::Kotlin,
        );
        assert!(
            out.contains("suspend fun <T> List<T>.process(x: T, y: Int): List<T> where T : Any"),
            "{out}"
        );
        assert!(out.contains("return x"), "{out}");

        let commented = "fun process(): Int /* keep */ { return x }\n";
        let out = must_rewrite(
            commented,
            "process",
            sig_edit(None, Some(": String")),
            Language::Kotlin,
        );
        assert!(
            out.contains("fun process(): String /* keep */ { return x }"),
            "{out}"
        );
        assert!(!out.contains("Int"), "{out}");

        let before_colon = "fun process() /* keep */ : Int { return x }\n";
        let out = must_rewrite(
            before_colon,
            "process",
            sig_edit(None, Some(": String")),
            Language::Kotlin,
        );
        assert!(
            out.contains("fun process() /* keep */ : String { return x }"),
            "{out}"
        );
        assert!(!out.contains(": Int"), "{out}");
        assert!(!out.contains(": String /* keep */ :"), "{out}");

        let between = "fun process(): /* keep */ Int { return x }\n";
        let out = must_rewrite(
            between,
            "process",
            sig_edit(None, Some(": String")),
            Language::Kotlin,
        );
        assert_eq!(out, "fun process(): /* keep */ String { return x }\n");
        assert!(
            !out.contains("{ return x } /* keep */"),
            "comment must stay between : and String, not after the body: {out}"
        );

        let line_gap = "fun process(): // keep\n    Int { return x }\n";
        let out = must_rewrite(
            line_gap,
            "process",
            sig_edit(None, Some(": String")),
            Language::Kotlin,
        );
        assert_eq!(out, "fun process(): // keep\n    String { return x }\n");
        let err = try_rewrite_function_signature(
            src,
            "process",
            &sig_edit(None, Some("-> Int")),
            Language::Kotlin,
        )
        .unwrap_err();
        assert!(err.to_string().contains("return_type"), "{err}");
        assert!(crate::exit::is_invalid_input(&err), "{err}");
    }

    #[test]
    fn rewrite_csharp_and_php_return_types() {
        let src = "[Obsolete]\npublic async Task<int> Process<T>(T x) where T : struct {\n    return 1;\n}\n";
        let out = must_rewrite(
            src,
            "Process",
            sig_edit(Some("(T x, int y)"), Some("Task<string>")),
            Language::CSharp,
        );
        assert!(out.contains("[Obsolete]"), "{out}");
        assert!(
            out.contains("public async Task<string> Process<T>(T x, int y) where T : struct"),
            "{out}"
        );
        assert!(out.contains("return 1;"), "{out}");

        let expr = "public int Process(int x) => x;\n";
        let out = must_rewrite(
            expr,
            "Process",
            sig_edit(None, Some("long")),
            Language::CSharp,
        );
        assert!(out.contains("public long Process(int x) => x;"), "{out}");

        let local = "int process(int x) { return x; }\n";
        let out = must_rewrite(
            local,
            "process",
            sig_edit(None, Some("long")),
            Language::CSharp,
        );
        assert!(out.contains("long process(int x)"), "{out}");
        assert!(out.contains("return x;"), "{out}");

        let lookalike = "// void process(int x)\nvoid process(int x) { return 1; }\nstring s = \"void process(int x)\";\n";
        let out = must_rewrite(
            lookalike,
            "process",
            sig_edit(None, Some("long")),
            Language::CSharp,
        );
        assert!(out.contains("// void process(int x)"), "{out}");
        assert!(out.contains("\"void process(int x)\""), "{out}");
        assert!(out.contains("long process(int x)"), "{out}");

        let ctor = "class C { public C(int x) {} }\n";
        assert!(
            try_rewrite_function_signature(
                ctor,
                "C",
                &sig_edit(None, Some("string")),
                Language::CSharp,
            )
            .unwrap()
            .is_none()
        );
        let both = "class C { public C(int x) {} }\nclass D { public void C(int x) {} }\n";
        let out = must_rewrite(both, "C", sig_edit(None, Some("string")), Language::CSharp);
        assert!(out.contains("public C(int x)"), "{out}");
        assert!(out.contains("public string C(int x)"), "{out}");

        let err = try_rewrite_function_signature(
            src,
            "Process",
            &sig_edit(None, Some("-> string")),
            Language::CSharp,
        )
        .unwrap_err();
        assert!(err.to_string().contains("return_type"), "{err}");
        assert!(!err.to_string().contains("does not support"), "{err}");
        for bad in ["", "   ", ": string"] {
            let err = try_rewrite_function_signature(
                src,
                "Process",
                &sig_edit(None, Some(bad)),
                Language::CSharp,
            )
            .unwrap_err();
            assert!(crate::exit::is_invalid_input(&err), "{bad}: {err}");
            assert!(err.to_string().contains("return_type"), "{err}");
        }
        let err = try_rewrite_function_signature(
            src,
            "Process",
            &FunctionSigEdit {
                visibility: Some("private".into()),
                ..Default::default()
            },
            Language::CSharp,
        )
        .unwrap_err();
        assert!(err.to_string().contains("visibility"), "{err}");

        let php =
            "<?php\nclass C {\npublic static function &process($x): int {\n    return $x;\n}\n}\n";
        let out = must_rewrite(
            php,
            "process",
            sig_edit(Some("($x, $y)"), Some(": array")),
            Language::Php,
        );
        assert!(
            out.contains("public static function &process($x, $y): array"),
            "{out}"
        );
        assert!(out.contains("return $x;"), "{out}");
        let err = try_rewrite_function_signature(
            php,
            "process",
            &sig_edit(None, Some("string")),
            Language::Php,
        )
        .unwrap_err();
        assert!(err.to_string().contains("return_type"), "{err}");
        assert!(crate::exit::is_invalid_input(&err), "{err}");
    }

    #[test]
    fn rewrite_kotlin_and_php_insert_absent_return() {
        let kotlin = "fun process() {\n    return x\n}\n";
        let out = must_rewrite(
            kotlin,
            "process",
            sig_edit(None, Some(": List<Int>")),
            Language::Kotlin,
        );
        assert!(
            out.contains("fun process() : List<Int> {"),
            "space between ) and colon: {out}"
        );
        assert!(out.contains("    return x\n"), "{out}");
        assert!(!out.contains("List<Int>{"), "{out}");

        let php = "<?php\nfunction process($x) {\n    return $x;\n}\n";
        let out = must_rewrite(
            php,
            "process",
            sig_edit(None, Some(": array")),
            Language::Php,
        );
        assert!(
            out.contains("function process($x) : array {"),
            "space between ) and colon: {out}"
        );
        assert!(out.contains("    return $x;\n"), "{out}");
        assert!(!out.contains("array{"), "{out}");
    }

    #[test]
    fn rewrite_shell_parameters_stay_unsupported() {
        let src = "# bar() { echo old; }\nbar() { echo 1; }\necho \"bar() { echo old; }\"\n";
        let err = try_rewrite_function_signature(
            src,
            "bar",
            &sig_edit(Some("(a, b)"), None),
            Language::Shell,
        )
        .unwrap_err();
        assert!(crate::exit::is_invalid_input(&err), "{err}");
        assert!(err.to_string().contains("parameters"), "{err}");
        let err = try_rewrite_function_signature(
            src,
            "bar",
            &sig_edit(None, Some("int")),
            Language::Shell,
        )
        .unwrap_err();
        assert!(err.to_string().contains("return_type"), "{err}");
    }

    #[test]
    fn rewrite_java_constructor_parameters_still_apply() {
        let src = "class C { public C(int x) {} }\n";
        let out = must_rewrite(
            src,
            "C",
            sig_edit(Some("(int x, int y)"), None),
            Language::Java,
        );
        assert!(out.contains("public C(int x, int y)"), "{out}");
        assert!(
            try_rewrite_function_signature(
                src,
                "C",
                &sig_edit(None, Some("String")),
                Language::Java,
            )
            .unwrap()
            .is_none()
        );
    }

    #[test]
    fn rewrite_signature_first_match_leaves_later_function() {
        let src = "def process(data)\n  1\nend\ndef process(other)\n  2\nend\n";
        let out = must_rewrite(
            src,
            "process",
            sig_edit(Some("(data, flag)"), None),
            Language::Ruby,
        );
        assert!(out.contains("def process(data, flag)"), "{out}");
        assert!(out.contains("def process(other)"), "{out}");
    }

    #[test]
    fn find_function_span_swift_stops_at_body() {
        let source = "func process(x: Int) -> Int {\n    return x\n}\n";
        let span = find_function_span(source, "process", Language::Swift).unwrap();
        assert!(span.signature_text.contains("process"));
        assert!(span.signature_text.contains("->"));
        assert!(!span.signature_text.contains("return x"));
    }

    #[test]
    fn rewrite_swift_or_timeout_deadline_is_parse_timeout() {
        let source = crate::ast::nested_rust_source_for_timeout(80_000);
        let edit = sig_edit(Some("()"), Some("-> Int"));
        let _guard = crate::ast::ParseTimeoutGuard::set(std::time::Duration::from_millis(1));
        let err = rewrite_function_signature_or_timeout(&source, "main", &edit, Language::Swift)
            .unwrap_err();
        assert_eq!(
            crate::fallback::error_kind_str(&err),
            Some("parse_timeout"),
            "expected parse_timeout, got {err}"
        );
    }

    #[test]
    fn rewrite_swift_deadline_stays_none() {
        let source = crate::ast::nested_rust_source_for_timeout(80_000);
        let edit = sig_edit(Some("()"), Some("-> Int"));
        let _guard = crate::ast::ParseTimeoutGuard::set(std::time::Duration::from_millis(1));
        assert!(
            rewrite_function_signature(&source, "main", &edit, Language::Swift).is_none(),
            "Option rewrite_function_signature must stay None on deadline"
        );
    }

    #[test]
    fn rewrite_swift_missing_name_is_not_parse_timeout() {
        let edit = sig_edit(Some("()"), None);
        let out = rewrite_function_signature_or_timeout(
            "func process() {}\n",
            "absent",
            &edit,
            Language::Swift,
        )
        .unwrap();
        assert!(
            out.is_none(),
            "missing name must stay None, not parse_timeout"
        );
    }

    #[test]
    fn rewrite_function_signature_or_timeout_missing_name_is_none() {
        let edit = FunctionSigEdit {
            parameters: Some("()".into()),
            ..Default::default()
        };
        let out =
            rewrite_function_signature_or_timeout("fn main() {}", "absent", &edit, Language::Rust)
                .unwrap();
        assert!(
            out.is_none(),
            "no matching name must stay None, not parse_timeout"
        );
    }
}
