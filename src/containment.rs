//! Workspace path containment.
//!
//! Ensures that file operations stay within a designated workspace directory,
//! preventing path traversal attacks via `../` or symlinks that point outside
//! the workspace root.
//!
//! Two-layer defense:
//! 1. **Syntactic check** (no I/O): rejects absolute components in a relative path
//! 2. **Symlink-aware check**: canonicalizes and verifies the resolved path is contained
//!
//! ## Content vs entry containment (#2115)
//!
//! | Mode | API | Use for |
//! |------|-----|---------|
//! | **Follow** (default) | [`PathGuard::check_path`] | Content writes (`replace`, `doc_*`, append) so a symlink cannot smuggle writes outside the root |
//! | **Entry** (no-follow last component) | [`PathGuard::check_path_entry`] | Directory-entry ops (`file_delete`, path-only `file_rename`) so `workspace/link → /etc/passwd` can be unlinked without treating the op as touching `/etc/passwd` |
//!
//! ## Policy choices for different use cases
//!
//! | Policy | Use when | Example |
//! |--------|----------|---------|
//! | `Reject` | MCP server or untrusted agent output (default for safety) | CLI tools exposed over network |
//! | `AllowIfContained` | Trusted library use, absolute paths inside workspace only | Standard agent in project dir |
//! | `AllowAdditionalRoots(...)` or builder | Agents needing /tmp (incl. macOS symlinks), build artifacts, scratch dirs while keeping guard for sensitive paths | Host experiment mode / temp-file agents |
//!
//! **Threat model note**: MCP uses untrusted LLM-generated paths, so strict `Reject`.
//! Direct library embedding (LLM agent hosts that control the agent process) can use
//! relaxed policies because the host owns path policy.
//! Even with extra roots, escapes *out of* allowed roots are still blocked.
//!
//! # Example
//!
//! ```rust,no_run
//! use patchloom::containment::{PathGuard, AbsolutePathPolicy};
//! use std::path::PathBuf;
//!
//! let guard = PathGuard::new(
//!     PathBuf::from("/home/user/project"),
//!     AbsolutePathPolicy::Reject,
//! ).unwrap();
//!
//! // OK: relative path within workspace
//! let resolved = guard.check_path("src/main.rs").unwrap();
//!
//! // Error: escapes workspace
//! assert!(guard.check_path("../../etc/passwd").is_err());
//! ```
//!
//! ## Builder for agents
//!
//! ```rust,no_run
//! use patchloom::containment::PathGuard;
//!
//! let guard = PathGuard::builder(std::env::current_dir().unwrap())
//!     .allow_temp_directory()           // /tmp + std temp (handles macOS symlinks)
//!     .allow_root("/tmp/my-experiments")
//!     .build()
//!     .unwrap();
//! ```

use std::path::{Component, Path, PathBuf};

/// True when `text` is empty, whitespace-only, or only Unicode format
/// characters that carry no semantic content (ZWSP/ZWNJ/ZWJ/BOM).
///
/// Shared by path blankness and empty-YAML query remapping. `str::trim`
/// does not strip these format characters.
pub(crate) fn is_blank_text(text: &str) -> bool {
    text.chars().all(|c| {
        c.is_whitespace() || matches!(c, '\u{200b}' | '\u{200c}' | '\u{200d}' | '\u{feff}')
    })
}

/// True when a path string is empty, whitespace-only, or only Unicode
/// format characters that do not form a real path component (ZWSP/ZWNJ/ZWJ/BOM).
///
/// Empty paths would otherwise resolve as the workspace/cwd root (not a file).
pub fn is_blank_path(path: &str) -> bool {
    is_blank_text(path)
}

/// Canonicalize a path without the Windows `\\?\` UNC prefix when safe.
///
/// On Windows, [`std::fs::canonicalize`] returns paths like
/// `\\?\C:\Users\...`. Those break [`Path::starts_with`] when compared to a
/// non-UNC root (or vice versa) and look wrong in agent-facing display.
/// [`dunce::canonicalize`] strips the prefix when the path is shorter than
/// `MAX_PATH` and has no special characters. On non-Windows this is a
/// transparent passthrough to `std::fs::canonicalize`.
///
/// Prefer this for PathGuard roots, containment checks, and any path that may
/// be compared with `starts_with` or shown in error messages.
pub fn safe_canonicalize(path: &Path) -> std::io::Result<PathBuf> {
    dunce::canonicalize(path)
}

