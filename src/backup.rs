//! Backup session management for undo safety net.
//!
//! size-waiver: accepted single-domain bulk (policy #1408). Session create,
//! path sanitization, list/restore/prune, and host restore helper are one
//! unit; tests co-located. Do not split for LOC alone (#1494 restore API).
//!
//! Before any `--apply` write, commands save the original content of each
//! affected file to `.patchloom/backups/<timestamp>/`. The `patchloom undo`
//! command restores the most recent (or a chosen) backup.

use anyhow::Context;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};
#[cfg(test)]
use std::sync::Condvar;
#[cfg(test)]
use std::sync::LazyLock;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::containment::PathGuard;

/// Directory name under the project root.
pub const BACKUP_DIR: &str = ".patchloom/backups";

/// Marker file in an external backup store (sessions live in that directory).
const STORE_MARKER: &str = ".patchloom-store";

/// Bytes written to [`STORE_MARKER`]. Listing treats a store as flat only
/// when the marker matches, so a project root is not scanned by accident.
const STORE_MARKER_BYTES: &[u8] = b"patchloom-backup-store\n";

struct BackupStoreFrame {
    id: u64,
    path: PathBuf,
    #[cfg(test)]
    owner: std::thread::ThreadId,
}

static BACKUP_STORE_IDS: AtomicU64 = AtomicU64::new(1);

// Lock `BACKUP_STORE_GATE`, then this mutex. Never wait while holding this mutex.
static BACKUP_STORE: Mutex<Vec<BackupStoreFrame>> = Mutex::new(Vec::new());

#[cfg(test)]
static BACKUP_STORE_GATE: LazyLock<Mutex<HashSet<std::thread::ThreadId>>> =
    LazyLock::new(|| Mutex::new(HashSet::new()));

#[cfg(test)]
static BACKUP_STORE_GATE_CV: Condvar = Condvar::new();

fn lock_backup_store() -> std::sync::MutexGuard<'static, Vec<BackupStoreFrame>> {
    BACKUP_STORE.lock().unwrap_or_else(|err| err.into_inner())
}

#[cfg(test)]
fn lock_backup_store_gate() -> std::sync::MutexGuard<'static, HashSet<std::thread::ThreadId>> {
    BACKUP_STORE_GATE
        .lock()
        .unwrap_or_else(|err| err.into_inner())
}

#[cfg(test)]
fn wait_backup_store_gate(
    gate: std::sync::MutexGuard<'static, HashSet<std::thread::ThreadId>>,
) -> std::sync::MutexGuard<'static, HashSet<std::thread::ThreadId>> {
    BACKUP_STORE_GATE_CV
        .wait(gate)
        .unwrap_or_else(|err| err.into_inner())
}

/// While this guard is alive, [`BackupSession::new`] writes sessions into
/// `store` when that directory is outside the project.
/// The store is visible to Apply on every thread while the guard is alive.
///
/// A store inside the project keeps `<project>/.patchloom/backups`. Bind the
/// guard for the whole apply (`let _hold = ...`). `let _ =` drops it
/// immediately. [`with_backup_store`] is the shorter form (#2791).
#[must_use = "the store applies only while this guard is alive; bind it with `let _hold`"]
pub struct BackupStoreGuard {
    id: u64,
}

impl BackupStoreGuard {
    /// Point later [`BackupSession::new`] calls at `store` while this guard is alive.
    pub fn install(store: &Path) -> Self {
        let id = BACKUP_STORE_IDS.fetch_add(1, Ordering::Relaxed);
        #[cfg(test)]
        {
            let owner = std::thread::current().id();
            let mut gate = lock_backup_store_gate();
            loop {
                let mut stack = lock_backup_store();
                if !stack.iter().any(|frame| frame.owner != owner) {
                    stack.push(BackupStoreFrame {
                        id,
                        path: store.to_path_buf(),
                        owner,
                    });
                    return Self { id };
                }
                drop(stack);
                gate = wait_backup_store_gate(gate);
            }
        }
        #[cfg(not(test))]
        {
            lock_backup_store().push(BackupStoreFrame {
                id,
                path: store.to_path_buf(),
            });
            Self { id }
        }
    }
}

impl Drop for BackupStoreGuard {
    fn drop(&mut self) {
        let id = self.id;
        #[cfg(test)]
        let gate = lock_backup_store_gate();
        {
            let mut stack = lock_backup_store();
            stack.retain(|frame| frame.id != id);
        }
        #[cfg(test)]
        {
            BACKUP_STORE_GATE_CV.notify_all();
            drop(gate);
        }
    }
}

/// Run `body` with backup sessions stored under `store`.
///
/// Apply calls [`BackupSession::new`]. This guard makes that write
/// `<store>/<timestamp>` when `store` is outside the project, and records
/// the project root in the session manifest. A store inside the project
/// keeps today's `.patchloom/backups` layout (#2791).
/// The store is visible to Apply on every thread while the guard is alive.
pub fn with_backup_store<T>(store: &Path, body: impl FnOnce() -> T) -> T {
    let _guard = BackupStoreGuard::install(store);
    body()
}

#[cfg(test)]
pub(crate) fn admit_backup_store_waiter(id: std::thread::ThreadId) {
    lock_backup_store_gate().insert(id);
}

#[cfg(test)]
pub(crate) fn release_backup_store_waiter(id: std::thread::ThreadId) {
    lock_backup_store_gate().remove(&id);
}

fn active_backup_store() -> Option<PathBuf> {
    #[cfg(not(test))]
    {
        return lock_backup_store().last().map(|frame| frame.path.clone());
    }
    #[cfg(test)]
    active_backup_store_for_tests()
}

#[cfg(test)]
fn active_backup_store_for_tests() -> Option<PathBuf> {
    let mut gate = lock_backup_store_gate();
    loop {
        let stack = lock_backup_store();
        let here = std::thread::current().id();
        let owns_newest = stack.last().is_some_and(|frame| frame.owner == here);
        let admitted = gate.contains(&here);
        if owns_newest || admitted || stack.is_empty() {
            return stack.last().map(|frame| frame.path.clone());
        }
        drop(stack);
        gate = wait_backup_store_gate(gate);
    }
}

/// Sidecar written only by [`BackupSession::finalize`].
///
/// Restore of `__external__*` paths requires this file so a forged
/// `manifest.json` (cloned repo or user `file.create`) cannot write
/// outside the workspace. The path must be a regular file (not a
/// symlink) whose contents are exactly [`ORIGIN_SIDECAR_BYTES`].
pub(crate) const ORIGIN_SIDECAR: &str = ".origin";

/// Bytes [`BackupSession::finalize`] writes to [`ORIGIN_SIDECAR`].
pub(crate) const ORIGIN_SIDECAR_BYTES: &[u8] = b"backup-session\n";

/// Maximum age in days before pruning old backups.
const PRUNE_DAYS: u64 = 7;

/// True when `path` is inside a `.patchloom/backups` tree (any ancestor).
///
/// Lexically normalizes `.` and `..` so `foo/../.patchloom/backups/x`
/// is still detected. The `.patchloom` and `backups` segments are
/// compared case-insensitively so `.PATCHLOOM/backups` on APFS cannot
/// write into the real store. User writers must not target this store.
pub fn is_under_backup_dir(path: &Path) -> bool {
    let needle: Vec<_> = Path::new(BACKUP_DIR)
        .components()
        .filter_map(|c| match c {
            Component::Normal(s) => Some(s.to_os_string()),
            _ => None,
        })
        .collect();
    if needle.is_empty() {
        return false;
    }
    let mut norm: Vec<std::ffi::OsString> = Vec::new();
    for c in path.components() {
        match c {
            Component::Prefix(_) | Component::RootDir => {}
            Component::CurDir => {}
            Component::ParentDir => {
                let _ = norm.pop();
            }
            Component::Normal(s) => norm.push(s.to_os_string()),
        }
    }
    norm.windows(needle.len()).any(|w| {
        w.iter()
            .zip(needle.iter())
            .all(|(got, want)| path_component_eq_ignore_ascii_case(got, want))
    })
}

fn path_component_eq_ignore_ascii_case(a: &OsStr, b: &OsStr) -> bool {
    match (a.to_str(), b.to_str()) {
        (Some(a), Some(b)) => a.eq_ignore_ascii_case(b),
        _ => a == b,
    }
}

/// Refuse a user write whose destination is under [`BACKUP_DIR`].
pub fn refuse_user_write_under_backup_dir(path: &Path) -> anyhow::Result<()> {
    if is_under_backup_dir(path) {
        return Err(crate::exit::InvalidInputError {
            msg: format!("refusing write under {BACKUP_DIR}: {}", path.display()),
        }
        .into());
    }
    Ok(())
}

/// Refuse declared operation paths that resolve under [`BACKUP_DIR`].
pub(crate) fn refuse_declared_paths_under_backup_dir(
    cwd: &Path,
    op: &crate::plan::Operation,
) -> anyhow::Result<()> {
    for p in op.declared_paths() {
        let joined = if Path::new(&p).is_absolute() {
            PathBuf::from(&p)
        } else {
            cwd.join(&p)
        };
        refuse_user_write_under_backup_dir(&joined)?;
    }
    Ok(())
}

/// A single file entry in the backup manifest.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestEntry {
    /// Relative path from the project root.
    pub path: String,
    /// What happened to this file.
    pub action: FileAction,
    /// When set, `path` is a rename dest and undo is `fs::rename` back to this
    /// source (directory rename; #2538). Old manifests omit the field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub renamed_from: Option<String>,
}

/// What the apply operation did to a file.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum FileAction {
    /// File existed and was modified; original content is backed up.
    Modified,
    /// File was newly created (no original to back up).
    Created,
    /// File was deleted; original content is backed up.
    Deleted,
}

/// The manifest for a backup session.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest {
    pub timestamp: String,
    pub entries: Vec<ManifestEntry>,
    /// Directories created by `create_dir_all` during commit. Removed on
    /// restore/undo when still empty (#2501).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub created_dirs: Vec<String>,
}

/// On-disk manifest. `project_root` is written only for an external store.
/// Restore uses it only when [`session_honors_recorded_root`] is true. An
/// in-project session ignores it. Old manifests omit the field.
#[derive(Serialize)]
struct ManifestOnDisk<'a> {
    #[serde(flatten)]
    manifest: &'a Manifest,
    #[serde(skip_serializing_if = "Option::is_none")]
    project_root: Option<String>,
}

#[derive(Deserialize)]
struct ManifestOnDiskOwned {
    #[serde(flatten)]
    manifest: Manifest,
    #[serde(default)]
    project_root: Option<String>,
}

/// Convert a file path into a safe relative path for use inside a backup session.
///
/// If the file is under the project root, returns the relative path. Otherwise,
/// strips the root `/` (or drive prefix on Windows) so the path can be safely
/// joined under the session directory without replacing it.
pub(crate) fn sanitize_rel_path(file_path: &Path, project_root: &Path) -> PathBuf {
    // Rewrite //?/C:/... to C:\... first. dunce::simplified only strips
    // \\?\ , so a forward-slash extended dest would otherwise land under
    // __external__///?/C:/... (invalid `?` component, OS 123).
    let openable = crate::containment::prefer_openable_path(file_path);
    // Strip Windows \\?\ so strip_prefix and drive-letter parsing work
    // when the caller passed a std::fs::canonicalize path (#1931).
    let file_path = dunce::simplified(&openable);
    let project_root_simple = dunce::simplified(project_root);
    if let Ok(rel) = file_path.strip_prefix(project_root_simple) {
        return rel.to_path_buf();
    }
    // 8.3 TEMP vs long path: canonicalize both so a followed symlink
    // target still strips (GHA Windows `C:\Users\RUNNER~1` vs
    // `C:\Users\runneradmin`).
    if let (Ok(file_c), Ok(root_c)) = (
        crate::containment::safe_canonicalize(&openable),
        crate::containment::safe_canonicalize(project_root),
    ) {
        let file_c = dunce::simplified(&file_c);
        let root_c = dunce::simplified(&root_c);
        if let Ok(rel) = file_c.strip_prefix(root_c) {
            return rel.to_path_buf();
        }
    }
    // File is outside the project root. Place it under __external__/ with
    // enough information to reconstruct the original absolute path on restore.
    let s = file_path.to_string_lossy();
    if let Some(rest) = s.strip_prefix('/') {
        // Unix absolute path: /tmp/foo -> __external__/tmp/foo
        PathBuf::from(format!("__external__/{rest}"))
    } else if s.len() >= 3
        && s.as_bytes()[1] == b':'
        && (s.as_bytes()[2] == b'\\' || s.as_bytes()[2] == b'/')
    {
        // Windows absolute path: C:\tmp\foo -> __external_C__/tmp/foo
        let drive = s.as_bytes()[0] as char;
        let rest = &s[3..];
        PathBuf::from(format!("__external_{drive}__/{rest}"))
    } else {
        // Relative path that couldn't be stripped (shouldn't normally happen).
        PathBuf::from(format!("__external__/{s}"))
    }
}

/// Monotonic counter to disambiguate backup sessions created in the same
/// nanosecond in one process (concurrent threads).
static SESSION_COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Session directory name: `{nanos}_{pid}_{seq}`.
///
/// `seq` is per-process. Parallel CLI subprocesses (integration tests
/// using `cargo_bin` against the same project root) each start `seq` at 0,
/// so nanos+seq alone can collide and overwrite another apply's backup.
fn new_session_id() -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let seq = SESSION_COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    format!("{}_{}_{}", now.as_nanos(), std::process::id(), seq)
}

/// Parse `{nanos}_{pid}_{seq}` or legacy `{nanos}_{seq}` for newest-first order.
///
/// Filename lexicographic sort is wrong: `{n}_99_0` > `{n}_1000_0` as
/// strings, so `undo` would treat the older pid as latest.
fn parse_session_id_parts(name: &str) -> (u128, u32, u64) {
    let mut parts = name.split('_');
    let nanos = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let mid = parts
        .next()
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(0);
    match parts.next().and_then(|s| s.parse::<u64>().ok()) {
        Some(seq) => (nanos, mid.min(u32::MAX as u64) as u32, seq),
        None => (nanos, 0, mid),
    }
}

/// Recency key: nanos, then directory mtime (same-nanos cross-process), then seq.
pub(crate) fn session_recency_key(
    session_dir: &Path,
    timestamp: &str,
) -> (u128, std::time::SystemTime, u64) {
    let (nanos, _pid, seq) = parse_session_id_parts(timestamp);
    let mtime = std::fs::metadata(session_dir)
        .and_then(|m| m.modified())
        .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
    (nanos, mtime, seq)
}

/// An active backup session that collects originals before writes.
pub struct BackupSession {
    session_dir: PathBuf,
    project_root: PathBuf,
    timestamp: String,
    entries: Vec<ManifestEntry>,
    created_dirs: Vec<String>,
    /// Project root written into manifest.json when the session is not under
    /// `<project>/.patchloom/backups`.
    recorded_project_root: Option<PathBuf>,
}

impl BackupSession {
    /// Start a new backup session under `<project_root>/.patchloom/backups`.
    ///
    /// Creates the session directory and prunes stale backups older than 7
    /// days. When [`BackupStoreGuard`] is installed and the store is outside
    /// `project_root`, the session is `<store>/<timestamp>` instead (#2791).
    pub fn new(project_root: &Path) -> anyhow::Result<Self> {
        let store = active_backup_store();
        Self::open(project_root, store.as_deref())
    }

    /// Start a session for `project_root` stored at `store`.
    ///
    /// `store` outside the project writes `<store>/<timestamp>` and records
    /// `project_root` in the manifest. `store` inside the project keeps
    /// `<project_root>/.patchloom/backups/<timestamp>` (#2791).
    pub fn with_store(project_root: &Path, store: &Path) -> anyhow::Result<Self> {
        Self::open(project_root, Some(store))
    }

    fn open(project_root: &Path, store: Option<&Path>) -> anyhow::Result<Self> {
        let timestamp = new_session_id();
        let external = match store {
            Some(store) if !store_is_inside_project(store, project_root) => {
                Some(store.to_path_buf())
            }
            _ => None,
        };
        let (session_parent, recorded_project_root) = if let Some(store) = external {
            std::fs::create_dir_all(&store)
                .with_context(|| format!("failed to create backup store {}", store.display()))?;
            let marker = store.join(STORE_MARKER);
            if std::fs::read(&marker).ok().as_deref() != Some(STORE_MARKER_BYTES) {
                std::fs::write(&marker, STORE_MARKER_BYTES)
                    .with_context(|| format!("failed to mark backup store {}", store.display()))?;
            }
            (store, Some(canonical_project_root(project_root)))
        } else {
            (project_root.join(BACKUP_DIR), None)
        };
        let session_dir = session_parent.join(&timestamp);
        std::fs::create_dir_all(&session_dir)
            .with_context(|| format!("failed to create backup dir {}", session_dir.display()))?;

        // Restrict backup directory to owner-only access so that backed-up
        // files with sensitive content are not world-readable.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&session_dir, std::fs::Permissions::from_mode(0o700));
        }

        // Best-effort prune of old backups; ignore errors.
        if recorded_project_root.is_some() {
            let _ = prune_backup_dir(&session_parent);
        } else {
            let _ = prune_old_backups(project_root);
        }

