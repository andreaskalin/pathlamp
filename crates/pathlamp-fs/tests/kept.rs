//! The copies of a damaged state file: the same bytes are kept once,
//! however often they are met.

use std::fs;
use std::path::{Path, PathBuf};

use pathlamp_fs::{NotWritten, write_kept};

const NAME: &str = "key.json";

fn dir() -> (tempfile::TempDir, PathBuf) {
    let handle = tempfile::Builder::new()
        .prefix("pathlamp-kept-")
        .tempdir()
        .unwrap();
    let dir = handle.path().to_owned();
    (handle, dir)
}

/// Writes over `file`, whose content is taken as damaged.
fn write(dir: &Path, file: &Path) -> Result<(), NotWritten> {
    write_kept(dir, file, b"[]", |_| false)
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn the_same_damaged_bytes_are_kept_once_and_others_beside_them() {
    let (_temp, dir) = dir();
    let file = dir.join(NAME);
    for damaged in ["one", "one", "two", "two", "one"] {
        fs::write(&file, damaged).unwrap();
        write(&dir, &file).unwrap();
    }
    assert_eq!(
        names(&dir),
        [NAME, "key.json.damaged", "key.json.damaged.2"]
    );
    let kept = |name: &str| fs::read_to_string(dir.join(name)).unwrap();
    assert_eq!(kept("key.json.damaged"), "one");
    assert_eq!(kept("key.json.damaged.2"), "two");
}

/// The name is so long that the copy beside it can be made, and the file
/// that a write makes before it renames it cannot.
#[test]
fn a_write_that_fails_every_time_leaves_one_copy() {
    let (_temp, dir) = dir();
    let name = "k".repeat(240);
    let file = dir.join(&name);
    fs::write(&file, "damaged").unwrap();
    for _ in 0..3 {
        let written = write(&dir, &file);
        assert!(
            matches!(written, Err(NotWritten::Failed { .. })),
            "{written:?}"
        );
    }
    assert_eq!(names(&dir), [name.clone(), format!("{name}.damaged")]);
    assert_eq!(fs::read_to_string(&file).unwrap(), "damaged");
}

/// A link in the place of a copy is no copy, whatever it leads to.
#[cfg(unix)]
#[test]
fn a_link_to_the_same_bytes_is_not_taken_for_the_copy() {
    let (_temp, dir) = dir();
    let file = dir.join(NAME);
    fs::write(&file, "damaged").unwrap();
    fs::write(dir.join("elsewhere"), "damaged").unwrap();
    let link = dir.join("key.json.damaged");
    std::os::unix::fs::symlink(dir.join("elsewhere"), &link).unwrap();
    write(&dir, &file).unwrap();
    assert!(link.symlink_metadata().unwrap().is_symlink());
    let second = dir.join("key.json.damaged.2");
    assert_eq!(fs::read_to_string(second).unwrap(), "damaged");
}