/// True when `path` is under `root` after canonicalize-style compare.
///
/// On Windows, `\\localhost\C$\Users\...` is the same file as `C:\Users\...`
/// but [`Path::starts_with`] does not treat them as nested. Map local
/// `X$` admin shares to `X:\` before the prefix check (fixrealloop R117/R127).
fn path_is_under(path: &Path, root: &Path) -> bool {
    // Clippy 1.100 needless_bool sees only this compare once the Windows
    // block is cfg'd out. Keep the share and `\\?\` checks on Windows.
    #[cfg(not(windows))]
    {
        path.starts_with(root)
    }
    #[cfg(windows)]
    {
        if path.starts_with(root) {
            return true;
        }
        if let Some(mapped) = windows_local_drive_share_path(path) {
            if mapped.starts_with(root) {
                return true;
            }
            if let Some(root_mapped) = windows_local_drive_share_path(root) {
                return mapped.starts_with(root_mapped);
            }
        }
        if let Some(drive) = windows_extended_prefix_to_drive(path) {
            if drive.starts_with(root) {
                return true;
            }
            let root_simple = dunce::simplified(root);
            if drive.starts_with(root_simple) {
                return true;
            }
        }
        false
    }
}

/// Prefer `C:\...` over `\\localhost\C$\...` so later open/backup/persist
/// use a spelling Win32 accepts (verbatim UNC `\\?\UNC\localhost\C$` is
/// `ERROR_INVALID_NAME` on some backup paths).
fn prefer_local_drive_path(path: PathBuf) -> PathBuf {
    #[cfg(windows)]
    {
        if let Some(mapped) = windows_local_drive_share_path(&path) {
            return safe_canonicalize(&mapped).unwrap_or(mapped);
        }
    }
    path
}

/// Spelling Win32 `CopyFile` / backup accepts.
///
/// `//?/C:/Users/...` exists for `Path::exists` (and Python) but
/// `std::fs::copy` returns `ERROR_INVALID_NAME` (123). Rewrite
/// lexically to a drive-letter path. Do **not** canonicalize: that
/// follows a symlink dest and would copy the target instead of the
/// #2087 empty marker.
///
/// Also maps local `X$` UNC to `X:\` without following links.
pub(crate) fn prefer_openable_path(path: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        if let Some(drive) = windows_extended_prefix_to_drive(path) {
            return drive;
        }
        if let Some(mapped) = windows_local_drive_share_path(path) {
            return mapped;
        }
    }
    path.to_path_buf()
}

