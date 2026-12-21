use std::path::{Component, Path, PathBuf};

use super::{file_append_bytes, file_create_bytes, file_delete};
use crate::api::ApplyMode;
use crate::containment::{AbsolutePathPolicy, PathGuard};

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

fn lexical_collapse(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}

/// A directory symlink plus `..` can resolve inside the project while the
/// original spelling lexically leaves it. Create and append must use the
/// resolved file.
#[test]
fn file_bytes_dotdot_through_dir_symlink_stays_inside() {
    let sandbox = tempfile::TempDir::new().unwrap();
    let mut proj = sandbox.path().to_path_buf();
    for name in ["d1", "d2", "d3", "d4", "d5", "d6"] {
        proj.push(name);
    }
    proj.push("proj");
    let nested = proj.join("a").join("b").join("c").join("d").join("e");
    std::fs::create_dir_all(&nested).unwrap();
    let inside = proj.join("inside.txt");
    std::fs::write(&inside, b"payload").unwrap();
    let link = proj.join("sub");
    if !try_symlink_dir(&nested, &link) {
        return;
    }
    let mut rel = PathBuf::from("sub");
    for _ in 0..5 {
        rel.push("..");
    }
    rel.push("inside.txt");
    let lexical = lexical_collapse(&proj.join(&rel));
    assert!(
        lexical.starts_with(sandbox.path()),
        "lexical {} left the sandbox",
        lexical.display()
    );
    assert!(
        !lexical.starts_with(&proj),
        "lexical {} stayed in the project; the fixture does not escape",
        lexical.display()
    );
    let guard = PathGuard::new(proj.clone(), AbsolutePathPolicy::Reject).unwrap();
    guard
        .check_path(rel.to_str().unwrap())
        .expect("guard must allow the resolved path");

    let err = file_create_bytes(&rel, b"new", false, ApplyMode::Apply, Some(&guard)).unwrap_err();
    assert!(
        crate::fallback::is_already_exists(&err),
        "create must see the resolved file, got {err}"
    );
    assert_eq!(std::fs::read(&inside).unwrap(), b"payload");
    assert!(!lexical.exists(), "create wrote {}", lexical.display());

    let appended = file_append_bytes(&rel, b"!", ApplyMode::Apply, Some(&guard)).unwrap();
    assert!(appended.applied, "{appended:?}");
    assert_eq!(std::fs::read(&inside).unwrap(), b"payload!");
    assert!(!lexical.exists(), "append wrote {}", lexical.display());
    let sessions = crate::backup::list_sessions(&proj).unwrap();
    let manifest = proj
        .join(".patchloom")
        .join("backups")
        .join(&sessions[0].timestamp)
        .join("manifest.json");
    let text = std::fs::read_to_string(&manifest).unwrap();
    assert!(
        !text.contains(".."),
        "backup manifest kept a parent segment: {text}"
    );

    std::fs::remove_file(&inside).unwrap();
    let created = file_create_bytes(&rel, b"fresh", false, ApplyMode::Apply, Some(&guard)).unwrap();
    assert!(created.applied, "{created:?}");
    assert_eq!(std::fs::read(&inside).unwrap(), b"fresh");
    assert!(!lexical.exists(), "create wrote {}", lexical.display());
}

