//! A line of an ignore file that is not UTF-8 ends nothing: the rules
//! before and after it hold, for a walk, a list and the ignored directory
//! of a file, and nothing is said of the file, of which all is read.
//! Story ignore-line-not-utf8.

use std::fs;
use std::path::{Path, PathBuf};

use pathlamp_fs::{ListOptions, Untold, WalkOptions, ignored_ancestor, list, walk};

const IGNORE_FILES: [&str; 3] = [".gitignore", ".ignore", ".git/info/exclude"];

/// Rules with a line in Latin-1 between them, by itself and in a comment.
const TEXT: &[u8] = b"first\n# f\xf6r\nr\xe4ksm\xf6rg\xe5s\n*\xe5?\nlast\n";

struct Tree {
    root: PathBuf,
    _temp: tempfile::TempDir,
}

impl Tree {
    fn new() -> Tree {
        let temp = tempfile::Builder::new()
            .prefix("pathlamp-not-utf8-")
            .tempdir()
            .unwrap();
        let root = pathlamp_platform::paths::canonicalize(temp.path()).unwrap();
        Tree { root, _temp: temp }
    }

    fn write(&self, name: impl AsRef<Path>, text: &[u8]) -> PathBuf {
        let path = self.root.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, text).unwrap();
        path
    }

    /// The files a walk finds, relative to the root.
    fn walked(&self) -> Vec<PathBuf> {
        let relative = |path: PathBuf| path.strip_prefix(&self.root).unwrap().to_path_buf();
        let found = walk(&self.root, WalkOptions::default());
        found.into_iter().map(relative).collect()
    }
}

#[test]
fn the_rules_before_and_after_the_line_hold_in_each_ignore_file() {
    for name in IGNORE_FILES {
        let tree = Tree::new();
        for dir in ["first", "kept", "last"] {
            tree.write(format!("{dir}/a.md"), b"a\n");
        }
        tree.write(name, TEXT);
        let mut untold = Untold::new();
        assert_eq!(tree.walked(), [Path::new("kept/a.md")], "{name}: walk");
        let options = ListOptions {
            ignore: true,
            ..ListOptions::default()
        };
        let listed = list(&tree.root, options).unwrap();
        let listed: Vec<_> = listed.iter().map(|entry| entry.name.as_str()).collect();
        assert_eq!(listed, ["kept"], "{name}: list");
        for (dir, left_out) in [("first", true), ("kept", false), ("last", true)] {
            let dir = tree.root.join(dir);
            let ancestor = ignored_ancestor(&tree.root, &dir.join("a.md"));
            assert_eq!(ancestor, left_out.then_some(dir), "{name}: ancestor");
        }
        let told = untold.take();
        assert!(
            told.iter().all(|file| !file.path.starts_with(&tree.root)),
            "{name}: {told:?}"
        );
    }
}

/// As it does for git, which compares bytes. A system whose names are
/// characters cannot have such a file, and there is nothing to leave out.
#[cfg(unix)]
#[test]
fn a_rule_in_another_encoding_holds_for_the_names_in_it() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    for name in IGNORE_FILES {
        let tree = Tree::new();
        tree.write("kept.md", b"a\n");
        tree.write(name, b"r\xe4ka\n*\xe5?\n");
        for dir in [&b"r\xe4ka"[..], b"bl\xe5b"] {
            let dir = tree.root.join(OsStr::from_bytes(dir));
            if fs::create_dir(&dir).is_ok() {
                fs::write(dir.join("a.md"), "a\n").unwrap();
            }
        }
        let mut untold = Untold::new();
        assert_eq!(tree.walked(), [Path::new("kept.md")], "{name}");
        let told = untold.take();
        assert!(
            told.iter().all(|file| !file.path.starts_with(&tree.root)),
            "{name}: {told:?}"
        );
    }
}
