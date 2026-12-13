//! size-waiver: dest classify, dest-parent, append/prepend, rename_or_copy (policy #1408).
use std::path::{Path, PathBuf};

use crate::ops::replace::preferred_line_ending;

/// Pure helpers for file append/prepend content computation.
/// Used by api::file_* , plan execution (tx), and cmd/append for consistency.
/// Centralizes the "ensure line ending between existing and new" logic.
///
/// When a separator is needed, uses the file's dominant EOL (CRLF / CR / LF)
/// so Windows CRLF files without a final newline do not gain a bare LF.
/// Whitespace-only inject with no line break (`"   "`, `"\t"`) is invalid
/// for append, prepend, and create.
///
/// Empty `""` is identity (append/prepend) or an empty file (create).
/// A payload that contains `\n` or `\r` is a blank-line or multi-line
/// file (`"\n"`, `"\t\n"`, `"\n\t"`) and is accepted.
pub(crate) fn reject_whitespace_only_payload(payload: &str, kind: &str) -> anyhow::Result<()> {
    if !payload.is_empty()
        && payload.trim().is_empty()
        && !payload.contains('\n')
        && !payload.contains('\r')
    {
        return Err(anyhow::Error::new(crate::exit::InvalidInputError {
            msg: format!("{kind} content must not be whitespace-only without a line break"),
        }));
    }
    Ok(())
}

pub fn append_content(existing: &str, append: &str) -> String {
    if append.is_empty() {
        return existing.to_string();
    }
    let (bom, rest) = split_utf8_bom(existing);
    let eol = preferred_line_ending(rest);
    let append = crate::ops::replace::rewrite_line_endings(append, eol);
    let mut combined = rest.to_string();
    if !combined.is_empty() && !ends_with_line_ending(&combined) {
        combined.push_str(eol);
    }
    combined.push_str(&append);
    if bom.is_empty() {
        combined
    } else {
        let mut out = String::with_capacity(bom.len() + combined.len());
        out.push_str(bom);
        out.push_str(&combined);
        out
    }
}

/// Drop a leading UTF-8 BOM (`U+FEFF`). Windows Notepad, VS, and PowerShell
/// `Out-File` often write one; serde_json and ATX heading parse reject it.
pub fn strip_utf8_bom(s: &str) -> &str {
    s.strip_prefix('\u{feff}').unwrap_or(s)
}

/// Split a leading UTF-8 BOM from `s`.
///
/// Returns `("\u{feff}", rest)` when `s` starts with a BOM, otherwise
/// `("", s)`. Replace uses this so `^` matches the first line the same
/// way search does, then puts the BOM back at byte 0.
pub fn split_utf8_bom(s: &str) -> (&str, &str) {
    match s.strip_prefix('\u{feff}') {
        Some(rest) => ("\u{feff}", rest),
        None => ("", s),
    }
}

/// Line contents of `s`, treating `\n`, `\r\n`, and a lone `\r` as endings.
///
/// [`str::lines`] does not split on a lone CR. Search `$` / `^` and ATX
/// headings need the same model as [`crate::ops::replace::replace_whole_lines`]
/// so EditorConfig `end_of_line = cr` files match.
pub fn text_lines(s: &str) -> TextLines<'_> {
    TextLines { rest: s }
}

/// Iterator returned by [`text_lines`].
pub struct TextLines<'a> {
    rest: &'a str,
}

impl<'a> Iterator for TextLines<'a> {
    type Item = &'a str;

    fn next(&mut self) -> Option<&'a str> {
        if self.rest.is_empty() {
            return None;
        }
        let bytes = self.rest.as_bytes();
        let Some(pos) = bytes.iter().position(|&b| b == b'\n' || b == b'\r') else {
            let line = self.rest;
            self.rest = "";
            return Some(line);
        };
        let line = &self.rest[..pos];
        let adv = if bytes[pos] == b'\n' {
            pos + 1
        } else if pos + 1 < bytes.len() && bytes[pos + 1] == b'\n' {
            pos + 2
        } else {
            pos + 1
        };
        self.rest = &self.rest[adv..];
        Some(line)
    }
}

/// Like [`text_lines`], but each item is `(line, ending)` where `ending` is
/// `\n`, `\r\n`, `\r`, or empty for a last line with no terminator.
pub fn text_lines_with_endings(s: &str) -> TextLinesWithEndings<'_> {
    TextLinesWithEndings { rest: s }
}

/// Iterator returned by [`text_lines_with_endings`].
pub struct TextLinesWithEndings<'a> {
    rest: &'a str,
}

impl<'a> Iterator for TextLinesWithEndings<'a> {
    type Item = (&'a str, &'a str);

    fn next(&mut self) -> Option<Self::Item> {
        if self.rest.is_empty() {
            return None;
        }
        let bytes = self.rest.as_bytes();
        let Some(pos) = bytes.iter().position(|&b| b == b'\n' || b == b'\r') else {
            let line = self.rest;
            self.rest = "";
            return Some((line, ""));
        };
        let line = &self.rest[..pos];
        let (ending, adv) = if bytes[pos] == b'\n' {
            (&self.rest[pos..pos + 1], pos + 1)
        } else if pos + 1 < bytes.len() && bytes[pos + 1] == b'\n' {
            (&self.rest[pos..pos + 2], pos + 2)
        } else {
            (&self.rest[pos..pos + 1], pos + 1)
        };
        self.rest = &self.rest[adv..];
        Some((line, ending))
    }
}

/// Line-start byte offsets for one file, using the same CR / CRLF / LF
/// model as [`text_lines`]. Build once, then [`LineIndex::line_index`]
/// is a binary search (#2611).
#[derive(Clone, Debug)]
pub struct LineIndex {
    starts: Vec<usize>,
}

impl LineIndex {
    pub fn new(content: &str) -> Self {
        let bytes = content.as_bytes();
        let mut starts = Vec::with_capacity(bytes.len() / 32 + 1);
        starts.push(0);
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] != b'\n' && bytes[i] != b'\r' {
                i += 1;
                continue;
            }
            // Same count as the old scan: a break is counted once `offset`
            // passes the first byte of the ending. For CRLF that byte is
            // the CR, so the next line starts at the LF.
            let start = i + 1;
            if bytes[i] == b'\r' && start < bytes.len() && bytes[start] == b'\n' {
                i += 2;
            } else {
                i += 1;
            }
            if start <= bytes.len() {
                starts.push(start);
            }
        }
        Self { starts }
    }

    /// 0-based line of `offset`. An offset past the end is the last line.
    pub fn line_index(&self, offset: usize) -> usize {
        match self.starts.binary_search(&offset) {
            Ok(i) => i,
            Err(i) => i.saturating_sub(1),
        }
    }

    /// 1-based line and column, same numbers as [`text_line_column`].
    ///
    /// CRLF records the LF as the line start. The column origin is the
    /// byte after that LF, which is what `rfind` reports.
    pub fn line_and_column(&self, content: &str, offset: usize) -> (usize, usize) {
        let offset = offset.min(content.len());
        let line = self.line_index(offset);
        let recorded = self.starts.get(line).copied().unwrap_or(0);
        let line_start = crlf_content_start(content, recorded);
        (line + 1, offset.saturating_sub(line_start) + 1)
    }
}

fn crlf_content_start(content: &str, recorded: usize) -> usize {
    let bytes = content.as_bytes();
    if recorded > 0
        && recorded < bytes.len()
        && bytes[recorded] == b'\n'
        && bytes[recorded - 1] == b'\r'
    {
        recorded + 1
    } else {
        recorded
    }
}

/// 0-based `text_lines` index of the line that contains `offset`.
///
/// Prefer [`LineIndex`] when the same file is queried more than once.
pub fn text_line_index(content: &str, offset: usize) -> usize {
    let offset = offset.min(content.len());
    LineIndex::new(content).line_index(offset)
}

/// 1-based line and column of `offset`, treating `\n`, `\r\n`, and a lone
/// `\r` as line ends. Column is the byte offset from the start of that line.
pub fn text_line_column(content: &str, offset: usize) -> (usize, usize) {
    let offset = offset.min(content.len());
    let line = text_line_index(content, offset) + 1;
    let line_start = content[..offset]
        .rfind(['\n', '\r'])
        .map(|i| i + 1)
        .unwrap_or(0);
    (line, offset - line_start + 1)
}

pub fn prepend_content(existing: &str, prepend: &str) -> String {
    if prepend.is_empty() {
        return existing.to_string();
    }
    // Keep a leading BOM at byte 0 so the file stays UTF-8-with-BOM.
    let (bom, rest) = split_utf8_bom(existing);
    let eol = preferred_line_ending(rest);
    let mut combined = crate::ops::replace::rewrite_line_endings(prepend, eol);
    if !ends_with_line_ending(&combined) && !rest.is_empty() {
        combined.push_str(eol);
    }
    combined.push_str(rest);
    if bom.is_empty() {
        combined
    } else {
        let mut out = String::with_capacity(bom.len() + combined.len());
        out.push_str(bom);
        out.push_str(&combined);
        out
    }
}

#[inline]
fn ends_with_line_ending(s: &str) -> bool {
    s.ends_with("\r\n") || s.ends_with('\n') || s.ends_with('\r')
}

/// Directory-entry classification from one `symlink_metadata` call (#2087 / #2091).
///
/// Prefer this when a call site needs existence **and** kind (rename/delete
/// prechecks) so it does not re-stat the same path three times.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathEntryKind {
    /// No directory entry (or unreadable metadata).
    Missing,
    /// Regular file (`FileType::is_file`, not a symlink).
    RegularFile,
    /// Real directory (not a symlink to a directory).
    RealDirectory,
    /// Symlink, FIFO, socket, device, or other non-regular entry.
    Special,
}

impl PathEntryKind {
    #[inline]
    pub fn exists(self) -> bool {
        !matches!(self, Self::Missing)
    }

    #[inline]
    pub fn is_regular_file(self) -> bool {
        matches!(self, Self::RegularFile)
    }

    #[inline]
    pub fn is_real_directory(self) -> bool {
        matches!(self, Self::RealDirectory)
    }
}

