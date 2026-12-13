//! `list` and `stat` on real files in a temporary directory.

use std::fs;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use pathlamp_fs::{Kind, ListOptions, SortKey, list, stat};

fn dir(name: &str) -> (TempDir, PathBuf) {
    let handle = tempfile::Builder::new()
        .prefix(&format!("pathlamp-fs-list-{name}-"))
        .tempdir()
        .unwrap();
    let base = handle.path().to_owned();
    (handle, base)
}

fn names(dir: &Path, options: ListOptions) -> Vec<String> {
    list(dir, options)
        .unwrap()
        .into_iter()
        .map(|e| e.name)
        .collect()
}

#[test]
fn directories_first_then_natural_case_insensitive() {
    let (_dir, d) = dir("order");
    for sub in ["zeta", "Alpha"] {
        fs::create_dir(d.join(sub)).unwrap();
    }
    for file in ["file10.txt", "file2.txt", "Banana", "apple"] {
        fs::write(d.join(file), "x").unwrap();
    }
    assert_eq!(
        names(&d, ListOptions::default()),
        [
            "Alpha",
            "zeta",
            "apple",
            "Banana",
            "file2.txt",
            "file10.txt"
        ]
    );
}

#[test]
fn files_have_size_and_mtime_directories_do_not() {
    let (_dir, d) = dir("meta");
    fs::write(d.join("f"), "abc").unwrap();
    fs::create_dir(d.join("sub")).unwrap();
    let entries = list(&d, ListOptions::default()).unwrap();
    let (sub, f) = (&entries[0], &entries[1]);
    assert_eq!((sub.kind, sub.size, sub.mtime), (Kind::Dir, None, None));
    assert_eq!((f.kind, f.size), (Kind::File, Some(3)));
    assert!(f.mtime.unwrap() > 1_500_000_000);
}

#[test]
fn dotfiles_need_hidden() {
    let (_dir, d) = dir("hidden");
    fs::write(d.join(".env"), "").unwrap();
    fs::write(d.join("a"), "").unwrap();
    assert_eq!(names(&d, ListOptions::default()), ["a"]);
    let hidden = ListOptions {
        hidden: true,
        ..ListOptions::default()
    };
    assert_eq!(names(&d, hidden), [".env", "a"]);
}

#[test]
fn gitignore_applies_only_when_asked() {
    let (_dir, d) = dir("ignore");
    fs::write(d.join(".gitignore"), "*.log\n").unwrap();
    fs::write(d.join("a.log"), "").unwrap();
    fs::write(d.join("b.txt"), "").unwrap();
    assert_eq!(names(&d, ListOptions::default()), ["a.log", "b.txt"]);
    let ignoring = ListOptions {
        ignore: true,
        ..ListOptions::default()
    };
    assert_eq!(names(&d, ignoring), ["b.txt"]);
}

#[test]
fn sorts_by_size_after_directories() {
    let (_dir, d) = dir("size");
    fs::create_dir(d.join("sub")).unwrap();
    fs::write(d.join("big"), "xxxx").unwrap();
    fs::write(d.join("small"), "x").unwrap();
    let by_size = ListOptions {
        sort: SortKey::Size,
        ..ListOptions::default()
    };
    assert_eq!(names(&d, by_size), ["sub", "small", "big"]);
}

#[cfg(unix)]
#[test]
fn a_broken_symlink_is_an_entry_with_an_error() {
    let (_dir, d) = dir("broken");
    std::os::unix::fs::symlink("nowhere", d.join("dangling")).unwrap();
    std::os::unix::fs::symlink("f", d.join("ok")).unwrap();
    fs::write(d.join("f"), "x").unwrap();
    let entries = list(&d, ListOptions::default()).unwrap();
    let dangling = entries.iter().find(|e| e.name == "dangling").unwrap();
    assert_eq!(dangling.kind, Kind::Symlink);
    assert_eq!(dangling.error.as_ref().unwrap().code, 1001);
    assert_eq!(dangling.size, None);
    let ok = entries.iter().find(|e| e.name == "ok").unwrap();
    assert_eq!(
        (ok.kind, ok.size, ok.error.is_none()),
        (Kind::Symlink, Some(1), true)
    );
}

#[cfg(unix)]
#[test]
fn an_unreadable_subdirectory_is_an_ordinary_entry() {
    use std::os::unix::fs::PermissionsExt;
    /// Makes the directory removable again, also when an assertion fails.
    struct Restore(PathBuf);
    impl Drop for Restore {
        fn drop(&mut self) {
            let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o755));
        }
    }
    let (_dir, d) = dir("noperm");
    fs::create_dir(d.join("locked")).unwrap();
    let _restore = Restore(d.join("locked"));
    fs::set_permissions(d.join("locked"), fs::Permissions::from_mode(0o000)).unwrap();
    let entries = list(&d, ListOptions::default()).unwrap();
    assert_eq!(entries[0].name, "locked");
    assert_eq!(entries[0].kind, Kind::Dir);
    assert!(entries[0].error.is_none());
}

#[test]
fn the_listed_directory_itself_can_fail() {
    let (_dir, d) = dir("missing");
    let err = list(&d.join("nope"), ListOptions::default()).unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::NotFound);
}

#[test]
fn stat_matches_the_listing() {
    let (_dir, d) = dir("stat");
    fs::write(d.join("f"), "abc").unwrap();
    let listed = list(&d, ListOptions::default()).unwrap();
    assert_eq!(stat(&d.join("f")), listed[0]);
}
