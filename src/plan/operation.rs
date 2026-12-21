//! Plan `Operation` enum and helpers.
//!
//! Split from `plan/mod.rs` for file-size hygiene (#1376).

use serde::{Deserialize, Serialize};

/// A single operation within a plan.
#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(tag = "op")]
pub enum Operation {
    #[serde(rename = "replace")]
    Replace {
        /// Glob pattern to match files (e.g. "src/**/*.rs"). Mutually exclusive with path.
        glob: Option<String>,
        /// File path to replace in. Mutually exclusive with glob.
        /// Alias `file` matches MCP replace_text / LLM prior (#fixloop).
        #[serde(alias = "file")]
        path: Option<String>,
        /// Treat `old` as a regex pattern.
        #[serde(default)]
        regex: bool,
        /// Pattern to find (literal string or regex).
        /// Alias `from` accepted because agents often emit that name (LLM prior).
        #[serde(alias = "from")]
        old: String,
        /// Replacement text. Supports $1/$2 capture group references in regex mode.
        /// Alias `to` accepted because agents often emit that name (LLM prior).
        #[serde(rename = "new", alias = "to")]
        new_text: Option<String>,
        /// Replace only the Nth occurrence (1-based).
        nth: Option<usize>,
        /// Insert text before each match instead of replacing.
        insert_before: Option<String>,
        /// Insert text after each match instead of replacing.
        insert_after: Option<String>,
        /// Case-insensitive matching.
        #[serde(default)]
        case_insensitive: bool,
        /// Enable multiline matching (dot matches newlines in regex mode).
        #[serde(default)]
        multiline: bool,
        /// Return success even if no matches found (idempotent mode).
        #[serde(default)]
        if_exists: bool,
        /// Replace the entire line containing each match, not just the matched span.
        #[serde(default)]
        whole_line: bool,
        /// Line range restriction (e.g. "10:50"). Only valid with whole_line.
        range: Option<String>,
        /// Match only at word boundaries (\b). Prevents partial matches.
        #[serde(default)]
        word_boundary: bool,
        /// Context line(s) before the target for anchor-based fallback matching.
        before_context: Option<String>,
        /// Context line(s) after the target for anchor-based fallback matching.
        after_context: Option<String>,
        /// Fail if the pattern matches more than once (enforce unambiguous edits).
        #[serde(default)]
        unique: bool,
        /// Zero matches is an error (library fail-closed). Soft no-match when false.
        /// When both this and `if_exists` are true, `if_exists` wins.
        #[serde(default)]
        require_change: bool,
        /// Only rewrite shell command-position tokens (not arguments / longer words).
        /// Literal only; incompatible with regex/case_insensitive/word_boundary/fuzzy.
        #[serde(default)]
        command_position: bool,
        /// When exact match fails, try fuzzy/similarity fallback (library/plan/MCP).
        /// Also enabled implicitly when before_context/after_context is set.
        #[serde(default)]
        fuzzy: bool,
        /// Reject fuzzy matches below this score when set (#1687).
        #[serde(default)]
        min_fuzzy_score: Option<f64>,
        /// When exact `old` is absent, allow Similarity/fuzzy apply of a nearby
        /// span (historical default). When false (default), refuse the write and
        /// report the best candidate (#1758). Anchored context matches still apply.
        #[serde(default)]
        allow_absent_old: bool,
    },
    /// Constrained freeform fragment apply (#2018): Morph-style marker strip + required anchor.
    ///
    /// Exactly one of `after`, `before`, or `old` must be set. Fragment may include
    /// `// ... existing code ...` lines (stripped). No model merge / no anchor-less guess.
    #[serde(rename = "apply.fragment")]
    ApplyFragment {
        /// File to edit.
        path: String,
        /// New text or Morph-style snippet (lazy marker lines stripped).
        /// Aliases `new`/`to`/`content` match replace_text agent priors.
        #[serde(alias = "new", alias = "to", alias = "content")]
        fragment: String,
        /// Optional human instruction (explain only; not used for merge).
        #[serde(default)]
        instruction: Option<String>,
        /// Insert cleaned fragment after this unique anchor.
        #[serde(default)]
        after: Option<String>,
        /// Insert cleaned fragment before this unique anchor.
        #[serde(default)]
        before: Option<String>,
        /// Replace this unique span with the cleaned fragment.
        #[serde(default)]
        old: Option<String>,
        /// Fail if the anchor matches more than once (default true).
        #[serde(default = "default_true_unique")]
        unique: bool,
    },
    #[serde(rename = "doc.set")]
    DocSet {
        /// Path to the JSON, YAML, or TOML file.
        path: String,
        /// Dot-notation selector path (e.g. "server.port", "env.0.value").
        /// `.` (or empty / `/`) is the document root and replaces the whole value.
        /// Alias `key` accepted because agents often emit that name (LLM prior).
        #[serde(alias = "key")]
        selector: String,
        /// Value to set (any JSON type).
        value: serde_json::Value,
        /// Soft-skip (no write) when the file is missing or the selector is
        /// not present. Default false: missing file is `not_found`; a missing
        /// selector creates the key.
        #[serde(default)]
        if_exists: bool,
    },
    #[serde(rename = "doc.delete")]
    DocDelete {
        /// Path to the JSON, YAML, or TOML file.
        path: String,
        /// Dot-notation selector path to delete.
        #[serde(alias = "key")]
        selector: String,
    },
    #[serde(rename = "doc.merge")]
    DocMerge {
        /// Path to the JSON, YAML, or TOML file.
        path: String,
        /// Optional selector for the merge target (e.g. `0` for multi-doc YAML).
        /// When omitted, merges into the document root.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[serde(alias = "key")]
        selector: Option<String>,
        /// Object to deep-merge into the file (or selected object).
        value: serde_json::Value,
    },
    #[serde(rename = "doc.append")]
    DocAppend {
        /// Path to the JSON, YAML, or TOML file.
        path: String,
        /// Dot-notation selector path to an array.
        #[serde(alias = "key")]
        selector: String,
        /// Value to append to the array.
        value: serde_json::Value,
    },
    #[serde(rename = "doc.prepend")]
    DocPrepend {
        /// Path to the JSON, YAML, or TOML file.
        path: String,
        /// Dot-notation selector path to an array.
        #[serde(alias = "key")]
        selector: String,
        /// Value to prepend to the array.
        value: serde_json::Value,
    },
    #[serde(rename = "doc.update")]
    DocUpdate {
        /// Path to the JSON, YAML, or TOML file.
        path: String,
        /// Dot-notation selector path (supports wildcards and predicates).
        #[serde(alias = "key")]
        selector: String,
        /// New value for all matching locations.
        value: serde_json::Value,
    },
    #[serde(rename = "doc.move")]
    DocMove {
        /// Path to the JSON, YAML, or TOML file.
        path: String,
        /// Dot-notation source path.
        from: String,
        /// Dot-notation destination path.
        to: String,
    },
    #[serde(rename = "doc.ensure")]
    DocEnsure {
        /// Path to the JSON, YAML, or TOML file.
        path: String,
        /// Dot-notation selector path.
        #[serde(alias = "key")]
        selector: String,
        /// Value to set only if the key does not already exist.
        value: serde_json::Value,
    },
    #[serde(rename = "doc.delete_where")]
    DocDeleteWhere {
        /// Path to the JSON, YAML, or TOML file.
        path: String,
        /// Dot-notation selector path to an array.
        #[serde(alias = "key")]
        selector: String,
        /// Predicate in "field=value" format to match elements for deletion.
        predicate: String,
    },
    #[serde(rename = "md.replace_section")]
    MdReplaceSection {
        path: String,
        heading: String,
        content: String,
    },
    #[serde(rename = "md.insert_after_heading")]
    MdInsertAfterHeading {
        path: String,
        heading: String,
        content: String,
    },
    /// Insert after the full section body (sibling placement). #1726
    #[serde(rename = "md.insert_after_section")]
    MdInsertAfterSection {
        path: String,
        heading: String,
        content: String,
    },
    /// Alias `md.insert_before_section`: section start == heading line.
    #[serde(
        rename = "md.insert_before_heading",
        alias = "md.insert_before_section"
    )]
    MdInsertBeforeHeading {
        path: String,
        heading: String,
        content: String,
    },
    #[serde(rename = "md.upsert_bullet")]
    MdUpsertBullet {
        path: String,
        heading: String,
        /// Bullet text. Alias `content` matches CLI `--content` / other md ops.
        #[serde(alias = "content")]
        bullet: String,
    },
    #[serde(rename = "md.table_append")]
    MdTableAppend {
        path: String,
        heading: String,
        row: String,
    },
    #[serde(rename = "md.move_section")]
    MdMoveSection {
        path: String,
        heading: String,
        /// Destination file. When omitted, reorder within the same file.
        to: Option<String>,
        /// Insert before this heading at the destination.
        before: Option<String>,
        /// Insert after this heading at the destination.
        after: Option<String>,
    },
    #[serde(rename = "md.dedupe_headings")]
    MdDedupeHeadings { path: String },
    #[serde(rename = "tidy.fix")]
    TidyFix {
        path: String,
        ensure_final_newline: Option<bool>,
        trim_trailing_whitespace: Option<bool>,
        normalize_eol: Option<String>,
        /// Collapse consecutive blank lines into a single blank line.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        collapse_blanks: Option<bool>,
        /// Dedent specification: "4", "tab", or "auto".
        dedent: Option<String>,
        /// Indent specification: "4", "tab".
        indent: Option<String>,
        /// Line range restriction for dedent/indent: "10:50" (1-based inclusive).
        lines: Option<String>,
    },
    /// Replace the source of one Jupyter cell, addressed by its `id`.
    ///
    /// `source` is the cell body as one string. It is stored as an nbformat
    /// array of lines. Cell type, outputs, and every other byte outside that
    /// source value stay put. This is not a `doc.set` on the raw JSON.
    #[serde(rename = "notebook.edit")]
    NotebookEdit {
        path: String,
        /// Cell `id` from the notebook. Not a 0-based index.
        #[serde(alias = "id")]
        cell_id: String,
        /// New cell body. Newlines become the notebook source line array.
        source: String,
    },
    #[serde(rename = "file.create")]
    FileCreate {
        path: String,
        content: String,
        force: Option<bool>,
    },
    #[serde(rename = "file.append")]
    FileAppend { path: String, content: String },
    #[serde(rename = "file.prepend")]
    FilePrepend { path: String, content: String },
    #[serde(rename = "file.delete")]
    FileDelete {
        /// Path of the file to delete.
        path: String,
        /// Soft-skip (no write) when the file is missing. Default false:
        /// missing path is `not_found`.
        #[serde(default)]
        if_exists: bool,
    },
    #[serde(rename = "file.rename")]
    FileRename {
        from: String,
        to: String,
        /// If true, overwrite the destination if it already exists.
        #[serde(default)]
        force: bool,
    },
    #[serde(rename = "patch.apply")]
    PatchApply {
        diff: String,
        #[serde(default)]
        on_stale: crate::ops::patch::OnStale,
        #[serde(default)]
        allow_conflicts: bool,
        /// SEARCH/REPLACE only: update every exact match. Default unique.
        #[serde(default)]
        replace_all: bool,
    },
    #[serde(rename = "search")]
    Search {
        path: String,
        pattern: String,
        #[serde(default)]
        regex: bool,
        #[serde(default)]
        case_insensitive: bool,
        /// Enable multiline matching (dot matches newlines in regex mode).
        #[serde(default)]
        multiline: bool,
        /// Show lines that do NOT match the pattern.
        #[serde(default)]
        invert_match: bool,
        context: Option<usize>,
        before_context: Option<usize>,
        after_context: Option<usize>,
        /// Assert that the total match count equals N. Fails the operation otherwise.
        assert_count: Option<usize>,
        #[serde(default)]
        literal: bool,
        #[serde(default)]
        globs: Vec<String>,
        #[serde(default)]
        max_results: usize,
        #[serde(default)]
        exclude_patterns: Vec<String>,
        #[serde(default)]
        custom_ignore_filenames: Vec<String>,
    },
    #[serde(rename = "read")]
    Read {
        path: String,
        /// Optional line range (e.g., "10:25"). 1-based inclusive.
        lines: Option<String>,
        /// 1-based first line. Same window as Claude Code / Cursor `offset`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        offset: Option<u64>,
        /// How many lines to return, starting at `offset` (or line 1).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        limit: Option<u64>,
        /// 1-based inclusive start. Alias of the left side of `lines`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        start_line: Option<u64>,
        /// 1-based inclusive end. Alias of the right side of `lines`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        end_line: Option<u64>,
    },
    #[serde(rename = "md.lint_agents")]
    MdLintAgents { path: String },
    #[cfg(feature = "ast")]
    #[serde(rename = "ast.rename")]
    AstRename {
        /// File or directory to rename in. Directories are walked recursively.
        path: String,
        /// The identifier to rename (same field name as replace / ast.replace).
        /// Alias `from` matches replace/ast.replace agent priors.
        #[serde(alias = "from")]
        old: String,
        /// The new identifier name (same field name as replace / ast.replace JSON `new`).
        /// Alias `to` matches replace/ast.replace agent priors.
        #[serde(alias = "to")]
        new: String,
        /// Language hint (e.g. "rust", "go"). Overrides extension-based detection.
        #[serde(default)]
        lang: Option<String>,
    },
    #[cfg(feature = "ast")]
    #[serde(rename = "ast.replace")]
    AstReplace {
        /// File to replace in.
        path: String,
        /// Symbol name to scope the replacement to.
        /// Empty covers the whole file when `kind` is set.
        #[serde(default)]
        symbol: String,
        /// Text or pattern to find within the symbol body.
        #[serde(alias = "from")]
        old: String,
        /// Replacement text.
        #[serde(rename = "new", alias = "to")]
        new_text: String,
        /// Treat `old` as a regex pattern.
        #[serde(default)]
        regex: bool,
        /// Language hint (e.g. "rust", "go"). Overrides extension-based detection.
        #[serde(default)]
        lang: Option<String>,
        /// Tree-sitter node type. Empty symbol means the whole file.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        kind: Option<String>,
    },
    /// Replace a whole symbol span (including leading docs and attributes).
    #[cfg(feature = "ast")]
    #[serde(rename = "ast.replace_symbol")]
    AstReplaceSymbol {
        /// File containing the symbol.
        path: String,
        /// Symbol name to replace (qualified names like `Impl::method` accepted).
        symbol: String,
        /// Replacement source for the full symbol span.
        content: String,
        /// Language hint (e.g. "rust", "go"). Overrides extension-based detection.
        #[serde(default)]
        lang: Option<String>,
    },
    /// Delete a whole symbol span (including leading docs and attributes).
    #[cfg(feature = "ast")]
    #[serde(rename = "ast.delete_symbol")]
    AstDeleteSymbol {
        /// File containing the symbol.
        path: String,
        /// Symbol name to delete (qualified names like `Impl::method` accepted).
        symbol: String,
        /// Language hint (e.g. "rust", "go"). Overrides extension-based detection.
        #[serde(default)]
        lang: Option<String>,
    },
    /// Rewrite a function signature (structured fields and/or full signature text).
    ///
    /// Prefer structured `visibility` / `parameters` / `return_type` for multi-language
    /// edits via [`crate::ast::rewrite::rewrite_function_signature`]. Use
    /// `new_signature` to replace the entire signature span (any language with
    /// tree-sitter support). At least one of the structured fields or
    /// `new_signature` must be set.
    #[cfg(feature = "ast")]
    #[serde(rename = "ast.rewrite_signature")]
    AstRewriteSignature {
        /// Source file containing the function.
        path: String,
        /// Function name to rewrite (aliases `name`/`from` for agents).
        #[serde(alias = "name", alias = "from")]
        old: String,
        /// Full replacement signature text (replaces the signature span).
        /// Alias `to` matches rename/replace agent priors for the new text.
        #[serde(default, alias = "to")]
        new_signature: Option<String>,
        /// New visibility (e.g. `"pub"`, `"pub(crate)"`, or `""` for private).
        #[serde(default)]
        visibility: Option<String>,
        /// New parameter list including parens (e.g. `"(x: i32)"`).
        #[serde(default)]
        parameters: Option<String>,
        /// New return type using language-native syntax (e.g. `"-> String"`).
        #[serde(default)]
        return_type: Option<String>,
        /// Language hint (e.g. "rust", "python"). Overrides extension detection.
        #[serde(default)]
        lang: Option<String>,
    },
    #[cfg(feature = "ast")]
    #[serde(rename = "ast.insert")]
    AstInsert {
        /// File to insert code into.
        path: String,
        /// Code to insert.
        content: String,
        /// Module/impl/struct to insert into.
        #[serde(default)]
        inside: Option<String>,
        /// Insert after this symbol.
        #[serde(default)]
        after: Option<String>,
        /// Insert before this symbol.
        #[serde(default)]
        before: Option<String>,
        /// Position within `inside`: "start" or "end" (default).
        #[serde(default)]
        position: Option<String>,
        #[serde(default)]
        lang: Option<String>,
    },
    #[cfg(feature = "ast")]
    #[serde(rename = "ast.wrap")]
    AstWrap {
        path: String,
        /// Symbols to wrap (mutually exclusive with `lines`).
        #[serde(default)]
        symbols: Option<Vec<String>>,
        /// Line range to wrap (mutually exclusive with `symbols`).
        #[serde(default)]
        lines: Option<String>,
        /// The wrapping construct (e.g. "mod foo", "impl Bar").
        wrapper: String,
        /// Content to insert at the top of the wrapped block.
        #[serde(default)]
        preamble: Option<String>,
        #[serde(default)]
        lang: Option<String>,
    },
    #[cfg(feature = "ast")]
    #[serde(rename = "ast.imports")]
    AstImports {
        path: String,
        /// Import statements to add.
        #[serde(default)]
        add: Option<Vec<String>>,
        /// Import statements to remove.
        #[serde(default)]
        remove: Option<Vec<String>>,
        /// Deduplicate imports.
        #[serde(default)]
        dedupe: bool,
        #[serde(default)]
        lang: Option<String>,
    },
    #[cfg(feature = "ast")]
    #[serde(rename = "ast.reorder")]
    AstReorder {
        path: String,
        /// Scope to reorder within (module/impl). Default: top-level.
        #[serde(default)]
        inside: Option<String>,
        /// Ordering: "alphabetical", "reverse", "kind-first", or array of names.
        order: serde_json::Value,
        #[serde(default)]
        lang: Option<String>,
    },
    #[cfg(feature = "ast")]
    #[serde(rename = "ast.group")]
    AstGroup {
        path: String,
        /// Module name to create or append to.
        module: String,
        /// Symbols to move into the module.
        symbols: Vec<String>,
        /// Code to insert at the top of the module (e.g., `use super::*;`).
        #[serde(default)]
        preamble: Option<String>,
        /// Where to place new module: "first-symbol" (default), "end", or "after:<symbol>".
        #[serde(default)]
        position: Option<String>,
        #[serde(default)]
        lang: Option<String>,
    },
    #[cfg(feature = "ast")]
    #[serde(rename = "ast.move")]
    AstMove {
        /// Source file.
        path: String,
        /// Target file.
        target: String,
        /// Symbols to move.
        symbols: Vec<String>,
        /// Position in target: "end" (default), "start", "after:<symbol>", "before:<symbol>".
        #[serde(default)]
        position: Option<String>,
        /// Content to prepend to target file if it's being created.
        #[serde(default)]
        target_prepend: Option<String>,
        #[serde(default)]
        lang: Option<String>,
        /// Rewrite consumer `use`/import statements of moved symbols.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        update_imports: bool,
        /// Module path consumers currently import from (required with `update_imports`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        old_module_path: Option<String>,
        /// Module path consumers should import from (required with `update_imports`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        new_module_path: Option<String>,
    },
    #[cfg(feature = "ast")]
    #[serde(rename = "ast.extract_to_file")]
    AstExtractToFile {
        /// Source file containing the symbol.
        source: String,
        /// Name of the symbol to extract.
        symbol: String,
        /// Destination file path.
        target: String,
        /// Text to leave in place of the extracted block.
        #[serde(default)]
        replacement: Option<String>,
        /// If true (default for modules), remove the wrapper and un-indent.
        #[serde(default)]
        unwrap: Option<bool>,
        /// Content to prepend to the target file.
        #[serde(default)]
        prepend: Option<String>,
        /// Overwrite target if it exists.
        #[serde(default)]
        force: bool,
        #[serde(default)]
        lang: Option<String>,
        /// Rewrite consumer `use`/import statements of the extracted symbol.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        update_imports: bool,
        /// Module path consumers currently import from (required with `update_imports`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        old_module_path: Option<String>,
        /// Module path consumers should import from (required with `update_imports`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        new_module_path: Option<String>,
    },
    #[cfg(feature = "ast")]
    #[serde(rename = "ast.split")]
    AstSplit {
        /// The file to split.
        source: String,
        /// Target file specs.
        targets: Vec<SplitTargetSpec>,
        /// Symbols to keep in the source file.
        #[serde(default)]
        keep_in_source: Vec<String>,
        /// Text to append to source after split (e.g., `mod` declarations).
        #[serde(default)]
        source_suffix: Option<String>,
        /// Text to prepend to source after split.
        #[serde(default)]
        source_prefix: Option<String>,
        /// Error if any symbol is unaccounted for (default: true).
        #[serde(default)]
        require_exhaustive: Option<bool>,
        #[serde(default)]
        lang: Option<String>,
    },
}