#[test]
fn restore_dotdot_spelling_restores_resolved_file() {
    let sandbox = tempfile::TempDir::new().unwrap();
    let mut proj = sandbox.path().to_path_buf();
    for name in ["d1", "d2", "d3", "d4", "d5", "d6"] {
        proj.push(name);
    }
    proj.push("proj");
    let nested = proj.join("a").join("b").join("c").join("d").join("e");
    std::fs::create_dir_all(&nested).unwrap();
    let inside = proj.join("inside.txt");
    std::fs::write(&inside, b"payload").unwrap();
    let link = proj.join("sub");
    if !try_symlink_dir(&nested, &link) {
        return;
    }
    let mut rel = PathBuf::from("sub");
    for _ in 0..5 {
        rel.push("..");
    }
    rel.push("inside.txt");
    let lexical = lexical_collapse(&proj.join(&rel));
    assert!(lexical.starts_with(sandbox.path()) && !lexical.starts_with(&proj));
    if let Some(parent) = lexical.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(&lexical, b"decoy").unwrap();
    let guard = PathGuard::new(proj.clone(), AbsolutePathPolicy::Reject).unwrap();
    let appended = file_append_bytes(&rel, b"!", ApplyMode::Apply, Some(&guard)).unwrap();
    assert!(appended.applied, "{appended:?}");
    assert_eq!(std::fs::read(&inside).unwrap(), b"payload!");
    assert_eq!(std::fs::read(&lexical).unwrap(), b"decoy");
    let sessions = crate::backup::list_sessions(&proj).unwrap();
    let session_dir = proj
        .join(".patchloom")
        .join("backups")
        .join(&sessions[0].timestamp);
    let manifest_text = std::fs::read_to_string(session_dir.join("manifest.json")).unwrap();
    assert!(!manifest_text.contains(".."), "{manifest_text}");
    let blob = session_dir.join("inside.txt");
    assert!(blob.is_file(), "blob {}", blob.display());
    assert!(
        !blob
            .strip_prefix(&session_dir)
            .unwrap()
            .components()
            .any(|component| matches!(component, Component::ParentDir))
    );
    assert!(crate::backup::restore_path_from_latest_backup(&proj, &rel).unwrap());
    assert_eq!(std::fs::read(&inside).unwrap(), b"payload");
    assert_eq!(std::fs::read(&lexical).unwrap(), b"decoy");
    std::fs::write(&inside, b"dirty").unwrap();
    let restored = crate::backup::restore_session(&proj, &sessions[0].timestamp).unwrap();
    assert!(restored >= 1);
    assert_eq!(std::fs::read(&inside).unwrap(), b"payload");
    assert_eq!(std::fs::read(&lexical).unwrap(), b"decoy");

    let other = proj.join("other.txt");
    std::fs::write(&other, b"other").unwrap();
    let mut session = crate::backup::BackupSession::new(&proj).unwrap();
    session.save_before_write(&proj.join(&rel)).unwrap();
    session.save_before_write(&other).unwrap();
    let timestamp = session.finalize().unwrap().unwrap();
    let both = std::fs::read_to_string(
        proj.join(".patchloom")
            .join("backups")
            .join(&timestamp)
            .join("manifest.json"),
    )
    .unwrap();
    assert!(!both.contains(".."), "{both}");
    assert!(both.contains("inside.txt"), "{both}");
    assert!(both.contains("other.txt"), "{both}");
    std::fs::write(&inside, b"changed").unwrap();
    std::fs::write(&other, b"changed").unwrap();
    let count = crate::backup::restore_session(&proj, &timestamp).unwrap();
    assert_eq!(count, 2);
    assert_eq!(std::fs::read(&inside).unwrap(), b"payload");
    assert_eq!(std::fs::read(&other).unwrap(), b"other");
    assert_eq!(std::fs::read(&lexical).unwrap(), b"decoy");
}

/// Delete of the same spelling must remove the resolved file and must not
/// remove a file at the lexical `..` path. The backup manifest must not keep `..`.
#[test]
fn file_delete_dotdot_through_dir_symlink_removes_resolved_file() {
    let sandbox = tempfile::TempDir::new().unwrap();
    let mut proj = sandbox.path().to_path_buf();
    for name in ["d1", "d2", "d3", "d4", "d5", "d6"] {
        proj.push(name);
    }
    proj.push("proj");
    let nested = proj.join("a").join("b").join("c").join("d").join("e");
    std::fs::create_dir_all(&nested).unwrap();
    let inside = proj.join("inside.txt");
    std::fs::write(&inside, b"payload").unwrap();
    let link = proj.join("sub");
    if !try_symlink_dir(&nested, &link) {
        return;
    }
    let mut rel = PathBuf::from("sub");
    for _ in 0..5 {
        rel.push("..");
    }
    rel.push("inside.txt");
    let lexical = lexical_collapse(&proj.join(&rel));
    if let Some(parent) = lexical.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(&lexical, b"decoy").unwrap();
    let guard = PathGuard::new(proj.clone(), AbsolutePathPolicy::Reject).unwrap();
    guard
        .check_path_entry(rel.to_str().unwrap())
        .expect("guard must allow the entry spelling");

    let deleted = file_delete(&rel, ApplyMode::Apply, Some(&guard)).unwrap();
    assert!(deleted.applied, "{deleted:?}");
    assert!(!inside.exists(), "resolved file must be removed");
    assert_eq!(std::fs::read(&lexical).unwrap(), b"decoy");
    let sessions = crate::backup::list_sessions(&proj).unwrap();
    let manifest = std::fs::read_to_string(
        proj.join(".patchloom")
            .join("backups")
            .join(&sessions[0].timestamp)
            .join("manifest.json"),
    )
    .unwrap();
    assert!(!manifest.contains(".."), "{manifest}");
}

