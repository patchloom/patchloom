//! AST-aware operations using tree-sitter grammars.
//!
//! This module provides language detection, source file parsing, symbol
//! extraction, AST-aware rename, and syntax validation for 22 languages.
//! All functionality is gated on the `ast` feature flag.

pub mod deps;
pub mod diff;
pub mod extract_to_file;
pub mod group;
pub mod impact;
pub mod import_rewrite;
pub mod imports;
pub mod insert;
pub mod map;
pub mod move_symbols;
pub mod refs;
pub mod rename;
pub mod reorder;
pub mod replace;
pub mod rewrite;

pub mod search;
pub mod split;
pub mod symbol_extract;
pub mod symbols;
pub mod validate;
pub mod wrap;

#[cfg(test)]
use std::cell::Cell;
use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::ops::ControlFlow;
use std::path::Path;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

thread_local! {
    static PARSERS: RefCell<HashMap<Language, tree_sitter_lib::Parser>> =
        RefCell::new(HashMap::new());
}

/// Five seconds is well above a typical file (a 1 MB generated source
/// is usually tens of milliseconds) and still bounds MCP
/// `spawn_blocking` threads on pathological input (#2384).
const PARSE_TIMEOUT: Duration = Duration::from_millis(5_000);

#[cfg(test)]
thread_local! {
    static PARSE_TIMEOUT_OVERRIDE: Cell<Option<Duration>> = const { Cell::new(None) };
    static PARSE_COUNT: Cell<usize> = const { Cell::new(0) };
}

/// A programming, markup, or data language detected by file extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    Rust,
    TypeScript,
    JavaScript,
    Python,
    Go,
    Java,
    CSharp,
    Ruby,
    Php,
    Swift,
    Kotlin,
    Cpp,
    C,
    Hcl,
    Xml,
    Html,
    Css,
    Protobuf,
    Dockerfile,
    Markdown,
    Toml,
    Yaml,
    Json,
    Shell,
    Unknown,
}

/// Language names accepted by [`Language::from_name_or_ext`] before
/// falling through to [`LANGUAGE_EXT_ALIASES`].
const LANGUAGE_NAME_ALIASES: &[(&str, Language)] = &[
    ("rust", Language::Rust),
    ("typescript", Language::TypeScript),
    ("javascript", Language::JavaScript),
    ("python", Language::Python),
    ("golang", Language::Go),
    ("java", Language::Java),
    ("csharp", Language::CSharp),
    ("c#", Language::CSharp),
    ("ruby", Language::Ruby),
    ("kotlin", Language::Kotlin),
    ("hcl", Language::Hcl),
    ("terraform", Language::Hcl),
    ("html", Language::Html),
    ("css", Language::Css),
    ("protobuf", Language::Protobuf),
    ("dockerfile", Language::Dockerfile),
    ("docker", Language::Dockerfile),
    ("markdown", Language::Markdown),
    ("c++", Language::Cpp),
    ("shell", Language::Shell),
];

/// File-extension aliases accepted by [`Language::from_extension`].
const LANGUAGE_EXT_ALIASES: &[(&str, Language)] = &[
    ("rs", Language::Rust),
    ("ts", Language::TypeScript),
    ("tsx", Language::TypeScript),
    ("js", Language::JavaScript),
    ("jsx", Language::JavaScript),
    ("mjs", Language::JavaScript),
    ("cjs", Language::JavaScript),
    ("py", Language::Python),
    ("pyi", Language::Python),
    ("go", Language::Go),
    ("java", Language::Java),
    ("cs", Language::CSharp),
    ("rb", Language::Ruby),
    ("php", Language::Php),
    ("swift", Language::Swift),
    ("kt", Language::Kotlin),
    ("kts", Language::Kotlin),
    ("c", Language::C),
    ("h", Language::C),
    ("cpp", Language::Cpp),
    ("cxx", Language::Cpp),
    ("cc", Language::Cpp),
    ("hpp", Language::Cpp),
    ("hxx", Language::Cpp),
    ("hcl", Language::Hcl),
    ("tf", Language::Hcl),
    ("tfvars", Language::Hcl),
    ("xml", Language::Xml),
    ("xsl", Language::Xml),
    ("xslt", Language::Xml),
    ("xsd", Language::Xml),
    ("svg", Language::Xml),
    ("plist", Language::Xml),
    ("html", Language::Html),
    ("htm", Language::Html),
    ("css", Language::Css),
    ("proto", Language::Protobuf),
    ("dockerfile", Language::Dockerfile),
    ("md", Language::Markdown),
    ("mdx", Language::Markdown),
    ("toml", Language::Toml),
    ("yml", Language::Yaml),
    ("yaml", Language::Yaml),
    ("json", Language::Json),
    ("sh", Language::Shell),
    ("bash", Language::Shell),
    ("zsh", Language::Shell),
];