/// `//?/C:/Users/foo`, `\\?\C:\Users\foo`, or `\\.\C:\Users\foo` -> `C:\Users\foo`.
///
/// Leaves `\\?\UNC\...` for [`windows_local_drive_share_path`].
/// Does not map `\\.\NUL` / `\\.\pipe\...` (not a drive letter).
#[cfg(windows)]
fn windows_extended_prefix_to_drive(path: &Path) -> Option<PathBuf> {
    let raw = path.to_string_lossy();
    let rest = raw
        .strip_prefix("//?/")
        .or_else(|| raw.strip_prefix(r"\\?\"))
        .or_else(|| raw.strip_prefix("//./"))
        .or_else(|| raw.strip_prefix(r"\\.\"))?;
    if rest.len() >= 3
        && rest.as_bytes()[1] == b':'
        && (rest.as_bytes()[2] == b'/' || rest.as_bytes()[2] == b'\\')
    {
        return Some(PathBuf::from(rest.replace('/', "\\")));
    }
    None
}

/// `\\localhost\C$\Users\foo` -> `C:\Users\foo` when the host is this machine.
#[cfg(windows)]
fn windows_local_drive_share_path(path: &Path) -> Option<PathBuf> {
    let raw = path.to_string_lossy();
    let s = raw
        .strip_prefix(r"\\?\")
        .or_else(|| raw.strip_prefix(r"//?/"))
        .unwrap_or(raw.as_ref());
    let s = s
        .strip_prefix(r"UNC\")
        .or_else(|| s.strip_prefix(r"unc\"))
        .or_else(|| s.strip_prefix(r"UNC/"))
        .unwrap_or(s);
    let s = s.trim_start_matches(['\\', '/']);
    let is_sep = |c: u8| c == b'\\' || c == b'/';
    let host_end = s.as_bytes().iter().position(|&c| is_sep(c))?;
    let host = &s[..host_end];
    let after_host = &s[host_end + 1..];
    let share_end = after_host
        .as_bytes()
        .iter()
        .position(|&c| is_sep(c))
        .unwrap_or(after_host.len());
    let share = &after_host[..share_end];
    let rest = if share_end < after_host.len() {
        &after_host[share_end + 1..]
    } else {
        ""
    };
    if share.len() != 2 {
        return None;
    }
    let drive = share.as_bytes()[0];
    if !drive.is_ascii_alphabetic() || share.as_bytes()[1] != b'$' {
        return None;
    }
    if !windows_unc_host_is_local(host) {
        return None;
    }
    let letter = (drive as char).to_ascii_uppercase();
    if rest.is_empty() {
        Some(PathBuf::from(format!(r"{letter}:\")))
    } else {
        Some(PathBuf::from(format!(r"{letter}:\{rest}")))
    }
}

#[cfg(windows)]
fn windows_unc_host_is_local(host: &str) -> bool {
    let host = host
        .strip_prefix('[')
        .and_then(|h| h.strip_suffix(']'))
        .unwrap_or(host);
    if host.eq_ignore_ascii_case("localhost") || host == "127.0.0.1" {
        return true;
    }
    // IPv6 loopback: `::1`, `[::1]`, `0:0:0:0:0:0:0:1` (fixrealloop R131).
    if host
        .parse::<std::net::Ipv6Addr>()
        .is_ok_and(|addr| addr.is_loopback())
    {
        return true;
    }
    std::env::var("COMPUTERNAME")
        .map(|name| name.eq_ignore_ascii_case(host))
        .unwrap_or(false)
}

/// Policy for handling absolute paths.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AbsolutePathPolicy {
    /// Reject all absolute paths (current strict default, used by MCP).
    Reject,

    /// Allow absolute paths only if they resolve inside the primary workspace root.
    AllowIfContained,

    /// Allow absolute paths if they resolve inside the workspace root **or**
    /// inside any of the additional allowed roots.
    ///
    /// Recommended for most library/agent use cases (e.g. /tmp, scratch dirs).
    AllowAdditionalRoots(Vec<PathBuf>),
}

/// Return a list of common system temp directory paths (entry points).
/// Includes `std::env::temp_dir()` plus conventional locations like `/tmp`
/// (and its symlinked target on macOS), `/var/tmp`, and `$TMPDIR` on Unix.
/// On Windows also considers TEMP/TMP.
/// These are stored raw; callers canonicalize at check time so that
/// paths passed as `/tmp/...` resolve correctly under the allowed root.
fn system_temp_directory_roots() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = vec![std::env::temp_dir()];

    #[cfg(unix)]
    {
        push_unique(&mut roots, PathBuf::from("/tmp"));
        push_unique(&mut roots, PathBuf::from("/var/tmp"));
        if let Ok(v) = std::env::var("TMPDIR") {
            push_unique(&mut roots, PathBuf::from(v));
        }
    }

    #[cfg(windows)]
    {
        for var in ["TEMP", "TMP"] {
            if let Ok(v) = std::env::var(var) {
                push_unique(&mut roots, PathBuf::from(v));
            }
        }
    }

    roots
}

/// Helper to keep additional roots deduplicated (used by temp root builder
/// and policy merge paths).
fn push_unique(roots: &mut Vec<PathBuf>, p: PathBuf) {
    if !roots.contains(&p) {
        roots.push(p);
    }
}

impl AbsolutePathPolicy {
    /// Workspace root + common system temp directories (via `system_temp_directory_roots`).
    /// This covers `std::env::temp_dir()` plus `/tmp` (and symlinked forms like `/private/tmp`
    /// on macOS), `$TMPDIR`, etc. Intended for agents that need temp files or build outputs
    /// and commonly spell temp paths as `/tmp/...`.
    pub fn allow_workspace_and_temp_dir() -> Self {
        AbsolutePathPolicy::AllowAdditionalRoots(system_temp_directory_roots())
    }

    /// Allow the workspace plus any number of extra trusted roots.
    pub fn allow_additional_roots(roots: impl IntoIterator<Item = PathBuf>) -> Self {
        AbsolutePathPolicy::AllowAdditionalRoots(roots.into_iter().collect())
    }
}

/// Errors from workspace path validation.
///
/// Marked `#[non_exhaustive]` so new variants (e.g. [`Self::EmptyPath`]) can be
/// added without a forced major bump for every future case. Downstream `match`
/// arms should include a wildcard.
#[derive(Debug)]
#[non_exhaustive]
pub enum ContainmentError {
    /// The path is absolute and the policy rejects absolute paths.
    AbsolutePath(String),

    /// Empty or whitespace-only path (would resolve as the workspace root).
    EmptyPath,

    /// The path escapes the workspace directory (via `../` or symlinks).
    Escaped {
        /// The offending path.
        path: String,
        /// The workspace root.
        root: String,
    },

    /// The checked path is outside every resolved root, and at least one
    /// extra allow-root could not be resolved. `root` is the primary
    /// workspace. `unresolved` names each dropped allow-root and the I/O
    /// error, so this is distinct from a plain [`Self::Escaped`] (#2735).
    UnresolvedAllowRoot {
        /// The offending path.
        path: String,
        /// The primary workspace root.
        root: String,
        /// Extra allow-roots that could not be resolved, in policy order.
        unresolved: Vec<FailedAllowRoot>,
    },

    /// Failed to canonicalize a path (I/O error).
    Canonicalize {
        /// The path that failed to canonicalize.
        path: String,
        /// The underlying I/O error.
        source: std::io::Error,
    },
}

impl std::fmt::Display for ContainmentError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ContainmentError::AbsolutePath(p) => write!(f, "absolute paths are not allowed: {p}"),
            ContainmentError::EmptyPath => write!(f, "path must not be empty"),
            ContainmentError::Escaped { path, root } => {
                write!(
                    f,
                    "path escapes workspace directory: {path} (workspace: {root})"
                )
            }
            ContainmentError::UnresolvedAllowRoot {
                path,
                root,
                unresolved,
            } => {
                write!(
                    f,
                    "path escapes workspace directory: {path} (workspace: {root}); "
                )?;
                write_unresolved_allow_roots(f, unresolved)
            }
            ContainmentError::Canonicalize { path, source } => {
                write!(f, "failed to canonicalize path: {path}: {source}")
            }
        }
    }
}

/// One extra allow-root that could not be resolved to an existing ancestor.
#[derive(Debug)]
pub struct FailedAllowRoot {
    /// The allow-root path as configured on the guard.
    pub path: String,
    /// Why that path could not be resolved.
    pub source: std::io::Error,
}

fn write_unresolved_allow_roots(
    f: &mut std::fmt::Formatter<'_>,
    unresolved: &[FailedAllowRoot],
) -> std::fmt::Result {
    let label = if unresolved.len() == 1 {
        "extra allow-root could not be resolved"
    } else {
        "extra allow-roots could not be resolved"
    };
    write!(f, "{label}: ")?;
    for (i, item) in unresolved.iter().enumerate() {
        if i > 0 {
            f.write_str("; ")?;
        }
        write!(f, "{} ({})", item.path, item.source)?;
    }
    Ok(())
}

impl std::error::Error for ContainmentError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ContainmentError::Canonicalize { source, .. } => Some(source),
            ContainmentError::UnresolvedAllowRoot { unresolved, .. } => unresolved
                .first()
                .map(|item| &item.source as &(dyn std::error::Error + 'static)),
            _ => None,
        }
    }
}

/// Workspace path guard with cached canonical root.
///
/// Validates that paths stay within the workspace directory after
/// symlink resolution. Two-layer defense:
/// 1. Syntactic check (no I/O): rejects absolute components in a relative path
/// 2. Symlink-aware check: canonicalizes and verifies containment
#[derive(Debug, Clone)]
pub struct PathGuard {
    root: PathBuf,
    canon_root: PathBuf,
    absolute_policy: AbsolutePathPolicy,
}

/// Canonical roots for one absolute-path check, plus extra allow-roots
/// that could not be resolved (#2735).
struct AllowedRoots {
    roots: Vec<PathBuf>,
    unresolved: Vec<FailedAllowRoot>,
}

impl PathGuard {
    /// Create a new path guard rooted at `root`.
    ///
    /// Canonicalizes `root` once at construction time.
    /// Returns an error if `root` cannot be canonicalized.
    pub fn new(
        root: PathBuf,
        absolute_policy: AbsolutePathPolicy,
    ) -> Result<Self, ContainmentError> {
        Self::new_with_policy(root, absolute_policy)
    }

    /// Validate that `path` stays within the workspace root (or additional roots if configured).
    ///
    /// Returns the canonicalized path on success. Rejects paths that
    /// escape the allowed roots via `../` traversal or **followed** symlinks.
    ///
    /// Use this for **content** ops. For unlink/rename of directory entries
    /// (including symlinks whose target is outside the workspace), use
    /// [`check_path_entry`] instead (#2115).
    pub fn check_path(&self, path: &str) -> Result<PathBuf, ContainmentError> {
        if is_blank_path(path) {
            return Err(ContainmentError::EmptyPath);
        }
        let p = Path::new(path);

        if p.is_absolute() {
            let allowed = self.absolute_allowed_roots(path)?;
            return self.check_resolved_absolute(path, p, allowed);
        }

        // Relative paths are contained against the primary root only.
        // `..` is judged after symlink resolution, not by lexical depth (#2466).
        reject_absolute_components(path, p, &self.root)?;

        // Symlink-aware containment check (primary root).
        self.check_resolved_relative(path)
    }

    /// Validate that a **directory entry** path stays under allowed roots without
    /// following the final path component (#2115).
    ///
    /// Resolves the **parent** with normal symlink following, then appends the
    /// final file name without following that name. Use for `file_delete` and
    /// path-only `file_rename` so hosts can unlink `workspace/link → outside`
    /// under a workspace PathGuard without the guard treating the op as
    /// touching the outside target.
    ///
    /// Intermediate directory components still follow (a parent dir that is a
    /// symlink out of the workspace is still rejected).
    pub fn check_path_entry(&self, path: &str) -> Result<PathBuf, ContainmentError> {
        if is_blank_path(path) {
            return Err(ContainmentError::EmptyPath);
        }
        let p = Path::new(path);

        if p.is_absolute() {
            let allowed = self.absolute_allowed_roots(path)?;
            return self.check_entry_under_roots(path, p, allowed);
        }

        reject_absolute_components(path, p, &self.root)?;
        let joined = self.root.join(path);
        self.check_entry_under_roots(
            path,
            &joined,
            AllowedRoots {
                roots: vec![self.canon_root.clone()],
                unresolved: Vec::new(),
            },
        )
    }

    /// The original (non-canonicalized) workspace root.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The canonicalized workspace root.
    pub fn canon_root(&self) -> &Path {
        &self.canon_root
    }

    /// Whether `path` resolves inside this workspace.
    ///
    /// Missing tails stay on their existing ancestor. A canonicalize
    /// failure is not inside. Unlike [`Path::starts_with`], `..` after
    /// a real directory symlink is followed before the prefix check.
    pub(crate) fn resolved_is_inside(&self, path: &Path) -> bool {
        match canonicalize_or_ancestor(path) {
            Ok(canon) => path_is_under(&canon, &self.canon_root),
            Err(_) => false,
        }
    }

    /// Returns true if the path would be allowed under the current policy
    /// (dry-run, no error details). Follow semantics ([`check_path`]).
    pub fn would_allow(&self, path: &str) -> bool {
        self.check_path(path).is_ok()
    }

    /// Dry-run entry-mode check ([`check_path_entry`]).
    pub fn would_allow_entry(&self, path: &str) -> bool {
        self.check_path_entry(path).is_ok()
    }

    /// Allowed canonical roots for absolute-path checks under the current policy.
    ///
    /// Returns `Err(AbsolutePath)` when absolute paths are rejected.
    ///
    /// A scratch root may not exist yet. Keep the existing ancestor plus the
    /// missing tail. An extra root with no resolvable ancestor is recorded
    /// on [`AllowedRoots::unresolved`] and named when a later check escapes
    /// (#2735). It does not reject paths that still sit under a resolved root.
    fn absolute_allowed_roots(&self, path: &str) -> Result<AllowedRoots, ContainmentError> {
        match &self.absolute_policy {
            AbsolutePathPolicy::Reject => Err(ContainmentError::AbsolutePath(path.to_string())),
            AbsolutePathPolicy::AllowIfContained => Ok(AllowedRoots {
                roots: vec![self.canon_root.clone()],
                unresolved: Vec::new(),
            }),
            AbsolutePathPolicy::AllowAdditionalRoots(extra) => {
                let mut allowed = AllowedRoots {
                    roots: vec![self.canon_root.clone()],
                    unresolved: Vec::new(),
                };
                for r in extra {
                    match canonicalize_or_ancestor(r) {
                        Ok(c) => allowed.roots.push(c),
                        Err(source) => allowed.unresolved.push(FailedAllowRoot {
                            path: r.display().to_string(),
                            source,
                        }),
                    }
                }
                Ok(allowed)
            }
        }
    }

    /// Escape against the primary workspace, naming any extra allow-root
    /// that could not be resolved (#2735).
    fn escape_error(&self, path: &str, allowed: AllowedRoots) -> ContainmentError {
        // Prefer dunce-simplified display so agent JSON does not echo \\?\ (#1931).
        let path = dunce::simplified(Path::new(path))
            .to_string_lossy()
            .into_owned();
        let root = self.root.display().to_string();
        if allowed.unresolved.is_empty() {
            ContainmentError::Escaped { path, root }
        } else {
            ContainmentError::UnresolvedAllowRoot {
                path,
                root,
                unresolved: allowed.unresolved,
            }
        }
    }

    /// Parent-follow + final-component no-follow under `allowed`.
    fn check_entry_under_roots(
        &self,
        display: &str,
        path: &Path,
        allowed: AllowedRoots,
    ) -> Result<PathBuf, ContainmentError> {
        // Do not lexically collapse `..` before following an existing prefix
        // (`link/../x` must resolve `link` first; #2466).
        let openable = prefer_openable_path(path);
        let Some(file_name) = openable.file_name() else {
            // No final component (e.g. `/` or `..`): fall back to follow check.
            return self.check_resolved_absolute(display, path, allowed);
        };
        let parent = openable.parent().unwrap_or_else(|| Path::new("."));
        let parent_canon =
            canonicalize_or_ancestor(parent).map_err(|e| ContainmentError::Canonicalize {
                path: display.to_string(),
                source: e,
            })?;
        let contained = allowed
            .roots
            .iter()
            .any(|r| path_is_under(parent_canon.as_path(), r));
        if !contained {
            return Err(self.escape_error(display, allowed));
        }
        let mut entry = prefer_local_drive_path(parent_canon);
        entry.push(file_name);
        Ok(entry)
    }

    /// Check that an absolute path resolves within one of the allowed roots.
    fn check_resolved_absolute(
        &self,
        path: &str,
        p: &Path,
        allowed: AllowedRoots,
    ) -> Result<PathBuf, ContainmentError> {
        let canon = canonicalize_or_ancestor(p).map_err(|e| ContainmentError::Canonicalize {
            path: path.to_string(),
            source: e,
        })?;
        let contained = allowed.roots.iter().any(|r| path_is_under(&canon, r));
        if !contained {
            return Err(self.escape_error(path, allowed));
        }
        Ok(prefer_local_drive_path(canon))
    }

    /// Check that a relative path, joined with root, resolves within the workspace.
    fn check_resolved_relative(&self, path: &str) -> Result<PathBuf, ContainmentError> {
        let joined = self.root.join(path);
        let canon =
            canonicalize_or_ancestor(&joined).map_err(|e| ContainmentError::Canonicalize {
                path: path.to_string(),
                source: e,
            })?;
        if !path_is_under(&canon, &self.canon_root) {
            return Err(ContainmentError::Escaped {
                path: dunce::simplified(Path::new(path))
                    .to_string_lossy()
                    .into_owned(),
                root: self.root.display().to_string(),
            });
        }
        Ok(prefer_local_drive_path(canon))
    }
}

/// Builder for `PathGuard` to ergonomically configure flexible policies
/// (useful for library users like agents that need temp dirs or extra roots).
pub struct PathGuardBuilder {
    root: PathBuf,
    policy: AbsolutePathPolicy,
}

impl PathGuard {
    /// Create a builder for ergonomic configuration of allowed roots.
    pub fn builder(root: PathBuf) -> PathGuardBuilder {
        PathGuardBuilder {
            root,
            policy: AbsolutePathPolicy::Reject,
        }
    }

    /// Create with explicit policy (back-compat + power users).
    pub fn new_with_policy(
        root: PathBuf,
        policy: AbsolutePathPolicy,
    ) -> Result<Self, ContainmentError> {
        let canon_root = safe_canonicalize(&root).map_err(|e| ContainmentError::Canonicalize {
            path: root.display().to_string(),
            source: e,
        })?;
        Ok(Self {
            root,
            canon_root,
            absolute_policy: policy,
        })
    }
}

impl PathGuardBuilder {
    /// Allow the system temporary directory (and common aliases such as `/tmp` on Unix).
    /// Uses `system_temp_directory_roots()` so that literal `/tmp/...` paths (common
    /// from agents, scripts, and LLM output) are allowed even on macOS where
    /// `std::env::temp_dir()` returns a `/var/folders/...` path and `/tmp` is a symlink
    /// to `/private/tmp`.
    /// Merges into existing policy if needed.
    pub fn allow_temp_directory(mut self) -> Self {
        let temps = system_temp_directory_roots();
        self.policy = match self.policy {
            AbsolutePathPolicy::Reject | AbsolutePathPolicy::AllowIfContained => {
                AbsolutePathPolicy::AllowAdditionalRoots(temps)
            }
            AbsolutePathPolicy::AllowAdditionalRoots(mut roots) => {
                for t in temps {
                    push_unique(&mut roots, t);
                }
                AbsolutePathPolicy::AllowAdditionalRoots(roots)
            }
        };
        self
    }

    /// Allow one or more additional trusted roots (e.g. scratch dirs).
    /// Merges into existing policy.
    pub fn allow_root(mut self, additional: impl Into<PathBuf>) -> Self {
        let extra = additional.into();
        self.policy = match self.policy {
            AbsolutePathPolicy::Reject | AbsolutePathPolicy::AllowIfContained => {
                AbsolutePathPolicy::AllowAdditionalRoots(vec![extra])
            }
            AbsolutePathPolicy::AllowAdditionalRoots(mut roots) => {
                push_unique(&mut roots, extra);
                AbsolutePathPolicy::AllowAdditionalRoots(roots)
            }
        };
        self
    }

    /// Build the `PathGuard`.
    pub fn build(self) -> Result<PathGuard, ContainmentError> {
        PathGuard::new_with_policy(self.root, self.policy)
    }
}

/// Reject `RootDir` and `Prefix` on a path classified as relative.
///
/// Negative `..` depth is not an escape by itself. `../proj/src` is inside a
/// workspace named `proj`, and a directory symlink can climb lexically
/// negative and still resolve inside. Real escapes fail `path_is_under`
/// after `canonicalize_or_ancestor` follows existing prefixes (#2466).
/// Do not lexically collapse `..` before that follow.
///
/// `root` is included in [`ContainmentError::Escaped`] so CLI `--contain`
/// and MCP errors name the workspace that was enforced.
fn reject_absolute_components(path: &str, p: &Path, root: &Path) -> Result<(), ContainmentError> {
    if p.components()
        .any(|component| matches!(component, Component::RootDir | Component::Prefix(_)))
    {
        return Err(ContainmentError::Escaped {
            path: path.to_string(),
            root: root.display().to_string(),
        });
    }
    Ok(())
}

/// Path to open, create, or back up.
///
/// `PathGuard` follows a directory symlink before it collapses `..`. A later
/// `create` or `copy` of the original spelling lets Windows collapse `..`
/// lexically and create the file outside the project. Spellings with no `..`
/// stay unchanged so a final symlink entry is not followed here.
pub(crate) fn path_for_io(path: &Path) -> std::io::Result<PathBuf> {
    if !path
        .components()
        .any(|component| matches!(component, Component::ParentDir))
    {
        return Ok(path.to_path_buf());
    }
    canonicalize_or_ancestor(path)
}

/// Like [`path_for_io`], but the final component is not followed.
///
/// Delete and rename unlink that entry. Resolving only the parent keeps a
/// symlink or junction name while still collapsing `..` after a directory
/// symlink.
pub(crate) fn path_for_io_entry(path: &Path) -> std::io::Result<PathBuf> {
    if !path
        .components()
        .any(|component| matches!(component, Component::ParentDir))
    {
        return Ok(path.to_path_buf());
    }
    let Some(name) = path.file_name() else {
        return path_for_io(path);
    };
    let Some(parent) = path.parent() else {
        return path_for_io(path);
    };
    Ok(path_for_io(parent)?.join(name))
}

/// Canonicalize a path, or if it doesn't exist, canonicalize the nearest
/// existing ancestor and append the remaining components.
///
/// Uses [`safe_canonicalize`] (dunce) so Windows UNC prefixes do not break
/// containment `starts_with` checks against the PathGuard root.
pub(crate) fn canonicalize_or_ancestor(path: &Path) -> std::io::Result<PathBuf> {
    // Rewrite //?/C:/... to C:\... before exists/canonicalize. Path::exists
    // accepts that spelling but dunce/std canonicalize can leave a form
    // that does not start_with a drive-letter root (#2320).
    let openable = prefer_openable_path(path);
    // Follow existing prefixes before collapsing `..`. Lexical pop of
    // `link/../x` would skip a symlink and let the kernel resolve `..`
    // from the target (#2466).
    let resolved = resolve_dotdot_following_existing(&openable)?;
    let path = resolved.as_path();

    if path.exists() {
        return safe_canonicalize(path);
    }
    // Walk up to the nearest existing ancestor.
    let mut ancestor = path;
    let mut tail_components = Vec::new();
    loop {
        match ancestor.parent() {
            Some(p) if p.exists() => {
                // Collect remaining components (the filename at each level).
                if let Some(file_name) = ancestor.file_name() {
                    tail_components.push(file_name.to_os_string());
                }
                let canon_ancestor = safe_canonicalize(p)?;
                // Rebuild the path by appending tail components in reverse.
                let mut result = canon_ancestor;
                for c in tail_components.into_iter().rev() {
                    result.push(c);
                }
                return Ok(result);
            }
            Some(p) => {
                if let Some(file_name) = ancestor.file_name() {
                    tail_components.push(file_name.to_os_string());
                }
                ancestor = p;
            }
            None => return safe_canonicalize(path),
        }
    }
}

/// Collapse `.` / `..` while following existing prefixes (including symlinks).
fn resolve_dotdot_following_existing(path: &Path) -> std::io::Result<PathBuf> {
    let mut current = PathBuf::new();
    for c in path.components() {
        match c {
            Component::Prefix(_) | Component::RootDir => current.push(c),
            Component::CurDir => {
                if current.as_os_str().is_empty() {
                    current.push(c);
                }
            }
            Component::ParentDir => {
                if current.as_os_str().is_empty() {
                    current.push(c);
                    continue;
                }
                if current.exists() {
                    current = safe_canonicalize(&current)?;
                    if let Some(parent) = current.parent() {
                        current = parent.to_path_buf();
                    }
                } else if !current.pop() {
                    current.push(c);
                }
            }
            Component::Normal(_) => current.push(c),
        }
    }
    if current.as_os_str().is_empty() {
        current.push(".");
    }
    Ok(current)
}

// Static assertions: all public API types must be Send + Sync.
const _: () = {
    fn _assert<T: Send + Sync>() {}
    let _ = _assert::<PathGuard>;
    let _ = _assert::<AbsolutePathPolicy>;
    let _ = _assert::<ContainmentError>;
    let _ = _assert::<FailedAllowRoot>;
};

#[cfg(test)]
#[path = "containment_tests.rs"]
mod tests;