/// Classify a path with a single `symlink_metadata` (does not follow links).
pub fn classify_path_entry(path: &Path) -> PathEntryKind {
    #[cfg(windows)]
    let collapsed = windows_collapse_dest_path(path);
    #[cfg(windows)]
    let path = collapsed.as_path();
    match std::fs::symlink_metadata(path) {
        Err(_) => PathEntryKind::Missing,
        Ok(meta) => {
            let ft = meta.file_type();
            // Unix: the link itself reports is_dir/is_file false.
            // Windows: a dest file symlink can report is_file() == true;
            // exclude those so dest-symlink refuse does not treat them as RegularFile.
            // Windows directory junctions are reparse points that often report
            // is_dir() and may or may not report is_symlink() (mount-point tag
            // vs IO_REPARSE_TAG_SYMLINK). Treat them as Special so delete
            // unlinks the junction and does not refuse them as RealDirectory.
            if ft.is_dir() && !ft.is_symlink() && !is_windows_reparse_point(&meta) {
                PathEntryKind::RealDirectory
            } else if ft.is_file() && !ft.is_symlink() && !is_windows_reparse_point(&meta) {
                PathEntryKind::RegularFile
            } else {
                PathEntryKind::Special
            }
        }
    }
}

/// True when the path exists as a directory entry (including dangling symlinks).
///
/// Prefer this over `Path::exists()` for delete/unlink: `exists()` follows
/// links and reports false for broken symlinks that `remove_file` can still
/// unlink (#2087). When you also need kind, use [`classify_path_entry`] once.
pub fn path_entry_exists(path: &Path) -> bool {
    classify_path_entry(path).exists()
}

/// True when `path` is a real directory (not a symlink to a directory).
///
/// Symlinks are unlinkable even when their target is a directory (#2087).
pub fn is_real_directory(path: &Path) -> bool {
    classify_path_entry(path).is_real_directory()
}

/// Refuse **delete** targets that are real directories.
///
/// Allows regular files, symlinks (unlink the link only), FIFOs, sockets,
/// and device nodes. Hosts use this so `file_delete` does not dual-path
/// through `std::fs::remove_file` for special nodes (#2087).
/// Directory **rename** does not call this helper (`file_rename` may move a
/// real directory).
pub fn ensure_unlinkable_not_directory(
    path: &Path,
    display: &str,
) -> Result<(), crate::exit::InvalidInputError> {
    if classify_path_entry(path).is_real_directory() {
        return Err(crate::exit::InvalidInputError {
            msg: format!("target is not a file: {display}"),
        });
    }
    Ok(())
}