fn lookup_alias(table: &[(&str, Language)], key: &str) -> Option<Language> {
    table
        .iter()
        .find(|(name, _)| *name == key)
        .map(|(_, lang)| *lang)
}

/// Names and aliases accepted by [`Language::from_name_or_ext`].
///
/// Used for close-match hints when an explicit `lang` token is unknown.
/// Known no-grammar variants (`markdown`, `md`, `dockerfile`) stay here so
/// they resolve to a real language, not "unknown language".
fn language_hint_names() -> impl Iterator<Item = &'static str> {
    LANGUAGE_NAME_ALIASES.iter().map(|(n, _)| *n).chain(
        LANGUAGE_EXT_ALIASES
            .iter()
            .map(|(n, _)| *n)
            .filter(|n| !LANGUAGE_NAME_ALIASES.iter().any(|(m, _)| m == n)),
    )
}

impl Language {
    /// Detect language from a file extension string (without the leading dot).
    pub fn from_extension(ext: &str) -> Self {
        lookup_alias(LANGUAGE_EXT_ALIASES, &ext.to_lowercase()).unwrap_or(Self::Unknown)
    }

    /// Detect language from a language name or file extension string.
    /// Tries common language names first (e.g. "rust", "python",
    /// "typescript"), then falls back to extension matching.
    pub fn from_name_or_ext(s: &str) -> Self {
        let key = s.to_lowercase();
        lookup_alias(LANGUAGE_NAME_ALIASES, &key).unwrap_or_else(|| Self::from_extension(&key))
    }

    /// Detect language from a file path by its extension.
    pub fn from_path(path: &Path) -> Self {
        // Handle extensionless files by filename.
        if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
            let lower = name.to_lowercase();
            if lower == "dockerfile" || lower.starts_with("dockerfile.") {
                return Self::Dockerfile;
            }
            if lower == "makefile" || lower == "gnumakefile" {
                return Self::Shell; // Makefiles use shell syntax
            }
        }
        match path.extension().and_then(|e| e.to_str()) {
            Some(ext) => Self::from_extension(ext),
            None => Self::Unknown,
        }
    }

    /// Returns `true` if this language has tree-sitter grammar support.
    pub fn has_grammar(self) -> bool {
        !matches!(self, Self::Markdown | Self::Dockerfile | Self::Unknown)
    }
}

/// Parse an explicit language hint.
///
/// Tokens that resolve to [`Language::Unknown`] are `invalid_input` naming
/// the token (plus a close match). Known no-grammar names such as
/// `markdown` / `dockerfile` stay those languages so callers can keep the
/// existing "unsupported language" path.
pub(crate) fn parse_lang_hint(s: &str) -> anyhow::Result<Language> {
    let lang = Language::from_name_or_ext(s);
    if lang != Language::Unknown {
        return Ok(lang);
    }
    let similar = crate::fallback::find_similar_among(language_hint_names(), &s.to_lowercase(), 1);
    let mut msg = format!("unknown language '{s}'");
    if let Some(hint) = similar.first() {
        msg.push_str(&format!(" (did you mean: {hint}?)"));
    }
    Err(crate::exit::InvalidInputError { msg }.into())
}