        Ok(Self {
            session_dir,
            project_root: project_root.to_path_buf(),
            timestamp,
            entries: Vec::new(),
            created_dirs: Vec::new(),
            recorded_project_root,
        })
    }

    /// Record a directory that commit is about to create with `create_dir_all`.
    pub fn record_created_dir(&mut self, dir_path: &Path) {
        let rel = sanitize_rel_path(dir_path, &self.project_root);
        let rel_str = rel.to_string_lossy().to_string();
        if self.created_dirs.iter().any(|p| p == &rel_str) {
            return;
        }
        self.created_dirs.push(rel_str);
    }

    /// Save the original content of a file before it is modified.
    /// If the file does not exist, records it as a "created" action.
    pub fn save_before_write(&mut self, file_path: &Path) -> anyhow::Result<()> {
        let openable = crate::containment::prefer_openable_path(file_path);
        // A relative backup path that still contains `..` is joined under the
        // session directory and can leave the project. Store the resolved file.
        let resolved = crate::containment::path_for_io(&openable)
            .with_context(|| format!("failed to resolve path {}", file_path.display()))?;
        let file_path = resolved.as_path();
        // Content writes through a symlink rewrite the regular target (#1230).
        // Record that target so undo restores the file, not the link (#2491).
        let record_path =
            regular_target_of_symlink(file_path).unwrap_or_else(|| file_path.to_path_buf());
        let rel = sanitize_rel_path(&record_path, &self.project_root);
        let rel_str = rel.to_string_lossy().to_string();

        // Skip duplicates (same file modified twice in one session).
        if self.entries.iter().any(|e| e.path == rel_str) {
            return Ok(());
        }

        if record_path.exists() {
            let backup_path = self.session_dir.join(&rel_str);
            if let Some(parent) = backup_path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            if crate::ops::file::is_regular_file_for_backup(&record_path) {
                std::fs::copy(&record_path, &backup_path).with_context(|| {
                    format!(
                        "failed to back up {} to {}",
                        record_path.display(),
                        backup_path.display()
                    )
                })?;
            } else {
                std::fs::write(&backup_path, b"").with_context(|| {
                    format!(
                        "writing empty backup marker for {} (special node)",
                        file_path.display()
                    )
                })?;
            }
            self.entries.push(ManifestEntry {
                path: rel_str,
                action: FileAction::Modified,
                renamed_from: None,
            });
        } else {
            self.entries.push(ManifestEntry {
                path: rel_str,
                action: FileAction::Created,
                renamed_from: None,
            });
        }

        Ok(())
    }

    /// Record a file that was deleted by the apply operation.
    pub fn save_before_delete(&mut self, file_path: &Path) -> anyhow::Result<()> {
        let openable = crate::containment::prefer_openable_path(file_path);
        // Same session-join rule as save_before_write. Keep the final entry
        // name so a symlink delete does not back up the target.
        let resolved = crate::containment::path_for_io_entry(&openable)
            .with_context(|| format!("failed to resolve path {}", file_path.display()))?;
        let file_path = resolved.as_path();
        let rel = sanitize_rel_path(file_path, &self.project_root);
        let rel_str = rel.to_string_lossy().to_string();

        if self.entries.iter().any(|e| e.path == rel_str) {
            return Ok(());
        }

        if file_path.exists() {
            let backup_path = self.session_dir.join(&rel_str);
            if let Some(parent) = backup_path.parent() {
                std::fs::create_dir_all(parent)
                    .with_context(|| format!("creating backup dir for {rel_str}"))?;
            }
            // Regular files: full byte backup. Symlinks / FIFO / socket / device:
            // empty marker only (fs::copy on FIFO blocks; symlink copy follows
            // target). Restore recreates an empty regular file — hosts that
            // need the special node type recreated must re-create it themselves
            // (#2087).
            if crate::ops::file::is_regular_file_for_backup(file_path) {
                std::fs::copy(file_path, &backup_path)
                    .with_context(|| format!("backing up {rel_str} before delete"))?;
            } else {
                std::fs::write(&backup_path, b"")
                    .with_context(|| format!("writing empty backup marker for {rel_str}"))?;
            }
        }

        self.entries.push(ManifestEntry {
            path: rel_str,
            action: FileAction::Deleted,
            renamed_from: None,
        });
        Ok(())
    }

    /// Record a directory rename so undo is `fs::rename` dest back to source (#2538).
    pub fn save_before_dir_rename(&mut self, src: &Path, dst: &Path) -> anyhow::Result<()> {
        let src_rel = sanitize_rel_path(src, &self.project_root)
            .to_string_lossy()
            .into_owned();
        let dst_rel = sanitize_rel_path(dst, &self.project_root)
            .to_string_lossy()
            .into_owned();
        if self.entries.iter().any(|e| e.path == dst_rel) {
            return Ok(());
        }
        self.entries.push(ManifestEntry {
            path: dst_rel,
            action: FileAction::Created,
            renamed_from: Some(src_rel),
        });
        Ok(())
    }

    /// Write the manifest and finalize the backup session.
    /// Returns `None` if no files were backed up.
    pub fn finalize(self) -> anyhow::Result<Option<String>> {
        if self.entries.is_empty() && self.created_dirs.is_empty() {
            // Clean up empty session directory.
            let _ = std::fs::remove_dir(&self.session_dir);
            return Ok(None);
        }

        let manifest = Manifest {
            timestamp: self.timestamp.clone(),
            entries: self.entries,
            created_dirs: self.created_dirs,
        };

        let manifest_path = self.session_dir.join("manifest.json");
        let json = serde_json::to_string_pretty(&ManifestOnDisk {
            manifest: &manifest,
            project_root: self
                .recorded_project_root
                .as_ref()
                .map(|root| root.to_string_lossy().into_owned()),
        })?;
        std::fs::write(&manifest_path, json)
            .with_context(|| format!("failed to write manifest {}", manifest_path.display()))?;

        let origin_path = self.session_dir.join(ORIGIN_SIDECAR);
        std::fs::write(&origin_path, ORIGIN_SIDECAR_BYTES)
            .with_context(|| format!("failed to write session origin {}", origin_path.display()))?;

        Ok(Some(self.timestamp))
    }
}

/// Back up files, write new content atomically, and finalize the backup session.
/// All originals are saved before any writes begin, ensuring consistency.
///
/// Each element is `(path, content, policy)` where `path` is the file to write,
/// `content` is the new file content, and `policy` controls write transformations.
pub fn backup_write_files(
    cwd: &Path,
    files: &[(&Path, &str, &crate::write::WritePolicy)],
) -> anyhow::Result<()> {
    let mut session = BackupSession::new(cwd)?;
    for &(path, _, _) in files {
        session.save_before_write(path)?;
    }
    // Finalize (write manifest) BEFORE performing writes so the backup is
    // discoverable even if a write fails mid-batch, allowing `patchloom undo`
    // to restore the partially-modified files.
    let backup_ts = session.finalize()?;

    let write_result: anyhow::Result<()> = (|| {
        for &(path, content, policy) in files {
            crate::write::atomic_write(path, content, policy)?;
        }
        Ok(())
    })();

    if let Err(e) = write_result {
        // Auto-restore on partial write failure; surface typed fail-restore
        // so hosts peel session via `backup_session_from_error` (#2127 residual).
        let Some(ts) = backup_ts else {
            return Err(e);
        };
        let mutation_msg = e.to_string();
        return match restore_session(cwd, &ts) {
            Ok(_) => Err(crate::exit::MutationAfterBackupError::restored(ts, mutation_msg).into()),
            Err(restore_err) => Err(crate::exit::MutationAfterBackupError::restore_failed(
                ts,
                restore_err.to_string(),
                mutation_msg,
            )
            .into()),
        };
    }
    Ok(())
}

/// Walk `path` and its parent directories for roots that contain `.patchloom/backups`.
///
/// Returns project roots (directories that own a `.patchloom/backups` child),
/// nearest first. When `path` is a file, the walk starts at its parent.
/// When `path` is a directory, the walk starts at `path` itself.
///
/// The walk is **uncapped** (climbs to the filesystem root). That matches the
/// common embedder undo helper; contrast [`list_sessions_under`] which caps
/// ancestor depth via [`ListSessionsOptions::max_depth`]. An empty
/// `.patchloom/backups` directory still counts as a root (presence of the
/// directory, not non-empty sessions).
///
/// Embedders use this for undo/restore discovery without reimplementing the
/// parent walk or hard-coding [`BACKUP_DIR`] (#1934). Prefer
/// [`list_sessions_under`] when you need session manifests under a known root;
/// this helper only answers "where are backup directories?" along the ancestor chain.
pub fn find_backup_roots(path: &Path) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    let mut current = if path.is_dir() {
        path.to_path_buf()
    } else {
        path.parent().unwrap_or(path).to_path_buf()
    };
    loop {
        let backup_dir = current.join(BACKUP_DIR);
        if backup_dir.is_dir() {
            roots.push(current.clone());
        }
        if !current.pop() {
            break;
        }
    }
    roots
}

/// List available backup sessions, most recent first.
///
/// Pass a project root, or an external store from [`BackupSession::with_store`]
/// or [`with_backup_store`]. An external store lists `<store>/<timestamp>`
/// (#2791). A `.patchloom/backups` directory inside that store does not
/// change the listing root.
///
/// Session directories without a readable `manifest.json` (or with corrupt
/// JSON) are omitted. This helper does not print. CLI `undo --list` puts
/// listing warnings on the JSON envelope or a `--jsonl` trailer.
pub fn list_sessions(project_root: &Path) -> anyhow::Result<Vec<Manifest>> {
    let (sessions, _warnings) = collect_listed_sessions(project_root)?;
    Ok(sessions)
}

/// Warning when a session directory has no `manifest.json`.
fn missing_manifest_warning(session_dir: &Path) -> String {
    format!(
        "warning: backup session {} has no manifest.json",
        session_dir.display()
    )
}

/// Warning when `manifest.json` exists but cannot be read.
fn unreadable_manifest_warning(manifest_path: &Path, err: &impl std::fmt::Display) -> String {
    format!(
        "warning: unreadable backup manifest {}: {err}",
        manifest_path.display()
    )
}

/// Warning when `manifest.json` is not valid session JSON.
fn corrupted_manifest_warning(manifest_path: &Path, err: &impl std::fmt::Display) -> String {
    format!(
        "warning: corrupted backup manifest {}: {err}",
        manifest_path.display()
    )
}

/// Collect sessions plus listing warnings (missing/corrupt/unreadable
/// manifests, dropped `read_dir` dirents). Does not print.
fn collect_listed_sessions(project_root: &Path) -> anyhow::Result<(Vec<Manifest>, Vec<String>)> {
    let Some(backup_dir) = backup_listing_dir(project_root) else {
        return Ok((Vec::new(), Vec::new()));
    };
    if !backup_dir.exists() {
        return Ok((Vec::new(), Vec::new()));
    }

    let mut warnings = Vec::new();
    let mut dropped_dirents = 0usize;
    let mut entries: Vec<_> = std::fs::read_dir(&backup_dir)?
        .filter_map(|e| match e {
            Ok(ent) => Some(ent),
            Err(_) => {
                dropped_dirents += 1;
                None
            }
        })
        .filter(|e| e.path().is_dir())
        .collect();
    if dropped_dirents > 0 {
        warnings.push(format!(
            "warning: skipped {dropped_dirents} unreadable backup dirent(s) under {}",
            backup_dir.display()
        ));
    }

    entries.sort_by(|a, b| {
        let ka = session_recency_key(&a.path(), &a.file_name().to_string_lossy());
        let kb = session_recency_key(&b.path(), &b.file_name().to_string_lossy());
        kb.cmp(&ka)
    });

    let marked_store = is_store_marker(&backup_dir);
    let mut sessions = Vec::new();
    for entry in entries {
        let session_dir = entry.path();
        let dir_id = entry.file_name().to_string_lossy().into_owned();
        // `.patchloom` is the nested container, not a flat session id.
        if marked_store
            && path_component_eq_ignore_ascii_case(OsStr::new(&dir_id), OsStr::new(".patchloom"))
        {
            continue;
        }
        if let Err(reason) = validate_session_id(&dir_id) {
            warnings.push(format!(
                "warning: backup session {} has an invalid directory name ({reason})",
                session_dir.display()
            ));
            continue;
        }
        let manifest_path = session_dir.join("manifest.json");
        if !manifest_path.exists() {
            warnings.push(missing_manifest_warning(&session_dir));
            continue;
        }
        let content = match std::fs::read_to_string(&manifest_path) {
            Ok(content) => content,
            Err(e) => {
                warnings.push(unreadable_manifest_warning(&manifest_path, &e));
                continue;
            }
        };
        match serde_json::from_str::<Manifest>(&content) {
            Ok(manifest) => {
                if manifest.timestamp != dir_id {
                    warnings.push(format!(
                        "warning: backup session {dir_id} manifest timestamp {:?} does not match the directory name",
                        manifest.timestamp
                    ));
                    continue;
                }
                sessions.push(manifest);
            }
            Err(e) => warnings.push(corrupted_manifest_warning(&manifest_path, &e)),
        }
    }

    Ok((sessions, warnings))
}

/// Options for [`list_sessions_under`] (#1688).
#[derive(Debug, Clone)]
pub struct ListSessionsOptions {
    /// Also search ancestor directories of `project_root` for `.patchloom/backups`.
    pub ancestors: bool,
    /// Also search descendants for nested `.patchloom/backups` (default true).
    pub descendants: bool,
    /// Max directory depth for descendant walks (default 8).
    pub max_depth: Option<usize>,
}

impl Default for ListSessionsOptions {
    fn default() -> Self {
        Self {
            ancestors: false,
            descendants: true,
            max_depth: Some(8),
        }
    }
}

/// One backup root plus its sessions (newest first), for nested monorepo layouts (#1688).
#[derive(Debug, Clone)]
pub struct SessionListing {
    /// Directory that contains `.patchloom/backups` (the project root for that tree).
    pub project_root: PathBuf,
    /// Sessions under that root, newest first.
    pub sessions: Vec<Manifest>,
    /// Missing, unreadable, or corrupt manifests under this root.
    ///
    /// Empty when every session dir had a readable `manifest.json`.
    /// Callers that print (CLI `undo --list`) own the eprint; this helper
    /// does not eprint, so hosts can put warnings on JSON instead of
    /// dropping them as stderr-only.
    pub warnings: Vec<String>,
}

/// List backup sessions under `project_root`, optionally walking nested crates.
///
/// Library Apply stores sessions under each file's parent tree, so monorepo
/// edits may create `crates/foo/.patchloom/backups/` while the workspace root
/// only has its own backups. Agent hosts use this helper instead of
/// reimplementing nested discovery.
///
/// A root is included when it has usable sessions **or** listing warnings
/// (missing/corrupt/unreadable `manifest.json`). Warnings live on
/// [`SessionListing::warnings`]; this function does not eprint. Use
/// [`list_sessions`] when the caller wants stderr warnings and only
/// usable manifests.
pub fn list_sessions_under(
    project_root: &Path,
    opts: &ListSessionsOptions,
) -> anyhow::Result<Vec<SessionListing>> {
    let mut roots: Vec<PathBuf> = Vec::new();
    roots.push(project_root.to_path_buf());

    if opts.ancestors {
        // Cap ancestor walk so hosts cannot accidentally walk to filesystem root
        // on deep absolute paths (same budget as descendant max_depth default).
        let ancestor_cap = opts.max_depth.unwrap_or(8).max(1);
        let mut cur = project_root.parent();
        let mut walked = 0usize;
        while let Some(p) = cur {
            if walked >= ancestor_cap {
                break;
            }
            roots.push(p.to_path_buf());
            walked += 1;
            cur = p.parent();
        }
    }

    if opts.descendants {
        let max_depth = opts.max_depth.unwrap_or(8);
        collect_descendant_backup_roots(project_root, max_depth, 0, &mut roots)?;
    }

    // Dedupe while preserving order.
    let mut seen = std::collections::HashSet::new();
    let mut unique_roots = Vec::new();
    for r in roots {
        if seen.insert(r.clone()) {
            unique_roots.push(r);
        }
    }

    let mut out = Vec::new();
    for root in unique_roots {
        // Need warning strings on the listing (CLI undo --json / jsonl).
        // list_sessions drops them.
        let (sessions, warnings) = collect_listed_sessions(&root)?;
        if !sessions.is_empty() || !warnings.is_empty() {
            out.push(SessionListing {
                project_root: root,
                sessions,
                warnings,
            });
        }
    }

    // Global newest-first using the same recency key as list_sessions.
    out.sort_by(|a, b| {
        let ka = a.sessions.first().map(|s| {
            session_recency_key(
                &a.project_root.join(BACKUP_DIR).join(&s.timestamp),
                &s.timestamp,
            )
        });
        let kb = b.sessions.first().map(|s| {
            session_recency_key(
                &b.project_root.join(BACKUP_DIR).join(&s.timestamp),
                &s.timestamp,
            )
        });
        kb.cmp(&ka)
    });
    Ok(out)
}

fn collect_descendant_backup_roots(
    dir: &Path,
    max_depth: usize,
    depth: usize,
    out: &mut Vec<PathBuf>,
) -> anyhow::Result<()> {
    if depth >= max_depth {
        return Ok(());
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Ok(());
    };
    for entry in entries.filter_map(|e| e.ok()) {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let name = entry.file_name();
        let name = name.to_string_lossy();
        // Skip heavy / VCS / backup dirs themselves.
        if matches!(
            name.as_ref(),
            ".git" | "target" | "node_modules" | ".patchloom" | "dist" | "build" | ".venv"
        ) {
            continue;
        }
        let backup = path.join(BACKUP_DIR);
        if backup.is_dir() {
            out.push(path.clone());
        }
        collect_descendant_backup_roots(&path, max_depth, depth + 1, out)?;
    }
    Ok(())
}

/// Restore a single path from the most recent backup session that contains it.
///
/// Used by agent hosts for post-Apply validate/revert recipes (#1494): Apply an
/// edit, run a host validator, and on failure call this helper to put the file
/// back without re-implementing backup layout.
///
/// Restores **only** the requested path (exact match), not sibling entries in
/// the same session. Prefer [`restore_path_from_session`] when the host already
/// knows the session timestamp.
///
/// Returns `true` if a backup entry was found and restored, `false` if no
/// session had the path.
pub fn restore_path_from_latest_backup(project_root: &Path, path: &Path) -> anyhow::Result<bool> {
    let sessions = list_sessions(project_root)?;
    // Match the same relative form used when writing the manifest. Exact
    // match only: bare file-name matching would restore the wrong session
    // when two paths share a basename under the same project root.
    // An external store records the project root in the manifest. Sanitize
    // against that root, not the store, or `a.txt` never matches (#2791).
    for manifest in &sessions {
        let session_dir = session_dir_under_backup(project_root, &manifest.timestamp)?;
        let (full, recorded) = load_session_manifest(&session_dir, &manifest.timestamp)?;
        let root = project_root_for_restore(project_root, &session_dir, recorded.as_deref())?;
        let hit = manifest_has_path(&full.entries, path, &root);
        if hit {
            return restore_path_from_session(project_root, &manifest.timestamp, path);
        }
    }
    Ok(false)
}

/// Restore one path from a specific backup session (exact path match only).
///
/// `project_root` may be the project or an external backup store (#2791).
///
/// Unlike [`restore_session`], sibling files in the same session are left
/// untouched. Missing session is an error; session present but path absent
/// returns `Ok(false)`.
///
/// See #1660.
pub fn restore_path_from_session(
    project_root: &Path,
    session_timestamp: &str,
    path: &Path,
) -> anyhow::Result<bool> {
    restore_path_from_session_with_guard(project_root, session_timestamp, path, None)
}

/// Like [`restore_path_from_session`], with optional [`PathGuard`].
pub fn restore_path_from_session_with_guard(
    project_root: &Path,
    session_timestamp: &str,
    path: &Path,
    guard: Option<&PathGuard>,
) -> anyhow::Result<bool> {
    let session_dir = session_dir_under_backup(project_root, session_timestamp)?;
    let (manifest, recorded) = load_session_manifest(&session_dir, session_timestamp)?;
    let project_root_buf =
        project_root_for_restore(project_root, &session_dir, recorded.as_deref())?;
    let project_root = project_root_buf.as_path();

    let Some(entry) = find_manifest_entry(&manifest.entries, path, project_root) else {
        return Ok(false);
    };

    check_restore_policy(
        project_root,
        &session_dir,
        &entry.path,
        entry.renamed_from.is_some(),
        guard,
    )?;
    if let Some((deleted, other)) = case_only_partner_entries(&manifest.entries, entry)
        && restore_live_case_only_pair(project_root, &session_dir, deleted, other)?
    {
        return Ok(true);
    }
    let target = resolve_restore_path(project_root, &entry.path);

    match entry.action {
        FileAction::Modified => {
            let backup = session_dir.join(&entry.path);
            if !backup.exists() {
                // Entry listed but blob gone: fail closed (not "path not in session").
                return Err(crate::exit::InvalidInputError {
                    msg: format!(
                        "backup session {session_timestamp} is incomplete for {}; modified backup blob missing",
                        entry.path
                    ),
                }
                .into());
            }
            ensure_restore_parent_dir(&target, &entry.path)?;
            refuse_restore_onto_non_regular(&target, &entry.path)?;
            std::fs::copy(&backup, &target)
                .with_context(|| format!("restoring modified file {}", entry.path))?;
            Ok(true)
        }
        FileAction::Created => {
            if let Some(from) = entry.renamed_from.as_deref() {
                let src = resolve_restore_path(project_root, from);
                return undo_recorded_dir_rename(&target, &src, &entry.path, from);
            }
            refuse_restore_onto_non_regular(&target, &entry.path)?;
            if target.exists() {
                std::fs::remove_file(&target)
                    .with_context(|| format!("removing created file {} during undo", entry.path))?;
                Ok(true)
            } else {
                Ok(false)
            }
        }
        FileAction::Deleted => {
            let backup = session_dir.join(&entry.path);
            if !backup.exists() {
                return Err(crate::exit::InvalidInputError {
                    msg: format!(
                        "backup session {session_timestamp} is incomplete for {}; deleted backup blob missing",
                        entry.path
                    ),
                }
                .into());
            }
            ensure_restore_parent_dir(&target, &entry.path)?;
            refuse_restore_onto_non_regular(&target, &entry.path)?;
            std::fs::copy(&backup, &target)
                .with_context(|| format!("restoring deleted file {}", entry.path))?;
            Ok(true)
        }
    }
}