#[test]
fn file_append_bytes_unreadable_is_invalid_input() {
    let dir = tempfile::TempDir::new().unwrap();
    let file = dir.path().join("locked.txt");
    std::fs::write(&file, b"hello").unwrap();
    let hold = hold_exclusive(&file);
    if std::fs::read(&file).is_ok() {
        drop(hold);
        restore_mode(&file);
        return;
    }
    let err = file_append_bytes(&file, b"x", ApplyMode::Apply, None).unwrap_err();
    let msg = err.to_string();
    assert!(
        crate::exit::is_invalid_input(&err),
        "permission must be invalid_input, got {err:#}"
    );
    assert!(msg.contains("failed to read"), "{msg}");
    assert!(msg.contains("locked.txt"), "{msg}");
    assert!(
        msg.contains("Permission")
            || msg.contains("os error")
            || msg.contains("denied")
            || msg.contains("being used"),
        "OS detail missing from Display: {msg}"
    );
    assert_eq!(msg.matches("failed to read").count(), 1, "{msg}");
    drop(hold);
    restore_mode(&file);
    assert_eq!(std::fs::read(&file).unwrap(), b"hello");
}

#[test]
fn file_create_bytes_symlink_does_not_suggest_force() {
    let dir = tempfile::TempDir::new().unwrap();
    let target = dir.path().join("target.txt");
    let link = dir.path().join("link.txt");
    std::fs::write(&target, b"keep").unwrap();
    #[cfg(unix)]
    let linked = std::os::unix::fs::symlink(&target, &link).is_ok();
    #[cfg(windows)]
    let linked = std::os::windows::fs::symlink_file(&target, &link).is_ok();
    #[cfg(not(any(unix, windows)))]
    let linked = false;
    if !linked {
        return;
    }
    let err = file_create_bytes(&link, b"new", false, ApplyMode::Apply, None).unwrap_err();
    let msg = err.to_string();
    assert!(
        crate::exit::is_already_exists(&err),
        "symlink entry is already_exists, got {msg}"
    );
    assert!(msg.contains("not overwritten"), "{msg}");
    assert!(!msg.contains("force"), "{msg}");
    assert_eq!(std::fs::read(&target).unwrap(), b"keep");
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

/// Absolute `sub/../link.txt` so the spelling contains `..`.
fn dotdot_file_symlink() -> Option<(tempfile::TempDir, PathBuf, PathBuf)> {
    let dir = tempfile::TempDir::new().unwrap();
    let proj = dir.path().join("proj");
    let nested = proj.join("nested");
    std::fs::create_dir_all(&nested).unwrap();
    if !try_symlink_dir(&nested, &proj.join("sub")) {
        return None;
    }
    let target = proj.join("target.txt");
    let link = proj.join("link.txt");
    std::fs::write(&target, b"keep").unwrap();
    if !try_symlink_file(&target, &link) {
        return None;
    }
    let via = proj.join("sub").join("..").join("link.txt");
    Some((dir, via, target))
}

#[test]
fn file_create_bytes_dotdot_force_refuses_symlink() {
    let Some((_dir, via, target)) = dotdot_file_symlink() else {
        return;
    };
    let err = file_create_bytes(&via, b"new", true, ApplyMode::Apply, None).unwrap_err();
    let msg = err.to_string();
    assert!(
        crate::exit::is_invalid_input(&err),
        "force create through dotdot must refuse the link, got {msg}"
    );
    assert!(
        msg.contains("refusing to write through symlink destination"),
        "{msg}"
    );
    assert!(msg.contains("link.txt"), "{msg}");
    assert!(!msg.contains("target.txt"), "{msg}");
    assert_eq!(std::fs::read(&target).unwrap(), b"keep");

    let err = file_create_bytes(&via, b"new", false, ApplyMode::Apply, None).unwrap_err();
    let msg = err.to_string();
    assert!(
        crate::exit::is_already_exists(&err),
        "unforced create stays already_exists, got {msg}"
    );
    assert!(msg.contains("not overwritten"), "{msg}");
    assert!(!msg.contains("force"), "{msg}");
    assert_eq!(std::fs::read(&target).unwrap(), b"keep");
}

#[cfg(any(feature = "cli", feature = "files"))]
#[test]
fn file_create_dotdot_force_refuses_symlink() {
    let Some((_dir, via, target)) = dotdot_file_symlink() else {
        return;
    };
    let err = super::file_create(&via, "new", true, ApplyMode::Apply, None).unwrap_err();
    let msg = err.to_string();
    assert!(
        crate::exit::is_invalid_input(&err),
        "text force create through dotdot must refuse the link, got {msg}"
    );
    assert!(
        msg.contains("refusing to write through symlink destination"),
        "{msg}"
    );
    assert!(msg.contains("link.txt"), "{msg}");
    assert!(!msg.contains("target.txt"), "{msg}");
    assert_eq!(std::fs::read(&target).unwrap(), b"keep");
}

fn restore_mode(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o644));
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
}

fn hold_exclusive(path: &Path) -> Option<std::fs::File> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o000)).unwrap();
        None
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        std::fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(path)
            .ok()
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = path;
        None
    }
}