impl std::fmt::Display for Language {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            Self::Rust => "Rust",
            Self::TypeScript => "TypeScript",
            Self::JavaScript => "JavaScript",
            Self::Python => "Python",
            Self::Go => "Go",
            Self::Java => "Java",
            Self::CSharp => "C#",
            Self::Ruby => "Ruby",
            Self::Php => "PHP",
            Self::Swift => "Swift",
            Self::Kotlin => "Kotlin",
            Self::Cpp => "C++",
            Self::C => "C",
            Self::Hcl => "HCL",
            Self::Xml => "XML",
            Self::Html => "HTML",
            Self::Css => "CSS",
            Self::Protobuf => "Protobuf",
            Self::Dockerfile => "Dockerfile",
            Self::Markdown => "Markdown",
            Self::Toml => "TOML",
            Self::Yaml => "YAML",
            Self::Json => "JSON",
            Self::Shell => "Shell",
            Self::Unknown => "Unknown",
        };
        f.write_str(s)
    }
}

/// Map a [`Language`] to its tree-sitter grammar.
///
/// Returns the tree-sitter `Language` object for supported languages, or
/// `None` for languages without grammar support (Markdown, Dockerfile, Unknown).
///
/// Library consumers can use this to build custom tree-sitter parsers using
/// the same grammar versions that patchloom uses internally.
pub fn ts_language_for(lang: Language) -> Option<tree_sitter_lib::Language> {
    match lang {
        Language::Rust => Some(tree_sitter_rust::LANGUAGE.into()),
        Language::Python => Some(tree_sitter_python::LANGUAGE.into()),
        Language::TypeScript => Some(tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into()),
        Language::JavaScript => Some(tree_sitter_javascript::LANGUAGE.into()),
        Language::Go => Some(tree_sitter_go::LANGUAGE.into()),
        Language::Shell => Some(tree_sitter_bash::LANGUAGE.into()),
        Language::Hcl => Some(tree_sitter_hcl::LANGUAGE.into()),
        Language::Toml => Some(tree_sitter_toml_ng::LANGUAGE.into()),
        Language::Yaml => Some(tree_sitter_yaml::LANGUAGE.into()),
        Language::Json => Some(tree_sitter_json::LANGUAGE.into()),
        Language::Xml => Some(tree_sitter_xml::LANGUAGE_XML.into()),
        Language::Html => Some(tree_sitter_html::LANGUAGE.into()),
        Language::Css => Some(tree_sitter_css::LANGUAGE.into()),
        Language::Protobuf => Some(tree_sitter_proto::LANGUAGE.into()),
        Language::C => Some(tree_sitter_c::LANGUAGE.into()),
        Language::Cpp => Some(tree_sitter_cpp::LANGUAGE.into()),
        Language::Java => Some(tree_sitter_java::LANGUAGE.into()),
        Language::Ruby => Some(tree_sitter_ruby::LANGUAGE.into()),
        Language::CSharp => Some(tree_sitter_c_sharp::LANGUAGE.into()),
        Language::Swift => Some(tree_sitter_swift::LANGUAGE.into()),
        Language::Kotlin => Some(tree_sitter_kotlin_sg::LANGUAGE.into()),
        Language::Php => Some(tree_sitter_php::LANGUAGE_PHP.into()),
        _ => None,
    }
}

/// Why [`try_parse_source`] did not return a tree (#2406).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseFailure {
    /// Language has no tree-sitter grammar, or the parser could not be set up.
    NoGrammar,
    /// The 5 second parse deadline fired before a tree was produced.
    DeadlineExceeded,
}

/// Stable hash of source bytes for the plan-local AST tree cache (#2546).
pub(crate) fn hash_source(source: &str) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    source.as_bytes().hash(&mut hasher);
    hasher.finish()
}

/// Parse source text, distinguishing no-grammar from a deadline (#2406).
///
/// [`parse_source`] stays an `Option` wrapper for existing callers.
pub fn try_parse_source(
    source: &str,
    lang: Language,
) -> Result<(tree_sitter_lib::Tree, tree_sitter_lib::Language), ParseFailure> {
    try_parse_source_with_old(source, lang, None)
}