/// Spellings that may name one manifest row.
///
/// A write through a symlink stores the regular target. Restore of the link
/// path has to try that target or it returns false and leaves the edit.
/// A spelling that contains `..` keeps only the resolved file. The unresolved
/// path is not a hit: on Windows canonicalize collapses it onto a different
/// file before the symlink is followed (#2812).
fn push_spelling(out: &mut Vec<String>, spelling: String) {
    if !out.iter().any(|existing| existing == &spelling) {
        out.push(spelling);
    }
}

fn same_manifest_path(spelling: &str, entry_path: &str) -> bool {
    spelling.replace('\\', "/") == entry_path.replace('\\', "/")
}

fn spelling_has_parent_dir(path: &Path) -> bool {
    path.components()
        .any(|component| matches!(component, Component::ParentDir))
}

fn path_spellings(path: &Path, project_root: &Path) -> Vec<String> {
    let joined = if path.is_relative() {
        project_root.join(path)
    } else {
        path.to_path_buf()
    };
    // `..` is resolved from the project join, not from the process cwd.
    if spelling_has_parent_dir(path) || spelling_has_parent_dir(&joined) {
        return resolved_dotdot_spellings(&joined, project_root);
    }
    let mut out = vec![
        sanitize_rel_path(path, project_root)
            .to_string_lossy()
            .into_owned(),
        path.to_string_lossy().into_owned(),
    ];
    if let Some(target) = regular_target_of_symlink(path) {
        push_spelling(
            &mut out,
            sanitize_rel_path(&target, project_root)
                .to_string_lossy()
                .into_owned(),
        );
    }
    if path.is_relative() {
        push_spelling(&mut out, joined.to_string_lossy().into_owned());
    }
    out
}

fn resolved_dotdot_spellings(joined: &Path, project_root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let openable = crate::containment::prefer_openable_path(joined);
    let Ok(resolved) = crate::containment::path_for_io(&openable) else {
        return out;
    };
    let content_path = regular_target_of_symlink(&resolved).unwrap_or(resolved);
    push_resolved_spelling(&mut out, &content_path, project_root);
    if let Ok(entry) = crate::containment::path_for_io_entry(&openable) {
        push_resolved_spelling(&mut out, &entry, project_root);
    }
    out
}

fn push_resolved_spelling(out: &mut Vec<String>, path: &Path, project_root: &Path) {
    let sanitized = sanitize_rel_path(path, project_root);
    if spelling_has_parent_dir(&sanitized) {
        return;
    }
    push_spelling(out, sanitized.to_string_lossy().replace('\\', "/"));
}

fn manifest_has_path(entries: &[ManifestEntry], path: &Path, project_root: &Path) -> bool {
    let spells = path_spellings(path, project_root);
    entries
        .iter()
        .any(|entry| spells.iter().any(|s| same_manifest_path(s, &entry.path)))
}

pub(crate) fn find_manifest_entry<'a>(
    entries: &'a [ManifestEntry],
    path: &Path,
    project_root: &Path,
) -> Option<&'a ManifestEntry> {
    let spells = path_spellings(path, project_root);
    entries
        .iter()
        .find(|entry| spells.iter().any(|s| same_manifest_path(s, &entry.path)))
}

/// Undo a directory rename recorded as Created + `renamed_from`.
///
/// A case-only rename on a case-insensitive volume leaves both names in
/// place. `!src.exists()` is false then, so the rename still has to run.
fn undo_recorded_dir_rename(
    target: &Path,
    src: &Path,
    dest_rel: &str,
    from_rel: &str,
) -> anyhow::Result<bool> {
    let case_only = target.exists()
        && same_case_insensitive_file(target, src)
        && is_case_only_path_pair(dest_rel, from_rel);
    if (target.exists() && !src.exists()) || case_only {
        std::fs::rename(target, src)
            .with_context(|| format!("undo directory rename {dest_rel} -> {from_rel}"))?;
        return Ok(true);
    }
    Ok(false)
}

fn is_case_only_path_pair(a: &str, b: &str) -> bool {
    let pa = Path::new(a);
    let pb = Path::new(b);
    pa.parent() == pb.parent()
        && pa.file_name().is_some()
        && pa.file_name() != pb.file_name()
        && pa.file_name().map(|n| n.to_ascii_lowercase())
            == pb.file_name().map(|n| n.to_ascii_lowercase())
}

fn same_case_insensitive_file(a: &Path, b: &Path) -> bool {
    match (
        crate::containment::safe_canonicalize(a),
        crate::containment::safe_canonicalize(b),
    ) {
        (Ok(ca), Ok(cb)) => ca == cb,
        _ => false,
    }
}

/// `(Deleted, Modified|Created)` pair for a case-only rename, if present.
fn case_only_partner_entries<'a>(
    entries: &'a [ManifestEntry],
    entry: &'a ManifestEntry,
) -> Option<(&'a ManifestEntry, &'a ManifestEntry)> {
    match entry.action {
        FileAction::Deleted => {
            let other = entries.iter().find(|o| {
                matches!(o.action, FileAction::Modified | FileAction::Created)
                    && is_case_only_path_pair(&entry.path, &o.path)
            })?;
            Some((entry, other))
        }
        FileAction::Modified | FileAction::Created => {
            let deleted = entries.iter().find(|d| {
                matches!(d.action, FileAction::Deleted)
                    && is_case_only_path_pair(&d.path, &entry.path)
            })?;
            Some((deleted, entry))
        }
    }
}

/// Rename the live case-insensitive entry back to `deleted.path`, then copy
/// the Deleted blob so later edits of the new name do not survive undo.
fn restore_live_case_only_pair(
    project_root: &Path,
    session_dir: &Path,
    deleted: &ManifestEntry,
    other: &ManifestEntry,
) -> anyhow::Result<bool> {
    let original = resolve_restore_path(project_root, &deleted.path);
    let current = resolve_restore_path(project_root, &other.path);
    if !current.exists() || !same_case_insensitive_file(&original, &current) {
        return Ok(false);
    }
    refuse_restore_onto_non_regular(&original, &deleted.path)?;
    crate::ops::file::rename_or_copy(&current, &original).with_context(|| {
        format!(
            "restoring case-only name {} -> {}",
            other.path, deleted.path
        )
    })?;
    let blob = session_dir.join(&deleted.path);
    if blob.exists() {
        std::fs::copy(&blob, &original)
            .with_context(|| format!("restoring deleted file {}", deleted.path))?;
    }
    Ok(true)
}

/// Restore a specific backup session, returning the number of files restored.
///
/// `project_root` may be the project or an external backup store. A marked
/// external store still restores into the recorded absolute project root
/// (#2791). An in-project session ignores manifest `project_root` and uses
/// the caller root. A missing, empty, or relative recorded root on a marked
/// store is `invalid_input`.
///
/// Uncontained (no [`PathGuard`]). Legitimate `__external__*` entries from a
/// real [`BackupSession`] still restore. Use
/// [`restore_session_with_guard`] for `--contain` / MCP / library hosts.
pub fn restore_session(project_root: &Path, timestamp: &str) -> anyhow::Result<usize> {
    restore_session_with_guard(project_root, timestamp, None)
}

/// Restore a backup session, refusing targets outside `guard` when set.
///
/// With a guard: `__external__*` and any resolved path outside the workspace
/// are rejected before any write or delete. Without a guard, `__external__*`
/// still requires [`ORIGIN_SIDECAR`] (written only by [`BackupSession`]).
pub fn restore_session_with_guard(
    project_root: &Path,
    timestamp: &str,
    guard: Option<&PathGuard>,
) -> anyhow::Result<usize> {
    let session_dir = session_dir_under_backup(project_root, timestamp)?;
    let (manifest, recorded) = load_session_manifest(&session_dir, timestamp)?;
    let project_root_buf =
        project_root_for_restore(project_root, &session_dir, recorded.as_deref())?;
    let project_root = project_root_buf.as_path();

    // Phase 1: validate all entries and required blobs before any mutation so
    // a missing blob cannot leave a half-undone tree.
    let mut missing: Vec<String> = Vec::new();
    for entry in &manifest.entries {
        check_restore_policy(
            project_root,
            &session_dir,
            &entry.path,
            entry.renamed_from.is_some(),
            guard,
        )?;
        if let Some(from) = entry.renamed_from.as_deref() {
            check_restore_policy(project_root, &session_dir, from, true, guard)?;
        }
        match entry.action {
            FileAction::Modified | FileAction::Deleted => {
                let backup = session_dir.join(&entry.path);
                if !backup.exists() {
                    let kind = match entry.action {
                        FileAction::Modified => "modified",
                        FileAction::Deleted => "deleted",
                        FileAction::Created => unreachable!(),
                    };
                    missing.push(format!("{} ({kind} backup blob missing)", entry.path));
                }
            }
            FileAction::Created => {}
        }
    }
    // Directories recorded by create_dir_all are not manifest entries.
    // The same policy as file paths: `..`, untrusted `__external__*`, and
    // a guard that follows symlinks. skip_dest_kind so a real directory
    // is not refused as a non-file before undo removes it.
    for rel in &manifest.created_dirs {
        check_restore_policy(project_root, &session_dir, rel, true, guard)?;
    }
    if !missing.is_empty() {
        return Err(crate::exit::InvalidInputError {
            msg: format!(
                "backup session {timestamp} is incomplete; not removing session. Missing: {}",
                missing.join("; ")
            ),
        }
        .into());
    }
    classify_restore_write_dests(project_root, &manifest)?;

    // Phase 2: apply restores only after every required blob exists.
    let mut restored = 0;
    // Case-only rename records Deleted(old) + Modified/Created(new) for the
    // same directory entry on NTFS/APFS. Copy-restore leaves the new casing
    // in place (#2345). Rename the live entry back, then skip both rows.
    let mut skip = HashSet::new();
    for (i, deleted) in manifest.entries.iter().enumerate() {
        if !matches!(deleted.action, FileAction::Deleted) {
            continue;
        }
        for (j, other) in manifest.entries.iter().enumerate() {
            if i == j
                || !matches!(other.action, FileAction::Modified | FileAction::Created)
                || !is_case_only_path_pair(&deleted.path, &other.path)
            {
                continue;
            }
            if restore_live_case_only_pair(project_root, &session_dir, deleted, other)? {
                skip.insert(i);
                skip.insert(j);
                restored += 1;
                break;
            }
        }
    }
    for (idx, entry) in manifest.entries.iter().enumerate() {
        if skip.contains(&idx) {
            continue;
        }
        let target = resolve_restore_path(project_root, &entry.path);
        match entry.action {
            FileAction::Modified => {
                let backup = session_dir.join(&entry.path);
                ensure_restore_parent_dir(&target, &entry.path)?;
                refuse_restore_onto_non_regular(&target, &entry.path)?;
                std::fs::copy(&backup, &target)
                    .with_context(|| format!("restoring modified file {}", entry.path))?;
                restored += 1;
            }
            FileAction::Created => {
                if let Some(from) = entry.renamed_from.as_deref() {
                    let src = resolve_restore_path(project_root, from);
                    if undo_recorded_dir_rename(&target, &src, &entry.path, from)? {
                        restored += 1;
                    }
                    continue;
                }
                // File was newly created by the apply; remove it if still present.
                // Already gone is fine (idempotent undo of create).
                refuse_restore_onto_non_regular(&target, &entry.path)?;
                if target.exists() {
                    std::fs::remove_file(&target).with_context(|| {
                        format!("removing created file {} during undo", entry.path)
                    })?;
                    restored += 1;
                }
            }
            FileAction::Deleted => {
                let backup = session_dir.join(&entry.path);
                ensure_restore_parent_dir(&target, &entry.path)?;
                refuse_restore_onto_non_regular(&target, &entry.path)?;
                std::fs::copy(&backup, &target)
                    .with_context(|| format!("restoring deleted file {}", entry.path))?;
                restored += 1;
            }
        }
    }

    // Innermost first so nested create_dir_all trees unwind (#2501).
    let mut created_dirs = manifest.created_dirs;
    created_dirs.sort_by_key(|p| std::cmp::Reverse(p.len()));
    for rel in created_dirs {
        let target = resolve_restore_path(project_root, &rel);
        if target.is_dir() {
            match std::fs::remove_dir(&target) {
                Ok(()) => {
                    restored += 1;
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(_) => {
                    // Still has entries (or not empty); leave it.
                }
            }
        }
    }

    Ok(restored)
}

/// Remove a consumed backup session directory so subsequent `undo` calls
/// reach older sessions instead of replaying the same one.
///
/// `project_root` may be the project or an external backup store (#2791).
pub fn remove_session(project_root: &Path, timestamp: &str) -> anyhow::Result<()> {
    let session_dir = session_dir_under_backup(project_root, timestamp)?;
    if session_dir.is_dir() {
        std::fs::remove_dir_all(&session_dir)
            .with_context(|| format!("removing consumed backup session {timestamp}"))?;
    }
    Ok(())
}

/// Session directory names are the id. Reject path-shaped or mismatched ids
/// so `join` cannot escape `.patchloom/backups/` (#2468).
fn validate_session_id(timestamp: &str) -> Result<(), String> {
    if timestamp.is_empty() || crate::containment::is_blank_path(timestamp) {
        return Err("empty".into());
    }
    let path = Path::new(timestamp);
    if path.is_absolute() {
        return Err("absolute path".into());
    }
    if timestamp.contains('/') || timestamp.contains('\\') {
        return Err("contains a path separator".into());
    }
    let mut comps = path.components();
    match comps.next() {
        Some(std::path::Component::Normal(_)) if comps.next().is_none() => Ok(()),
        _ => Err("must be a single directory name".into()),
    }
}

fn session_dir_under_backup(root_or_store: &Path, timestamp: &str) -> anyhow::Result<PathBuf> {
    validate_session_id(timestamp).map_err(|reason| {
        anyhow::Error::new(crate::exit::InvalidInputError {
            msg: format!("invalid backup session id '{timestamp}': {reason}"),
        })
    })?;
    if let Some(found) = find_existing_session(root_or_store, timestamp)? {
        return Ok(found);
    }
    contained_session_dir(&root_or_store.join(BACKUP_DIR), timestamp, root_or_store)
}

/// Why `__external__*` restore must not trust this session.
///
/// Distinguishes missing sidecar, non-regular (symlink or other), unreadable,
/// and wrong bytes. `None` means a regular `.origin` with the expected bytes.
/// `Path::is_file` is not used: it follows symlinks.
fn session_origin_untrusted_reason(session_dir: &Path) -> Option<String> {
    let origin = session_dir.join(ORIGIN_SIDECAR);
    match std::fs::symlink_metadata(&origin) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            Some(format!("missing {ORIGIN_SIDECAR}"))
        }
        Err(e) => Some(format!("unreadable {ORIGIN_SIDECAR}: {e}")),
        Ok(meta) if meta.file_type().is_symlink() => {
            Some("not a regular file (symlink)".to_string())
        }
        Ok(meta) if meta.file_type().is_file() => match std::fs::read(&origin) {
            Ok(bytes) if bytes == ORIGIN_SIDECAR_BYTES => None,
            Ok(_) => Some(format!("wrong bytes in {ORIGIN_SIDECAR}")),
            Err(e) => Some(format!("unreadable {ORIGIN_SIDECAR}: {e}")),
        },
        Ok(_) => Some("not a regular file".to_string()),
    }
}

/// If `path` is a symlink to a regular file, return the canonical target.
/// Dangling links, symlink-to-dir, and FIFO stay `None` (#2491).
fn regular_target_of_symlink(path: &Path) -> Option<PathBuf> {
    let meta = std::fs::symlink_metadata(path).ok()?;
    if !meta.file_type().is_symlink() {
        return None;
    }
    let target = crate::containment::safe_canonicalize(path).ok()?;
    if crate::ops::file::is_regular_file_for_backup(&target) {
        Some(target)
    } else {
        None
    }
}

/// Restore must not follow a dest symlink (or write onto a directory /
/// FIFO / other special node). Missing dest is fine; only a regular
/// file (or no entry) may be copied or unlinked.
fn refuse_restore_onto_non_regular(
    target: &Path,
    entry_path: &str,
) -> Result<(), crate::exit::InvalidInputError> {
    use crate::ops::file::{PathEntryKind, classify_path_entry};
    match classify_path_entry(target) {
        PathEntryKind::Missing | PathEntryKind::RegularFile => Ok(()),
        PathEntryKind::RealDirectory | PathEntryKind::Special => {
            Err(crate::exit::InvalidInputError {
                msg: format!(
                    "refusing restore onto non-regular destination (symlink or special file): {entry_path}"
                ),
            })
        }
    }
}

fn is_external_manifest_path(entry_path: &str) -> bool {
    if entry_path == "__external__" || entry_path.starts_with("__external__/") {
        return true;
    }
    entry_path.starts_with("__external_")
        && entry_path.len() > 14
        && entry_path
            .as_bytes()
            .get(11)
            .is_some_and(|b| b.is_ascii_alphabetic())
        && entry_path[12..].starts_with("__/")
}

/// Path traversal, untrusted `__external__*`, and contained restore policy.
fn check_restore_policy(
    project_root: &Path,
    session_dir: &Path,
    entry_path: &str,
    skip_dest_kind: bool,
    guard: Option<&PathGuard>,
) -> anyhow::Result<()> {
    validate_restore_path(entry_path)?;
    let external = is_external_manifest_path(entry_path);
    if external && let Some(reason) = session_origin_untrusted_reason(session_dir) {
        return Err(crate::exit::InvalidInputError {
            msg: format!(
                "refusing external restore from untrusted session ({reason}): {entry_path}"
            ),
        }
        .into());
    }
    let target = resolve_restore_path(project_root, entry_path);
    if let Some(g) = guard {
        if external {
            return Err(crate::fallback::EditError::guard_rejected(format!(
                "contained restore refuses paths outside the project root: {entry_path}"
            )));
        }
        g.check_path(&target.to_string_lossy())
            .map_err(crate::fallback::EditError::guard_rejected)?;
    }
    if !skip_dest_kind {
        refuse_restore_onto_non_regular(&target, entry_path)?;
    }
    Ok(())
}

/// Reject internal manifest paths that would escape the project root via
/// `..` traversal. Uses a syntactic depth check so it works regardless of
/// whether the target path exists on disk (#386).
fn validate_restore_path(entry_path: &str) -> anyhow::Result<()> {
    let mut depth: i32 = 0;
    for component in Path::new(entry_path).components() {
        match component {
            std::path::Component::ParentDir => {
                depth -= 1;
                if depth < 0 {
                    return Err(anyhow::Error::new(crate::exit::InvalidInputError {
                        msg: format!("restore path escapes project root: {entry_path}"),
                    }));
                }
            }
            std::path::Component::Normal(_) => {
                depth += 1;
            }
            std::path::Component::CurDir => {}
            _ => {
                return Err(anyhow::Error::new(crate::exit::InvalidInputError {
                    msg: format!("unexpected path component in restore path: {entry_path}"),
                }));
            }
        }
    }
    Ok(())
}

