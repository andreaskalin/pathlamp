//! A walk holds no directory open that it is not reading, however deep it
//! is: a process may have few files open, and a tree many levels.

#![cfg(target_os = "linux")]

use std::fs;
use std::path::Path;

use pathlamp_fs::{WalkOptions, walk_while};

/// How many files under `root` this process has open.
fn open_under(root: &Path) -> usize {
    let open = fs::read_dir("/proc/self/fd").unwrap();
    open.filter_map(|fd| fs::read_link(fd.unwrap().path()).ok())
        .filter(|file| file.starts_with(root))
        .count()
}

#[test]
fn a_walk_has_no_directory_open_between_its_entries() {
    let temp = tempfile::Builder::new()
        .prefix("pathlamp-fs-walk-handles-")
        .tempdir_in("/var/tmp")
        .unwrap();
    let root = pathlamp_platform::paths::canonicalize(temp.path()).unwrap();
    // Each level has a file that is left when the walk goes down.
    let mut dir = root.clone();
    for _ in 0..20 {
        dir.push("a");
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("z.md"), "x\n").unwrap();
    }
    let mut most = 0;
    let files = walk_while(&root, WalkOptions::default(), || {
        most = most.max(open_under(&root));
        true
    });
    assert_eq!(files.count(), 20);
    assert_eq!(most, 0);
}