/// Like [`try_parse_source`], but reuse `old_tree` for incremental parse (#2546).
///
/// Increments [`PARSE_COUNT`] on every real parse, including incremental.
/// Cache hits in the tx layer must not call this.
pub fn try_parse_source_with_old(
    source: &str,
    lang: Language,
    old_tree: Option<&tree_sitter_lib::Tree>,
) -> Result<(tree_sitter_lib::Tree, tree_sitter_lib::Language), ParseFailure> {
    let ts_lang = ts_language_for(lang).ok_or(ParseFailure::NoGrammar)?;
    #[cfg(test)]
    PARSE_COUNT.with(|c| c.set(c.get().saturating_add(1)));
    let tree = PARSERS.with(|slot| {
        let mut map = slot.borrow_mut();
        let parser = match map.entry(lang) {
            std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
            std::collections::hash_map::Entry::Vacant(v) => {
                let mut parser = tree_sitter_lib::Parser::new();
                parser
                    .set_language(&ts_lang)
                    .map_err(|_| ParseFailure::NoGrammar)?;
                v.insert(parser)
            }
        };
        // Resume after a cancelled parse would continue mid-document.
        parser.reset();
        match parse_with_deadline(parser, source, old_tree) {
            Ok(tree) => Ok(tree),
            Err(e) => {
                parser.reset();
                Err(e)
            }
        }
    })?;
    Ok((tree, ts_lang))
}

/// Parse source text for a given language, returning the tree-sitter tree.
///
/// Reuses a thread-local [`tree_sitter_lib::Parser`] per [`Language`].
/// Returns `None` if the language has no grammar support, if parsing
/// fails, or if the parse exceeds the 5 second deadline.
///
/// # Example
///
/// ```rust
/// use patchloom::ast::{parse_source, Language};
///
/// let source = "fn main() { println!(\"hello\"); }";
/// let (tree, _lang) = parse_source(source, Language::Rust).unwrap();
/// assert!(!tree.root_node().has_error());
/// ```
pub fn parse_source(
    source: &str,
    lang: Language,
) -> Option<(tree_sitter_lib::Tree, tree_sitter_lib::Language)> {
    try_parse_source(source, lang).ok()
}

fn parse_deadline() -> Duration {
    #[cfg(test)]
    {
        if let Some(d) = PARSE_TIMEOUT_OVERRIDE.with(Cell::get) {
            return d;
        }
    }
    PARSE_TIMEOUT
}

fn parse_with_deadline(
    parser: &mut tree_sitter_lib::Parser,
    source: &str,
    old_tree: Option<&tree_sitter_lib::Tree>,
) -> Result<tree_sitter_lib::Tree, ParseFailure> {
    let deadline = Instant::now() + parse_deadline();
    let timed_out = std::cell::Cell::new(false);
    let mut progress = |_state: &tree_sitter_lib::ParseState| {
        if Instant::now() >= deadline {
            timed_out.set(true);
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    };
    let options = tree_sitter_lib::ParseOptions::new().progress_callback(&mut progress);
    let bytes = source.as_bytes();
    let len = bytes.len();
    match parser.parse_with_options(
        &mut |i, _| {
            if i < len { &bytes[i..] } else { &[] as &[u8] }
        },
        old_tree,
        Some(options),
    ) {
        Some(tree) => Ok(tree),
        None if timed_out.get() => Err(ParseFailure::DeadlineExceeded),
        None => Err(ParseFailure::NoGrammar),
    }
}

/// Override the per-file parse deadline in tests (`cfg(test)` only).
#[cfg(test)]
pub(crate) struct ParseTimeoutGuard {
    prev: Option<Duration>,
}

#[cfg(test)]
impl ParseTimeoutGuard {
    pub(crate) fn set(timeout: Duration) -> Self {
        let prev = PARSE_TIMEOUT_OVERRIDE.with(|c| c.replace(Some(timeout)));
        Self { prev }
    }
}

#[cfg(test)]
impl Drop for ParseTimeoutGuard {
    fn drop(&mut self) {
        PARSE_TIMEOUT_OVERRIDE.with(|c| c.set(self.prev));
    }
}

/// Count of [`try_parse_source`] calls on this thread (test only).
#[cfg(test)]
pub(crate) fn reset_parse_count() {
    PARSE_COUNT.with(|c| c.set(0));
}

#[cfg(test)]
pub(crate) fn take_parse_count() -> usize {
    PARSE_COUNT.with(|c| {
        let n = c.get();
        c.set(0);
        n
    })
}

/// Deeply nested Rust source that trips a 1 ms parse deadline.
#[cfg(test)]
pub(crate) fn nested_rust_source_for_timeout(depth: usize) -> String {
    let mut source = String::from("fn main() { let x = ");
    source.push_str(&"(".repeat(depth));
    source.push('1');
    source.push_str(&")".repeat(depth));
    source.push_str("; }\n");
    source
}

/// Find the text of the first child with a given node kind.
///
/// Walks the immediate children of `node` and returns the source text
/// of the first child whose `kind()` matches `kind`. Useful for building
/// custom AST extractors on top of patchloom's tree-sitter grammars.
pub fn child_text_by_kind<'a>(
    node: tree_sitter_lib::Node<'a>,
    kind: &str,
    source: &'a str,
) -> Option<&'a str> {
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.kind() == kind {
            return child.utf8_text(source.as_bytes()).ok();
        }
    }
    None
}