/// Classify dest kind for restore writes.
///
/// Created-file undo only deletes the dest and does not mkdir parents,
/// but a symlink/dir dest is still `invalid_input` (same as apply).
/// Preview and apply share this so dest-dir / dest-symlink refuse is
/// not apply-only.
pub(crate) fn classify_restore_write_dests(
    project_root: &Path,
    manifest: &Manifest,
) -> Result<(), crate::exit::InvalidInputError> {
    for entry in &manifest.entries {
        if entry.renamed_from.is_some() {
            continue;
        }
        let target = resolve_restore_path(project_root, &entry.path);
        refuse_restore_onto_non_regular(&target, &entry.path)?;
    }
    Ok(())
}

/// Create missing directories for a restore write.
fn ensure_restore_parent_dir(target: &Path, entry_path: &str) -> anyhow::Result<()> {
    if let Some(parent) = target.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("creating parent dir for restore target {entry_path}"))?;
    }
    Ok(())
}

/// Resolve the restore target path from a manifest entry.
///
/// Paths starting with `__external__/` were backed up from outside the project
/// root (Unix). Paths starting with `__external_X__/` carry a Windows drive
/// letter. Both are reconstructed back to their original absolute location.
fn resolve_restore_path(project_root: &Path, entry_path: &str) -> PathBuf {
    if let Some(rest) = entry_path.strip_prefix("__external__/") {
        // Unix external path: __external__/tmp/foo -> /tmp/foo
        PathBuf::from(format!("/{rest}"))
    } else if entry_path.starts_with("__external_")
        && entry_path.len() > 14
        && entry_path
            .as_bytes()
            .get(11)
            .is_some_and(|b| b.is_ascii_alphabetic())
        && entry_path[12..].starts_with("__/")
    {
        // Windows external path: __external_C__/tmp/foo -> C:\tmp\foo
        let drive = entry_path.as_bytes()[11] as char;
        let rest = &entry_path[15..];
        PathBuf::from(format!("{drive}:\\{rest}"))
    } else {
        project_root.join(entry_path)
    }
}

fn canonical_project_root(project_root: &Path) -> PathBuf {
    let opened = crate::containment::prefer_openable_path(project_root);
    if let Ok(canon) = crate::containment::safe_canonicalize(&opened) {
        return dunce::simplified(&canon).to_path_buf();
    }
    dunce::simplified(&opened).to_path_buf()
}

fn simplified_path(path: &Path) -> PathBuf {
    let opened = crate::containment::prefer_openable_path(path);
    // A missing store must use the same ancestor walk as containment.
    // Canonicalizing only when the path exists compares a long project
    // path with the lexical store path (`/tmp` vs `/private/tmp`, or a
    // not-yet-created directory inside the project).
    if let Ok(canon) = crate::containment::canonicalize_or_ancestor(&opened) {
        return dunce::simplified(&canon).to_path_buf();
    }
    dunce::simplified(&opened).to_path_buf()
}

/// True when `store` is the project or a directory inside it.
fn store_is_inside_project(store: &Path, project: &Path) -> bool {
    let store = simplified_path(store);
    let project = simplified_path(project);
    store == project || store.starts_with(&project)
}

fn is_store_marker(dir: &Path) -> bool {
    std::fs::read(dir.join(STORE_MARKER)).ok().as_deref() == Some(STORE_MARKER_BYTES)
}

/// Marked external stores list `<store>/<timestamp>`. A nested
/// `.patchloom/backups` inside that store is not the listing root.
/// Unmarked directories still list `<root>/.patchloom/backups` when it exists.
fn backup_listing_dir(root_or_store: &Path) -> Option<PathBuf> {
    if is_store_marker(root_or_store) {
        return Some(root_or_store.to_path_buf());
    }
    let nested = root_or_store.join(BACKUP_DIR);
    if nested.is_dir() {
        return Some(nested);
    }
    None
}

fn load_session_manifest(
    session_dir: &Path,
    timestamp: &str,
) -> anyhow::Result<(Manifest, Option<String>)> {
    let manifest_path = session_dir.join("manifest.json");
    let content = std::fs::read_to_string(&manifest_path).with_context(|| {
        format!(
            "no backup session found for {timestamp} (use `patchloom undo --list` to see available sessions)"
        )
    })?;
    let on_disk: ManifestOnDiskOwned = serde_json::from_str(&content)
        .with_context(|| format!("parsing backup manifest for session {timestamp}"))?;
    Ok((on_disk.manifest, on_disk.project_root))
}

fn project_root_for_restore(
    root_or_store: &Path,
    session_dir: &Path,
    recorded: Option<&str>,
) -> anyhow::Result<PathBuf> {
    if session_honors_recorded_root(session_dir) {
        absolute_recorded_root(recorded)
    } else {
        Ok(root_or_store.to_path_buf())
    }
}

fn session_honors_recorded_root(session_dir: &Path) -> bool {
    // In-project layout wins even if somebody dropped `.patchloom-store`
    // into `.patchloom/backups`. `is_under_backup_dir` is the existing
    // case-insensitive `.patchloom` + `backups` check.
    if is_under_backup_dir(session_dir) {
        return false;
    }
    session_dir.parent().is_some_and(is_store_marker)
}

fn absolute_recorded_root(recorded: Option<&str>) -> anyhow::Result<PathBuf> {
    let Some(raw) = recorded else {
        return Err(crate::exit::InvalidInputError {
            msg: "external backup store session is missing project_root".to_string(),
        }
        .into());
    };
    let path = Path::new(raw);
    if raw.is_empty() || path.is_relative() {
        return Err(crate::exit::InvalidInputError {
            msg: format!(
                "external backup store session project_root must be an absolute path, got {raw:?}"
            ),
        }
        .into());
    }
    Ok(path.to_path_buf())
}

fn contained_session_dir(
    backup_dir: &Path,
    timestamp: &str,
    root_or_store: &Path,
) -> anyhow::Result<PathBuf> {
    let session_dir = backup_dir.join(timestamp);
    if session_dir
        .parent()
        .is_none_or(|parent| parent != backup_dir)
    {
        return Err(crate::exit::InvalidInputError {
            msg: format!(
                "backup session '{timestamp}' is not under {}",
                backup_dir.display()
            ),
        }
        .into());
    }
    if session_dir.exists() {
        let backup_canon = crate::containment::safe_canonicalize(backup_dir)
            .unwrap_or_else(|_| backup_dir.to_path_buf());
        let session_canon = crate::containment::safe_canonicalize(&session_dir)
            .unwrap_or_else(|_| session_dir.clone());
        if session_canon == backup_canon
            || !session_canon.starts_with(&backup_canon)
            || session_canon == root_or_store
        {
            return Err(crate::exit::InvalidInputError {
                msg: format!("backup session '{timestamp}' resolves outside the backup directory"),
            }
            .into());
        }
    }
    Ok(session_dir)
}

fn find_existing_session(root_or_store: &Path, timestamp: &str) -> anyhow::Result<Option<PathBuf>> {
    let mut parents = Vec::new();
    parents.push(root_or_store.join(BACKUP_DIR));
    // Flat <store>/<id> sessions exist only in a marked external store.
    // An unmarked project child with manifest.json is not a session (#2802).
    if is_store_marker(root_or_store) {
        parents.push(root_or_store.to_path_buf());
    }
    if let Some(store) = active_backup_store()
        && store != root_or_store
        && !store_is_inside_project(&store, root_or_store)
    {
        parents.push(store);
    }
    for parent in parents {
        if parent.join(timestamp).join("manifest.json").is_file() {
            return Ok(Some(contained_session_dir(
                &parent,
                timestamp,
                root_or_store,
            )?));
        }
    }
    Ok(None)
}

/// Prune backup sessions older than 7 days.
///
/// Uses the creation timestamp embedded in the session directory name
/// (nanoseconds since UNIX epoch) instead of filesystem mtime, which can
/// be updated by file operations like `patchloom undo`.
pub fn prune_old_backups(project_root: &Path) -> anyhow::Result<usize> {
    prune_backup_dir(&project_root.join(BACKUP_DIR))
}

