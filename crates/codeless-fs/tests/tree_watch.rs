//! `TreeWatcher` on real trees in a temporary directory: one watcher per
//! test and a few directories each (the machine's inotify limits are
//! shared with other programs).

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use codeless_fs::{Change, ChangeKind, DEBOUNCE, TreeWatcher, WalkOptions, walk};

/// How long a test waits for a report or for the first walk to end.
const WAIT: Duration = Duration::from_secs(10);

struct Fixture {
    root: PathBuf,
    rx: Receiver<Vec<Change>>,
    watcher: Option<TreeWatcher>,
}

impl Fixture {
    /// A fresh tree, set up by `build` before the watch starts.
    fn new(name: &str, build: impl FnOnce(&Path)) -> Fixture {
        let root = fs::canonicalize(std::env::temp_dir())
            .unwrap()
            .join(format!("codeless-fs-tree-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        build(&root);
        let (tx, rx) = mpsc::channel();
        let watcher = TreeWatcher::new(&root, move |changes| {
            let _ = tx.send(changes);
        })
        .unwrap();
        let fixture = Fixture {
            root,
            rx,
            watcher: Some(watcher),
        };
        let began = Instant::now();
        while fixture.watcher().is_scanning() {
            assert!(began.elapsed() < WAIT, "the first walk did not end");
            std::thread::sleep(Duration::from_millis(5));
        }
        fixture
    }

    fn watcher(&self) -> &TreeWatcher {
        self.watcher.as_ref().unwrap()
    }

    fn path(&self, relative: &str) -> PathBuf {
        self.root.join(relative)
    }

    fn write(&self, relative: &str, text: &str) -> PathBuf {
        write(&self.root, relative, text);
        self.path(relative)
    }

    /// The changes reported until one for `path` of `kind`, that one
    /// included.
    fn until(&self, path: &Path, kind: ChangeKind) -> Vec<Change> {
        let mut seen = Vec::new();
        let began = Instant::now();
        loop {
            let left = WAIT.checked_sub(began.elapsed()).unwrap_or_else(|| {
                panic!(
                    "no {kind:?} for {} within {WAIT:?}; seen {seen:?}",
                    path.display()
                )
            });
            let Ok(batch) = self.rx.recv_timeout(left) else {
                continue;
            };
            let done = batch
                .iter()
                .any(|change| change.path == path && change.kind == kind);
            seen.extend(batch);
            if done {
                return seen;
            }
        }
    }

    /// Writes a file the watcher must report and returns everything
    /// reported until it is: whatever was done before it has been seen
    /// by then.
    fn sentinel(&self, name: &str) -> Vec<Change> {
        let sentinel = self.write(name, "sentinel\n");
        self.until(&sentinel, ChangeKind::Created)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        drop(self.watcher.take());
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn write(root: &Path, relative: &str, text: &str) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn change(path: &Path, kind: ChangeKind) -> Change {
    Change {
        path: path.to_path_buf(),
        kind,
    }
}

fn about<'a>(changes: &'a [Change], path: &Path) -> Vec<&'a Change> {
    changes
        .iter()
        .filter(|change| change.path == path)
        .collect()
}

#[test]
fn the_tree_but_not_what_it_ignores_is_watched_and_a_file_is_created_modified_and_removed() {
    let tree = Fixture::new("kinds", |root| {
        write(root, ".gitignore", "target/\n");
        fs::create_dir_all(root.join("a/b")).unwrap();
        fs::create_dir_all(root.join("target")).unwrap();
    });
    assert_eq!(tree.watcher().watched_directories(), 3);
    assert_eq!(tree.watcher().unwatched(), None);

    let file = tree.write("a/b/new.md", "one\n");
    let seen = tree.until(&file, ChangeKind::Created);
    assert_eq!(about(&seen, &file), [&change(&file, ChangeKind::Created)]);

    tree.write("a/b/new.md", "two\n");
    tree.until(&file, ChangeKind::Modified);

    fs::remove_file(&file).unwrap();
    tree.until(&file, ChangeKind::Removed);
}

#[test]
fn ignored_hidden_files_and_directories_are_never_reported() {
    let tree = Fixture::new("never", |root| {
        write(root, ".gitignore", "target/\n*.tmp.md\n");
        fs::create_dir_all(root.join("a")).unwrap();
        fs::create_dir_all(root.join("target")).unwrap();
    });
    assert_eq!(tree.watcher().watched_directories(), 2);

    tree.write("target/out.md", "built\n");
    let ignored = tree.write("a/draft.tmp.md", "one\n");
    tree.write("a/draft.tmp.md", "two\n");
    fs::remove_file(&ignored).unwrap();
    tree.write(".hidden.md", "secret\n");
    tree.write("a/.hidden.md", "secret\n");
    fs::create_dir(tree.path("a/sub")).unwrap();

    let seen = tree.sentinel("a/sentinel.md");
    assert_eq!(
        seen,
        [change(&tree.path("a/sentinel.md"), ChangeKind::Created)]
    );
}

#[test]
fn a_directory_made_with_its_parents_and_written_into_at_once_is_watched() {
    let tree = Fixture::new("mkdir", |root| {
        fs::create_dir_all(root.join("a")).unwrap();
    });

    fs::create_dir_all(tree.path("a/x/y")).unwrap();
    let first = tree.write("a/x/y/first.md", "one\n");
    tree.until(&first, ChangeKind::Created);

    let second = tree.write("a/x/y/second.md", "two\n");
    tree.until(&second, ChangeKind::Created);
    assert_eq!(tree.watcher().watched_directories(), 4);
}

/// Past a window: what follows is in the next one.
fn next_window() {
    std::thread::sleep(DEBOUNCE * 2);
}

/// What holds of ten writes whatever the windows they fall in: the file
/// is modified once or more, and neither created nor removed.
fn assert_only_modified(seen: &[Change], file: &Path) {
    let about = about(seen, file);
    assert!(!about.is_empty(), "no report for {}", file.display());
    assert!(
        about
            .iter()
            .all(|change| change.kind == ChangeKind::Modified),
        "{about:?}"
    );
}

/// What holds of a file made and removed whatever the windows: nothing,
/// or a creation followed by a removal; never a creation alone.
fn assert_fleeting(seen: &[Change], file: &Path) {
    let kinds: Vec<ChangeKind> = about(seen, file).iter().map(|c| c.kind).collect();
    assert!(
        kinds.is_empty() || kinds == [ChangeKind::Created, ChangeKind::Removed],
        "{kinds:?}"
    );
}

#[test]
fn ten_writes_are_reports_of_modified_whatever_the_windows() {
    let tree = Fixture::new("ten", |root| {
        write(root, "busy.md", "0\n");
    });
    let file = tree.path("busy.md");

    for n in 1..=10 {
        tree.write("busy.md", &format!("{n}\n"));
    }
    assert_only_modified(&tree.sentinel("sentinel.md"), &file);
}

#[test]
fn ten_writes_in_windows_of_their_own_are_reports_of_modified() {
    let tree = Fixture::new("ten-split", |root| {
        write(root, "busy.md", "0\n");
    });
    let file = tree.path("busy.md");

    for n in 1..=10 {
        tree.write("busy.md", &format!("{n}\n"));
        next_window();
    }
    let seen = tree.sentinel("sentinel.md");
    assert_only_modified(&seen, &file);
    assert!(about(&seen, &file).len() > 1, "the windows did not split");
}

#[test]
fn a_file_created_and_removed_is_not_reported_alone_as_created() {
    let tree = Fixture::new("fleeting", |_| {});

    let fleeting = tree.write("fleeting.md", "here\n");
    fs::remove_file(&fleeting).unwrap();
    assert_fleeting(&tree.sentinel("sentinel.md"), &fleeting);
}

#[test]
fn a_file_created_and_removed_in_windows_of_its_own_is_created_then_removed() {
    let tree = Fixture::new("fleeting-split", |_| {});

    let fleeting = tree.write("fleeting.md", "here\n");
    next_window();
    fs::remove_file(&fleeting).unwrap();
    next_window();
    let seen = tree.sentinel("sentinel.md");
    assert_fleeting(&seen, &fleeting);
    assert_eq!(
        about(&seen, &fleeting),
        [
            &change(&fleeting, ChangeKind::Created),
            &change(&fleeting, ChangeKind::Removed)
        ]
    );
}

#[test]
fn a_save_by_rename_over_a_known_file_is_modified() {
    let tree = Fixture::new("rename", |root| {
        write(root, "saved.md", "old\n");
    });
    let file = tree.path("saved.md");

    let temporary = tree.write("saved.md.new", "new\n");
    fs::rename(&temporary, &file).unwrap();
    let seen = tree.sentinel("sentinel.md");
    assert_eq!(about(&seen, &file), [&change(&file, ChangeKind::Modified)]);
    assert_eq!(about(&seen, &temporary), Vec::<&Change>::new());
}

#[test]
fn the_files_whose_write_is_reported_are_those_a_walk_lists() {
    let files = [
        "a.md",
        "x.tmp.md",
        "keep.tmp.md",
        "scratch.md",
        "sub/b.md",
        "sub/local.md",
        "sub/scratch.md",
        "sub/deep/local.md",
        "sub/deep/c.md",
        "build/out.md",
        ".hidden.md",
        ".hidden/x.md",
        "sub/.hidden.md",
    ];
    let tree = Fixture::new("differential", |root| {
        write(root, ".gitignore", "*.tmp.md\n!keep.tmp.md\nbuild/\n");
        write(root, ".ignore", "scratch.md\n");
        write(root, "sub/.gitignore", "local.md\n");
        write(root, "sub/deep/.gitignore", "!local.md\n");
        for file in files {
            write(root, file, "0\n");
        }
        fs::write(root.join("sub/binary"), b"\0\x01\x02").unwrap();
    });

    for file in files {
        tree.write(file, "1\n");
    }
    fs::write(tree.path("sub/binary"), b"\0\x03\x04").unwrap();
    let expected: HashSet<PathBuf> = walk(&tree.root, WalkOptions::default())
        .into_iter()
        .collect();
    let sentinel = tree.path("zz-sentinel.md");
    let reported: HashSet<PathBuf> = tree
        .sentinel("zz-sentinel.md")
        .into_iter()
        .map(|change| change.path)
        .filter(|path| *path != sentinel)
        .collect();
    assert_eq!(reported, expected);
    assert!(expected.contains(&tree.path("keep.tmp.md")));
    assert!(expected.contains(&tree.path("sub/deep/local.md")));
}

#[test]
fn a_path_that_is_not_a_directory_is_refused() {
    let dir = fs::canonicalize(std::env::temp_dir())
        .unwrap()
        .join(format!("codeless-fs-tree-refused-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("file.md");
    fs::write(&file, "x\n").unwrap();

    assert!(TreeWatcher::new(&file, |_| {}).is_err());
    assert!(TreeWatcher::new(&dir.join("missing"), |_| {}).is_err());
    let _ = fs::remove_dir_all(&dir);
}