/// Target file specification for `ast.split`.
#[cfg(feature = "ast")]
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, schemars::JsonSchema)]
pub struct SplitTargetSpec {
    /// Target file path.
    pub path: String,
    /// Symbols to move into this file.
    pub symbols: Vec<String>,
    /// Content to prepend to this target file.
    #[serde(default)]
    pub prepend: Option<String>,
}

impl Operation {
    /// Human-readable label for this operation (matches the serde tag name).
    pub fn label(&self) -> &'static str {
        match self {
            Operation::Replace { .. } => "replace",
            Operation::ApplyFragment { .. } => "apply.fragment",
            Operation::DocSet { .. } => "doc.set",
            Operation::DocDelete { .. } => "doc.delete",
            Operation::DocMerge { .. } => "doc.merge",
            Operation::DocAppend { .. } => "doc.append",
            Operation::DocPrepend { .. } => "doc.prepend",
            Operation::DocUpdate { .. } => "doc.update",
            Operation::DocMove { .. } => "doc.move",
            Operation::DocEnsure { .. } => "doc.ensure",
            Operation::DocDeleteWhere { .. } => "doc.delete_where",
            Operation::MdReplaceSection { .. } => "md.replace_section",
            Operation::MdInsertAfterHeading { .. } => "md.insert_after_heading",
            Operation::MdInsertAfterSection { .. } => "md.insert_after_section",
            Operation::MdInsertBeforeHeading { .. } => "md.insert_before_heading",
            Operation::MdUpsertBullet { .. } => "md.upsert_bullet",
            Operation::MdTableAppend { .. } => "md.table_append",
            Operation::MdMoveSection { .. } => "md.move_section",
            Operation::MdDedupeHeadings { .. } => "md.dedupe_headings",
            Operation::TidyFix { .. } => "tidy.fix",
            Operation::FileAppend { .. } => "file.append",
            Operation::FilePrepend { .. } => "file.prepend",
            Operation::NotebookEdit { .. } => "notebook.edit",
            Operation::FileCreate { .. } => "file.create",
            Operation::FileDelete { .. } => "file.delete",
            Operation::FileRename { .. } => "file.rename",
            Operation::PatchApply { .. } => "patch.apply",
            Operation::Read { .. } => "read",
            Operation::Search { .. } => "search",
            Operation::MdLintAgents { .. } => "md.lint_agents",
            #[cfg(feature = "ast")]
            Operation::AstRename { .. } => "ast.rename",
            #[cfg(feature = "ast")]
            Operation::AstReplace { .. } => "ast.replace",
            #[cfg(feature = "ast")]
            Operation::AstReplaceSymbol { .. } => "ast.replace_symbol",
            #[cfg(feature = "ast")]
            Operation::AstDeleteSymbol { .. } => "ast.delete_symbol",
            #[cfg(feature = "ast")]
            Operation::AstRewriteSignature { .. } => "ast.rewrite_signature",
            #[cfg(feature = "ast")]
            Operation::AstInsert { .. } => "ast.insert",
            #[cfg(feature = "ast")]
            Operation::AstWrap { .. } => "ast.wrap",
            #[cfg(feature = "ast")]
            Operation::AstImports { .. } => "ast.imports",
            #[cfg(feature = "ast")]
            Operation::AstReorder { .. } => "ast.reorder",
            #[cfg(feature = "ast")]
            Operation::AstGroup { .. } => "ast.group",
            #[cfg(feature = "ast")]
            Operation::AstMove { .. } => "ast.move",
            #[cfg(feature = "ast")]
            Operation::AstExtractToFile { .. } => "ast.extract_to_file",
            #[cfg(feature = "ast")]
            Operation::AstSplit { .. } => "ast.split",
        }
    }

    /// Whether this operation requires flushing the doc cache before execution.
    ///
    /// Non-doc operations (replace, md, file, patch, read, search, tidy, ast)
    /// need the doc cache flushed because they read/write files directly and
    /// would see stale content if doc mutations are still buffered.
    pub fn needs_doc_flush(&self) -> bool {
        matches!(
            self,
            Operation::Replace { .. }
                | Operation::ApplyFragment { .. }
                | Operation::MdReplaceSection { .. }
                | Operation::MdInsertAfterHeading { .. }
                | Operation::MdInsertAfterSection { .. }
                | Operation::MdInsertBeforeHeading { .. }
                | Operation::MdUpsertBullet { .. }
                | Operation::MdTableAppend { .. }
                | Operation::MdMoveSection { .. }
                | Operation::MdDedupeHeadings { .. }
                | Operation::PatchApply { .. }
                | Operation::FileAppend { .. }
                | Operation::FilePrepend { .. }
                | Operation::NotebookEdit { .. }
                | Operation::FileCreate { .. }
                | Operation::FileDelete { .. }
                | Operation::FileRename { .. }
                | Operation::Read { .. }
                | Operation::Search { .. }
                | Operation::MdLintAgents { .. }
                | Operation::TidyFix { .. }
        ) || {
            #[cfg(feature = "ast")]
            {
                matches!(
                    self,
                    Operation::AstRename { .. }
                        | Operation::AstReplace { .. }
                        | Operation::AstReplaceSymbol { .. }
                        | Operation::AstDeleteSymbol { .. }
                        | Operation::AstInsert { .. }
                        | Operation::AstWrap { .. }
                        | Operation::AstImports { .. }
                        | Operation::AstReorder { .. }
                        | Operation::AstGroup { .. }
                        | Operation::AstMove { .. }
                        | Operation::AstExtractToFile { .. }
                        | Operation::AstSplit { .. }
                )
            }
            #[cfg(not(feature = "ast"))]
            {
                false
            }
        }
    }

    /// Returns the file paths declared by this operation for containment
    /// validation. See [`declared_paths`] for details.
    pub fn declared_paths(&self) -> Vec<String> {
        crate::plan::declared_paths(self)
    }

    /// True when declared paths should use entry containment (no-follow last
    /// component) rather than follow-mode `PathGuard::check_path` (#2115).
    pub fn uses_entry_containment(&self) -> bool {
        matches!(self, Self::FileDelete { .. } | Self::FileRename { .. })
    }
}

/// Serde default for [`Operation::ApplyFragment::unique`] (agents need fail-closed uniqueness).
fn default_true_unique() -> bool {
    true
}
