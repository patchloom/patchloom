//! Tidy (whitespace normalization) operation for the library API.
//!
//! Delegates to the tx engine via `execute_as_edit_result`.

use std::path::Path;

use crate::containment::PathGuard;
use crate::plan::Operation;
use crate::write::EolMode;

use super::{ApplyMode, EditResult, WritePolicyOptions};

/// Options for indentation transforms (separate from write policy).
#[derive(Debug, Clone, Default)]
pub struct TidyIndentOptions {
    /// Dedent specification: `"auto"`, `"tab"`, or a numeric string (e.g. `"4"`).
    pub dedent: Option<String>,
    /// Indent specification: `"tab"` or a numeric string (e.g. `"4"`).
    pub indent: Option<String>,
    /// Line range restriction: `"10:50"` (1-based inclusive).
    pub lines: Option<String>,
}

/// Apply whitespace normalization to a file using the given write policy.
///
/// Normalizes final newlines, line endings, trailing whitespace,
/// consecutive blank lines, and charset (`Utf8Bom` / `Utf8` / `Keep`;
/// `Unsupported`, including `utf-16le` and `utf-16be`, is `invalid_input`)
/// according to the policy options. CLI `tidy` writes those two charsets
/// back only when the file already has that BOM.
/// Optionally applies dedent/indent transforms via `indent_opts`.
///
/// `WritePolicyOptions::normalize_eol == None` matches bare CLI `tidy fix`:
/// mixed endings flatten to the dominant style. Set `Some(EolMode::Keep)`
/// to leave mixed endings unchanged. Uniform CRLF or LF is not converted.
pub fn tidy(
    path: &Path,
    policy_opts: &WritePolicyOptions,
    mode: ApplyMode,
    guard: Option<&PathGuard>,
) -> anyhow::Result<EditResult> {
    tidy_with_indent(
        path,
        policy_opts,
        &TidyIndentOptions::default(),
        mode,
        guard,
    )
}

/// Apply whitespace normalization with optional dedent/indent transforms.
pub fn tidy_with_indent(
    path: &Path,
    policy_opts: &WritePolicyOptions,
    indent_opts: &TidyIndentOptions,
    mode: ApplyMode,
    guard: Option<&PathGuard>,
) -> anyhow::Result<EditResult> {
    let caller_path = path;
    let path_owned = super::library_abs_path(path, guard)?;
    let path = path_owned.as_path();

    // TidyFix has no charset field; non-Keep is applied locally.
    let result = if !matches!(policy_opts.charset, crate::write::CharsetMode::Keep) {
        tidy_apply_policy_locally(path, caller_path, policy_opts, indent_opts, mode, guard)?
    } else {
        // None omits the plan field so tidy.fix unmixes (CLI default).
        // Some(Keep) stays keep so hosts can opt out of unmix.
        let eol_str = match policy_opts.normalize_eol {
            Some(EolMode::Lf) => Some("lf".to_string()),
            Some(EolMode::Crlf) => Some("crlf".to_string()),
            Some(EolMode::Cr) => Some("cr".to_string()),
            Some(EolMode::Keep) => Some("keep".to_string()),
            None => None,
        };
        let op = Operation::TidyFix {
            path: super::library_op_path(caller_path, path, guard),
            ensure_final_newline: Some(policy_opts.ensure_final_newline),
            trim_trailing_whitespace: Some(policy_opts.trim_trailing_whitespace),
            normalize_eol: eol_str,
            collapse_blanks: if policy_opts.collapse_blanks {
                Some(true)
            } else {
                None
            },
            dedent: indent_opts.dedent.clone(),
            indent: indent_opts.indent.clone(),
            lines: indent_opts.lines.clone(),
        };
        tidy_write(op, caller_path, mode, guard)?
    };
    // Optional post-Apply format/lint hooks from WritePolicyOptions (#1690).
    super::maybe_post_write(
        result.applied,
        path,
        policy_opts.post_write.as_ref(),
        policy_opts.post_write_cwd.as_deref(),
        result.backup_session.as_deref(),
        guard,
    )?;
    Ok(result)
}

