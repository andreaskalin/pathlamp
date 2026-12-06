//! Neither lookup on `PATH` (the clipboard's `find_on_path` and
//! `spawn::resolve`) finds a program through a relative entry, even
//! when that entry really holds an executable file. Nothing is run.

#![cfg(unix)]

use std::ffi::OsStr;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use codeless_platform::clipboard::find_on_path;
use codeless_platform::spawn::resolve;

/// `to` relative to `from`, for plain absolute paths.
fn relative_to(to: &Path, from: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for _ in from.components().skip(1) {
        out.push("..");
    }
    out.push(to.strip_prefix("/").unwrap());
    out
}

#[test]
fn neither_lookup_finds_a_program_in_a_relative_path_entry() {
    let dir = std::env::temp_dir().join(format!("cl-which-rel-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let program = dir.join("tool");
    fs::write(&program, "").unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();

    let cwd = std::env::current_dir().unwrap();
    let relative = relative_to(&dir, &cwd);
    assert!(relative.is_relative());
    assert!(cwd.join(&relative).join("tool").is_file());

    for entry in [relative.as_os_str(), OsStr::new(""), OsStr::new(".")] {
        assert_eq!(find_on_path("tool", entry), None, "{entry:?}");
        assert_eq!(resolve("tool", None, Some(entry)), None, "{entry:?}");
    }
    // An absolute entry after the relative one is still searched.
    let mixed = std::env::join_paths([relative.as_path(), dir.as_path()]).unwrap();
    assert_eq!(find_on_path("tool", &mixed), Some(program.clone()));
    assert_eq!(resolve("tool", None, Some(&mixed)), Some(program));

    let _ = fs::remove_dir_all(&dir);
}
