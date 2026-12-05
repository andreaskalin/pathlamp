//! Watching a tree for changes, debounced, under the ignore rules.

use std::io;
use std::path::{Path, PathBuf};

/// What happened to a file, as the watcher saw it at the end of a window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChangeKind {
    Created,
    Modified,
    Removed,
}

/// A file that changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub path: PathBuf,
    pub kind: ChangeKind,
}

/// Reports changes to the files under a directory.
pub struct TreeWatcher;

impl TreeWatcher {
    /// Watches `root` and returns; the rest of the tree is walked on the
    /// watcher's thread. `on_change` is called from that thread, once per
    /// `DEBOUNCE` window, files only.
    pub fn new(
        _root: &Path,
        _on_change: impl Fn(Vec<Change>) + Send + 'static,
    ) -> io::Result<TreeWatcher> {
        todo!()
    }

    pub fn watched_directories(&self) -> usize {
        todo!()
    }

    /// True until the first walk has ended.
    pub fn is_scanning(&self) -> bool {
        todo!()
    }

    /// Why part of the tree is not watched, if so.
    pub fn unwatched(&self) -> Option<String> {
        todo!()
    }
}

/// What the walk and the window need of the system's watcher, so that a
/// test can make a watch fail.
trait Watch {
    fn watch(&mut self, dir: &Path) -> io::Result<()>;
    fn unwatch(&mut self, dir: &Path);
}

/// What the watcher's thread knows of the tree: the directories it
/// watches and the files it has listed in them.
struct Tree {
    unwatched: Option<String>,
}

impl Tree {
    /// A tree whose root is watched and nothing listed yet.
    fn new(_root: &Path) -> Tree {
        todo!()
    }

    fn watched(&self) -> usize {
        todo!()
    }

    /// Watches the directories under `dir`, which is watched, and lists
    /// their files; returns the files it did not know.
    fn scan(
        &mut self,
        _dir: &Path,
        _watcher: &mut impl Watch,
        _keep_going: &dyn Fn() -> bool,
    ) -> Vec<PathBuf> {
        todo!()
    }

    /// The changes made by a window whose events named `touched`.
    fn settle(&mut self, _touched: &[PathBuf], _watcher: &mut impl Watch) -> Vec<Change> {
        todo!()
    }
}

/// The kind of change of a file, from whether it was known before the
/// window and whether it is there after it.
fn kind_of(_known: bool, _there: bool) -> Option<ChangeKind> {
    todo!()
}

/// Refuses a backend that cannot watch a tree by its directories.
fn refuse(_kind: notify::WatcherKind) -> io::Result<()> {
    todo!()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn the_kind_comes_from_what_was_known_and_what_is_there() {
        assert_eq!(kind_of(false, true), Some(ChangeKind::Created));
        assert_eq!(kind_of(true, true), Some(ChangeKind::Modified));
        assert_eq!(kind_of(true, false), Some(ChangeKind::Removed));
        assert_eq!(kind_of(false, false), None);
    }

    #[test]
    fn the_kqueue_backend_is_refused_by_name() {
        let error = refuse(notify::WatcherKind::Kqueue).unwrap_err();
        assert!(error.to_string().contains("kqueue"), "{error}");
    }

    #[test]
    fn the_other_backends_are_taken() {
        for kind in [
            notify::WatcherKind::Inotify,
            notify::WatcherKind::Fsevent,
            notify::WatcherKind::ReadDirectoryChangesWatcher,
        ] {
            assert!(refuse(kind).is_ok(), "{kind:?}");
        }
    }

    /// Watches every directory but the one named `fails`.
    struct Failing {
        fails: PathBuf,
    }

    impl Watch for Failing {
        fn watch(&mut self, dir: &Path) -> io::Result<()> {
            if dir == self.fails {
                return Err(io::Error::other("inotify watch limit reached"));
            }
            Ok(())
        }

        fn unwatch(&mut self, _dir: &Path) {}
    }

    #[test]
    fn a_watch_that_fails_ends_the_walk_and_leaves_the_rest_running() {
        let root = fs::canonicalize(std::env::temp_dir())
            .unwrap()
            .join(format!("codeless-fs-tree-unit-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for dir in ["a", "b", "c"] {
            fs::create_dir_all(root.join(dir)).unwrap();
        }
        let mut watcher = Failing {
            fails: root.join("b"),
        };
        let mut tree = Tree::new(&root);

        tree.scan(&root, &mut watcher, &|| true);
        assert_eq!(tree.watched(), 2, "the root and a; neither b nor c");
        let reason = tree.unwatched.clone().expect("a reason");
        assert!(reason.contains("inotify watch limit reached"), "{reason}");
        assert!(
            reason.contains(&root.join("b").display().to_string()),
            "{reason}"
        );

        let file = root.join("a/new.md");
        fs::write(&file, "x\n").unwrap();
        assert_eq!(
            tree.settle(std::slice::from_ref(&file), &mut watcher),
            [Change {
                path: file,
                kind: ChangeKind::Created
            }]
        );
        let _ = fs::remove_dir_all(&root);
    }
}
