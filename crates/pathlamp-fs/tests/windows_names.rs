//! A walk, a listing and a tree watcher on Windows, in a directory whose
//! path is written as people write it: each file is the one of that name,
//! also where Windows reads the plain path otherwise (`a.` is `a`, `con`
//! the console) or not at all (a long one), and its path has the form
//! `paths::canonicalize` gives. These tests only exist on Windows, and
//! run on the Windows CI job.
#![cfg(windows)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use pathlamp_fs::{
    Change, ChangeKind, ListOptions, TreeWatcher, WalkOptions, ignored_ancestor, list, walk,
};
use pathlamp_platform::paths;

/// How long a test waits: a file taken for the console is read until
/// somebody types.
const WAIT: Duration = Duration::from_secs(30);

/// Names a plain path does not give, and two that it does.
const NAMES: [&str; 6] = ["a", "a.", "aux.md", "con", "nul.txt", "z.md"];

/// A directory with one file for each of [`NAMES`], whose text is its
/// name.
struct Desk {
    /// Canonical, in the plain form.
    root: PathBuf,
    /// The same in the extended form, in which any file can be made.
    extended: PathBuf,
    _temp: tempfile::TempDir,
}

impl Desk {
    fn new() -> Desk {
        let temp = tempfile::Builder::new()
            .prefix("cl-names-")
            .tempdir()
            .unwrap();
        let desk = Desk {
            root: paths::canonicalize(temp.path()).unwrap(),
            extended: fs::canonicalize(temp.path()).unwrap(),
            _temp: temp,
        };
        assert!(!desk.root.to_str().unwrap().starts_with(r"\\?\"));
        for name in NAMES {
            desk.write(name, name);
        }
        desk
    }

    /// Writes the file `name` and gives its canonical path.
    fn write(&self, name: &str, text: &str) -> PathBuf {
        let file = self.extended.join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, text).unwrap();
        paths::canonicalize(file).unwrap()
    }
}

/// The name of a directory whose plain path is too long for Windows.
fn long() -> String {
    ["d".repeat(150), "e".repeat(150)].join(r"\")
}

/// What `work` gives, within [`WAIT`].
#[track_caller]
fn bounded<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || sender.send(work()));
    receiver.recv_timeout(WAIT).expect("it did not end in time")
}

/// Each of `files` with its text.
fn read(files: Vec<PathBuf>) -> BTreeMap<PathBuf, String> {
    files
        .into_iter()
        .map(|file| {
            let text = fs::read_to_string(&file).unwrap();
            (file, text)
        })
        .collect()
}

#[test]
fn a_walk_gives_every_file_by_its_canonical_path() {
    let desk = Desk::new();
    let mut expected: BTreeMap<PathBuf, String> = NAMES
        .iter()
        .map(|name| (desk.write(name, name), (*name).to_owned()))
        .collect();
    for name in [r"sub.\b.md".to_owned(), format!(r"{}\c.md", long())] {
        expected.insert(desk.write(&name, &name), name);
    }
    desk.write(".gitignore", "left-out.md\n");
    desk.write("left-out.md", "");
    desk.write(r"sub\left-out.md", "");
    let root = desk.root.clone();
    let walked = bounded(move || read(walk(&root, WalkOptions::default())));
    assert_eq!(walked, expected);
    let written = |files: &BTreeMap<PathBuf, String>| -> Vec<String> {
        files
            .keys()
            .map(|path| path.display().to_string())
            .collect()
    };
    assert_eq!(written(&walked), written(&expected));
}

#[test]
fn a_listing_describes_every_file_by_its_canonical_path() {
    let desk = Desk::new();
    // Of other sizes: `a.` read as `a` would show.
    let mut expected: Vec<(String, String, Option<u64>)> = NAMES
        .iter()
        .enumerate()
        .map(|(size, name)| {
            let path = desk.write(name, &"x".repeat(size));
            let path = path.to_str().unwrap().to_owned();
            ((*name).to_owned(), path, Some(size as u64))
        })
        .collect();
    expected.sort();
    for ignore in [false, true] {
        let root = desk.root.clone();
        let options = ListOptions {
            ignore,
            ..ListOptions::default()
        };
        let mut listed: Vec<_> = bounded(move || list(&root, options))
            .unwrap()
            .into_iter()
            .map(|entry| {
                assert_eq!(entry.error, None, "{}", entry.name);
                let path = entry.path.to_str().unwrap().to_owned();
                (entry.name, path, entry.size)
            })
            .collect();
        listed.sort();
        assert_eq!(listed, expected, "ignore: {ignore}");
    }
}