/// Find the text of the first child matching any of the given kinds.
///
/// Like [`child_text_by_kind`], but matches against multiple node kinds.
/// Returns the source text of the first child whose kind is in `kinds`.
pub fn child_text_by_kinds<'a>(
    node: tree_sitter_lib::Node<'a>,
    kinds: &[&str],
    source: &'a str,
) -> Option<&'a str> {
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if kinds.contains(&child.kind()) {
            return child.utf8_text(source.as_bytes()).ok();
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn language_from_extension() {
        assert_eq!(Language::from_extension("rs"), Language::Rust);
        assert_eq!(Language::from_extension("ts"), Language::TypeScript);
        assert_eq!(Language::from_extension("tsx"), Language::TypeScript);
        assert_eq!(Language::from_extension("js"), Language::JavaScript);
        assert_eq!(Language::from_extension("py"), Language::Python);
        assert_eq!(Language::from_extension("go"), Language::Go);
        assert_eq!(Language::from_extension("java"), Language::Java);
        assert_eq!(Language::from_extension("cs"), Language::CSharp);
        assert_eq!(Language::from_extension("rb"), Language::Ruby);
        assert_eq!(Language::from_extension("php"), Language::Php);
        assert_eq!(Language::from_extension("swift"), Language::Swift);
        assert_eq!(Language::from_extension("kt"), Language::Kotlin);
        assert_eq!(Language::from_extension("c"), Language::C);
        assert_eq!(Language::from_extension("cpp"), Language::Cpp);
        assert_eq!(Language::from_extension("hcl"), Language::Hcl);
        assert_eq!(Language::from_extension("tf"), Language::Hcl);
        assert_eq!(Language::from_extension("proto"), Language::Protobuf);
        assert_eq!(Language::from_extension("sh"), Language::Shell);
        assert_eq!(Language::from_extension("toml"), Language::Toml);
        assert_eq!(Language::from_extension("yml"), Language::Yaml);
        assert_eq!(Language::from_extension("json"), Language::Json);
        assert_eq!(Language::from_extension("xml"), Language::Xml);
        assert_eq!(Language::from_extension("unknown"), Language::Unknown);
    }

    #[test]
    fn language_from_extension_case_insensitive() {
        assert_eq!(Language::from_extension("RS"), Language::Rust);
        assert_eq!(Language::from_extension("Py"), Language::Python);
    }

    #[test]
    fn every_hint_name_resolves() {
        for name in language_hint_names() {
            assert_ne!(
                Language::from_name_or_ext(name),
                Language::Unknown,
                "hint name {name:?} must be accepted by from_name_or_ext"
            );
        }
    }

    #[test]
    fn every_alias_is_a_hint() {
        let hints: Vec<&str> = language_hint_names().collect();
        for (name, _) in LANGUAGE_NAME_ALIASES.iter().chain(LANGUAGE_EXT_ALIASES) {
            assert!(
                hints.contains(name),
                "alias {name:?} must appear in language_hint_names"
            );
        }
        for name in ["markdown", "md", "dockerfile"] {
            assert_ne!(
                Language::from_name_or_ext(name),
                Language::Unknown,
                "{name} must stay a real language"
            );
        }
    }

    #[test]
    fn language_from_path_uses_extension() {
        assert_eq!(
            Language::from_path(Path::new("src/main.rs")),
            Language::Rust
        );
        assert_eq!(
            Language::from_path(Path::new("lib/foo.py")),
            Language::Python
        );
    }

    #[test]
    fn language_from_path_dockerfile() {
        assert_eq!(
            Language::from_path(Path::new("Dockerfile")),
            Language::Dockerfile
        );
        assert_eq!(
            Language::from_path(Path::new("Dockerfile.prod")),
            Language::Dockerfile
        );
    }

    #[test]
    fn has_grammar_excludes_non_parseable() {
        assert!(Language::Rust.has_grammar());
        assert!(Language::Python.has_grammar());
        assert!(!Language::Markdown.has_grammar());
        assert!(!Language::Dockerfile.has_grammar());
        assert!(!Language::Unknown.has_grammar());
    }

    #[test]
    fn parse_lang_hint_unknown_token_suggests_close_match() {
        let err = parse_lang_hint("python3").unwrap_err();
        assert!(
            crate::exit::is_invalid_input(&err),
            "unknown token must be invalid_input, got: {err}"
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
    fn parse_lang_hint_keeps_known_no_grammar_names() {
        assert_eq!(parse_lang_hint("markdown").unwrap(), Language::Markdown);
        assert_eq!(parse_lang_hint("md").unwrap(), Language::Markdown);
        assert_eq!(parse_lang_hint("dockerfile").unwrap(), Language::Dockerfile);
    }

    #[test]
    fn parse_lang_hint_accepts_extension_aliases() {
        assert_eq!(parse_lang_hint("rs").unwrap(), Language::Rust);
        assert_eq!(parse_lang_hint("py").unwrap(), Language::Python);
    }

    #[test]
    fn parse_source_rust() {
        let source = "fn main() { println!(\"hello\"); }";
        let (tree, _) = parse_source(source, Language::Rust).expect("should parse Rust source");
        assert!(!tree.root_node().has_error());
    }

    #[test]
    fn parse_source_python() {
        let source = "def hello():\n    print('hello')\n";
        let (tree, _) = parse_source(source, Language::Python).expect("should parse Python source");
        assert!(!tree.root_node().has_error());
    }

    #[test]
    fn parse_source_hcl() {
        let source = "module \"vpc\" {\n  source = \"./modules/vpc\"\n}\n";
        let (tree, _) = parse_source(source, Language::Hcl).expect("should parse HCL source");
        assert!(!tree.root_node().has_error());
    }

    #[test]
    fn parse_source_yaml() {
        let source = "name: patchloom\nversion: 1\n";
        let (tree, _) = parse_source(source, Language::Yaml).expect("should parse YAML source");
        assert!(!tree.root_node().has_error());
    }

    #[test]
    fn parse_source_unknown_returns_none() {
        let result = parse_source("anything", Language::Unknown);
        assert!(result.is_none());
    }

    #[test]
    fn try_parse_source_unknown_is_no_grammar() {
        assert_eq!(
            try_parse_source("anything", Language::Unknown).unwrap_err(),
            ParseFailure::NoGrammar
        );
    }

    #[test]
    // Unique: parse boundary returns DeadlineExceeded, not NoGrammar.
    fn try_parse_source_deadline_is_distinct() {
        let _guard = ParseTimeoutGuard::set(Duration::from_millis(1));
        let source = nested_rust_source_for_timeout(80_000);
        assert_eq!(
            try_parse_source(&source, Language::Rust).unwrap_err(),
            ParseFailure::DeadlineExceeded
        );
    }

    #[test]
    // Unique: parse_source maps a deadline to None and cancels instead of hanging.
    fn parse_source_pathological_returns_none() {
        let _guard = ParseTimeoutGuard::set(Duration::from_millis(1));
        let source = nested_rust_source_for_timeout(80_000);
        let start = Instant::now();
        assert!(
            parse_source(&source, Language::Rust).is_none(),
            "deeply nested source must take the existing None path"
        );
        assert!(
            start.elapsed() < Duration::from_secs(2),
            "deadline must cancel instead of hanging"
        );
    }

    #[test]
    // Unique: dropping the guard restores later parses.
    fn parse_source_still_parses_after_timeout() {
        {
            let _guard = ParseTimeoutGuard::set(Duration::from_millis(1));
            let source = nested_rust_source_for_timeout(80_000);
            assert!(parse_source(&source, Language::Rust).is_none());
        }
        let source = "fn main() { println!(\"hello\"); }";
        let (tree, _) = parse_source(source, Language::Rust).expect("reset after timeout");
        assert!(!tree.root_node().has_error());
    }

    #[test]
    fn parse_source_reuses_parser_across_calls() {
        let rust = "fn main() {}";
        let python = "def hello():\n    pass\n";
        let (a, _) = parse_source(rust, Language::Rust).expect("first rust");
        let (b, _) = parse_source(python, Language::Python).expect("python");
        PARSERS.with(|slot| {
            let map = slot.borrow();
            assert!(map.contains_key(&Language::Rust));
            assert!(map.contains_key(&Language::Python));
        });
        let cached = PARSERS.with(|slot| slot.borrow().len());
        let (c, _) = parse_source(rust, Language::Rust).expect("second rust");
        let cached_again = PARSERS.with(|slot| slot.borrow().len());
        assert_eq!(
            cached_again, cached,
            "second rust parse must reuse the cache"
        );
        assert!(!a.root_node().has_error());
        assert!(!b.root_node().has_error());
        assert!(!c.root_node().has_error());
    }

    #[test]
    fn default_grammars_load_on_tree_sitter_027() {
        // tree-sitter 0.27 can reject older language ABIs at set_language.
        // Exhaustive so a new Language variant must be classified here.
        use Language::*;
        let langs = [
            Rust, TypeScript, JavaScript, Python, Go, Java, CSharp, Ruby, Php, Swift, Kotlin, Cpp,
            C, Hcl, Xml, Html, Css, Protobuf, Dockerfile, Markdown, Toml, Yaml, Json, Shell,
            Unknown,
        ];
        let _exhaust = |l: Language| match l {
            Rust | TypeScript | JavaScript | Python | Go | Java | CSharp | Ruby | Php | Swift
            | Kotlin | Cpp | C | Hcl | Xml | Html | Css | Protobuf | Dockerfile | Markdown
            | Toml | Yaml | Json | Shell | Unknown => {}
        };
        let _ = _exhaust;
        for lang in langs {
            if !lang.has_grammar() {
                continue;
            }
            let ts_lang = ts_language_for(lang).unwrap_or_else(|| panic!("{lang} grammar missing"));
            let mut parser = tree_sitter_lib::Parser::new();
            parser.set_language(&ts_lang).unwrap_or_else(|e| {
                panic!("{lang} rejected by tree-sitter 0.27: {e}");
            });
        }
    }

    #[test]
    fn display_formatting() {
        assert_eq!(Language::Rust.to_string(), "Rust");
        assert_eq!(Language::CSharp.to_string(), "C#");
        assert_eq!(Language::Cpp.to_string(), "C++");
    }

    #[test]
    fn try_parse_source_with_old_increments_parse_count() {
        reset_parse_count();
        let source = "fn main() {}\n";
        let (tree, _) = try_parse_source(source, Language::Rust).expect("cold parse");
        let edited = "fn main() { let x = 1; }\n";
        let (next, _) =
            try_parse_source_with_old(edited, Language::Rust, Some(&tree)).expect("incremental");
        assert!(!next.root_node().has_error());
        assert_eq!(take_parse_count(), 2, "incremental parse still counts");
    }
}