fn prune_backup_dir(backup_dir: &Path) -> anyhow::Result<usize> {
    if !backup_dir.exists() {
        return Ok(0);
    }

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let max_age = std::time::Duration::from_secs(PRUNE_DAYS * 24 * 60 * 60);

    let mut pruned = 0;
    for entry in std::fs::read_dir(backup_dir)?.filter_map(|e| e.ok()) {
        let name = entry.file_name();
        let dir_name = name.to_string_lossy();
        // Session directories are named "{nanos}_{pid}_{seq}" (older
        // sessions were "{nanos}_{seq}"). Parse the nanos prefix.
        if let Some(nanos_str) = dir_name.split('_').next()
            && let Ok(nanos) = nanos_str.parse::<u128>()
        {
            // Compare using u128 nanos directly to avoid u128→u64 truncation.
            let now_nanos = now.as_nanos();
            let age_nanos = now_nanos.saturating_sub(nanos);
            let max_age_nanos = max_age.as_nanos();
            if age_nanos > max_age_nanos {
                let _ = std::fs::remove_dir_all(entry.path());
                pruned += 1;
            }
        }
    }

    Ok(pruned)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn session_id_includes_pid_and_is_unique() {
        let dir = TempDir::new().unwrap();
        let a = BackupSession::new(dir.path()).unwrap();
        let b = BackupSession::new(dir.path()).unwrap();
        assert_ne!(a.timestamp, b.timestamp);
        let pid = std::process::id().to_string();
        let a_parts: Vec<&str> = a.timestamp.split('_').collect();
        let b_parts: Vec<&str> = b.timestamp.split('_').collect();
        assert_eq!(a_parts.len(), 3, "expected nanos_pid_seq: {}", a.timestamp);
        assert_eq!(a_parts[1], pid);
        assert_eq!(b_parts[1], pid);
        assert_ne!(a_parts[2], b_parts[2]);
    }

    #[test]
    fn backup_and_restore_modified_file() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.txt");
        std::fs::write(&file, "original content").unwrap();

        // Create backup session and save the original.
        let mut session = BackupSession::new(dir.path()).unwrap();
        session.save_before_write(&file).unwrap();
        let ts = session.finalize().unwrap().unwrap();

        // Simulate modification.
        std::fs::write(&file, "modified content").unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "modified content");

        // Restore.
        let restored = restore_session(dir.path(), &ts).unwrap();
        assert_eq!(restored, 1);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "original content");
    }

    #[test]
    fn backup_and_restore_created_file() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("new.txt");

        // File doesn't exist yet.
        let mut session = BackupSession::new(dir.path()).unwrap();
        session.save_before_write(&file).unwrap();
        let ts = session.finalize().unwrap().unwrap();

        // Simulate creation.
        std::fs::write(&file, "new content").unwrap();
        assert!(file.exists());

        // Restore should delete the file.
        let restored = restore_session(dir.path(), &ts).unwrap();
        assert_eq!(restored, 1);
        assert!(!file.exists());
    }

    #[test]
    fn backup_and_restore_deleted_file() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("doomed.txt");
        std::fs::write(&file, "doomed content").unwrap();

        let mut session = BackupSession::new(dir.path()).unwrap();
        session.save_before_delete(&file).unwrap();
        let ts = session.finalize().unwrap().unwrap();

        // Simulate deletion.
        std::fs::remove_file(&file).unwrap();
        assert!(!file.exists());

        // Restore should recreate the file.
        let restored = restore_session(dir.path(), &ts).unwrap();
        assert_eq!(restored, 1);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "doomed content");
    }

    fn on_disk_file_name(path: &Path) -> Option<String> {
        let parent = path.parent()?;
        let want = path.file_name()?;
        std::fs::read_dir(parent)
            .ok()?
            .filter_map(|e| e.ok())
            .find_map(|e| {
                let name = e.file_name();
                if name.eq_ignore_ascii_case(want) {
                    Some(name.to_string_lossy().into_owned())
                } else {
                    None
                }
            })
    }

    fn fs_is_case_insensitive(dir: &Path) -> bool {
        let probe = dir.join("CaseProbe-2345.tmp");
        let _ = std::fs::remove_file(&probe);
        if std::fs::write(&probe, b"x").is_err() {
            return false;
        }
        let folded = dir.join("caseprobe-2345.tmp");
        let same = folded.exists()
            && crate::containment::safe_canonicalize(&probe).ok()
                == crate::containment::safe_canonicalize(&folded).ok();
        let _ = std::fs::remove_file(&probe);
        same
    }

    /// Case-only rename backup is Deleted(old) + Modified(new) on the same
    /// NTFS/APFS file. Undo must restore the original directory-entry case.
    #[test]
    fn restore_case_only_rename_pair_restores_original_casing() {
        let dir = TempDir::new().unwrap();
        if !fs_is_case_insensitive(dir.path()) {
            return;
        }
        let original = dir.path().join("Hello.txt");
        std::fs::write(&original, "payload\n").unwrap();
        let mut session = BackupSession::new(dir.path()).unwrap();
        session.save_before_delete(&original).unwrap();
        session
            .save_before_write(&dir.path().join("hello.txt"))
            .unwrap();
        let ts = session.finalize().unwrap().unwrap();
        crate::ops::file::rename_or_copy(&original, &dir.path().join("hello.txt")).unwrap();
        assert_eq!(on_disk_file_name(&original).as_deref(), Some("hello.txt"));
        std::fs::write(dir.path().join("hello.txt"), "edited\n").unwrap();

        let restored = restore_session(dir.path(), &ts).unwrap();
        assert_eq!(restored, 1, "case-only pair is one logical restore");
        assert_eq!(on_disk_file_name(&original).as_deref(), Some("Hello.txt"));
        assert_eq!(std::fs::read_to_string(&original).unwrap(), "payload\n");
    }

    #[test]
    fn restore_path_case_only_rename_restores_original_casing() {
        let dir = TempDir::new().unwrap();
        if !fs_is_case_insensitive(dir.path()) {
            return;
        }
        let original = dir.path().join("Hello.txt");
        std::fs::write(&original, "payload\n").unwrap();
        let mut session = BackupSession::new(dir.path()).unwrap();
        session.save_before_delete(&original).unwrap();
        session
            .save_before_write(&dir.path().join("hello.txt"))
            .unwrap();
        let ts = session.finalize().unwrap().unwrap();
        crate::ops::file::rename_or_copy(&original, &dir.path().join("hello.txt")).unwrap();
        std::fs::write(dir.path().join("hello.txt"), "edited\n").unwrap();

        let ok = restore_path_from_session(dir.path(), &ts, &dir.path().join("hello.txt")).unwrap();
        assert!(ok);
        assert_eq!(on_disk_file_name(&original).as_deref(), Some("Hello.txt"));
        assert_eq!(std::fs::read_to_string(&original).unwrap(), "payload\n");
    }

    /// Case-only directory rename is one Created row. On a case-insensitive
    /// volume both names exist, and undo must still restore the original case.
    #[test]
    fn restore_case_only_dir_rename_restores_original_casing() {
        let dir = TempDir::new().unwrap();
        if !fs_is_case_insensitive(dir.path()) {
            return;
        }
        let original = dir.path().join("HelloDir");
        std::fs::create_dir(&original).unwrap();
        std::fs::write(original.join("f.txt"), "keep\n").unwrap();
        let renamed = dir.path().join("hellodir");
        let mut session = BackupSession::new(dir.path()).unwrap();
        session.save_before_dir_rename(&original, &renamed).unwrap();
        let ts = session.finalize().unwrap().unwrap();
        std::fs::rename(&original, &renamed).unwrap();
        assert_eq!(on_disk_file_name(&original).as_deref(), Some("hellodir"));

        let restored = restore_session(dir.path(), &ts).unwrap();
        assert_eq!(restored, 1, "directory case must count as restored");
        assert_eq!(on_disk_file_name(&original).as_deref(), Some("HelloDir"));
        assert_eq!(
            std::fs::read_to_string(dir.path().join("HelloDir").join("f.txt")).unwrap(),
            "keep\n"
        );
    }

    #[test]
    fn restore_path_from_latest_backup_follows_symlink_to_target() {
        let dir = TempDir::new().unwrap();
        let target = dir.path().join("target.txt");
        let link = dir.path().join("link.txt");
        std::fs::write(&target, "orig").unwrap();
        if !try_symlink_file(&target, &link) {
            return;
        }
        let mut session = BackupSession::new(dir.path()).unwrap();
        session.save_before_write(&link).unwrap();
        let ts = session.finalize().unwrap().unwrap();
        std::fs::write(&target, "changed").unwrap();

        let ok = restore_path_from_latest_backup(dir.path(), &link).unwrap();
        assert!(ok, "link path must match the stored target");
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "orig");
        assert!(
            link.symlink_metadata().unwrap().file_type().is_symlink(),
            "undo must not replace the link entry"
        );
        let _ = ts;
    }

    fn try_symlink_dir(target: &Path, link: &Path) -> bool {
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(target, link).is_ok()
        }
        #[cfg(windows)]
        {
            std::os::windows::fs::symlink_dir(target, link).is_ok()
        }
        #[cfg(not(any(unix, windows)))]
        {
            let _ = (target, link);
            false
        }
    }

    #[test]
    fn path_spellings_windows_dotdot_does_not_match_lexical_file() {
        let dir = TempDir::new().unwrap();
        let proj = dir.path().join("proj");
        let nested = proj.join("dir").join("nested");
        std::fs::create_dir_all(&nested).unwrap();
        let lexical = proj.join("file.txt");
        let resolved = proj.join("dir").join("file.txt");
        std::fs::write(&lexical, "lexical").unwrap();
        std::fs::write(&resolved, "resolved").unwrap();
        let sub = proj.join("sub");
        if !try_symlink_dir(&nested, &sub) {
            return;
        }
        let abs = proj.join("sub").join("..").join("file.txt");
        let entries = vec![
            ManifestEntry {
                path: "file.txt".into(),
                action: FileAction::Modified,
                renamed_from: None,
            },
            ManifestEntry {
                path: "dir/file.txt".into(),
                action: FileAction::Modified,
                renamed_from: None,
            },
        ];
        let abs_spells = path_spellings(&abs, &proj);
        let rel_spells = path_spellings(Path::new("sub/../file.txt"), &proj);
        let hit = find_manifest_entry(&entries, &abs, &proj);
        let hit_path = hit.map(|entry| entry.path.replace('\\', "/"));
        assert_eq!(
            hit_path.as_deref(),
            Some("dir/file.txt"),
            "abs {abs_spells:?} rel {rel_spells:?}"
        );
        assert!(
            rel_spells.iter().all(|spelling| !spelling.contains("..")),
            "relative dotdot spellings must be the resolved file, got {rel_spells:?}"
        );
        assert!(
            !rel_spells
                .iter()
                .any(|spelling| spelling.replace('\\', "/") == "file.txt"),
            "relative dotdot spellings must not include file.txt: {rel_spells:?}"
        );
    }

    #[test]
    fn restore_latest_dotdot_skips_newer_lexical_session() {
        let dir = TempDir::new().unwrap();
        let proj = dir.path().join("proj");
        let nested = proj.join("dir").join("nested");
        std::fs::create_dir_all(&nested).unwrap();
        let lexical = proj.join("file.txt");
        let resolved = proj.join("dir").join("file.txt");
        std::fs::write(&lexical, "lexical").unwrap();
        std::fs::write(&resolved, "resolved").unwrap();
        let sub = proj.join("sub");
        if !try_symlink_dir(&nested, &sub) {
            return;
        }
        // Newer session's only row is the unresolved `..` spelling. Older
        // session has the resolved file. Undo must not restore the lexical row.
        write_dotdot_session(&proj, "2000_1_1", "sub/../file.txt", "lexical-backup");
        write_dotdot_session(&proj, "1000_1_0", "dir/file.txt", "resolved");
        std::fs::write(&lexical, "lexical-dirty").unwrap();
        std::fs::write(&resolved, "dirty").unwrap();
        let abs = proj.join("sub").join("..").join("file.txt");
        let ok = restore_path_from_latest_backup(&proj, &abs).unwrap();
        assert!(ok, "older dir/file.txt session must match");
        assert_eq!(std::fs::read_to_string(&resolved).unwrap(), "resolved");
        assert_eq!(std::fs::read_to_string(&lexical).unwrap(), "lexical-dirty");
    }

    fn write_dotdot_session(proj: &Path, ts: &str, entry_path: &str, bytes: &str) {
        let session_dir = proj.join(BACKUP_DIR).join(ts);
        let blob = session_dir.join(entry_path);
        if let Some(parent) = blob.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(&blob, bytes).unwrap();
        let manifest = Manifest {
            timestamp: ts.to_string(),
            entries: vec![ManifestEntry {
                path: entry_path.to_string(),
                action: FileAction::Modified,
                renamed_from: None,
            }],
            created_dirs: Vec::new(),
        };
        std::fs::write(
            session_dir.join("manifest.json"),
            serde_json::to_string(&manifest).unwrap(),
        )
        .unwrap();
    }

    fn try_symlink_file(target: &Path, link: &Path) -> bool {
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(target, link).is_ok()
        }
        #[cfg(windows)]
        {
            std::os::windows::fs::symlink_file(target, link).is_ok()
        }
        #[cfg(not(any(unix, windows)))]
        {
            let _ = (target, link);
            false
        }
    }

    /// `save_before_write` must not `fs::copy` a FIFO (blocks forever).
    #[cfg(unix)]
    #[test]
    fn save_before_write_fifo_empty_marker_no_hang() {
        use std::process::Command as StdCommand;
        use std::time::{Duration, Instant};

        let dir = TempDir::new().unwrap();
        let fifo = dir.path().join("pipe.fifo");
        let status = StdCommand::new("mkfifo")
            .arg(&fifo)
            .status()
            .expect("mkfifo available on unix CI");
        assert!(status.success());

        let mut session = BackupSession::new(dir.path()).unwrap();
        let start = Instant::now();
        session
            .save_before_write(&fifo)
            .expect("FIFO write backup must not hang");
        assert!(
            start.elapsed() < Duration::from_secs(2),
            "save_before_write on FIFO took {:?}",
            start.elapsed()
        );
        let ts = session.finalize().unwrap().unwrap();
        let marker = dir
            .path()
            .join(".patchloom/backups")
            .join(&ts)
            .join("pipe.fifo");
        assert!(marker.exists());
        assert_eq!(std::fs::read(&marker).unwrap(), b"");
    }

    #[test]
    fn restore_incomplete_session_errors_and_keeps_session() {
        // Missing Modified backup blob must fail closed (not silently skip and
        // delete the session), so agents can still recover via manual copy.
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("keep.txt");
        std::fs::write(&file, "original").unwrap();

        let mut session = BackupSession::new(dir.path()).unwrap();
        session.save_before_write(&file).unwrap();
        let ts = session.finalize().unwrap().unwrap();

        // Corrupt: remove the backup blob but leave the manifest entry.
        let backup_blob = dir
            .path()
            .join(".patchloom/backups")
            .join(&ts)
            .join("keep.txt");
        assert!(backup_blob.exists(), "precondition: backup blob exists");
        std::fs::remove_file(&backup_blob).unwrap();

        std::fs::write(&file, "mutated").unwrap();
        let err = restore_session(dir.path(), &ts).unwrap_err();
        let msg = err.to_string();
        assert!(
            msg.contains("incomplete") && msg.contains("keep.txt"),
            "expected incomplete-session error, got: {msg}"
        );
        // Session must remain so a second undo attempt or manual recovery works.
        let sessions = list_sessions(dir.path()).unwrap();
        assert!(
            sessions.iter().any(|s| s.timestamp == ts),
            "incomplete restore must not remove the session"
        );
        // Disk left as-is (mutated content not partially restored).
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "mutated");
    }

    #[test]
    fn list_sessions_missing_manifest_warns_instead_of_silent_skip() {
        let dir = TempDir::new().unwrap();
        let session_dir = dir.path().join(BACKUP_DIR).join("incomplete-no-manifest");
        std::fs::create_dir_all(&session_dir).unwrap();

        let (sessions, warnings) = collect_listed_sessions(dir.path()).unwrap();
        assert!(
            sessions.is_empty(),
            "dir without manifest is not a usable session: {sessions:?}"
        );
        assert_eq!(
            warnings,
            vec![missing_manifest_warning(&session_dir)],
            "list must warn instead of pretending zero sessions"
        );
        assert_eq!(
            warnings[0],
            format!(
                "warning: backup session {} has no manifest.json",
                session_dir.display()
            )
        );

        // Public list still succeeds and stays silent (warnings stay on
        // collect_listed_sessions).
        assert!(list_sessions(dir.path()).unwrap().is_empty());
    }

    #[test]
    fn list_sessions_corrupt_manifest_warns_instead_of_silent_skip() {
        let dir = TempDir::new().unwrap();
        let session_dir = dir.path().join(BACKUP_DIR).join("corrupt-manifest");
        std::fs::create_dir_all(&session_dir).unwrap();
        let manifest_path = session_dir.join("manifest.json");
        std::fs::write(&manifest_path, "not-json").unwrap();

        let (sessions, warnings) = collect_listed_sessions(dir.path()).unwrap();
        assert!(sessions.is_empty(), "corrupt JSON is not a usable session");
        assert_eq!(warnings.len(), 1, "got: {warnings:?}");
        assert!(
            warnings[0].starts_with(&format!(
                "warning: corrupted backup manifest {}",
                manifest_path.display()
            )),
            "corrupt list must name the file, got: {}",
            warnings[0]
        );
    }

    #[test]
    fn list_sessions_rejects_forged_dotdot_timestamp() {
        let dir = TempDir::new().unwrap();
        let session_dir = dir.path().join(BACKUP_DIR).join("1789_1_0");
        std::fs::create_dir_all(&session_dir).unwrap();
        std::fs::write(
            session_dir.join("manifest.json"),
            r#"{"timestamp":"../..","entries":[]}"#,
        )
        .unwrap();

        let (sessions, warnings) = collect_listed_sessions(dir.path()).unwrap();
        assert!(
            sessions.is_empty(),
            "forged timestamp must not be listed as a session id: {sessions:?}"
        );
        assert!(
            warnings
                .iter()
                .any(|w| w.contains("timestamp") || w.contains("1789_1_0")),
            "mismatch must be warned, got: {warnings:?}"
        );
    }

    #[test]
    fn remove_session_does_not_delete_project_child_with_manifest() {
        let dir = TempDir::new().unwrap();
        let notes = dir.path().join("notes");
        std::fs::create_dir_all(&notes).unwrap();
        std::fs::write(notes.join("manifest.json"), r#"{ "name": "notes" }"#).unwrap();
        std::fs::write(notes.join("keep.txt"), "keep").unwrap();
        remove_session(dir.path(), "notes").unwrap();
        assert_eq!(
            std::fs::read_to_string(notes.join("keep.txt")).unwrap(),
            "keep"
        );

        write_named_session(dir.path(), "real-session");
        remove_session(dir.path(), "real-session").unwrap();
        assert!(!dir.path().join(BACKUP_DIR).join("real-session").exists());
        assert_eq!(
            std::fs::read_to_string(notes.join("keep.txt")).unwrap(),
            "keep"
        );

        write_named_session(dir.path(), "notes");
        remove_session(dir.path(), "notes").unwrap();
        assert!(!dir.path().join(BACKUP_DIR).join("notes").exists());
        assert_eq!(
            std::fs::read_to_string(notes.join("keep.txt")).unwrap(),
            "keep"
        );
    }

    #[test]
    fn remove_session_refuses_parent_escape() {
        let dir = TempDir::new().unwrap();
        let marker = dir.path().join("keep.txt");
        std::fs::write(&marker, "keep").unwrap();
        std::fs::create_dir_all(dir.path().join(BACKUP_DIR).join("real_session")).unwrap();

        let err = remove_session(dir.path(), "../..").unwrap_err();
        assert!(
            marker.exists(),
            "forged session id must not remove_dir_all the project root"
        );
        assert_eq!(std::fs::read_to_string(&marker).unwrap(), "keep");
        assert!(
            err.to_string().contains("session") || crate::exit::is_invalid_input(&err),
            "got: {err}"
        );
    }

    #[test]
    fn restore_session_refuses_parent_escape() {
        let dir = TempDir::new().unwrap();
        let marker = dir.path().join("keep.txt");
        std::fs::write(&marker, "keep").unwrap();
        std::fs::create_dir_all(dir.path().join(BACKUP_DIR)).unwrap();

        let err = restore_session(dir.path(), "../..").unwrap_err();
        assert!(marker.exists(), "restore must not target the project root");
        assert_eq!(std::fs::read_to_string(&marker).unwrap(), "keep");
        assert!(
            crate::exit::is_invalid_input(&err) || err.to_string().contains("session"),
            "got: {err}"
        );
    }

    #[test]
    fn list_sessions_returns_newest_first() {
        let dir = TempDir::new().unwrap();

        // Create two sessions with guaranteed different timestamps.
        let file = dir.path().join("a.txt");
        std::fs::write(&file, "v1").unwrap();
        let mut s1 = BackupSession::new(dir.path()).unwrap();
        s1.save_before_write(&file).unwrap();
        let ts1 = s1.finalize().unwrap().unwrap();

        // Small delay to guarantee a different nanosecond timestamp.
        std::thread::sleep(std::time::Duration::from_millis(10));

        std::fs::write(&file, "v2").unwrap();
        let mut s2 = BackupSession::new(dir.path()).unwrap();
        s2.save_before_write(&file).unwrap();
        let ts2 = s2.finalize().unwrap().unwrap();

        assert_ne!(ts1, ts2, "timestamps must differ");
        let sessions = list_sessions(dir.path()).unwrap();
        assert_eq!(sessions.len(), 2);
        assert_eq!(sessions[0].timestamp, ts2);
        assert_eq!(sessions[1].timestamp, ts1);
    }

    fn write_named_session(root: &std::path::Path, ts: &str) {
        let d = root.join(BACKUP_DIR).join(ts);
        std::fs::create_dir_all(&d).unwrap();
        let manifest = Manifest {
            timestamp: ts.to_string(),
            entries: Vec::new(),
            created_dirs: Vec::new(),
        };
        std::fs::write(
            d.join("manifest.json"),
            serde_json::to_string(&manifest).unwrap(),
        )
        .unwrap();
    }

    #[test]
    fn list_sessions_same_nanos_orders_by_mtime_not_lexicographic_pid() {
        let dir = TempDir::new().unwrap();
        let n = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let older = format!("{n}_99_0");
        let newer = format!("{n}_1000_0");
        write_named_session(dir.path(), &older);
        std::thread::sleep(std::time::Duration::from_millis(20));
        write_named_session(dir.path(), &newer);

        let sessions = list_sessions(dir.path()).unwrap();
        assert_eq!(
            sessions
                .iter()
                .map(|s| s.timestamp.as_str())
                .collect::<Vec<_>>(),
            vec![newer.as_str(), older.as_str()],
            "lexicographic Reverse would list _99_ before _1000_"
        );
    }

    #[test]
    fn list_sessions_same_nanos_seq_10_is_newer_than_seq_9() {
        let dir = TempDir::new().unwrap();
        let n = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        write_named_session(dir.path(), &format!("{n}_1_9"));
        write_named_session(dir.path(), &format!("{n}_1_10"));

        let sessions = list_sessions(dir.path()).unwrap();
        assert_eq!(sessions[0].timestamp, format!("{n}_1_10"));
        assert_eq!(sessions[1].timestamp, format!("{n}_1_9"));
    }

    #[test]
    fn parse_session_id_legacy_two_part() {
        assert_eq!(parse_session_id_parts("12_3"), (12, 0, 3));
        assert_eq!(parse_session_id_parts("12_4_5"), (12, 4, 5));
    }

    #[test]
    fn empty_session_cleans_up() {
        let dir = TempDir::new().unwrap();
        let session = BackupSession::new(dir.path()).unwrap();
        let result = session.finalize().unwrap();
        assert!(result.is_none());
    }

    #[test]
    fn duplicate_save_ignored() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("dup.txt");
        std::fs::write(&file, "original").unwrap();

        let mut session = BackupSession::new(dir.path()).unwrap();
        session.save_before_write(&file).unwrap();
        session.save_before_write(&file).unwrap(); // Should be ignored.

        let ts = session.finalize().unwrap().unwrap();
        let sessions = list_sessions(dir.path()).unwrap();
        assert_eq!(sessions[0].entries.len(), 1);

        // Still restores correctly.
        std::fs::write(&file, "changed").unwrap();
        restore_session(dir.path(), &ts).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "original");
    }

    #[test]
    fn prune_old_backups_removes_stale_sessions() {
        let dir = TempDir::new().unwrap();

        // Create a fake session directory with a timestamp 8 days in the past.
        let eight_days_ago = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            - std::time::Duration::from_secs(8 * 24 * 60 * 60);
        let old_ts = format!("{}_0", eight_days_ago.as_nanos());
        let old_dir = dir.path().join(BACKUP_DIR).join(&old_ts);
        std::fs::create_dir_all(&old_dir).unwrap();
        std::fs::write(old_dir.join("manifest.json"), "[]").unwrap();

        let pruned = prune_old_backups(dir.path()).unwrap();
        assert_eq!(pruned, 1);
        assert!(!old_dir.exists());
    }

    #[test]
    fn prune_old_backups_keeps_recent_sessions() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("a.txt");
        std::fs::write(&file, "v1").unwrap();

        let mut session = BackupSession::new(dir.path()).unwrap();
        session.save_before_write(&file).unwrap();
        session.finalize().unwrap().unwrap();

        // Session is fresh; prune should not remove it.
        let pruned = prune_old_backups(dir.path()).unwrap();
        assert_eq!(pruned, 0);

        let sessions = list_sessions(dir.path()).unwrap();
        assert_eq!(sessions.len(), 1);
    }

    #[test]
    fn prune_old_backups_no_backup_dir() {
        let dir = TempDir::new().unwrap();
        let pruned = prune_old_backups(dir.path()).unwrap();
        assert_eq!(pruned, 0);
    }

    #[test]
    fn prune_old_backups_handles_large_nanos_without_truncation() {
        let dir = TempDir::new().unwrap();

        // Create a fake session with a timestamp that exceeds u64::MAX nanos.
        // u64::MAX nanos = ~584 years from epoch (around year 2554).
        // Use a value > u64::MAX to verify no truncation occurs.
        let huge_nanos: u128 = u64::MAX as u128 + 1_000_000_000;
        let ts_str = format!("{huge_nanos}_0");
        let future_dir = dir.path().join(BACKUP_DIR).join(&ts_str);
        std::fs::create_dir_all(&future_dir).unwrap();
        std::fs::write(future_dir.join("manifest.json"), "[]").unwrap();

        // This session is far in the future, so pruning should NOT remove it.
        // Before the fix, `as u64` truncation would make the timestamp wrap
        // around to near-epoch, causing it to appear very old and get pruned.
        let pruned = prune_old_backups(dir.path()).unwrap();
        assert_eq!(
            pruned, 0,
            "future session with u128 timestamp should not be pruned"
        );
        assert!(
            future_dir.exists(),
            "directory should still exist after prune"
        );
    }

    #[test]
    fn sanitize_rel_path_inside_project() {
        let root = Path::new("/project");
        let file = Path::new("/project/src/main.rs");
        let rel = sanitize_rel_path(file, root);
        assert_eq!(rel, PathBuf::from("src/main.rs"));
    }

    #[test]
    fn sanitize_rel_path_outside_project() {
        let root = Path::new("/project");
        let file = Path::new("/tmp/other/file.txt");
        let rel = sanitize_rel_path(file, root);
        assert_eq!(rel, PathBuf::from("__external__/tmp/other/file.txt"));
    }

    /// `//?/C:/ws/t.txt` must strip to `t.txt`, not `__external__///?/C:/...`.
    #[cfg(windows)]
    #[test]
    fn sanitize_rel_path_forward_extended_prefix_inside_project() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("t.txt");
        std::fs::write(&file, "x").unwrap();
        let fwd = PathBuf::from(format!(
            "//?/{}",
            file.display().to_string().replace('\\', "/")
        ));
        let rel = sanitize_rel_path(&fwd, dir.path());
        assert_eq!(rel, PathBuf::from("t.txt"), "got {rel:?}");
    }

    /// Backup blob for a `//?/` dest must be the workspace sibling, not
    /// `__external__*` (create_dir_all of `?` is OS 123).
    #[cfg(windows)]
    #[test]
    fn save_before_write_forward_extended_prefix_is_workspace_relative() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("t.txt");
        std::fs::write(&file, "orig\n").unwrap();
        let fwd = PathBuf::from(format!(
            "//?/{}",
            file.display().to_string().replace('\\', "/")
        ));

        let mut session = BackupSession::new(dir.path()).unwrap();
        session.save_before_write(&fwd).unwrap();
        let ts = session.finalize().unwrap().unwrap();

        let sessions = list_sessions(dir.path()).unwrap();
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].entries.len(), 1);
        assert_eq!(
            sessions[0].entries[0].path.replace('\\', "/"),
            "t.txt",
            "manifest path must be workspace-relative, not __external__: {}",
            sessions[0].entries[0].path
        );
        assert!(
            !sessions[0].entries[0].path.contains('?'),
            "manifest must not keep ?: {}",
            sessions[0].entries[0].path
        );

        let blob = dir.path().join(BACKUP_DIR).join(&ts).join("t.txt");
        assert_eq!(std::fs::read_to_string(&blob).unwrap(), "orig\n");
    }

    /// `//?/` symlink-to-file backs up the regular target (#2491), not
    /// `__external_C__*` (8.3 TEMP vs long path after canonicalize).
    #[cfg(windows)]
    #[test]
    fn save_before_write_forward_extended_symlink_backs_up_target() {
        let dir = TempDir::new().unwrap();
        let target = dir.path().join("target.txt");
        let link = dir.path().join("link.txt");
        std::fs::write(&target, "secret\n").unwrap();
        if let Err(e) = std::os::windows::fs::symlink_file(&target, &link) {
            eprintln!("skip file symlink test: {e}");
            return;
        }
        let fwd = PathBuf::from(format!(
            "//?/{}",
            link.display().to_string().replace('\\', "/")
        ));
        let mut session = BackupSession::new(dir.path()).unwrap();
        session.save_before_write(&fwd).unwrap();
        let ts = session.finalize().unwrap().unwrap();
        let sessions = list_sessions(dir.path()).unwrap();
        assert_eq!(
            sessions[0].entries[0].path.replace('\\', "/"),
            "target.txt",
            "got {}",
            sessions[0].entries[0].path
        );
        let blob = dir.path().join(BACKUP_DIR).join(&ts).join("target.txt");
        assert_eq!(
            std::fs::read_to_string(&blob).unwrap(),
            "secret\n",
            "regular target bytes must be backed up"
        );
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "secret\n");
    }

    #[test]
    fn backup_file_outside_project_root() {
        let project = TempDir::new().unwrap();
        let external = TempDir::new().unwrap();
        let ext_file = external.path().join("outside.txt");
        std::fs::write(&ext_file, "external content").unwrap();

        let mut session = BackupSession::new(project.path()).unwrap();
        session.save_before_write(&ext_file).unwrap();
        session.finalize().unwrap().unwrap();

        // The backup should be stored safely (not overwriting the original).
        assert_eq!(
            std::fs::read_to_string(&ext_file).unwrap(),
            "external content",
            "original file must not be corrupted by backup"
        );

        // The backup directory should contain the file under __external__/.
        let sessions = list_sessions(project.path()).unwrap();
        assert_eq!(sessions.len(), 1);
        assert!(
            sessions[0].entries[0].path.starts_with("__external"),
            "external file path should be under __external*/ (got: {})",
            sessions[0].entries[0].path
        );
    }

    #[test]
    fn resolve_restore_path_internal() {
        let root = Path::new("/project");
        let p = resolve_restore_path(root, "src/main.rs");
        assert_eq!(p, PathBuf::from("/project/src/main.rs"));
    }

    #[test]
    fn resolve_restore_path_external_unix() {
        let root = Path::new("/project");
        let p = resolve_restore_path(root, "__external__/tmp/other/file.txt");
        assert_eq!(p, PathBuf::from("/tmp/other/file.txt"));
    }

    #[test]
    fn resolve_restore_path_external_windows() {
        let root = Path::new("/project");
        let p = resolve_restore_path(root, "__external_C__/Users/name/file.txt");
        assert_eq!(p, PathBuf::from("C:\\Users/name/file.txt"));
    }

    #[test]
    fn backup_and_restore_external_file() {
        let project = TempDir::new().unwrap();
        let external = TempDir::new().unwrap();
        let ext_file = external.path().join("data.txt");
        std::fs::write(&ext_file, "original external").unwrap();

        // Back up the external file.
        let mut session = BackupSession::new(project.path()).unwrap();
        session.save_before_write(&ext_file).unwrap();
        let ts = session.finalize().unwrap().unwrap();

        // Simulate modification.
        std::fs::write(&ext_file, "modified external").unwrap();

        // Restore should put the original content back at the external path.
        let restored = restore_session(project.path(), &ts).unwrap();
        assert_eq!(restored, 1);
        assert_eq!(
            std::fs::read_to_string(&ext_file).unwrap(),
            "original external"
        );
    }

    #[test]
    fn delete_backup_file_outside_project_root() {
        let project = TempDir::new().unwrap();
        let external = TempDir::new().unwrap();
        let ext_file = external.path().join("doomed.txt");
        std::fs::write(&ext_file, "doomed external").unwrap();

        let mut session = BackupSession::new(project.path()).unwrap();
        session.save_before_delete(&ext_file).unwrap();
        session.finalize().unwrap().unwrap();

        // Original must not be corrupted by the backup process.
        assert_eq!(
            std::fs::read_to_string(&ext_file).unwrap(),
            "doomed external"
        );
    }

    #[test]
    fn restore_rejects_path_traversal() {
        let dir = TempDir::new().unwrap();
        // Manually create a crafted manifest with a path traversal entry.
        let ts = "999999999";
        let session_dir = dir.path().join(BACKUP_DIR).join(ts);
        std::fs::create_dir_all(&session_dir).unwrap();
        let manifest = Manifest {
            timestamp: ts.to_string(),
            entries: vec![ManifestEntry {
                path: "../../etc/passwd".to_string(),
                action: FileAction::Modified,
                renamed_from: None,
            }],
            created_dirs: Vec::new(),
        };
        let json = serde_json::to_string_pretty(&manifest).unwrap();
        std::fs::write(session_dir.join("manifest.json"), json).unwrap();

        let result = restore_session(dir.path(), ts);
        assert!(
            result.is_err(),
            "restore should reject path traversal, got: {:?}",
            result
        );
        let err = result.unwrap_err().to_string();
        assert!(
            err.contains("escapes project root"),
            "error should mention escaping: {err}"
        );
    }

    #[test]
    fn restore_rejects_traversal_in_renamed_from() {
        let dir = TempDir::new().unwrap();
        // Dummy dest so a missing renamed_from check would actually fs::rename.
        std::fs::create_dir(dir.path().join("moved")).unwrap();
        let ts = "777777777";
        let session_dir = dir.path().join(BACKUP_DIR).join(ts);
        std::fs::create_dir_all(&session_dir).unwrap();
        let manifest = Manifest {
            timestamp: ts.to_string(),
            entries: vec![ManifestEntry {
                path: "moved".to_string(),
                action: FileAction::Created,
                renamed_from: Some("../../outside".to_string()),
            }],
            created_dirs: Vec::new(),
        };
        let json = serde_json::to_string_pretty(&manifest).unwrap();
        std::fs::write(session_dir.join("manifest.json"), json).unwrap();

        let result = restore_session(dir.path(), ts);
        assert!(
            result.is_err(),
            "restore should reject renamed_from traversal, got: {:?}",
            result
        );
        let err = result.unwrap_err().to_string();
        assert!(
            err.contains("escapes project root"),
            "error should mention escaping: {err}"
        );
    }

    #[test]
    fn restore_rejects_traversal_in_external_prefix() {
        let dir = TempDir::new().unwrap();
        let ts = "888888888";
        let session_dir = dir.path().join(BACKUP_DIR).join(ts);
        std::fs::create_dir_all(&session_dir).unwrap();
        let manifest = Manifest {
            timestamp: ts.to_string(),
            entries: vec![ManifestEntry {
                path: "__external__/../../../etc/shadow".to_string(),
                action: FileAction::Modified,
                renamed_from: None,
            }],
            created_dirs: Vec::new(),
        };
        std::fs::write(
            session_dir.join("manifest.json"),
            serde_json::to_string_pretty(&manifest).unwrap(),
        )
        .unwrap();

        let result = restore_session(dir.path(), ts);
        assert!(
            result.is_err(),
            "external path with .. should be rejected, got: {result:?}"
        );
    }

    #[test]
    fn backup_write_files_backs_up_before_writing() {
        let dir = TempDir::new().unwrap();
        let f1 = dir.path().join("a.txt");
        let f2 = dir.path().join("b.txt");
        std::fs::write(&f1, "original-a").unwrap();
        std::fs::write(&f2, "original-b").unwrap();

        let policy = crate::write::WritePolicy::default();
        let files: Vec<(&Path, &str, &crate::write::WritePolicy)> =
            vec![(&f1, "new-a", &policy), (&f2, "new-b", &policy)];
        backup_write_files(dir.path(), &files).unwrap();

        assert_eq!(std::fs::read_to_string(&f1).unwrap(), "new-a");
        assert_eq!(std::fs::read_to_string(&f2).unwrap(), "new-b");

        // Undo should restore originals, proving backup happened before writes.
        let sessions = list_sessions(dir.path()).unwrap();
        assert_eq!(sessions.len(), 1);
        restore_session(dir.path(), &sessions[0].timestamp).unwrap();
        assert_eq!(std::fs::read_to_string(&f1).unwrap(), "original-a");
        assert_eq!(std::fs::read_to_string(&f2).unwrap(), "original-b");
    }

    /// Regression: backup_write_files must auto-restore on partial write
    /// failure so the caller does not end up with a half-written batch.
    #[test]
    fn backup_write_files_auto_restores_on_partial_failure() {
        let dir = TempDir::new().unwrap();
        let real = dir.path().join("real.txt");
        std::fs::write(&real, "original").unwrap();

        // Second target is in a nonexistent directory so atomic_write fails.
        let bad = dir.path().join("no_such_dir").join("fail.txt");

        let policy = crate::write::WritePolicy::default();
        let files: Vec<(&Path, &str, &crate::write::WritePolicy)> =
            vec![(&real, "updated", &policy), (&bad, "x", &policy)];
        let result = backup_write_files(dir.path(), &files);
        let err = result.expect_err("write to missing dir should fail");
        let session = crate::exit::backup_session_from_error(&err)
            .expect("fail-restore must peel session without Display scrape");
        assert!(
            !session.is_empty(),
            "session id must be non-empty after finalize"
        );
        // After the auto-restore, the first file should be back to its
        // original content (not left in the "updated" state).
        assert_eq!(
            std::fs::read_to_string(&real).unwrap(),
            "original",
            "auto-restore should revert partial writes"
        );
    }

    #[test]
    fn backup_write_files_manifest_survives_write_failure() {
        let dir = TempDir::new().unwrap();
        let real = dir.path().join("real.txt");
        std::fs::write(&real, "original").unwrap();

        // Target a file whose parent directory does not exist so atomic_write fails.
        let bad = dir.path().join("no_such_dir").join("fail.txt");

        let policy = crate::write::WritePolicy::default();
        let files: Vec<(&Path, &str, &crate::write::WritePolicy)> =
            vec![(&real, "updated", &policy), (&bad, "x", &policy)];
        let result = backup_write_files(dir.path(), &files);
        let err = result.expect_err("write to missing dir should fail");

        // The manifest must exist because finalize() runs before writes.
        let sessions = list_sessions(dir.path()).unwrap();
        assert_eq!(sessions.len(), 1, "backup session must be finalized");
        let session = crate::exit::backup_session_from_error(&err).expect("peel session");
        assert_eq!(session, sessions[0].timestamp);

        // Auto-restore should have reverted the first file back to original.
        assert_eq!(std::fs::read_to_string(&real).unwrap(), "original");
    }

    #[test]
    fn remove_session_allows_sequential_undo() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("seq.txt");

        // Session 1: back up "v1"
        std::fs::write(&file, "v1").unwrap();
        let mut s1 = BackupSession::new(dir.path()).unwrap();
        s1.save_before_write(&file).unwrap();
        let ts1 = s1.finalize().unwrap().unwrap();

        // Simulate modification to "v2"
        std::fs::write(&file, "v2").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(10));

        // Session 2: back up "v2"
        let mut s2 = BackupSession::new(dir.path()).unwrap();
        s2.save_before_write(&file).unwrap();
        let ts2 = s2.finalize().unwrap().unwrap();

        // Simulate modification to "v3"
        std::fs::write(&file, "v3").unwrap();

        // First undo: restore most recent (ts2) -> file becomes "v2"
        let sessions = list_sessions(dir.path()).unwrap();
        assert_eq!(sessions.len(), 2);
        let latest = &sessions[0].timestamp;
        assert_eq!(latest, &ts2);
        restore_session(dir.path(), latest).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "v2");

        // Remove consumed session
        remove_session(dir.path(), latest).unwrap();
        let sessions = list_sessions(dir.path()).unwrap();
        assert_eq!(sessions.len(), 1, "consumed session should be removed");

        // Second undo: now the most recent is ts1 -> file becomes "v1"
        let latest = &sessions[0].timestamp;
        assert_eq!(latest, &ts1);
        restore_session(dir.path(), latest).unwrap();
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            "v1",
            "sequential undo should reach the original content"
        );
    }

    #[test]
    fn restore_path_from_latest_backup_restores_bytes() {
        let dir = tempfile::TempDir::new().unwrap();
        let file = dir.path().join("data.txt");
        std::fs::write(&file, "before").unwrap();

        let mut session = BackupSession::new(dir.path()).unwrap();
        session.save_before_write(&file).unwrap();
        session.finalize().unwrap();

        std::fs::write(&file, "after").unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "after");

        let ok = restore_path_from_latest_backup(dir.path(), &file).unwrap();
        assert!(ok);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "before");
    }

    #[test]
    fn restore_path_from_latest_backup_ignores_junk_session_dir() {
        let dir = tempfile::TempDir::new().unwrap();
        let file = dir.path().join("data.txt");
        std::fs::write(&file, "before").unwrap();

        let mut session = BackupSession::new(dir.path()).unwrap();
        session.save_before_write(&file).unwrap();
        session.finalize().unwrap();

        std::fs::create_dir_all(dir.path().join(BACKUP_DIR).join("bad-session")).unwrap();
        std::fs::write(&file, "after").unwrap();

        let ok = restore_path_from_latest_backup(dir.path(), &file).unwrap();
        assert!(ok);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "before");
    }

    #[test]
    fn restore_path_from_latest_backup_missing_returns_false() {
        let dir = tempfile::TempDir::new().unwrap();
        let file = dir.path().join("never_backed_up.txt");
        std::fs::write(&file, "x").unwrap();
        let ok = restore_path_from_latest_backup(dir.path(), &file).unwrap();
        assert!(!ok);
    }

    #[test]
    fn restore_path_from_session_only_one_file() {
        let dir = tempfile::TempDir::new().unwrap();
        let a = dir.path().join("a.txt");
        let b = dir.path().join("b.txt");
        std::fs::write(&a, "A").unwrap();
        std::fs::write(&b, "B").unwrap();

        let mut session = BackupSession::new(dir.path()).unwrap();
        session.save_before_write(&a).unwrap();
        session.save_before_write(&b).unwrap();
        session.finalize().unwrap();
        std::fs::write(&a, "A2").unwrap();
        std::fs::write(&b, "B2").unwrap();

        let sessions = list_sessions(dir.path()).unwrap();
        let ts = &sessions[0].timestamp;
        assert!(restore_path_from_session(dir.path(), ts, &a).unwrap());
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "A");
        assert_eq!(std::fs::read_to_string(&b).unwrap(), "B2");
    }

    #[test]
    fn restore_path_does_not_match_on_basename_alone() {
        let dir = tempfile::TempDir::new().unwrap();
        let a = dir.path().join("a");
        let b = dir.path().join("b");
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        let file_a = a.join("same.txt");
        let file_b = b.join("same.txt");
        std::fs::write(&file_a, "A").unwrap();
        std::fs::write(&file_b, "B").unwrap();

        // Backup only a/same.txt under project root.
        let mut session = BackupSession::new(dir.path()).unwrap();
        session.save_before_write(&file_a).unwrap();
        session.finalize().unwrap();
        std::fs::write(&file_a, "A2").unwrap();

        // Requesting b/same.txt must not restore a's session by basename.
        let ok = restore_path_from_latest_backup(dir.path(), &file_b).unwrap();
        assert!(!ok, "basename-only match would restore the wrong path");
        assert_eq!(std::fs::read_to_string(&file_a).unwrap(), "A2");
        assert_eq!(std::fs::read_to_string(&file_b).unwrap(), "B");
    }

    /// #1934: find_backup_roots walks parents and returns nearest roots first.
    #[test]
    fn find_backup_roots_walks_parents_nearest_first() {
        let outer = tempfile::TempDir::new().unwrap();
        let nested = outer.path().join("crates").join("pkg");
        std::fs::create_dir_all(&nested).unwrap();
        let nested_file = nested.join("src").join("lib.rs");
        std::fs::create_dir_all(nested_file.parent().unwrap()).unwrap();
        std::fs::write(&nested_file, "fn main() {}").unwrap();

        // Outer root has backups; nested crate also has its own.
        let outer_marker = outer.path().join("outer.txt");
        std::fs::write(&outer_marker, "o").unwrap();
        let mut s = BackupSession::new(outer.path()).unwrap();
        s.save_before_write(&outer_marker).unwrap();
        s.finalize().unwrap();

        let nested_marker = nested.join("inner.txt");
        std::fs::write(&nested_marker, "i").unwrap();
        let mut s = BackupSession::new(&nested).unwrap();
        s.save_before_write(&nested_marker).unwrap();
        s.finalize().unwrap();

        // From a file under nested: nested root first, then outer.
        let from_file = find_backup_roots(&nested_file);
        assert!(
            from_file.len() >= 2,
            "expected nested + outer roots, got {from_file:?}"
        );
        assert_eq!(from_file[0], nested, "nearest root first: {from_file:?}");
        assert!(
            from_file.iter().any(|r| r == outer.path()),
            "must include outer root: {from_file:?}"
        );

        // From a directory: start at that directory when it has backups.
        let from_dir = find_backup_roots(&nested);
        assert_eq!(from_dir[0], nested);

        // Path with no backup ancestors under a fresh empty tree.
        let empty = tempfile::TempDir::new().unwrap();
        let alone = empty.path().join("alone.txt");
        std::fs::write(&alone, "x").unwrap();
        let none = find_backup_roots(&alone);
        assert!(
            !none.iter().any(|r| r == empty.path()),
            "empty tree must not invent a backup root: {none:?}"
        );

        // Empty `.patchloom/backups` directory still counts as a root.
        let bare = tempfile::TempDir::new().unwrap();
        std::fs::create_dir_all(bare.path().join(BACKUP_DIR)).unwrap();
        let f = bare.path().join("f.txt");
        std::fs::write(&f, "x").unwrap();
        let roots = find_backup_roots(&f);
        assert!(
            roots.iter().any(|r| r == bare.path()),
            "empty backups dir must still be a root: {roots:?}"
        );
    }

    /// #1688: ancestors walk is capped by max_depth (does not climb to FS root).
    #[test]
    fn list_sessions_under_ancestors_respects_max_depth() {
        let deep = tempfile::TempDir::new().unwrap();
        let nested = deep.path().join("a").join("b").join("c").join("d");
        std::fs::create_dir_all(&nested).unwrap();
        // Session only at the temp root (two levels above nested with cap=2).
        let file = deep.path().join("top.txt");
        std::fs::write(&file, "x").unwrap();
        let mut session = BackupSession::new(deep.path()).unwrap();
        session.save_before_write(&file).unwrap();
        session.finalize().unwrap();

        // From nested, max_depth=2 walks a/b then a (not deep root unless shallow enough).
        let found = list_sessions_under(
            &nested,
            &ListSessionsOptions {
                ancestors: true,
                descendants: false,
                max_depth: Some(2),
            },
        )
        .unwrap();
        // nested is deep/a/b/c/d → parents: c, b (cap 2). top session is at deep root.
        assert!(
            found.is_empty(),
            "cap 2 from nested/d must not reach temp root: {found:?}"
        );

        let found_far = list_sessions_under(
            &nested,
            &ListSessionsOptions {
                ancestors: true,
                descendants: false,
                max_depth: Some(8),
            },
        )
        .unwrap();
        // May include sibling host temp sessions above deep; require our root.
        assert!(
            found_far.iter().any(|l| l.project_root == deep.path()),
            "cap 8 should reach temp root: {found_far:?}"
        );
    }

    /// #1688: list_sessions_under walks nested crate roots and skips heavy dirs.
    #[test]
    fn list_sessions_under_nested_and_depth_cap() {
        let workspace = tempfile::TempDir::new().unwrap();
        let nested = workspace.path().join("crates").join("pkg");
        std::fs::create_dir_all(&nested).unwrap();
        let file = nested.join("f.txt");
        std::fs::write(&file, "x").unwrap();

        let mut session = BackupSession::new(&nested).unwrap();
        session.save_before_write(&file).unwrap();
        let ts = session.finalize().unwrap().expect("session");

        // Direct workspace list misses nested.
        assert!(list_sessions(workspace.path()).unwrap().is_empty());

        let listings = list_sessions_under(
            workspace.path(),
            &ListSessionsOptions {
                descendants: true,
                max_depth: Some(8),
                ancestors: false,
            },
        )
        .unwrap();
        assert_eq!(listings.len(), 1);
        assert_eq!(listings[0].sessions[0].timestamp, ts);

        // Depth 1 from workspace only sees `crates/`, not `crates/pkg`.
        let shallow = list_sessions_under(
            workspace.path(),
            &ListSessionsOptions {
                descendants: true,
                max_depth: Some(1),
                ancestors: false,
            },
        )
        .unwrap();
        assert!(
            shallow.is_empty(),
            "max_depth=1 should not reach crates/pkg: {shallow:?}"
        );
    }

    #[test]
    fn list_sessions_under_missing_manifest_returns_warnings() {
        let dir = TempDir::new().unwrap();
        let session_dir = dir.path().join(BACKUP_DIR).join("incomplete-no-manifest");
        std::fs::create_dir_all(&session_dir).unwrap();

        let listings = list_sessions_under(
            dir.path(),
            &ListSessionsOptions {
                descendants: false,
                ancestors: false,
                max_depth: Some(8),
            },
        )
        .unwrap();
        assert_eq!(listings.len(), 1, "warning-only root must still be listed");
        assert!(
            listings[0].sessions.is_empty(),
            "missing manifest is not usable: {:?}",
            listings[0].sessions
        );
        assert_eq!(
            listings[0].warnings,
            vec![missing_manifest_warning(&session_dir)]
        );
        assert!(
            listings[0].warnings[0].contains("manifest.json"),
            "warning must name manifest.json: {:?}",
            listings[0].warnings
        );
    }

    #[test]
    fn is_under_backup_dir_detects_normalized_paths() {
        assert!(is_under_backup_dir(Path::new(
            ".patchloom/backups/evil/manifest.json"
        )));
        assert!(is_under_backup_dir(Path::new(
            "/proj/.patchloom/backups/id/blob"
        )));
        assert!(is_under_backup_dir(Path::new(
            "foo/../.patchloom/backups/x"
        )));
        assert!(is_under_backup_dir(Path::new(".patchloom/./backups/x")));
        assert!(is_under_backup_dir(Path::new(".patchloom/backups")));
        assert!(!is_under_backup_dir(Path::new(".patchloom/other")));
        assert!(!is_under_backup_dir(Path::new("src/main.rs")));
        assert!(!is_under_backup_dir(Path::new("backups/foo")));
    }

    #[test]
    fn is_under_backup_dir_detects_case_fold() {
        assert!(is_under_backup_dir(Path::new(
            ".PATCHLOOM/backups/x/manifest.json"
        )));
        assert!(is_under_backup_dir(Path::new(".Patchloom/BACKUPS/x")));
        assert!(is_under_backup_dir(Path::new(
            "/proj/.patchloom/BACKUPS/id/blob"
        )));
        assert!(is_under_backup_dir(Path::new(
            "foo/../.PATCHLOOM/backups/x"
        )));
        assert!(!is_under_backup_dir(Path::new(".PATCHLOOM/other")));
        assert!(!is_under_backup_dir(Path::new("BACKUPS/foo")));
    }

    #[test]
    fn finalize_writes_origin_sidecar() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("a.txt");
        std::fs::write(&file, "x").unwrap();
        let mut session = BackupSession::new(dir.path()).unwrap();
        session.save_before_write(&file).unwrap();
        let ts = session.finalize().unwrap().unwrap();
        assert!(
            dir.path()
                .join(BACKUP_DIR)
                .join(&ts)
                .join(ORIGIN_SIDECAR)
                .is_file(),
            "BackupSession must write {ORIGIN_SIDECAR}"
        );
    }

    #[test]
    fn file_create_refuses_backup_dir_write() {
        let dir = TempDir::new().unwrap();
        let target = dir
            .path()
            .join(BACKUP_DIR)
            .join("evil")
            .join("manifest.json");
        let err = crate::api::file_create(
            &target,
            "{\"forged\":true}\n",
            false,
            crate::api::ApplyMode::Apply,
            None,
        )
        .unwrap_err();
        assert!(
            crate::exit::is_invalid_input(&err),
            "expected invalid_input, got: {err:#}"
        );
        assert!(!target.exists(), "forged backup manifest must not exist");
    }

    #[test]
    fn file_create_refuses_case_fold_backup_dir_write() {
        let dir = TempDir::new().unwrap();
        let target = dir
            .path()
            .join(".PATCHLOOM")
            .join("backups")
            .join("x")
            .join("manifest.json");
        let err = crate::api::file_create(
            &target,
            "{\"forged\":true}\n",
            false,
            crate::api::ApplyMode::Apply,
            None,
        )
        .unwrap_err();
        assert!(
            crate::exit::is_invalid_input(&err),
            "expected invalid_input, got: {err:#}"
        );
        assert!(
            !target.exists(),
            "forged case-fold backup manifest must not exist"
        );
    }

    #[test]
    fn writers_refuse_backup_dir_targets() {
        let dir = TempDir::new().unwrap();
        let dest = dir.path().join(BACKUP_DIR).join("evil").join("x.txt");
        std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
        std::fs::write(&dest, "old").unwrap();

        let err = crate::api::replace_text(
            &dest,
            "old",
            "new",
            &crate::api::ReplaceOptions::default(),
            crate::api::ApplyMode::Apply,
            None,
        )
        .unwrap_err();
        assert!(crate::exit::is_invalid_input(&err), "{err:#}");
        assert_eq!(std::fs::read_to_string(&dest).unwrap(), "old");

        let err =
            crate::api::file_append(&dest, "more", crate::api::ApplyMode::Apply, None).unwrap_err();
        assert!(crate::exit::is_invalid_input(&err), "{err:#}");
        assert_eq!(std::fs::read_to_string(&dest).unwrap(), "old");

        let err =
            crate::api::file_prepend(&dest, "pre", crate::api::ApplyMode::Apply, None).unwrap_err();
        assert!(crate::exit::is_invalid_input(&err), "{err:#}");
        assert_eq!(std::fs::read_to_string(&dest).unwrap(), "old");

        let src = dir.path().join("src.txt");
        std::fs::write(&src, "moved").unwrap();
        let err = crate::api::file_rename(&src, &dest, true, crate::api::ApplyMode::Apply, None)
            .unwrap_err();
        assert!(crate::exit::is_invalid_input(&err), "{err:#}");
        assert_eq!(std::fs::read_to_string(&dest).unwrap(), "old");
        assert_eq!(std::fs::read_to_string(&src).unwrap(), "moved");
    }

    fn write_forged_created_dirs(project: &Path, ts: &str, dirs: &[String], with_origin: bool) {
        let session_dir = project.join(BACKUP_DIR).join(ts);
        std::fs::create_dir_all(&session_dir).unwrap();
        let manifest = Manifest {
            timestamp: ts.to_string(),
            entries: Vec::new(),
            created_dirs: dirs.to_vec(),
        };
        std::fs::write(
            session_dir.join("manifest.json"),
            serde_json::to_string_pretty(&manifest).unwrap(),
        )
        .unwrap();
        if with_origin {
            std::fs::write(session_dir.join(ORIGIN_SIDECAR), ORIGIN_SIDECAR_BYTES).unwrap();
        }
    }

    fn write_forged_session(
        project: &Path,
        ts: &str,
        entry_path: &str,
        action: FileAction,
        blob: Option<&[u8]>,
        with_origin: bool,
    ) {
        let session_dir = project.join(BACKUP_DIR).join(ts);
        std::fs::create_dir_all(&session_dir).unwrap();
        if let Some(bytes) = blob {
            let blob_path = session_dir.join(entry_path);
            if let Some(parent) = blob_path.parent() {
                std::fs::create_dir_all(parent).unwrap();
            }
            std::fs::write(blob_path, bytes).unwrap();
        }
        let manifest = Manifest {
            timestamp: ts.to_string(),
            entries: vec![ManifestEntry {
                path: entry_path.to_string(),
                action,
                renamed_from: None,
            }],
            created_dirs: Vec::new(),
        };
        std::fs::write(
            session_dir.join("manifest.json"),
            serde_json::to_string_pretty(&manifest).unwrap(),
        )
        .unwrap();
        if with_origin {
            std::fs::write(session_dir.join(ORIGIN_SIDECAR), ORIGIN_SIDECAR_BYTES).unwrap();
        }
    }

    #[test]
    fn restore_contain_refuses_forged_external() {
        let dir = TempDir::new().unwrap();
        let outside = TempDir::new().unwrap();
        let outside_file = outside.path().join("forged-undo-target");
        std::fs::write(&outside_file, "keep me").unwrap();

        let ext_path = sanitize_rel_path(&outside_file, dir.path())
            .to_string_lossy()
            .into_owned();
        assert!(
            ext_path.starts_with("__external"),
            "expected external prefix, got {ext_path}"
        );
        let ts = "forged-contain";
        write_forged_session(
            dir.path(),
            ts,
            &ext_path,
            FileAction::Modified,
            Some(b"pwned"),
            true,
        );

        let guard = PathGuard::new(
            dir.path().to_path_buf(),
            crate::containment::AbsolutePathPolicy::AllowIfContained,
        )
        .unwrap();
        let err = restore_session_with_guard(dir.path(), ts, Some(&guard)).unwrap_err();
        assert!(
            crate::api::is_guard_rejected(&err) || crate::exit::is_invalid_input(&err),
            "contained restore must fail, got: {err:#}"
        );
        assert_eq!(std::fs::read_to_string(&outside_file).unwrap(), "keep me");
    }

    #[test]
    fn restore_contain_refuses_created_dir_outside() {
        let dir = TempDir::new().unwrap();
        let outside = TempDir::new().unwrap();
        let outside_dir = outside.path().join("empty-undo-dir");
        std::fs::create_dir(&outside_dir).unwrap();

        let ext_path = sanitize_rel_path(&outside_dir, dir.path())
            .to_string_lossy()
            .into_owned();
        let ts = "forged-created-dir";
        write_forged_created_dirs(dir.path(), ts, &[ext_path], true);

        let guard = PathGuard::new(
            dir.path().to_path_buf(),
            crate::containment::AbsolutePathPolicy::AllowIfContained,
        )
        .unwrap();
        let err = restore_session_with_guard(dir.path(), ts, Some(&guard)).unwrap_err();
        assert!(
            crate::api::is_guard_rejected(&err) || crate::exit::is_invalid_input(&err),
            "contained undo must refuse an outside created dir, got: {err:#}"
        );
        assert!(outside_dir.is_dir(), "outside directory must stay");
    }

    #[test]
    fn restore_created_dir_parent_escape_refused() {
        let parent = TempDir::new().unwrap();
        let project = parent.path().join("proj");
        std::fs::create_dir(&project).unwrap();
        let outside = parent.path().join("empty-escape");
        std::fs::create_dir(&outside).unwrap();

        let ts = "forged-dotdot-dir";
        write_forged_created_dirs(&project, ts, &["../empty-escape".to_string()], false);

        let err = restore_session(&project, ts).unwrap_err();
        assert!(
            crate::exit::is_invalid_input(&err),
            "created_dirs must not walk out with .., got: {err:#}"
        );
        assert!(outside.is_dir(), "escaped directory must stay");
    }

    #[cfg(unix)]
    #[test]
    fn restore_contain_refuses_created_dir_through_symlink() {
        let dir = TempDir::new().unwrap();
        let outside = TempDir::new().unwrap();
        let outside_dir = outside.path().join("via-link");
        std::fs::create_dir(&outside_dir).unwrap();
        std::os::unix::fs::symlink(outside.path(), dir.path().join("out")).unwrap();

        let ts = "forged-symlink-dir";
        write_forged_created_dirs(dir.path(), ts, &["out/via-link".to_string()], true);

        let guard = PathGuard::new(
            dir.path().to_path_buf(),
            crate::containment::AbsolutePathPolicy::AllowIfContained,
        )
        .unwrap();
        let err = restore_session_with_guard(dir.path(), ts, Some(&guard)).unwrap_err();
        assert!(
            crate::api::is_guard_rejected(&err),
            "contain must follow the directory symlink, got: {err:#}"
        );
        assert!(
            outside_dir.is_dir(),
            "directory behind the symlink must stay"
        );
    }

    #[test]
    fn restore_removes_created_dir_inside_project() {
        let dir = TempDir::new().unwrap();
        let made = dir.path().join("made");
        std::fs::create_dir(&made).unwrap();
        let ts = "real-created-dir";
        write_forged_created_dirs(dir.path(), ts, &["made".to_string()], false);

        let restored = restore_session(dir.path(), ts).unwrap();
        assert_eq!(restored, 1);
        assert!(
            !made.exists(),
            "undo must remove the directory the apply created"
        );
    }

    #[test]
    fn restore_contain_refuses_created_external_delete() {
        let dir = TempDir::new().unwrap();
        let outside = TempDir::new().unwrap();
        let outside_file = outside.path().join("forged-created-target");
        std::fs::write(&outside_file, "do not delete").unwrap();

        let ext_path = sanitize_rel_path(&outside_file, dir.path())
            .to_string_lossy()
            .into_owned();
        let ts = "forged-created";
        write_forged_session(dir.path(), ts, &ext_path, FileAction::Created, None, true);

        let guard = PathGuard::new(
            dir.path().to_path_buf(),
            crate::containment::AbsolutePathPolicy::AllowIfContained,
        )
        .unwrap();
        let err = restore_session_with_guard(dir.path(), ts, Some(&guard)).unwrap_err();
        assert!(
            crate::api::is_guard_rejected(&err) || crate::exit::is_invalid_input(&err),
            "contained restore must fail, got: {err:#}"
        );
        assert!(
            outside_file.exists(),
            "Created + __external__ must not delete under contain"
        );
        assert_eq!(
            std::fs::read_to_string(&outside_file).unwrap(),
            "do not delete"
        );
    }

    #[test]
    fn restore_forged_external_without_origin_refused() {
        let dir = TempDir::new().unwrap();
        let outside = TempDir::new().unwrap();
        let outside_file = outside.path().join("forged-untrusted");
        std::fs::write(&outside_file, "keep").unwrap();

        let ext_path = sanitize_rel_path(&outside_file, dir.path())
            .to_string_lossy()
            .into_owned();
        let ts = "forged-no-origin";
        write_forged_session(
            dir.path(),
            ts,
            &ext_path,
            FileAction::Modified,
            Some(b"pwned"),
            false,
        );

        let err = restore_session(dir.path(), ts).unwrap_err();
        let msg = err.to_string();
        assert!(
            crate::exit::is_invalid_input(&err),
            "untrusted external restore must be invalid_input, got: {err:#}"
        );
        assert!(
            msg.contains("missing .origin"),
            "missing sidecar must name that case, got: {msg}"
        );
        assert_eq!(std::fs::read_to_string(&outside_file).unwrap(), "keep");
    }

    /// A `.origin` *symlink* to a regular file (even one whose contents match
    /// the sidecar) must not make `__external__` restore trusted.
    #[cfg(unix)]
    #[test]
    fn restore_forged_external_symlink_origin_refused() {
        let dir = TempDir::new().unwrap();
        let outside = TempDir::new().unwrap();
        let outside_file = outside.path().join("forged-symlink-origin");
        std::fs::write(&outside_file, "keep").unwrap();

        let ext_path = sanitize_rel_path(&outside_file, dir.path())
            .to_string_lossy()
            .into_owned();
        let ts = "forged-symlink-origin";
        write_forged_session(
            dir.path(),
            ts,
            &ext_path,
            FileAction::Modified,
            Some(b"pwned"),
            false,
        );
        // Decoy regular file with the exact sidecar bytes. `Path::is_file`
        // would follow this link and treat the session as trusted.
        let decoy = dir.path().join("README");
        std::fs::write(&decoy, ORIGIN_SIDECAR_BYTES).unwrap();
        let origin = dir.path().join(BACKUP_DIR).join(ts).join(ORIGIN_SIDECAR);
        std::os::unix::fs::symlink(&decoy, &origin).unwrap();

        let err = restore_session(dir.path(), ts).unwrap_err();
        let msg = err.to_string();
        assert!(
            crate::exit::is_invalid_input(&err),
            "symlink .origin must not trust external restore, got: {err:#}"
        );
        assert!(
            msg.contains("symlink") && msg.contains("not a regular file"),
            "symlink .origin must name symlink / not a regular file, got: {msg}"
        );
        assert!(
            !msg.contains("missing"),
            "symlink .origin must not look like a missing sidecar, got: {msg}"
        );
        assert_eq!(std::fs::read_to_string(&outside_file).unwrap(), "keep");
    }

    /// Regular `.origin` whose bytes are not the BackupSession sidecar.
    #[test]
    fn restore_forged_external_wrong_origin_bytes_refused() {
        let dir = TempDir::new().unwrap();
        let outside = TempDir::new().unwrap();
        let outside_file = outside.path().join("forged-wrong-origin");
        std::fs::write(&outside_file, "keep").unwrap();

        let ext_path = sanitize_rel_path(&outside_file, dir.path())
            .to_string_lossy()
            .into_owned();
        let ts = "forged-wrong-origin";
        write_forged_session(
            dir.path(),
            ts,
            &ext_path,
            FileAction::Modified,
            Some(b"pwned"),
            false,
        );
        std::fs::write(
            dir.path().join(BACKUP_DIR).join(ts).join(ORIGIN_SIDECAR),
            b"not-a-backup-session\n",
        )
        .unwrap();

        let err = restore_session(dir.path(), ts).unwrap_err();
        let msg = err.to_string();
        assert!(
            crate::exit::is_invalid_input(&err),
            "wrong .origin bytes must not trust external restore, got: {err:#}"
        );
        assert!(
            msg.contains("wrong bytes"),
            "wrong .origin bytes must name that case, got: {msg}"
        );
        assert!(
            !msg.contains("missing"),
            "wrong bytes must not look like a missing sidecar, got: {msg}"
        );
        assert_eq!(std::fs::read_to_string(&outside_file).unwrap(), "keep");
    }

    /// Regular `.origin` that cannot be read is unreadable, not missing.
    #[cfg(unix)]
    #[test]
    fn restore_forged_external_unreadable_origin_refused() {
        use std::os::unix::fs::PermissionsExt;

        let dir = TempDir::new().unwrap();
        let outside = TempDir::new().unwrap();
        let outside_file = outside.path().join("forged-unreadable-origin");
        std::fs::write(&outside_file, "keep").unwrap();

        let ext_path = sanitize_rel_path(&outside_file, dir.path())
            .to_string_lossy()
            .into_owned();
        let ts = "forged-unreadable-origin";
        write_forged_session(
            dir.path(),
            ts,
            &ext_path,
            FileAction::Modified,
            Some(b"pwned"),
            false,
        );
        let origin = dir.path().join(BACKUP_DIR).join(ts).join(ORIGIN_SIDECAR);
        std::fs::write(&origin, ORIGIN_SIDECAR_BYTES).unwrap();
        std::fs::set_permissions(&origin, std::fs::Permissions::from_mode(0o000)).unwrap();
        if std::fs::read(&origin).is_ok() {
            std::fs::set_permissions(&origin, std::fs::Permissions::from_mode(0o644)).unwrap();
            return;
        }

        let err = restore_session(dir.path(), ts).unwrap_err();
        let msg = err.to_string();
        let _ = std::fs::set_permissions(&origin, std::fs::Permissions::from_mode(0o644));
        assert!(
            crate::exit::is_invalid_input(&err),
            "unreadable .origin must be invalid_input, got: {err:#}"
        );
        assert!(
            msg.contains("unreadable"),
            "unreadable .origin must name that case, got: {msg}"
        );
        assert!(
            !msg.contains("missing"),
            "unreadable .origin must not look like a missing sidecar, got: {msg}"
        );
        assert_eq!(std::fs::read_to_string(&outside_file).unwrap(), "keep");
    }

    /// Write through a symlink must back up the regular target so undo works (#2491).
    #[cfg(unix)]
    #[test]
    fn save_before_write_symlink_to_regular_restores_target() {
        let dir = TempDir::new().unwrap();
        let target = dir.path().join("target.txt");
        let link = dir.path().join("link.txt");
        std::fs::write(&target, "orig").unwrap();
        std::os::unix::fs::symlink(&target, &link).unwrap();

        let mut session = BackupSession::new(dir.path()).unwrap();
        session.save_before_write(&link).unwrap();
        let ts = session.finalize().unwrap().unwrap();

        std::fs::write(&link, "x").unwrap();
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "x");

        restore_session(dir.path(), &ts).unwrap();
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "orig");
        assert!(
            link.symlink_metadata().unwrap().file_type().is_symlink(),
            "link entry must remain a symlink"
        );
    }

    #[cfg(unix)]
    #[test]
    fn save_before_write_dangling_symlink_does_not_follow() {
        let dir = TempDir::new().unwrap();
        let link = dir.path().join("dangling.txt");
        std::os::unix::fs::symlink(dir.path().join("missing.txt"), &link).unwrap();

        let mut session = BackupSession::new(dir.path()).unwrap();
        session.save_before_write(&link).unwrap();
        let ts = session.finalize().unwrap().unwrap();
        let sessions = list_sessions(dir.path()).unwrap();
        assert_eq!(sessions[0].entries[0].path, "dangling.txt");
        assert_eq!(sessions[0].entries[0].action, FileAction::Created);
        let blob = dir.path().join(BACKUP_DIR).join(&ts).join("dangling.txt");
        assert!(
            !blob.exists() || std::fs::read(&blob).unwrap().is_empty(),
            "dangling symlink must not invent target bytes"
        );
    }

    #[cfg(unix)]
    #[test]
    fn save_before_write_symlink_to_dir_stays_empty_marker() {
        let dir = TempDir::new().unwrap();
        let sub = dir.path().join("sub");
        std::fs::create_dir(&sub).unwrap();
        let link = dir.path().join("linkdir");
        std::os::unix::fs::symlink(&sub, &link).unwrap();

        let mut session = BackupSession::new(dir.path()).unwrap();
        session.save_before_write(&link).unwrap();
        let ts = session.finalize().unwrap().unwrap();
        let blob = dir.path().join(BACKUP_DIR).join(&ts).join("linkdir");
        assert_eq!(std::fs::read(&blob).unwrap(), b"");
    }

    /// Undo must not `fs::copy` through a dest that is now a symlink.
    #[cfg(unix)]
    #[test]
    fn restore_refuses_dest_symlink_leaves_target() {
        let dir = TempDir::new().unwrap();
        let dest = dir.path().join("app.toml");
        std::fs::write(&dest, "original dest").unwrap();

        let mut session = BackupSession::new(dir.path()).unwrap();
        session.save_before_write(&dest).unwrap();
        let ts = session.finalize().unwrap().unwrap();

        std::fs::write(&dest, "modified dest").unwrap();
        std::fs::remove_file(&dest).unwrap();
        let outside = TempDir::new().unwrap();
        let outside_file = outside.path().join("secret");
        std::fs::write(&outside_file, "do not overwrite").unwrap();
        std::os::unix::fs::symlink(&outside_file, &dest).unwrap();

        let err = restore_session(dir.path(), &ts).unwrap_err();
        assert!(
            crate::exit::is_invalid_input(&err),
            "restore onto dest symlink must be invalid_input, got: {err:#}"
        );
        assert_eq!(
            std::fs::read_to_string(&outside_file).unwrap(),
            "do not overwrite"
        );
        assert!(
            dest.symlink_metadata().unwrap().file_type().is_symlink(),
            "dest entry must remain a symlink"
        );
    }

    fn write_session_with_project_root(
        session_dir: &Path,
        timestamp: &str,
        project_root: &str,
        blob: &[u8],
    ) {
        std::fs::create_dir_all(session_dir).unwrap();
        std::fs::write(session_dir.join("a.txt"), blob).unwrap();
        let manifest = serde_json::json!({
            "timestamp": timestamp,
            "entries": [{
                "path": "a.txt",
                "action": "modified",
            }],
            "project_root": project_root,
        });
        std::fs::write(
            session_dir.join("manifest.json"),
            serde_json::to_string_pretty(&manifest).unwrap(),
        )
        .unwrap();
    }

    #[test]
    fn in_project_manifest_ignores_recorded_project_root() {
        let project = TempDir::new().unwrap();
        let other = TempDir::new().unwrap();
        let session_dir = project.path().join(BACKUP_DIR).join("inproj-ignore-root");
        let other_root = other.path().to_string_lossy().into_owned();
        write_session_with_project_root(
            &session_dir,
            "inproj-ignore-root",
            &other_root,
            b"from-backup",
        );
        std::fs::write(project.path().join("a.txt"), b"dirty").unwrap();
        std::fs::write(other.path().join("a.txt"), b"untouched").unwrap();
        let n = restore_session(project.path(), "inproj-ignore-root").unwrap();
        assert!(n >= 1);
        assert_eq!(
            std::fs::read(project.path().join("a.txt")).unwrap(),
            b"from-backup"
        );
        assert_eq!(
            std::fs::read(other.path().join("a.txt")).unwrap(),
            b"untouched"
        );

        let rel_dir = project.path().join(BACKUP_DIR).join("inproj-ignore-rel");
        write_session_with_project_root(
            &rel_dir,
            "inproj-ignore-rel",
            "rel-2827",
            b"from-rel-ignored",
        );
        std::fs::write(project.path().join("a.txt"), b"dirty-rel").unwrap();
        restore_session(project.path(), "inproj-ignore-rel").unwrap();
        assert_eq!(
            std::fs::read(project.path().join("a.txt")).unwrap(),
            b"from-rel-ignored"
        );
        assert!(
            !std::env::current_dir()
                .unwrap()
                .join("rel-2827")
                .join("a.txt")
                .exists()
        );

        let store = TempDir::new().unwrap();
        std::fs::write(store.path().join(STORE_MARKER), STORE_MARKER_BYTES).unwrap();
        assert!(is_store_marker(store.path()));
        assert!(!store.path().join(".patchloom").join("backups").exists());
        let ext = store.path().join("ext-uses-root");
        let project_root = project.path().to_string_lossy().into_owned();
        write_session_with_project_root(&ext, "ext-uses-root", &project_root, b"from-store");
        std::fs::write(project.path().join("a.txt"), b"dirty-again").unwrap();
        restore_session(store.path(), "ext-uses-root").unwrap();
        assert_eq!(
            std::fs::read(project.path().join("a.txt")).unwrap(),
            b"from-store"
        );
        assert!(!store.path().join("a.txt").exists());
        assert_eq!(
            std::fs::read(other.path().join("a.txt")).unwrap(),
            b"untouched"
        );
    }

    #[test]
    fn marked_store_rejects_empty_or_relative_project_root() {
        let project = TempDir::new().unwrap();
        std::fs::write(project.path().join("a.txt"), b"keep-project").unwrap();

        let store = TempDir::new().unwrap();
        std::fs::write(store.path().join(STORE_MARKER), STORE_MARKER_BYTES).unwrap();
        std::fs::write(store.path().join("a.txt"), b"sentinel").unwrap();
        let empty = store.path().join("ext-empty-root");
        write_session_with_project_root(&empty, "ext-empty-root", "", b"from-empty");
        let err = restore_session(store.path(), "ext-empty-root").unwrap_err();
        assert!(
            crate::exit::is_invalid_input(&err),
            "empty project_root must be invalid_input, got: {err:#}"
        );
        let msg = err.to_string();
        assert!(
            msg.contains("absolute"),
            "empty project_root must require an absolute path, got: {msg}"
        );
        assert_eq!(
            std::fs::read(store.path().join("a.txt")).unwrap(),
            b"sentinel"
        );
        assert_eq!(
            std::fs::read(project.path().join("a.txt")).unwrap(),
            b"keep-project"
        );

        let store_rel = TempDir::new().unwrap();
        std::fs::write(store_rel.path().join(STORE_MARKER), STORE_MARKER_BYTES).unwrap();
        std::fs::write(store_rel.path().join("a.txt"), b"sentinel").unwrap();
        let rel = store_rel.path().join("ext-rel-root");
        write_session_with_project_root(&rel, "ext-rel-root", "rel-2827", b"from-rel");
        let err = restore_session(store_rel.path(), "ext-rel-root").unwrap_err();
        assert!(
            crate::exit::is_invalid_input(&err),
            "relative project_root must be invalid_input, got: {err:#}"
        );
        let msg = err.to_string();
        assert!(
            msg.contains("absolute"),
            "relative project_root must require an absolute path, got: {msg}"
        );
        assert_eq!(
            std::fs::read(project.path().join("a.txt")).unwrap(),
            b"keep-project"
        );
        assert!(
            !std::env::current_dir()
                .unwrap()
                .join("rel-2827")
                .join("a.txt")
                .exists()
        );
        assert_eq!(
            std::fs::read(store_rel.path().join("a.txt")).unwrap(),
            b"sentinel"
        );
    }

    #[test]
    fn backup_store_outside_project_apply_skips_patchloom() {
        let project = TempDir::new().unwrap();
        let store = TempDir::new().unwrap();
        let file = project.path().join("a.txt");
        std::fs::write(&file, "old\n").unwrap();
        let result = with_backup_store(store.path(), || {
            crate::api::replace_text(
                &file,
                "old",
                "new",
                &crate::api::ReplaceOptions::default(),
                crate::api::ApplyMode::Apply,
                None,
            )
        })
        .unwrap();
        assert!(result.applied, "{result:?}");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "new\n");
        assert!(
            !project.path().join(".patchloom").exists(),
            "project must not gain .patchloom"
        );
        let sessions = list_sessions(store.path()).unwrap();
        assert_eq!(sessions.len(), 1);
        let ts = sessions[0].timestamp.clone();
        let raw = std::fs::read_to_string(store.path().join(&ts).join("manifest.json")).unwrap();
        assert!(raw.contains("project_root"), "{raw}");
        assert!(restore_path_from_session(store.path(), &ts, &file).unwrap());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "old\n");
        std::fs::write(&file, "new\n").unwrap();
        assert!(restore_session(store.path(), &ts).unwrap() >= 1);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "old\n");
        assert!(!project.path().join(".patchloom").exists());
        remove_session(store.path(), &ts).unwrap();
        assert!(!store.path().join(&ts).exists());
    }

    #[test]
    fn backup_store_inside_project_keeps_dot_patchloom() {
        let project = TempDir::new().unwrap();
        let store = project.path().join("nested");
        std::fs::create_dir(&store).unwrap();
        let file = project.path().join("a.txt");
        std::fs::write(&file, "old\n").unwrap();
        let mut session = BackupSession::with_store(project.path(), &store).unwrap();
        session.save_before_write(&file).unwrap();
        let ts = session.finalize().unwrap().unwrap();
        assert!(project.path().join(BACKUP_DIR).join(&ts).is_dir());
        assert!(!store.join(&ts).exists());
        assert!(!is_store_marker(&store));
        std::fs::write(&file, "new\n").unwrap();
        assert!(restore_session(project.path(), &ts).unwrap() >= 1);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "old\n");
    }

    #[test]
    fn backup_store_missing_inside_project_keeps_dot_patchloom() {
        let project = TempDir::new().unwrap();
        let store = project.path().join("not-created");
        assert!(!store.exists());
        let file = project.path().join("a.txt");
        std::fs::write(&file, "old\n").unwrap();
        let mut session = BackupSession::with_store(project.path(), &store).unwrap();
        session.save_before_write(&file).unwrap();
        let ts = session.finalize().unwrap().unwrap();
        assert!(project.path().join(BACKUP_DIR).join(&ts).is_dir());
        assert!(
            !store.exists(),
            "a missing store inside the project must not be created as a flat store"
        );
    }

    #[test]
    fn backup_store_dotdot_outside_is_external() {
        let project = TempDir::new().unwrap();
        let store = project
            .path()
            .join("..")
            .join(format!("patchloom-ext-store-{}", std::process::id()));
        assert!(!store.exists());
        let file = project.path().join("a.txt");
        std::fs::write(&file, "old\n").unwrap();
        let mut session = BackupSession::with_store(project.path(), &store).unwrap();
        session.save_before_write(&file).unwrap();
        let ts = session.finalize().unwrap().unwrap();
        assert!(store.join(&ts).join("manifest.json").is_file());
        assert!(!project.path().join(".patchloom").exists());
        let _ = std::fs::remove_dir_all(&store);
    }

    #[test]
    fn external_store_with_nested_backups_lists_flat_sessions() {
        let project = TempDir::new().unwrap();
        let store = TempDir::new().unwrap();
        let nested = store.path().join(".patchloom").join("backups").join("old");
        std::fs::create_dir_all(&nested).unwrap();
        let old = Manifest {
            timestamp: "old".into(),
            entries: Vec::new(),
            created_dirs: Vec::new(),
        };
        std::fs::write(
            nested.join("manifest.json"),
            serde_json::to_string(&old).unwrap(),
        )
        .unwrap();
        let file = project.path().join("a.txt");
        std::fs::write(&file, "old\n").unwrap();
        with_backup_store(store.path(), || {
            crate::api::replace_text(
                &file,
                "old",
                "new",
                &crate::api::ReplaceOptions::default(),
                crate::api::ApplyMode::Apply,
                None,
            )
            .unwrap();
        });
        let sessions = list_sessions(store.path()).unwrap();
        assert!(
            sessions.iter().any(|session| {
                store
                    .path()
                    .join(&session.timestamp)
                    .join("manifest.json")
                    .is_file()
                    && !session.timestamp.contains('/')
                    && !session.timestamp.contains('\\')
            }),
            "flat session missing: {sessions:?}"
        );
        assert!(
            sessions.iter().all(|session| session.timestamp != "old"),
            "nested session is ignored, not listed beside the flat one: {sessions:?}"
        );
        assert!(restore_path_from_latest_backup(store.path(), &file).unwrap());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "old\n");
        assert!(!project.path().join(".patchloom").exists());
        assert!(nested.join("manifest.json").is_file());
        let (_listed, warnings) = collect_listed_sessions(store.path()).unwrap();
        assert!(
            warnings
                .iter()
                .all(|warning| !warning.contains(".patchloom")),
            "listing must not warn about the .patchloom container: {warnings:?}"
        );
    }

    #[test]
    fn backup_store_latest_backup_restores_project_file() {
        let project = TempDir::new().unwrap();
        let store = TempDir::new().unwrap();
        let file = project.path().join("a.txt");
        std::fs::write(&file, "old\n").unwrap();
        with_backup_store(store.path(), || {
            crate::api::replace_text(
                &file,
                "old",
                "new",
                &crate::api::ReplaceOptions::default(),
                crate::api::ApplyMode::Apply,
                None,
            )
            .unwrap();
        });
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "new\n");
        assert!(restore_path_from_latest_backup(store.path(), &file).unwrap());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "old\n");
        assert!(!project.path().join(".patchloom").exists());
    }

    struct ReleaseAdmit(std::thread::ThreadId);

    impl Drop for ReleaseAdmit {
        fn drop(&mut self) {
            release_backup_store_waiter(self.0);
        }
    }

    fn assert_session_under_store(project: &Path, store: &Path) {
        let project_backups = project.join(".patchloom").join("backups");
        let sessions = list_sessions(store).unwrap();
        assert_eq!(
            sessions.len(),
            1,
            "expected the session under the external store, project backups exist: {}",
            project_backups.exists()
        );
        let ts = &sessions[0].timestamp;
        assert!(
            store.join(ts).join("manifest.json").is_file(),
            "session directory must be <store>/{ts}"
        );
        assert!(
            !project_backups.join(ts).exists(),
            "project must not contain .patchloom/backups/{ts}"
        );
    }

    #[test]
    fn backup_store_is_visible_on_another_thread() {
        let project = TempDir::new().unwrap();
        let store = TempDir::new().unwrap();
        let file = project.path().join("created.txt");
        let file_for_worker = file.clone();
        let (id_tx, id_rx) = std::sync::mpsc::channel();
        let (go_tx, go_rx) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || {
            let id = std::thread::current().id();
            id_tx.send(id).unwrap();
            go_rx.recv().unwrap();
            let _release = ReleaseAdmit(id);
            crate::api::file_create(
                &file_for_worker,
                "from-thread\n",
                false,
                crate::api::ApplyMode::Apply,
                None,
            )
            .unwrap();
        });
        let worker_id = id_rx.recv().unwrap();
        // Admit before install or the test gate deadlocks the join.
        admit_backup_store_waiter(worker_id);
        with_backup_store(store.path(), || {
            go_tx.send(()).unwrap();
            worker.join().unwrap();
        });
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "from-thread\n");
        assert_session_under_store(project.path(), store.path());
    }

    #[test]
    fn outer_guard_drop_keeps_inner_store() {
        let project = TempDir::new().unwrap();
        let store_a = TempDir::new().unwrap();
        let store_b = TempDir::new().unwrap();
        let file = project.path().join("created.txt");
        let outer = BackupStoreGuard::install(store_a.path());
        let inner = BackupStoreGuard::install(store_b.path());
        drop(outer);
        crate::api::file_create(
            &file,
            "under-b\n",
            false,
            crate::api::ApplyMode::Apply,
            None,
        )
        .unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "under-b\n");
        assert_session_under_store(project.path(), store_b.path());
        assert!(
            list_sessions(store_a.path()).unwrap().is_empty(),
            "dropped outer store must not receive the session"
        );
        drop(inner);
        let later = project.path().join("later.txt");
        crate::api::file_create(
            &later,
            "in-project\n",
            false,
            crate::api::ApplyMode::Apply,
            None,
        )
        .unwrap();
        assert!(
            project.path().join(".patchloom").join("backups").is_dir(),
            "after the inner guard drops, the next session is in-project"
        );
        assert_eq!(list_sessions(store_b.path()).unwrap().len(), 1);
        assert!(list_sessions(store_a.path()).unwrap().is_empty());
    }

    #[test]
    fn backup_store_is_visible_inside_spawn_blocking() {
        let project = TempDir::new().unwrap();
        let store = TempDir::new().unwrap();
        let file = project.path().join("created.txt");
        let file_for_task = file.clone();
        let (ready_tx, ready_rx) = std::sync::mpsc::channel();
        let (go_tx, go_rx) = std::sync::mpsc::channel();
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .unwrap();
        let handle = rt.spawn(async move {
            tokio::task::spawn_blocking(move || {
                let id = std::thread::current().id();
                admit_backup_store_waiter(id);
                let _release = ReleaseAdmit(id);
                ready_tx.send(()).unwrap();
                go_rx.recv().unwrap();
                crate::api::file_create(
                    &file_for_task,
                    "from-blocking\n",
                    false,
                    crate::api::ApplyMode::Apply,
                    None,
                )
                .unwrap();
            })
            .await
            .unwrap();
        });
        ready_rx.recv().unwrap();
        with_backup_store(store.path(), || {
            go_tx.send(()).unwrap();
            rt.block_on(handle).unwrap();
        });
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "from-blocking\n");
        assert_session_under_store(project.path(), store.path());
    }
}