/// What the ignore rules leave out is found by its own name, and walked
/// by the path given.
#[test]
fn an_ignored_directory_is_given_by_its_canonical_path() {
    let desk = Desk::new();
    desk.write(".gitignore", "aux/\n");
    desk.write(r"sub.\.gitignore", "*\n");
    for name in [r"aux\b.md", r"sub.\b.md"] {
        let file = desk.write(name, "text");
        let directory = ignored_ancestor(&desk.root, &file).expect(name);
        let expected = paths::canonicalize(desk.extended.join(name).parent().unwrap()).unwrap();
        assert_eq!(directory, expected);
    }
    let listed = desk.write(r"other.\b.md", "text");
    assert_eq!(ignored_ancestor(&desk.root, &listed), None);
}

/// The changes reported until one for each of `files`.
#[track_caller]
fn reported(changes: &Receiver<Vec<Change>>, files: &[PathBuf]) -> Vec<Change> {
    let began = Instant::now();
    let mut seen: Vec<Change> = Vec::new();
    while !files
        .iter()
        .all(|file| seen.iter().any(|change| change.path == *file))
    {
        let left = WAIT.checked_sub(began.elapsed()).unwrap_or_default();
        match changes.recv_timeout(left) {
            Ok(window) => seen.extend(window),
            Err(error) => panic!("{error}: of {files:?} only {seen:?}"),
        }
    }
    seen
}

#[test]
fn a_tree_with_a_long_directory_is_watched_whole() {
    let desk = Desk::new();
    let deep = desk.write(&format!(r"{}\c.md", long()), "");
    // After the long ones in the order of the walk.
    let later = desk.write(r"later\d.md", "");
    let odd = desk.write(r"sub.\b.md", "");
    let (sender, changes) = mpsc::channel();
    let root = desk.root.clone();
    let watcher = bounded(move || {
        let watcher = TreeWatcher::new(&root, move |window| {
            let _ = sender.send(window);
        })
        .unwrap();
        while watcher.is_scanning() {
            thread::sleep(Duration::from_millis(5));
        }
        watcher
    });
    assert_eq!(watcher.unwatched(), None);
    assert_eq!(watcher.watched_directories(), 5);

    let files = [deep, later, odd, paths::join(&desk.root, "a.")];
    for file in &files {
        fs::write(file, "changed").unwrap();
    }
    for change in reported(&changes, &files) {
        assert_eq!(change.kind, ChangeKind::Modified);
        let path = change.path.to_str().unwrap();
        let expected = files.iter().find(|file| **file == change.path);
        assert_eq!(expected.and_then(|file| file.to_str()), Some(path));
    }

    let new = desk.write(r"new.\e.md", "new");
    let seen = reported(&changes, std::slice::from_ref(&new));
    assert!(
        seen.iter()
            .any(|change| change.path == new && change.kind == ChangeKind::Created)
    );
    fs::remove_file(&new).unwrap();
    let seen = reported(&changes, std::slice::from_ref(&new));
    assert_eq!(seen.last().unwrap().kind, ChangeKind::Removed);
}

/// The root itself may be a directory only the extended form names.
#[test]
fn a_tree_in_a_long_directory_is_watched() {
    let desk = Desk::new();
    let file = desk.write(&format!(r"{}\c.md", long()), "");
    let root: &Path = file.parent().unwrap();
    let (sender, changes) = mpsc::channel();
    let _watcher = TreeWatcher::new(root, move |window| {
        let _ = sender.send(window);
    })
    .unwrap();
    fs::write(&file, "changed").unwrap();
    reported(&changes, std::slice::from_ref(&file));
}