/// True when `meta` is a Windows reparse point (junction, symlink, mount).
#[cfg(windows)]
fn is_windows_reparse_point(meta: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

#[cfg(not(windows))]
fn is_windows_reparse_point(_meta: &std::fs::Metadata) -> bool {
    false
}

/// True when `path` names a Windows Alternate Data Stream (`file.txt:stream`).
///
/// Drive letters (`C:\…`) and `\\?\` prefixes are not streams. Extra `:` after
/// the first component is an ADS (or a device path like `\\.\NUL`).
/// IPv6 UNC hosts (`\\[::1]\C$\…`, `\\::1\C$\…`) contain `:` in the host;
/// those colons are not a stream (fixrealloop R131).
pub fn is_windows_ads_path(path: &Path) -> bool {
    #[cfg(windows)]
    {
        let raw = path.to_string_lossy();
        let s = raw
            .strip_prefix(r"\\?\")
            .or_else(|| raw.strip_prefix(r"//?/"))
            .or_else(|| raw.strip_prefix(r"\\.\"))
            .or_else(|| raw.strip_prefix("//./"))
            .unwrap_or(raw.as_ref());
        let rest = if let Some(after_host) = skip_windows_unc_host(s) {
            after_host
        } else if s.len() >= 2 && s.as_bytes()[1] == b':' && s.as_bytes()[0].is_ascii_alphabetic() {
            &s[2..]
        } else {
            s
        };
        rest.contains(':')
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        false
    }
}

/// Share+path after a UNC host (`\\host\…`, `//host/…`, or `UNC\host\…`).
///
/// IPv6 hosts may be bracketed (`[::1]`) or bare (`::1`). Returns `None`
/// when `s` is not a UNC spelling.
#[cfg(windows)]
fn skip_windows_unc_host(s: &str) -> Option<&str> {
    let s = s
        .strip_prefix(r"UNC\")
        .or_else(|| s.strip_prefix(r"unc\"))
        .or_else(|| s.strip_prefix(r"UNC/"))
        .or_else(|| s.strip_prefix(r"unc/"))
        .or_else(|| {
            if s.starts_with(r"\\") || s.starts_with("//") {
                Some(s.trim_start_matches(['\\', '/']))
            } else {
                None
            }
        })?;
    if let Some(rest) = s.strip_prefix('[') {
        let end = rest.find(']')?;
        let after = &rest[end + 1..];
        return Some(after.trim_start_matches(['\\', '/']));
    }
    let is_sep = |c: u8| c == b'\\' || c == b'/';
    let host_end = s.as_bytes().iter().position(|&c| is_sep(c))?;
    Some(&s[host_end + 1..])
}

/// Refuse Windows ADS / device-colon paths as `invalid_input`.
pub fn ensure_not_windows_ads_path(
    path: &Path,
    display: &str,
) -> Result<(), crate::exit::InvalidInputError> {
    if is_windows_ads_path(path) {
        return Err(crate::exit::InvalidInputError {
            msg: format!("refusing Windows alternate data stream path: {display}"),
        });
    }
    Ok(())
}

/// True for Windows drive-relative (`C:foo`) or root-relative (`\foo`) dests.
///
/// `C:foo` is the current directory on drive `C:`, not `--cwd`. `\foo`
/// is `C:\foo` (drive root). Both ignore `--cwd` and are not portable
/// file names. `C:\foo`, `C:/foo`, and UNC stay false.
pub(crate) fn windows_path_is_drive_or_root_relative(raw: &str) -> bool {
    let s = raw
        .strip_prefix(r"\\?\")
        .or_else(|| raw.strip_prefix(r"//?/"))
        .or_else(|| raw.strip_prefix(r"\\.\"))
        .or_else(|| raw.strip_prefix("//./"))
        .unwrap_or(raw);
    if s.starts_with(r"\\") || s.starts_with("//") {
        return false;
    }
    let head = s.get(..4).unwrap_or(s);
    if head.eq_ignore_ascii_case(r"unc\") || head.eq_ignore_ascii_case("unc/") {
        return false;
    }
    let b = s.as_bytes();
    if b.len() >= 2 && b[1] == b':' && b[0].is_ascii_alphabetic() {
        return b.len() == 2 || (b[2] != b'\\' && b[2] != b'/');
    }
    !b.is_empty() && (b[0] == b'\\' || b[0] == b'/')
}

/// True when `s` is a drive letter plus colon after stripping `\\?\` /
/// `\\.\` / `//?/` / `//./` (`C:`, `\\?\C:`). Used so `\\?\C:\` stays a
/// drive root instead of collapsing to `\\?\C:` (drive-relative).
fn windows_is_drive_letter_colon(s: &str) -> bool {
    let s = s
        .strip_prefix(r"\\?\")
        .or_else(|| s.strip_prefix(r"//?/"))
        .or_else(|| s.strip_prefix(r"\\.\"))
        .or_else(|| s.strip_prefix("//./"))
        .unwrap_or(s);
    let b = s.as_bytes();
    b.len() == 2 && b[1] == b':' && b[0].is_ascii_alphabetic()
}

/// Drop trailing `\`/`/` so dest identity matches Win32 (`keep.txt\\` is
/// `keep.txt`). Leave a drive root (`C:\`, `\\?\C:\`) and a lone `\`/`/`
/// alone.
pub fn windows_collapse_trailing_separators(raw: &str) -> &str {
    let mut t = raw;
    loop {
        let next = t.trim_end_matches(['\\', '/']);
        if next.len() == t.len() {
            return t;
        }
        if next.is_empty() {
            return t;
        }
        if windows_is_drive_letter_colon(next) {
            return t;
        }
        t = next;
    }
}

/// Collapse trailing `\`/`/` so dest identity matches Win32.
///
/// Shared by classify, dest-parent, persist, and CLI rewrite. No-op when
/// the spelling already matches [`windows_collapse_trailing_separators`].
pub(crate) fn windows_collapse_dest_path(path: &Path) -> PathBuf {
    let raw = path.to_string_lossy();
    let collapsed = windows_collapse_trailing_separators(raw.as_ref());
    if collapsed == raw.as_ref() {
        path.to_path_buf()
    } else {
        PathBuf::from(collapsed)
    }
}

/// True when a dest cannot be a Windows file name (`<>"|?*`, C0, `\\.\`,
/// a component that ends in space or `.`, a bare `NUL` component,
/// drive-relative `C:foo`, or root-relative `\foo`).
///
/// Win32 strips trailing spaces and dots, so `file.txt ` / `file.txt.`
/// persist as `file.txt` and `--force` overwrites the collapsed name.
/// Bare `NUL` is the null device and persist is `already_exists` then
/// `rollback`. `NUL.txt` is a real file. Reserved names like `CON` are
/// not listed: Win11 can create a real `CON` file. ADS / extra `:` is
/// [`is_windows_ads_path`]. Drive-relative / root-relative dests ignore
/// `--cwd` (fixrealloop R188).
pub fn is_windows_illegal_dest_path(path: &Path) -> bool {
    #[cfg(windows)]
    {
        let raw = path.to_string_lossy();
        if windows_path_is_drive_or_root_relative(raw.as_ref()) {
            return true;
        }
        let s = raw
            .strip_prefix(r"\\?\")
            .or_else(|| raw.strip_prefix(r"//?/"))
            .or_else(|| raw.strip_prefix(r"\\.\"))
            .or_else(|| raw.strip_prefix("//./"))
            .unwrap_or(raw.as_ref());
        // `\\.\C:\file` is a drive dest (same as C:\file). `\\.\NUL` /
        // `\\.\pipe\...` stay illegal after this strip (no X:\ form).
        if raw.contains(r"\\.\") || raw.contains("//./") {
            let drive_form = s.len() >= 3
                && s.as_bytes()[1] == b':'
                && (s.as_bytes()[2] == b'/' || s.as_bytes()[2] == b'\\');
            if !drive_form {
                return true;
            }
        }
        for comp in std::path::Path::new(s).components() {
            let std::path::Component::Normal(name) = comp else {
                continue;
            };
            let bytes = name.as_encoded_bytes();
            if bytes.last().is_some_and(|b| *b == b' ' || *b == b'.') {
                return true;
            }
            if bytes
                .iter()
                .any(|b| matches!(*b, 0x00..=0x1F | b'<' | b'>' | b'"' | b'|' | b'?' | b'*'))
            {
                return true;
            }
            // Bare NUL is the null device. Persist is "already exists" then
            // rollback. NUL.txt is a real file on Win11. CON/PRN/AUX/COM/LPT
            // also persist as real files here; do not list them.
            if bytes.eq_ignore_ascii_case(b"NUL") {
                return true;
            }
        }
        false
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        false
    }
}

/// Refuse dests Windows cannot persist, or dests that ignore `--cwd`,
/// before backup (`rollback` lie / process-cwd leak).
pub fn ensure_not_windows_illegal_dest(
    path: &Path,
    display: &str,
) -> Result<(), crate::exit::InvalidInputError> {
    if is_windows_illegal_dest_path(path) {
        let raw = path.to_string_lossy();
        let msg = if windows_path_is_drive_or_root_relative(raw.as_ref()) {
            format!(
                "refusing Windows dest that ignores --cwd (drive-relative or root-relative): {display}"
            )
        } else {
            format!("refusing Windows dest that is not a file name: {display}")
        };
        return Err(crate::exit::InvalidInputError { msg });
    }
    Ok(())
}

/// Unlink a directory entry without following it.
///
/// Regular files and Unix / Windows file symlinks use [`std::fs::remove_file`].
/// Windows directory junctions report `is_dir()` on the entry. Rust 1.98
/// `remove_dir` follows the junction and hits ACCESS_DENIED on the non-empty
/// target; `remove_file` often returns ERROR_DIRECTORY. Directory reparse
/// points are unlinked via .NET `Directory.Delete` (maps to
/// `RemoveDirectoryW` on the reparse point). Never `remove_dir_all`.
pub fn unlink_path_entry(path: &Path) -> std::io::Result<()> {
    let opened = crate::containment::path_for_io_entry(path)?;
    let path = opened.as_path();
    let meta = std::fs::symlink_metadata(path)?;
    #[cfg(windows)]
    if is_windows_reparse_point(&meta) && is_windows_directory_entry(&meta) {
        // Junctions often report !is_dir() on FileType. File symlinks are
        // reparse without DIRECTORY and must stay on remove_file.
        return unlink_windows_reparse_dir(path);
    }
    if meta.file_type().is_dir() {
        std::fs::remove_dir(path)
    } else {
        std::fs::remove_file(path)
    }
}

#[cfg(windows)]
fn is_windows_directory_entry(meta: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x10;
    meta.file_attributes() & FILE_ATTRIBUTE_DIRECTORY != 0
}

/// Unlink a directory junction / dir symlink without following the target.
///
/// Path is passed in an env var. .NET `Directory.Delete(..., false)` unlinks
/// the reparse point only. `Remove-Item` treats a junction as a container
/// with children and prompts (or `-Recurse` would walk the target).
/// `cmd /C rmdir` would interpret `&` / `|` after unquoted expansion.
#[cfg(windows)]
fn unlink_windows_reparse_dir(path: &Path) -> std::io::Result<()> {
    let output = std::process::Command::new("powershell")
        .env("PATCHLOOM_UNLINK", path)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "$ErrorActionPreference='Stop'; [System.IO.Directory]::Delete($env:PATCHLOOM_UNLINK, $false)",
        ])
        .output()?;
    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        Err(std::io::Error::other(format!(
            "failed to unlink directory reparse point {}: {stderr}",
            path.display()
        )))
    }
}

/// True when the path is a regular file suitable for byte backup via `fs::copy`.
///
/// Symlinks, FIFOs, sockets, and devices return false so callers write an empty
/// backup marker instead of blocking on FIFO open or copying through a link (#2087).
pub fn is_regular_file_for_backup(path: &Path) -> bool {
    classify_path_entry(path).is_regular_file()
}

/// True when `src` and `dst` are a same-directory case-only name change.
///
/// Dest missing: still case-only (`readme.md` -> `README.md` on Linux).
/// Dest present: only when both paths are the same inode (case-insensitive
/// volume). Two distinct files `Keep.txt` / `keep.txt` stay false (#2473).
pub fn is_case_only_rename(src: &Path, dst: &Path) -> bool {
    if src == dst
        || src.parent() != dst.parent()
        || src.file_name().map(|n| n.to_ascii_lowercase())
            != dst.file_name().map(|n| n.to_ascii_lowercase())
    {
        return false;
    }
    match (
        crate::containment::safe_canonicalize(src),
        crate::containment::safe_canonicalize(dst),
    ) {
        (Ok(ref s), Ok(ref d)) => s == d,
        (Ok(_), Err(_)) => !path_entry_exists(dst),
        _ => false,
    }
}

/// True when `dst` is `src` or a path under `src` (directory-into-self).
pub fn dest_is_inside_src(src: &Path, dst: &Path) -> bool {
    dst == src || dst.starts_with(src)
}

/// Rename a path, falling back to copy+delete across devices.
///
/// Shared by CLI direct-rename and tx commit (#2091 dedup). Force overwrite
/// must not delete a pre-existing dest on partial failure (backup holds bytes).
/// Uses [`path_entry_exists`] so dangling dest entries count as present.
/// Dest symlink / non-regular entries are refused before rename or EXDEV
/// copy so `std::fs::copy` cannot follow the dest and overwrite the target.
pub fn rename_or_copy(src: &Path, dst: &Path) -> anyhow::Result<()> {
    use anyhow::Context;

    refuse_non_regular_destination(dst, &dst.to_string_lossy())?;

    match std::fs::rename(src, dst) {
        Ok(()) => Ok(()),
        Err(e) if is_cross_device_rename_error(&e) => {
            // Cross-device copy opens the source; FIFO/socket would block forever.
            if !is_regular_file_for_backup(src) {
                anyhow::bail!(
                    "cannot cross-device rename special node {}: copy would open a non-regular file",
                    src.display()
                );
            }
            let dest_existed = path_entry_exists(dst);
            std::fs::copy(src, dst).with_context(|| {
                format!("cross-device copy {} -> {}", src.display(), dst.display())
            })?;
            if let Err(remove_err) = std::fs::remove_file(src) {
                if !dest_existed {
                    let _ = std::fs::remove_file(dst);
                }
                return Err(remove_err).with_context(|| {
                    format!(
                        "removing source after cross-device copy: {} -> {}",
                        src.display(),
                        dst.display()
                    )
                });
            }
            Ok(())
        }
        Err(e) => Err(e.into()),
    }
}

fn is_cross_device_rename_error(e: &std::io::Error) -> bool {
    #[cfg(unix)]
    {
        e.raw_os_error() == Some(libc::EXDEV)
    }
    #[cfg(windows)]
    {
        // ERROR_NOT_SAME_DEVICE
        e.raw_os_error() == Some(17)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = e;
        false
    }
}

/// Message when create finds an existing entry and `force` is not set.
///
/// A symlink is not overwritten. The hint must not tell the caller to pass
/// `force`, because that path refuses the link.
pub fn already_exists_overwrite_message(display: &str, path: &Path, cli_flag: bool) -> String {
    let symlink = std::fs::symlink_metadata(path)
        .map(|meta| meta.file_type().is_symlink())
        .unwrap_or(false);
    if symlink {
        format!("file already exists: {display} (symlink destination is not overwritten)")
    } else if cli_flag {
        format!("file already exists: {display} (use --force to overwrite)")
    } else {
        format!("file already exists: {display} (use force to overwrite)")
    }
}

/// Refuse a destination that is a symlink (do not follow).
///
/// Force-create must not write through a live link and overwrite the
/// target. Missing dest and regular files are allowed. Directory dests
/// are refused by a separate check.
pub fn refuse_symlink_destination(
    path: &Path,
    display: &str,
) -> Result<(), crate::exit::InvalidInputError> {
    let collapsed = windows_collapse_dest_path(path);
    let path = collapsed.as_path();
    match std::fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => Err(crate::exit::InvalidInputError {
            msg: format!("refusing to write through symlink destination: {display}"),
        }),
        _ => Ok(()),
    }
}

/// Refuse a destination that is a symlink or other non-regular entry.
///
/// Same-device `fs::rename` replaces the dest inode (does not follow).
/// Cross-device `std::fs::copy` follows a dest symlink and would
/// overwrite the target. Rename refuses dest symlink (and FIFO /
/// socket / device) on every device so policy matches force-create.
/// True when `src` is a symlink whose target is `dst`.
///
/// `./file` and `file` are the same regular entry and are not this.
/// Renaming the link onto that target would replace the file with the link.
pub fn symlink_points_at_dest(src: &Path, dst: &Path) -> bool {
    if src == dst {
        return false;
    }
    let Ok(meta) = std::fs::symlink_metadata(src) else {
        return false;
    };
    if !meta.file_type().is_symlink() {
        return false;
    }
    match (
        crate::containment::safe_canonicalize(src),
        crate::containment::safe_canonicalize(dst),
    ) {
        (Ok(left), Ok(right)) => left == right,
        _ => false,
    }
}

pub fn refuse_non_regular_destination(
    path: &Path,
    display: &str,
) -> Result<(), crate::exit::InvalidInputError> {
    match classify_path_entry(path) {
        PathEntryKind::Special => Err(crate::exit::InvalidInputError {
            msg: format!("refusing to write through symlink destination: {display}"),
        }),
        _ => Ok(()),
    }
}

/// Walk ancestors of `path` and ensure every existing component can host a dest.
///
/// Missing parents are fine (`create_dir_all` creates them on apply). An
/// ancestor that exists as a file (or other non-dir) makes
/// `create_dir_all` / tempfile placement fail at commit with a bare IO
/// error and can leave a spurious backup entry for a path that was never
/// written. Call this before staging `file.create` / rename destinations.
///
/// A symlink whose target is a directory is allowed (macOS `/tmp` points at
/// `/private/tmp`). Dangling links, FIFO/socket/device, and symlink-to-file
/// are refused.
pub fn ensure_parent_components_are_directories(
    path: &Path,
) -> Result<(), crate::exit::InvalidInputError> {
    // Win32 `keep.txt\\` is `keep.txt`. Raw `Path::parent()` would treat
    // the existing file as the dest parent (`invalid_input`) instead of
    // `already_exists`. Collapse dest identity first.
    let collapsed = windows_collapse_dest_path(path);
    let path = collapsed.as_path();
    let mut current = path.parent();
    while let Some(p) = current {
        if p.as_os_str().is_empty() {
            break;
        }
        match classify_path_entry(p) {
            PathEntryKind::RealDirectory => {
                // An existing directory implies higher ancestors are also dirs.
                break;
            }
            PathEntryKind::Missing => {
                current = p.parent();
            }
            PathEntryKind::Special if p.is_dir() => {
                // Followed a symlink (or other special) to a real directory.
                break;
            }
            _ => {
                return Err(crate::exit::InvalidInputError {
                    msg: format!("parent path is not a directory: {}", p.display()),
                });
            }
        }
    }
    Ok(())
}

/// True when a content write may follow `path`.
///
/// A regular file, or a symlink whose target is a regular file (`Path::is_file`
/// follows). Dangling links, directories, FIFOs, sockets, devices, and
/// symlink-to-directory are false so callers do not open them.
pub(crate) fn is_followed_content_file(path: &Path) -> bool {
    match classify_path_entry(path) {
        PathEntryKind::RegularFile => true,
        PathEntryKind::Special => path.is_file(),
        PathEntryKind::Missing | PathEntryKind::RealDirectory => false,
    }
}

/// Reject on-disk binary targets for text-oriented file ops (append/prepend).
///
/// NUL bytes are valid UTF-8, so `read_to_string` succeeds and used to rewrite
/// binaries as text. Matches replace/search skip policy (`is_binary` on the
/// first 8 KiB), including a symlink to a file. `display` is the path shown
/// in the error (CLI arg or op path). Returns [`crate::exit::BinaryError`]
/// (`error_kind: binary`) so hosts can distinguish content SoftSkip from
/// argument `invalid_input` (#1963).
pub fn ensure_not_binary_file(path: &Path, display: &str) -> Result<(), crate::exit::BinaryError> {
    // Follow file symlinks the same way as `files::is_binary_file` (metadata
    // follows, `is_file`, then an 8 KiB NUL probe). Do not open FIFOs, sockets,
    // or devices. Missing paths and open errors stay Ok.
    if path.exists() && crate::files::is_binary_file(path) {
        return Err(crate::exit::BinaryError {
            msg: format!("target is a binary file: {display}"),
        });
    }
    Ok(())
}

/// Probe `reader` the same way as [`ensure_not_binary_file`].
///
/// Isolated so tests can wrap the source in [`crate::files::ShortRead`].
/// Production uses [`crate::files::is_binary_file`], which cannot inject a
/// short read.
#[cfg(test)]
fn ensure_not_binary_reader<R: std::io::Read>(
    reader: &mut R,
    display: &str,
) -> Result<(), crate::exit::BinaryError> {
    let mut buf = Vec::with_capacity(crate::files::BINARY_PROBE_LEN);
    if crate::files::read_binary_probe_into(reader, &mut buf).is_err() {
        return Ok(());
    }
    if crate::files::is_binary(&buf) {
        return Err(crate::exit::BinaryError {
            msg: format!("target is a binary file: {display}"),
        });
    }
    Ok(())
}

/// When the user names exactly one existing file that is not valid text
/// (binary NUL, invalid UTF-8) **or cannot be read** (permission/IO), return
/// a typed error (`BinaryError` / `InvalidEncodingError` / `InvalidInputError`).
///
/// Soft walks use [`crate::files::try_read_text_file`]; explicit multi-path
/// lists use [`explicit_multi_path_non_text_refused`]. Sole explicit non-text
/// / unreadable must not report pattern `no_matches` or vacuous tidy "clean"
/// (#1894; fixrealloop sole unreadable). Content SoftSkip peels to
/// `binary` / `invalid_encoding` (#1963), not coarse `invalid_input`.
///
/// Prefer [`sole_explicit_non_text_for_scan`] when `--files-from` may supply
/// the sole path (positional `paths` is empty).
pub fn sole_explicit_non_text(paths: &[String], cwd: &Path) -> Option<anyhow::Error> {
    if paths.len() != 1 {
        return None;
    }
    let display = paths[0].as_str();
    if display.is_empty() {
        return None;
    }
    let path = {
        let p = Path::new(display);
        if p.is_absolute() {
            p.to_path_buf()
        } else {
            cwd.join(p)
        }
    };
    // Presence without following, then follow only for loadable targets.
    // Symlink-to-file must still load (replace/search follow); symlink-to-dir
    // returns None so directory walks proceed. Dangling (and other specials
    // that are neither file nor dir after follow) used to fall through
    // Path::is_file()==false into soft not_found (#2087 dual-path).
    match classify_path_entry(&path) {
        PathEntryKind::Missing | PathEntryKind::RealDirectory => {
            // Missing: later not_found. Directory: walk / multi-file scan.
            return None;
        }
        PathEntryKind::RegularFile => {}
        PathEntryKind::Special => {
            if path.is_file() {
                // Symlink to a regular file (or rare special that follows as file).
            } else if path.is_dir() {
                // Symlink to a directory: allow multi-file scan.
                return None;
            } else {
                // Dangling symlink, socket, etc.: present but not text.
                return Some(
                    crate::exit::InvalidInputError {
                        msg: format!("target is not a file: {display}"),
                    }
                    .into(),
                );
            }
        }
    }
    // Strict sole-path: binary / invalid UTF-8 → typed kinds; unreadable IO
    // on an existing file must also hard-fail (not soft no_matches / clean).
    match crate::files::load_text_strict(&path, display) {
        Ok(_) => None,
        Err(e) => {
            if crate::exit::is_load_text_strict_fail(&e) {
                Some(e)
            } else {
                // load_text_strict already prefixes "failed to read {display}";
                // do not double-wrap (fixrealloop: "failed to read x: failed to read x").
                Some(
                    crate::exit::InvalidInputError {
                        msg: crate::exit::agent_error_message(&e),
                    }
                    .into(),
                )
            }
        }
    }
}

/// Sole non-text for a scan that may use `--files-from`.
///
/// When `files_from` is set, resolve the list and apply the sole-path rule to
/// that list (positional `paths` is often empty). File-backed lists are
/// re-read; stdin lists should be resolved once by the caller and passed via
/// [`sole_explicit_non_text`] on the resolved slice.
pub fn sole_explicit_non_text_for_scan(
    paths: &[String],
    files_from: Option<&[String]>,
    cwd: &Path,
) -> Option<anyhow::Error> {
    match files_from {
        Some(list) => sole_explicit_non_text(list, cwd),
        None => sole_explicit_non_text(paths, cwd),
    }
}

/// When a multi-path / directory walk produced zero useful results, sample
/// unreadable paths so callers do **not** report pattern `no_matches` or
/// vacuous tidy "clean" (SoftTextSkip: unreadable may have masked the scan).
///
/// Content SoftSkip (binary / invalid UTF-8) alone does not trigger this.
pub fn empty_scan_masked_by_unreadable(
    file_paths: &[PathBuf],
    cwd: &Path,
) -> Option<crate::exit::InvalidInputError> {
    const SAMPLE_LIMIT: usize = 8;
    let mut sample = Vec::new();
    let mut count = 0usize;
    for path in file_paths {
        if !path.is_file() {
            continue;
        }
        if matches!(
            crate::files::try_read_text_file(path),
            Err(crate::files::SoftTextSkip::Unreadable)
        ) {
            count += 1;
            if sample.len() < SAMPLE_LIMIT {
                #[cfg(any(feature = "cli", feature = "files"))]
                let display = crate::files::relative_display(path, cwd)
                    .to_string_lossy()
                    .into_owned();
                #[cfg(not(any(feature = "cli", feature = "files")))]
                let display = path
                    .strip_prefix(cwd)
                    .unwrap_or(path)
                    .to_string_lossy()
                    .into_owned();
                sample.push(display);
            }
        }
    }
    if count == 0 {
        return None;
    }
    let sample_s = sample.join(", ");
    Some(crate::exit::InvalidInputError {
        msg: format!(
            "could not read {count} path(s) while scanning (e.g. {sample_s}); \
             not reporting as no matches / clean"
        ),
    })
}

/// Path soft-refused for non-pattern reasons (parity with replace/search `refused[]`).
#[derive(Debug, Clone, serde::Serialize, PartialEq, Eq)]
pub struct PathRefused {
    pub path: String,
    /// `binary`, `invalid_utf8`, or `unreadable`.
    pub reason: &'static str,
}

/// Explicit multi-file lists only: non-text / unreadable co-paths that walks
/// soft-skip.
///
/// Sole non-text is hard `invalid_input` via [`sole_explicit_non_text`].
/// Directory walks (any path is a directory) omit mass `refused[]` (noise).
/// Reasons: `binary`, `invalid_utf8`, `unreadable`, `not_regular_file`.
pub fn explicit_multi_path_non_text_refused(
    paths: &[String],
    cwd: &Path,
) -> Option<Vec<PathRefused>> {
    if paths.len() < 2 {
        return None;
    }
    if paths.iter().any(|p| {
        let path = {
            let raw = Path::new(p);
            if raw.is_absolute() {
                raw.to_path_buf()
            } else {
                cwd.join(raw)
            }
        };
        path.is_dir()
    }) {
        return None;
    }
    let mut refused = Vec::new();
    for p in paths {
        let path = {
            let raw = Path::new(p);
            if raw.is_absolute() {
                raw.to_path_buf()
            } else {
                cwd.join(raw)
            }
        };
        // Missing paths are callers' `skipped[]`, not refused. Do **not** use
        // `is_file()` here: FIFOs/sockets return false and would silently drop
        // specials from refused[] while replace (which soft-loads every path)
        // reports `not_regular_file` (MPI 2026-08-03 sibling of #2122).
        if !path_entry_exists(&path) {
            continue;
        }
        match crate::files::try_read_text_file(&path) {
            Ok(_) => {}
            Err(skip) => refused.push(PathRefused {
                path: p.clone(),
                reason: skip.as_reason(),
            }),
        }
    }
    if refused.is_empty() {
        None
    } else {
        refused.sort_by(|a, b| a.path.cmp(&b.path));
        Some(refused)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn append_adds_newline_separator() {
        assert_eq!(append_content("existing", "new"), "existing\nnew");
    }

    #[test]
    fn append_no_double_newline() {
        assert_eq!(append_content("existing\n", "new"), "existing\nnew");
    }

    #[test]
    fn append_empty_existing() {
        assert_eq!(append_content("", "new"), "new");
    }

    #[test]
    fn prepend_adds_newline_separator() {
        assert_eq!(prepend_content("existing", "new"), "new\nexisting");
    }

    #[test]
    fn prepend_no_double_newline() {
        assert_eq!(prepend_content("existing", "new\n"), "new\nexisting");
    }

    #[test]
    fn prepend_empty_existing() {
        assert_eq!(prepend_content("", "new"), "new");
    }

    #[test]
    fn prepend_empty_prepend() {
        assert_eq!(prepend_content("existing", ""), "existing");
    }

    #[test]
    fn append_empty_append() {
        assert_eq!(append_content("existing", ""), "existing");
    }

    #[test]
    fn whitespace_only_payload_is_invalid_input() {
        for payload in ["   ", "\t", " "] {
            let err = reject_whitespace_only_payload(payload, "append").expect_err(payload);
            assert!(
                crate::exit::is_invalid_input(&err),
                "payload {payload:?}: {err}"
            );
            assert!(
                err.to_string().contains("without a line break"),
                "payload {payload:?}: {err}"
            );
        }
        reject_whitespace_only_payload("", "append").expect("empty is identity");
        reject_whitespace_only_payload("\n", "append").expect("newline is a blank line");
        reject_whitespace_only_payload("\r\n", "append").expect("crlf is a blank line");
        reject_whitespace_only_payload("\n\t", "append").expect("newline plus indent is a file");
        reject_whitespace_only_payload("\t\n", "append").expect("indent plus newline is a file");
        reject_whitespace_only_payload("ok", "append").expect("real content");
    }

    #[test]
    fn append_empty_both() {
        assert_eq!(append_content("", ""), "");
    }

    #[test]
    fn prepend_empty_both() {
        assert_eq!(prepend_content("", ""), "");
    }

    #[test]
    fn prepend_keeps_utf8_bom_at_start() {
        let existing = "\u{feff}body\n";
        let out = prepend_content(existing, "HEAD\n");
        assert_eq!(out, "\u{feff}HEAD\nbody\n");
    }

    #[test]
    fn append_bom_only_does_not_insert_blank_line() {
        // #2512: BOM-only is empty text after peel, not "needs a separator".
        assert_eq!(append_content("\u{feff}", "hello"), "\u{feff}hello");
        assert_eq!(append_content("\u{feff}body", "more"), "\u{feff}body\nmore");
    }

    #[test]
    fn split_utf8_bom_peels_leading_mark() {
        assert_eq!(split_utf8_bom("\u{feff}end"), ("\u{feff}", "end"));
        assert_eq!(split_utf8_bom("end"), ("", "end"));
    }

    #[test]
    fn text_lines_splits_cr_crlf_and_lf() {
        assert_eq!(
            text_lines("end\rnext\r").collect::<Vec<_>>(),
            ["end", "next"]
        );
        assert_eq!(
            text_lines("end\r\nnext\r\n").collect::<Vec<_>>(),
            ["end", "next"]
        );
        assert_eq!(
            text_lines("end\nnext\n").collect::<Vec<_>>(),
            ["end", "next"]
        );
        assert_eq!(
            text_lines("# Head\rbody\r").collect::<Vec<_>>(),
            ["# Head", "body"]
        );
    }

    #[test]
    fn text_lines_matches_str_lines_on_lf() {
        for s in ["", "a", "a\n", "a\n\n", "a\nb", "a\nb\n"] {
            assert_eq!(
                text_lines(s).collect::<Vec<_>>(),
                s.lines().collect::<Vec<_>>(),
                "{s:?}"
            );
        }
    }

    #[test]
    fn text_line_index_and_column_cr_only() {
        let s = "end\rnext\r";
        assert_eq!(text_line_index(s, 0), 0);
        assert_eq!(text_line_index(s, 4), 1);
        assert_eq!(text_line_column(s, 0), (1, 1));
        assert_eq!(text_line_column(s, 4), (2, 1));
        assert_eq!(text_line_column("end\r\nnext", 5), (2, 1));
        assert_eq!(text_line_column("end\nnext", 4), (2, 1));
    }

    #[test]
    fn line_index_crlf_break_counts_when_offset_passes_cr() {
        assert_eq!(text_line_index("end\r\nnext", 4), 1);
        assert_eq!(text_line_index("a\n", 2), 1);
        assert_eq!(text_line_index("a\r\n", 2), 1);
        assert_eq!(text_line_index("a\r\n", 3), 1);
        let s = "end\r\nnext\r";
        let index = LineIndex::new(s);
        for offset in 0..=s.len() {
            assert_eq!(index.line_index(offset), text_line_index(s, offset));
        }
        for sample in [s, "end\nnext\n", "end\rnext\r", "a\r\nb\nc\r"] {
            let index = LineIndex::new(sample);
            for offset in 0..=sample.len() {
                assert_eq!(
                    index.line_and_column(sample, offset),
                    text_line_column(sample, offset),
                    "{sample:?} @{offset}"
                );
            }
        }
    }

    #[test]
    fn text_lines_with_endings_keeps_cr() {
        let parts: Vec<_> = text_lines_with_endings("end\rnext\r").collect();
        assert_eq!(parts, vec![("end", "\r"), ("next", "\r")]);
        let crlf: Vec<_> = text_lines_with_endings("end\r\nnext\r\n").collect();
        assert_eq!(crlf, vec![("end", "\r\n"), ("next", "\r\n")]);
    }

    #[test]
    fn prepend_symmetry_with_append() {
        // Both ensure a newline separator when content lacks trailing newline
        let a = append_content("base", "added");
        assert!(a.contains('\n'));
        let p = prepend_content("base", "added");
        assert!(p.contains('\n'));
    }

    #[test]
    fn real_directory_detected_not_file() {
        let dir = TempDir::new().unwrap();
        assert!(is_real_directory(dir.path()));
        assert_eq!(
            classify_path_entry(dir.path()),
            PathEntryKind::RealDirectory
        );
        let f = dir.path().join("f.txt");
        fs::write(&f, "x").unwrap();
        assert!(!is_real_directory(&f));
        assert!(is_regular_file_for_backup(&f));
        assert_eq!(classify_path_entry(&f), PathEntryKind::RegularFile);
        assert_eq!(
            classify_path_entry(&dir.path().join("missing")),
            PathEntryKind::Missing
        );
    }

    #[cfg(unix)]
    #[test]
    fn symlink_is_unlinkable_not_real_directory() {
        let dir = TempDir::new().unwrap();
        let target = dir.path().join("t");
        let link = dir.path().join("l");
        fs::write(&target, "x").unwrap();
        std::os::unix::fs::symlink(&target, &link).unwrap();
        assert!(!is_real_directory(&link));
        assert!(!is_regular_file_for_backup(&link));
        assert_eq!(classify_path_entry(&link), PathEntryKind::Special);
        ensure_unlinkable_not_directory(&link, "l").unwrap();
    }

    #[test]
    fn dest_is_inside_src_same_and_child_not_sibling() {
        let src = Path::new("/tmp/folder");
        assert!(dest_is_inside_src(src, src));
        assert!(dest_is_inside_src(src, Path::new("/tmp/folder/child")));
        assert!(!dest_is_inside_src(src, Path::new("/tmp/folder-new")));
        assert!(!dest_is_inside_src(src, Path::new("/tmp/other")));
    }

    #[test]
    fn rename_or_copy_moves_regular_file() {
        let dir = TempDir::new().unwrap();
        let src = dir.path().join("a.txt");
        let dst = dir.path().join("b.txt");
        fs::write(&src, "payload\n").unwrap();
        rename_or_copy(&src, &dst).unwrap();
        assert!(!src.exists());
        assert_eq!(fs::read_to_string(&dst).unwrap(), "payload\n");
    }

    /// Dest symlink must refuse before rename or EXDEV copy so the
    /// outside target is not overwritten.
    #[cfg(unix)]
    #[test]
    fn rename_or_copy_refuses_dest_symlink() {
        let dir = TempDir::new().unwrap();
        let src = dir.path().join("src.txt");
        let dest = dir.path().join("dest.txt");
        let outside = TempDir::new().unwrap();
        let outside_file = outside.path().join("secret");
        fs::write(&src, "payload\n").unwrap();
        fs::write(&outside_file, "do not overwrite").unwrap();
        std::os::unix::fs::symlink(&outside_file, &dest).unwrap();

        let err = rename_or_copy(&src, &dest).unwrap_err();
        assert!(
            crate::exit::is_invalid_input(&err),
            "dest symlink must be invalid_input, got: {err:#}"
        );
        assert_eq!(
            fs::read_to_string(&outside_file).unwrap(),
            "do not overwrite"
        );
        assert!(src.exists(), "source must remain after dest-symlink refuse");
        assert!(
            dest.symlink_metadata().unwrap().file_type().is_symlink(),
            "dest must remain a symlink"
        );
    }

    /// Windows dest file symlinks can report `FileType::is_file()`; they
    /// must still classify as Special so rename refuse does not follow.
    #[cfg(windows)]
    #[test]
    fn dest_file_symlink_is_special_and_rename_refuses() {
        let dir = TempDir::new().unwrap();
        let src = dir.path().join("src.txt");
        let dest = dir.path().join("dest.txt");
        let outside = TempDir::new().unwrap();
        let outside_file = outside.path().join("secret");
        fs::write(&src, "payload\n").unwrap();
        fs::write(&outside_file, "do not overwrite").unwrap();
        if let Err(e) = std::os::windows::fs::symlink_file(&outside_file, &dest) {
            // File symlinks need Developer Mode or admin.
            eprintln!("skip dest file symlink test: {e}");
            return;
        }

        assert_eq!(
            classify_path_entry(&dest),
            PathEntryKind::Special,
            "Windows dest file symlink must not classify as RegularFile"
        );
        assert!(!is_regular_file_for_backup(&dest));
        let err = refuse_non_regular_destination(&dest, "dest.txt").unwrap_err();
        assert!(
            err.msg.contains("symlink destination"),
            "unexpected refuse message: {}",
            err.msg
        );

        let err = rename_or_copy(&src, &dest).unwrap_err();
        assert!(
            crate::exit::is_invalid_input(&err),
            "dest file symlink must be invalid_input, got: {err:#}"
        );
        assert_eq!(
            fs::read_to_string(&outside_file).unwrap(),
            "do not overwrite"
        );
        assert!(src.exists(), "source must remain after dest-symlink refuse");
        assert!(
            dest.symlink_metadata().unwrap().file_type().is_symlink(),
            "dest must remain a symlink"
        );
    }

    #[cfg(windows)]
    fn try_create_junction(target: &std::path::Path, link: &std::path::Path) -> bool {
        let status = std::process::Command::new("cmd")
            .args([
                "/C",
                "mklink",
                "/J",
                &link.to_string_lossy(),
                &target.to_string_lossy(),
            ])
            .status();
        matches!(status, Ok(s) if s.success()) && link.exists()
    }

    #[cfg(windows)]
    fn try_create_junction_literal(target: &std::path::Path, link: &std::path::Path) -> bool {
        let status = std::process::Command::new("powershell")
            .env("PATCHLOOM_LINK", link)
            .env("PATCHLOOM_TARGET", target)
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "$ErrorActionPreference='Stop'; New-Item -ItemType Junction -Path $env:PATCHLOOM_LINK -Value $env:PATCHLOOM_TARGET",
            ])
            .status();
        matches!(status, Ok(s) if s.success()) && link.exists()
    }

    /// Directory junctions must classify as Special (unlinkable), not RealDirectory.
    #[cfg(windows)]
    #[test]
    fn directory_junction_is_special_not_real_directory() {
        let dir = TempDir::new().unwrap();
        let target = dir.path().join("real");
        fs::create_dir(&target).unwrap();
        fs::write(target.join("keep.txt"), "keep\n").unwrap();
        let link = dir.path().join("alias");
        if !try_create_junction(&target, &link) {
            eprintln!("skip junction classify: mklink /J failed");
            return;
        }
        assert_eq!(
            classify_path_entry(&link),
            PathEntryKind::Special,
            "junction must not classify as RealDirectory"
        );
        assert!(!is_real_directory(&link));
        assert!(!is_regular_file_for_backup(&link));
        ensure_unlinkable_not_directory(&link, "alias").unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn windows_ads_path_detects_stream_not_drive() {
        assert!(is_windows_ads_path(std::path::Path::new(
            "notes.txt:secret"
        )));
        assert!(is_windows_ads_path(std::path::Path::new(
            r"src\lib.rs:stream"
        )));
        assert!(!is_windows_ads_path(std::path::Path::new(
            r"C:\Users\name\file.txt"
        )));
        assert!(
            !is_windows_ads_path(std::path::Path::new(r"\\.\C:\Users\name\file.txt")),
            r"\\.\C:\file is a drive dest, not ADS host '.'"
        );
        assert!(!is_windows_ads_path(std::path::Path::new("notes.txt")));
        assert!(ensure_not_windows_ads_path(std::path::Path::new("a.txt:s"), "a.txt:s").is_err());
        assert!(
            !is_windows_ads_path(std::path::Path::new(r"\\[::1]\C$\Users\name\file.txt")),
            "IPv6 loopback UNC host colons are not ADS"
        );
        assert!(
            !is_windows_ads_path(std::path::Path::new(r"\\::1\C$\Users\name\file.txt")),
            "bare IPv6 loopback UNC host colons are not ADS"
        );
        assert!(
            !is_windows_ads_path(std::path::Path::new(
                r"\\?\UNC\[::1]\C$\Users\name\file.txt"
            )),
            "verbatim IPv6 UNC is not ADS"
        );
        assert!(
            is_windows_ads_path(std::path::Path::new(
                r"\\[::1]\C$\Users\name\file.txt:secret"
            )),
            "stream after an IPv6 UNC dest is still ADS"
        );
        assert!(
            is_windows_ads_path(std::path::Path::new(
                r"\\localhost\C$\Users\name\file.txt:s"
            )),
            "stream after a named UNC dest is still ADS"
        );
    }

    #[cfg(windows)]
    #[test]
    fn windows_illegal_dest_detects_angle_and_device() {
        assert!(is_windows_illegal_dest_path(std::path::Path::new(
            "bad<name.txt"
        )));
        assert!(is_windows_illegal_dest_path(std::path::Path::new(
            r"dir\foo|bar.txt"
        )));
        assert!(is_windows_illegal_dest_path(std::path::Path::new(
            r"\\.\NUL"
        )));
        assert!(is_windows_illegal_dest_path(std::path::Path::new(
            "//./NUL"
        )));
        assert!(!is_windows_illegal_dest_path(std::path::Path::new(
            r"C:\Users\name\file.txt"
        )));
        assert!(!is_windows_illegal_dest_path(std::path::Path::new(
            "notes.txt"
        )));
        assert!(
            is_windows_illegal_dest_path(std::path::Path::new("file.txt ")),
            "Win32 strips a trailing space so dest collapses to file.txt"
        );
        assert!(
            is_windows_illegal_dest_path(std::path::Path::new("file.txt.")),
            "Win32 strips a trailing dot so dest collapses to file.txt"
        );
        assert!(
            is_windows_illegal_dest_path(std::path::Path::new(r"dir\file.txt...")),
            "repeated trailing dots also collapse"
        );
        assert!(
            !is_windows_illegal_dest_path(std::path::Path::new(".gitignore")),
            "leading dot is a real name"
        );
        assert!(
            !is_windows_illegal_dest_path(std::path::Path::new("my file.txt")),
            "interior space is a real name"
        );
        assert!(
            !is_windows_illegal_dest_path(std::path::Path::new(r"\\?\C:\Users\name\file.txt")),
            "extended prefix is not illegal"
        );
        assert!(
            !is_windows_illegal_dest_path(std::path::Path::new(r"\\.\C:\Users\name\file.txt")),
            r"\\.\C:\file is a drive dest, not NUL/pipe"
        );
        assert!(
            is_windows_illegal_dest_path(std::path::Path::new(r"\\.\pipe\pl-test")),
            r"\\.\pipe stays illegal"
        );
        assert!(
            is_windows_illegal_dest_path(std::path::Path::new(r"\\.\CON")),
            r"\\.\CON is the console device, not a file"
        );
        assert!(
            is_windows_illegal_dest_path(std::path::Path::new("NUL")),
            "bare NUL is the null device"
        );
        assert!(
            is_windows_illegal_dest_path(std::path::Path::new("nul")),
            "NUL match is case-insensitive"
        );
        assert!(
            is_windows_illegal_dest_path(std::path::Path::new(r"nested\NUL")),
            "NUL as a path component is still the device"
        );
        assert!(
            !is_windows_illegal_dest_path(std::path::Path::new("NUL.txt")),
            "NUL.txt is a real file on Win11"
        );
        assert!(
            !is_windows_illegal_dest_path(std::path::Path::new("CON")),
            "Win11 can persist a real CON file"
        );
        assert!(ensure_not_windows_illegal_dest(std::path::Path::new("a<b"), "a<b").is_err());
        assert!(ensure_not_windows_illegal_dest(std::path::Path::new("NUL"), "NUL").is_err());
        assert!(
            is_windows_illegal_dest_path(std::path::Path::new("C:foo.txt")),
            "drive-relative dest ignores --cwd"
        );
        assert!(
            is_windows_illegal_dest_path(std::path::Path::new(r"\foo.txt")),
            "root-relative dest writes the drive root"
        );
        assert!(
            !is_windows_illegal_dest_path(std::path::Path::new(r"C:\Users\name\file.txt")),
            "drive+root remains a normal dest"
        );
        let err = ensure_not_windows_illegal_dest(std::path::Path::new("C:foo.txt"), "C:foo.txt")
            .expect_err("drive-relative");
        assert!(
            err.msg.contains("ignores --cwd"),
            "drive-relative message: {}",
            err.msg
        );
    }

    #[test]
    fn windows_path_drive_or_root_relative_table() {
        assert!(windows_path_is_drive_or_root_relative("C:foo.txt"));
        assert!(windows_path_is_drive_or_root_relative("C:"));
        assert!(windows_path_is_drive_or_root_relative(r"d:..\out.txt"));
        assert!(windows_path_is_drive_or_root_relative(r"\foo.txt"));
        assert!(windows_path_is_drive_or_root_relative("/foo.txt"));
        assert!(
            windows_path_is_drive_or_root_relative("/tmp/nonexistent.txt"),
            "Unix /tmp dests are root-relative on Windows"
        );
        assert!(windows_path_is_drive_or_root_relative(r"\\?\C:foo.txt"));
        assert!(!windows_path_is_drive_or_root_relative(
            r"C:\Users\name\file.txt"
        ));
        assert!(!windows_path_is_drive_or_root_relative(
            "C:/Users/name/file.txt"
        ));
        assert!(!windows_path_is_drive_or_root_relative(
            r"\\?\C:\Users\name\file.txt"
        ));
        assert!(!windows_path_is_drive_or_root_relative(
            "//?/C:/Users/name/file.txt"
        ));
        assert!(!windows_path_is_drive_or_root_relative(
            r"\\localhost\C$\Users\name\file.txt"
        ));
        assert!(!windows_path_is_drive_or_root_relative("notes.txt"));
        assert!(!windows_path_is_drive_or_root_relative(r"sub\file.txt"));
    }

    #[test]
    fn windows_collapse_trailing_separators_table() {
        assert_eq!(
            windows_collapse_trailing_separators(r"keep.txt\\"),
            "keep.txt"
        );
        assert_eq!(
            windows_collapse_trailing_separators("keep.txt/"),
            "keep.txt"
        );
        assert_eq!(
            windows_collapse_trailing_separators(r"keep.txt\\\\"),
            "keep.txt"
        );
        assert_eq!(windows_collapse_trailing_separators(r"C:\"), r"C:\");
        assert_eq!(windows_collapse_trailing_separators("C:/"), "C:/");
        assert_eq!(windows_collapse_trailing_separators(r"\\?\C:\"), r"\\?\C:\");
        assert_eq!(windows_collapse_trailing_separators("//?/C:/"), "//?/C:/");
        assert_eq!(windows_collapse_trailing_separators(r"\\.\C:\"), r"\\.\C:\");
        assert_eq!(
            windows_collapse_trailing_separators(r"\\server\share\"),
            r"\\server\share"
        );
        assert_eq!(
            windows_collapse_trailing_separators(r"\\?\C:\Users\"),
            r"\\?\C:\Users"
        );
        assert_eq!(
            windows_collapse_trailing_separators(r"C:\Users\"),
            r"C:\Users"
        );
        assert_eq!(
            windows_collapse_trailing_separators("notes.txt"),
            "notes.txt"
        );
        assert_eq!(windows_collapse_trailing_separators(r"\"), r"\");
        assert_eq!(windows_collapse_trailing_separators("/"), "/");
    }

    #[cfg(windows)]
    #[test]
    fn path_entry_exists_collapses_trailing_separators() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("keep.txt");
        fs::write(&file, "KEEP\n").unwrap();
        let slashed = PathBuf::from(format!("{}\\", file.display()));
        assert!(
            path_entry_exists(&slashed),
            "Win32 dest keep.txt\\ must exist as keep.txt"
        );
        assert_eq!(classify_path_entry(&slashed), PathEntryKind::RegularFile);
    }

    /// Unlink the junction reparse point; leave the target tree.
    #[cfg(windows)]
    #[test]
    fn unlink_path_entry_removes_junction_not_target() {
        let dir = TempDir::new().unwrap();
        let target = dir.path().join("real");
        fs::create_dir(&target).unwrap();
        fs::write(target.join("keep.txt"), "keep\n").unwrap();
        let link = dir.path().join("alias");
        if !try_create_junction(&target, &link) {
            eprintln!("skip junction unlink: mklink /J failed");
            return;
        }
        unlink_path_entry(&link).expect("unlink junction");
        assert!(!path_entry_exists(&link), "junction entry must be gone");
        assert!(target.is_dir(), "target dir must remain");
        assert_eq!(
            fs::read_to_string(target.join("keep.txt")).unwrap(),
            "keep\n"
        );
    }

    /// `&` in the name must not become a `cmd /C` operator (reviewer #2305).
    #[cfg(windows)]
    #[test]
    fn unlink_path_entry_removes_junction_with_ampersand_name() {
        let dir = TempDir::new().unwrap();
        let target = dir.path().join("real");
        fs::create_dir(&target).unwrap();
        fs::write(target.join("keep.txt"), "keep\n").unwrap();
        let link = dir.path().join("alias&echo injected");
        if !try_create_junction_literal(&target, &link) {
            eprintln!("skip junction unlink ampersand: create failed");
            return;
        }
        unlink_path_entry(&link).expect("unlink junction with &");
        assert!(!path_entry_exists(&link), "junction entry must be gone");
        assert!(target.is_dir(), "target dir must remain");
        assert_eq!(
            fs::read_to_string(target.join("keep.txt")).unwrap(),
            "keep\n"
        );
    }

    /// File reparse points stay on `remove_file` (not directory unlink).
    #[cfg(windows)]
    #[test]
    fn unlink_path_entry_removes_file_symlink_not_target() {
        let dir = TempDir::new().unwrap();
        let target = dir.path().join("real.txt");
        fs::write(&target, "keep\n").unwrap();
        let link = dir.path().join("alias.txt");
        if let Err(e) = std::os::windows::fs::symlink_file(&target, &link) {
            eprintln!("skip file symlink unlink: {e}");
            return;
        }
        unlink_path_entry(&link).expect("unlink file symlink");
        assert!(!path_entry_exists(&link), "symlink entry must be gone");
        assert_eq!(fs::read_to_string(&target).unwrap(), "keep\n");
    }

    #[test]
    fn append_crlf_file_without_final_newline_uses_crlf_separator() {
        // Windows file missing final newline must not gain a bare LF.
        let out = append_content("line1\r\nline2", "line3");
        assert_eq!(out, "line1\r\nline2\r\nline3");
    }

    #[test]
    fn append_crlf_file_with_final_newline_no_extra_separator() {
        let out = append_content("line1\r\nline2\r\n", "line3");
        assert_eq!(out, "line1\r\nline2\r\nline3");
    }

    #[test]
    fn prepend_crlf_payload_uses_file_eol_when_payload_lacks_eol() {
        let out = prepend_content("body\r\n", "head");
        assert_eq!(out, "head\r\nbody\r\n");
    }

    /// #2510: multi-line LF payloads must not mix into a CRLF file.
    #[test]
    fn append_lf_multiline_payload_on_crlf_file() {
        let out = append_content("a\r\nb\r\n", "h1\nh2");
        assert_eq!(out, "a\r\nb\r\nh1\r\nh2");
    }

    #[test]
    fn prepend_lf_multiline_payload_on_crlf_file() {
        let out = prepend_content("a\r\nb\r\n", "h1\nh2");
        assert_eq!(out, "h1\r\nh2\r\na\r\nb\r\n");
    }

    #[test]
    fn ensure_parents_ok_when_missing() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("a").join("b").join("c.txt");
        ensure_parent_components_are_directories(&path).unwrap();
    }

    #[test]
    fn ensure_parents_ok_when_dirs_exist() {
        let dir = TempDir::new().unwrap();
        let nested = dir.path().join("a").join("b");
        fs::create_dir_all(&nested).unwrap();
        let path = nested.join("c.txt");
        ensure_parent_components_are_directories(&path).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn ensure_parents_collapses_trailing_separators_on_existing_file() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("keep.txt");
        fs::write(&file, "KEEP\n").unwrap();
        let slashed = PathBuf::from(format!("{}\\", file.display()));
        ensure_parent_components_are_directories(&slashed)
            .expect("keep.txt\\ parent is the dir, not keep.txt");
    }

    #[test]
    fn ensure_parents_rejects_file_as_parent() {
        let dir = TempDir::new().unwrap();
        let blocking = dir.path().join("notdir");
        fs::write(&blocking, "file\n").unwrap();
        let path = blocking.join("child.txt");
        let err = ensure_parent_components_are_directories(&path).unwrap_err();
        assert!(
            err.msg.contains("not a directory"),
            "unexpected message: {}",
            err.msg
        );
        assert!(err.msg.contains("notdir"), "message should name the path");
    }

    #[test]
    fn ensure_parents_rejects_file_as_intermediate() {
        let dir = TempDir::new().unwrap();
        let blocking = dir.path().join("a");
        fs::write(&blocking, "file\n").unwrap();
        let path = blocking.join("b").join("c.txt");
        let err = ensure_parent_components_are_directories(&path).unwrap_err();
        assert!(err.msg.contains("not a directory"), "got: {}", err.msg);
    }

    #[cfg(unix)]
    #[test]
    fn ensure_parents_rejects_dangling_symlink_parent() {
        let dir = TempDir::new().unwrap();
        let broken = dir.path().join("broken");
        std::os::unix::fs::symlink(dir.path().join("missing"), &broken).unwrap();
        let path = broken.join("new.txt");
        let err = ensure_parent_components_are_directories(&path).unwrap_err();
        assert!(
            err.msg.contains("not a directory"),
            "dangling parent must refuse: {}",
            err.msg
        );
    }

    #[cfg(unix)]
    #[test]
    fn ensure_parents_ok_when_parent_is_symlink_to_dir() {
        let dir = TempDir::new().unwrap();
        let real = dir.path().join("real");
        fs::create_dir(&real).unwrap();
        let link = dir.path().join("link");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let path = link.join("new.txt");
        ensure_parent_components_are_directories(&path).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn ensure_parents_rejects_symlink_to_file_parent() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("f.txt");
        fs::write(&file, "x\n").unwrap();
        let link = dir.path().join("link");
        std::os::unix::fs::symlink(&file, &link).unwrap();
        let path = link.join("new.txt");
        let err = ensure_parent_components_are_directories(&path).unwrap_err();
        assert!(
            err.msg.contains("not a directory"),
            "symlink-to-file parent must refuse: {}",
            err.msg
        );
    }

    #[test]
    fn ensure_not_binary_ok_for_text() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("t.txt");
        fs::write(&path, "hello\n").unwrap();
        ensure_not_binary_file(&path, "t.txt").unwrap();
    }

    #[test]
    fn ensure_not_binary_rejects_nul() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("b.bin");
        fs::write(&path, b"hello\x00world").unwrap();
        let err = ensure_not_binary_file(&path, "b.bin").unwrap_err();
        assert!(err.msg.contains("binary file"), "got: {}", err.msg);
        assert!(err.msg.contains("b.bin"));
        let ae: anyhow::Error = err.into();
        assert_eq!(
            crate::fallback::edit_error_kind(&ae),
            Some(crate::fallback::EditErrorKind::Binary)
        );
    }

    #[cfg(unix)]
    #[test]
    fn ensure_not_binary_symlink_to_nul_is_binary() {
        let dir = TempDir::new().unwrap();
        let real = dir.path().join("b.bin");
        fs::write(&real, b"hello\x00world").unwrap();
        let link = dir.path().join("link.bin");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let err = ensure_not_binary_file(&link, "link.bin").unwrap_err();
        assert!(err.msg.contains("binary file"), "got: {}", err.msg);
    }

    #[cfg(unix)]
    #[test]
    fn ensure_not_binary_symlink_to_text_ok() {
        let dir = TempDir::new().unwrap();
        let real = dir.path().join("t.txt");
        fs::write(&real, "hello\n").unwrap();
        let link = dir.path().join("link.txt");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        ensure_not_binary_file(&link, "link.txt").unwrap();
    }

    #[test]
    fn ensure_not_binary_short_reads_still_see_nul_in_probe_window() {
        let mut data = vec![b'a'; 10_000];
        data[6000] = 0;
        let mut reader = crate::files::ShortRead {
            inner: std::io::Cursor::new(data),
            max_chunk: 100,
        };
        let err = ensure_not_binary_reader(&mut reader, "late.bin").unwrap_err();
        assert!(err.msg.contains("binary file"), "got: {}", err.msg);
        assert!(err.msg.contains("late.bin"));
    }

    #[test]
    fn ensure_not_binary_missing_path_ok() {
        let dir = TempDir::new().unwrap();
        ensure_not_binary_file(&dir.path().join("nope"), "nope").unwrap();
    }

    /// Must not open FIFOs for the binary probe (blocks forever).
    #[cfg(unix)]
    #[test]
    fn ensure_not_binary_fifo_no_hang() {
        use std::process::Command as StdCommand;
        use std::time::{Duration, Instant};

        let dir = TempDir::new().unwrap();
        let fifo = dir.path().join("p.fifo");
        assert!(
            StdCommand::new("mkfifo")
                .arg(&fifo)
                .status()
                .unwrap()
                .success()
        );
        let start = Instant::now();
        ensure_not_binary_file(&fifo, "p.fifo").unwrap();
        assert!(
            start.elapsed() < Duration::from_secs(2),
            "ensure_not_binary_file on FIFO took {:?}",
            start.elapsed()
        );
    }

    #[test]
    fn sole_explicit_non_text_detects_sole_binary() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("b.bin");
        fs::write(&path, b"x\x00y").unwrap();
        let err = sole_explicit_non_text(&["b.bin".into()], dir.path()).unwrap();
        assert!(err.to_string().contains("binary"));
        assert_eq!(
            crate::fallback::error_kind_str(&err),
            Some("binary"),
            "sole binary must peel to error_kind binary (#1963)"
        );
    }

    #[test]
    fn sole_explicit_non_text_none_for_text_or_multi() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("t.txt"), "hi\n").unwrap();
        fs::write(dir.path().join("b.bin"), b"x\x00y").unwrap();
        assert!(sole_explicit_non_text(&["t.txt".into()], dir.path()).is_none());
        assert!(sole_explicit_non_text(&["t.txt".into(), "b.bin".into()], dir.path()).is_none());
        assert!(sole_explicit_non_text(&[".".into()], dir.path()).is_none());
    }

    #[cfg(unix)]
    #[test]
    fn sole_explicit_non_text_rejects_dangling_symlink() {
        let dir = TempDir::new().unwrap();
        let link = dir.path().join("dangling.txt");
        std::os::unix::fs::symlink(dir.path().join("missing-target"), &link).unwrap();
        let err = sole_explicit_non_text(&["dangling.txt".into()], dir.path()).unwrap();
        assert!(
            crate::exit::is_invalid_input(&err),
            "dangling sole path must be invalid_input not not_found: {err}"
        );
        assert!(err.to_string().contains("not a file"), "got: {err}");
        assert_eq!(crate::fallback::error_kind_str(&err), Some("invalid_input"));
    }

    #[cfg(unix)]
    #[test]
    fn sole_explicit_non_text_allows_symlink_to_text_file() {
        let dir = TempDir::new().unwrap();
        let real = dir.path().join("real.txt");
        fs::write(&real, "hi\n").unwrap();
        let link = dir.path().join("link.txt");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        assert!(
            sole_explicit_non_text(&["link.txt".into()], dir.path()).is_none(),
            "symlink-to-file must still load as sole text path"
        );
    }

    #[cfg(unix)]
    #[test]
    fn sole_explicit_non_text_allows_symlink_to_directory() {
        let dir = TempDir::new().unwrap();
        let nested = dir.path().join("nested");
        fs::create_dir(&nested).unwrap();
        fs::write(nested.join("a.txt"), "x\n").unwrap();
        let link = dir.path().join("link_dir");
        std::os::unix::fs::symlink(&nested, &link).unwrap();
        assert!(
            sole_explicit_non_text(&["link_dir".into()], dir.path()).is_none(),
            "symlink-to-dir must allow multi-file scan"
        );
    }

    #[test]
    fn sole_explicit_non_text_rejects_invalid_utf8() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("bad.txt");
        fs::write(&path, b"hello \xff world\n").unwrap();
        let err = sole_explicit_non_text(&["bad.txt".into()], dir.path()).unwrap();
        let msg = err.to_string();
        assert!(msg.contains("UTF-8") || msg.contains("utf"), "got: {msg}");
        assert!(msg.contains("bad.txt"), "got: {msg}");
        assert_eq!(
            crate::fallback::error_kind_str(&err),
            Some("invalid_encoding"),
            "sole invalid UTF-8 must peel to invalid_encoding (#1963)"
        );
    }

    #[test]
    fn sole_explicit_non_text_for_scan_uses_files_from_list() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("b.bin"), b"x\x00y").unwrap();
        let list = vec!["b.bin".into()];
        // Positionals empty (typical --files-from only).
        assert!(sole_explicit_non_text(&[], dir.path()).is_none());
        let err = sole_explicit_non_text_for_scan(&[], Some(&list), dir.path()).unwrap();
        assert!(err.to_string().contains("binary"), "got: {err}");
        assert_eq!(crate::fallback::error_kind_str(&err), Some("binary"));
    }

    #[test]
    fn empty_scan_masked_by_unreadable_samples() {
        let dir = TempDir::new().unwrap();
        let locked = dir.path().join("locked.txt");
        fs::write(&locked, "x\n").unwrap();
        fs::write(dir.path().join("ok.txt"), "y\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
            if fs::read_to_string(&locked).is_ok() {
                fs::set_permissions(&locked, fs::Permissions::from_mode(0o644)).unwrap();
                return;
            }
            let paths = vec![locked.clone(), dir.path().join("ok.txt")];
            // ok.txt is readable → still report unreadable co-path when asked
            // only about the locked file set:
            let only_locked = vec![locked.clone()];
            let err = empty_scan_masked_by_unreadable(&only_locked, dir.path()).unwrap();
            assert!(err.msg.contains("could not read"), "got: {}", err.msg);
            assert!(err.msg.contains("locked.txt"), "got: {}", err.msg);
            // Mixed: still reports when unreadable present among scanned paths
            let err2 = empty_scan_masked_by_unreadable(&paths, dir.path()).unwrap();
            assert!(err2.msg.contains("could not read"), "got: {}", err2.msg);
            // Readable-only: no mask error
            assert!(
                empty_scan_masked_by_unreadable(&[dir.path().join("ok.txt")], dir.path()).is_none()
            );
            fs::set_permissions(&locked, fs::Permissions::from_mode(0o644)).unwrap();
        }
    }

    #[test]
    fn sole_explicit_non_text_rejects_unreadable() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("locked.txt");
        fs::write(&path, "hello\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
            // Root (common in Docker) can still read mode-000 files.
            if fs::read_to_string(&path).is_ok() {
                fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
                return;
            }
            let err = sole_explicit_non_text(&["locked.txt".into()], dir.path()).unwrap();
            let msg = err.to_string();
            assert!(msg.contains("failed to read"), "got: {msg}");
            // OS detail must appear in Display/msg (not only via {:#} on a chain).
            assert!(
                msg.contains("Permission denied")
                    || msg.contains("PermissionDenied")
                    || msg.contains("os error"),
                "OS detail missing: {msg}"
            );
            // Single prefix only (not "failed to read x: failed to read x").
            let failed_count = msg.matches("failed to read").count();
            assert_eq!(
                failed_count, 1,
                "unreadable error must not double-wrap load_text_strict context: {msg}"
            );
            assert!(
                msg.contains("locked.txt"),
                "path should appear once in message: {msg}"
            );
            fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
        }
    }

    #[test]
    fn multi_path_non_text_refused_lists_binary_and_utf8() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("t.txt"), "hi\n").unwrap();
        fs::write(dir.path().join("b.bin"), b"x\x00y").unwrap();
        fs::write(dir.path().join("bad.txt"), b"hi \xff\n").unwrap();
        let refused = explicit_multi_path_non_text_refused(
            &["t.txt".into(), "b.bin".into(), "bad.txt".into()],
            dir.path(),
        )
        .expect("non-text co-paths");
        assert_eq!(refused.len(), 2);
        let reasons: Vec<_> = refused.iter().map(|r| r.reason).collect();
        assert!(reasons.contains(&"binary"), "{refused:?}");
        assert!(reasons.contains(&"invalid_utf8"), "{refused:?}");
    }

    #[test]
    fn multi_path_non_text_refused_none_for_dir_walk_or_sole() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("b.bin"), b"x\x00y").unwrap();
        assert!(explicit_multi_path_non_text_refused(&["b.bin".into()], dir.path()).is_none());
        assert!(explicit_multi_path_non_text_refused(&[".".into()], dir.path()).is_none());
    }

    /// FIFO co-path must surface `not_regular_file` (not silent drop via
    /// `is_file()` filter). Shared by search/tidy multi-path (#2122 sibling).
    #[cfg(unix)]
    #[test]
    fn multi_path_non_text_refused_lists_fifo_not_regular_file() {
        use std::process::Command as StdCommand;
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("t.txt"), "hi\n").unwrap();
        let fifo = dir.path().join("p.fifo");
        StdCommand::new("mkfifo")
            .arg(&fifo)
            .status()
            .expect("mkfifo");
        let refused =
            explicit_multi_path_non_text_refused(&["t.txt".into(), "p.fifo".into()], dir.path())
                .expect("FIFO co-path must be refused");
        assert_eq!(refused.len(), 1, "{refused:?}");
        assert_eq!(refused[0].path, "p.fifo");
        assert_eq!(refused[0].reason, "not_regular_file");
    }

    #[test]
    fn case_only_rename_false_for_distinct_case_siblings() {
        let dir = TempDir::new().unwrap();
        let keep = dir.path().join("Keep.txt");
        let lower = dir.path().join("keep.txt");
        fs::write(&keep, "KEEP\n").unwrap();
        if fs::write(&lower, "lower\n").is_err()
            || fs::read(&keep).ok().as_deref() != Some(b"KEEP\n".as_ref())
            || fs::read(&lower).ok().as_deref() != Some(b"lower\n".as_ref())
        {
            assert!(
                is_case_only_rename(&keep, &lower),
                "same inode on a case-insensitive volume is case-only"
            );
            return;
        }
        assert!(
            !is_case_only_rename(&keep, &lower),
            "two files must not be treated as case-only"
        );
    }

    #[test]
    fn case_only_rename_true_when_dest_missing() {
        let dir = TempDir::new().unwrap();
        let src = dir.path().join("readme.md");
        let dst = dir.path().join("README.md");
        fs::write(&src, "hello\n").unwrap();
        assert!(
            is_case_only_rename(&src, &dst),
            "dest-missing case change is case-only on every volume"
        );
    }
}