fn tidy_apply_policy_locally(
    path: &Path,
    display_path: &Path,
    policy_opts: &WritePolicyOptions,
    indent_opts: &TidyIndentOptions,
    mode: ApplyMode,
    guard: Option<&PathGuard>,
) -> anyhow::Result<EditResult> {
    if indent_opts.dedent.is_some() && indent_opts.indent.is_some() {
        return Err(crate::exit::InvalidInputError {
            msg: "tidy.fix: 'dedent' and 'indent' cannot both be set".into(),
        }
        .into());
    }
    let mut policy = super::make_write_policy(policy_opts);
    policy.refuse_unsupported_charset()?;
    let charset = policy.charset;
    // Indent after whitespace policy but before charset so Utf8Bom stays
    // a leading U+FEFF (`    \u{feff}` would be a mid-line BOM).
    policy.charset = crate::write::CharsetMode::Keep;
    let path_str = display_path.to_string_lossy();
    let original = crate::files::load_text_strict(path, &path_str)?;
    let mut new_content = crate::write::apply_policy(&original, &policy).into_owned();
    if policy_opts.normalize_eol.is_none() {
        new_content = crate::write::unmix_eol(&new_content).into_owned();
    }

    let line_range = indent_opts
        .lines
        .as_deref()
        .map(crate::ops::read::parse_line_range)
        .transpose()?;
    if let Some(ref spec) = indent_opts.dedent {
        crate::write::parse_dedent_spec(spec)?;
        new_content = crate::write::dedent_content(&new_content, spec, line_range);
    }
    if let Some(ref spec) = indent_opts.indent {
        crate::write::parse_indent_spec(spec)?;
        new_content = crate::write::indent_content(&new_content, spec, line_range);
    }
    new_content = crate::write::apply_charset(&new_content, charset).into_owned();

    let noop_policy = crate::write::WritePolicy::default();
    let (applied, backup_session) =
        super::write_if_apply(path, &new_content, mode, &noop_policy, guard)?;
    let mut result =
        super::build_edit_result(&path_str, original, new_content, applied, "tidy", None);
    result.backup_session = backup_session;
    Ok(result)
}

#[cfg(any(feature = "cli", feature = "files"))]
fn tidy_write(
    op: Operation,
    path: &Path,
    mode: ApplyMode,
    guard: Option<&PathGuard>,
) -> anyhow::Result<EditResult> {
    let cwd = super::library_project_root(path, guard);
    let display = path.to_string_lossy();
    super::execute_as_edit_result_with_path(
        op,
        mode,
        cwd,
        guard,
        "tidy",
        None,
        Some(display.as_ref()),
    )
}

#[cfg(not(any(feature = "cli", feature = "files")))]
fn tidy_write(
    _op: Operation,
    path: &Path,
    mode: ApplyMode,
    guard: Option<&PathGuard>,
) -> anyhow::Result<EditResult> {
    // Fallback: apply policy directly through the write module.
    if let Operation::TidyFix {
        ensure_final_newline,
        trim_trailing_whitespace,
        normalize_eol,
        collapse_blanks,
        dedent,
        indent,
        lines,
        ..
    } = _op
    {
        let display = path.to_string_lossy();
        let path_owned = super::library_abs_path(path, guard)?;
        let path = path_owned.as_path();
        let path_str = display;
        let original = crate::files::load_text_strict(path, &path_str)?;

        let unmix = normalize_eol.is_none();
        let eol = normalize_eol
            .as_deref()
            .map(|s| match s {
                "lf" => EolMode::Lf,
                "crlf" => EolMode::Crlf,
                "cr" => EolMode::Cr,
                _ => EolMode::Keep,
            })
            .unwrap_or(EolMode::Keep);
        let policy = crate::write::WritePolicy {
            ensure_final_newline: ensure_final_newline.unwrap_or(false),
            normalize_eol: eol,
            trim_trailing_whitespace: trim_trailing_whitespace.unwrap_or(false),
            collapse_blanks: collapse_blanks.unwrap_or(false),
            charset: crate::write::CharsetMode::Keep,
            rejected_charset: None,
        };
        policy.refuse_unsupported_charset()?;
        let mut new_content = crate::write::apply_policy(&original, &policy).into_owned();
        if unmix {
            new_content = crate::write::unmix_eol(&new_content).into_owned();
        }

        // Apply dedent/indent after policy normalization.
        let line_range = lines
            .as_deref()
            .map(crate::ops::read::parse_line_range)
            .transpose()?;
        if let Some(ref spec) = dedent {
            crate::write::parse_dedent_spec(spec)?;
            new_content = crate::write::dedent_content(&new_content, spec, line_range);
        }
        if let Some(ref spec) = indent {
            crate::write::parse_indent_spec(spec)?;
            new_content = crate::write::indent_content(&new_content, spec, line_range);
        }

        let noop_policy = crate::write::WritePolicy::default();
        let (applied, backup_session) =
            super::write_if_apply(path, &new_content, mode, &noop_policy, guard)?;
        {
            let mut __e =
                super::build_edit_result(&path_str, original, new_content, applied, "tidy", None);
            __e.backup_session = backup_session;
            Ok(__e)
        }
    } else {
        anyhow::bail!("expected TidyFix operation")
    }
}
