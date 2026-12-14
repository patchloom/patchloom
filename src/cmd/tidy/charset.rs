//! Declared EditorConfig text for tidy.
//!
//! UTF-16 is decoded here, before `load_text_strict` and the NUL probe, and
//! only when `charset` is `utf-16le` or `utf-16be` and the file already has
//! that BOM.

use crate::write::{CharsetMode, EolMode, Utf16Endian, unsupported_charset_message};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub(crate) struct TidyFatal {
    pub kind: &'static str,
    pub msg: String,
}

#[derive(Debug, Clone)]
pub(super) struct DeclaredCharset {
    pub mode: CharsetMode,
    pub eol: Option<EolMode>,
    pub trim: bool,
}

#[derive(Debug)]
pub(super) struct TidyRead {
    pub text: String,
    pub utf16: Option<Utf16Endian>,
}

pub(super) fn declared_for(path: &Path, respect_ec: bool) -> Result<DeclaredCharset, TidyFatal> {
    if !respect_ec {
        return Ok(DeclaredCharset {
            mode: CharsetMode::Keep,
            eol: None,
            trim: true,
        });
    }
    let props = match ec4rs::properties_of(path) {
        Ok(props) => props,
        Err(_) => {
            return Ok(DeclaredCharset {
                mode: CharsetMode::Keep,
                eol: None,
                trim: true,
            });
        }
    };
    let eol = props
        .get::<ec4rs::property::EndOfLine>()
        .ok()
        .map(|val| match val {
            ec4rs::property::EndOfLine::Lf => EolMode::Lf,
            ec4rs::property::EndOfLine::CrLf => EolMode::Crlf,
            ec4rs::property::EndOfLine::Cr => EolMode::Cr,
        });
    let trim = match props.get::<ec4rs::property::TrimTrailingWs>() {
        Ok(ec4rs::property::TrimTrailingWs::Value(value)) => value,
        _ => true,
    };
    let mode = match crate::write::charset_from_editorconfig_props(&props) {
        crate::write::EditorconfigCharset::Mode(mode) => mode,
        crate::write::EditorconfigCharset::Rejected(token) => {
            return Err(TidyFatal {
                kind: "invalid_input",
                msg: unsupported_charset_message(&token),
            });
        }
    };
    Ok(DeclaredCharset { mode, eol, trim })
}

pub(super) fn read_for_tidy(
    path: &Path,
    declared: &DeclaredCharset,
    quiet: bool,
) -> Result<Option<TidyRead>, TidyFatal> {
    if let Some(endian) = Utf16Endian::from_mode(declared.mode) {
        let text = crate::write::decode_utf16_file(path, endian).map_err(fatal_from_decode)?;
        return Ok(Some(TidyRead {
            text,
            utf16: Some(endian),
        }));
    }
    if let CharsetMode::Unsupported(name) = declared.mode {
        return Err(TidyFatal {
            kind: "invalid_input",
            msg: unsupported_charset_message(name),
        });
    }
    match crate::files::read_text_file_logged(path, "tidy", quiet) {
        Some(text) => Ok(Some(TidyRead { text, utf16: None })),
        None => Ok(None),
    }
}

/// Inspect explicit files before `sole_explicit_non_text_for_scan`.
///
/// A matching UTF-16 BOM is recorded so the caller skips `load_text_strict`.
/// A decode error or rejected token fails here and does not fall through to
/// the NUL probe. Directories are left for the walk.
pub(super) fn preflight_declared(
    paths: &[String],
    cwd: &Path,
    respect_ec: bool,
) -> Result<HashSet<PathBuf>, TidyFatal> {
    let mut decoded = HashSet::new();
    if !respect_ec {
        return Ok(decoded);
    }
    for raw in paths {
        let abs = absolute_path(cwd, raw);
        if !abs.is_file() {
            continue;
        }
        let declared = declared_for(&abs, true)?;
        if let Some(read) = read_for_tidy(&abs, &declared, true)?
            && read.utf16.is_some()
        {
            decoded.insert(abs);
        }
    }
    Ok(decoded)
}

pub(super) fn record_fatal(slot: &std::sync::Mutex<Option<TidyFatal>>, fatal: TidyFatal) {
    let mut guard = slot.lock().unwrap_or_else(|err| err.into_inner());
    if guard.is_none() {
        *guard = Some(fatal);
    }
}

pub(super) fn without_decoded_refusals(
    refused: Option<Vec<crate::ops::file::PathRefused>>,
    decoded: &HashSet<PathBuf>,
    cwd: &Path,
) -> Option<Vec<crate::ops::file::PathRefused>> {
    let list = refused?;
    let list: Vec<_> = list
        .into_iter()
        .filter(|item| !decoded.contains(&absolute_path(cwd, &item.path)))
        .collect();
    if list.is_empty() { None } else { Some(list) }
}

fn absolute_path(cwd: &Path, raw: &str) -> PathBuf {
    let path = Path::new(raw);
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        cwd.join(path)
    }
}

fn fatal_from_decode(err: anyhow::Error) -> TidyFatal {
    let kind = if crate::exit::is_invalid_encoding(&err) {
        "invalid_encoding"
    } else {
        "invalid_input"
    };
    TidyFatal {
        kind,
        msg: crate::exit::agent_error_message(&err),
    }
}
