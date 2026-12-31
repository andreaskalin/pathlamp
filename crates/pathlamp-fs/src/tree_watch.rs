//! Watching a tree for changes, debounced, under the ignore rules.
//!
//! A [`TreeWatcher`] watches each directory of a tree that a
//! [`walk`](crate::walk) enters, one non-recursive watch per directory,
//! so that what the project ignores (`target/`, `node_modules/`) costs
//! nothing. [`TreeWatcher::new`] watches the root and returns; a thread
//! of its own walks the rest, then collects the events of each
//! [`DEBOUNCE`] window and lists the directories they name with the
//! walk's own filters. The kind of a change comes from that listing and
//! the one before, not from the events, whose kinds differ per backend:
//! a file is created when it was not known and is there, modified when
//! known and there, removed when known and gone. A directory that
//! appears is watched and walked, and the files already in it are
//! created.
//!
//! When the system drops events (inotify's queue overflows), `notify`
//! flags one for a rescan: the thread then lists every watched
//! directory again, and a known file whose modification time or size
//! differs from its listing's is modified.
//!
//! On Windows the watcher keeps every path in the extended form
//! ([`paths::literal`]): `notify` gives a directory to the system as it
//! is written, and joins the names of its events to it. What the watcher
//! tells has the form of a canonical path ([`paths::plain`]).

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Instant, SystemTime};

use notify::{EventKind, RecommendedWatcher, RecursiveMode};
use pathlamp_platform::paths;
use pathlamp_platform::regular::Patience;
use pathlamp_platform::sight::Sight;

use crate::walk::{WalkOptions, builder, is_listed_file};
use crate::watch::{DEBOUNCE, into_io, locked};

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

/// What the thread tells the handle.
struct Status {
    watched: usize,
    scanning: bool,
    unwatched: Option<String>,
}

/// What the watcher's thread is sent: a path an event named, a rescan
/// asked for by an event, or the end.
enum Message {
    Touched(PathBuf),
    Rescan,
    Stop,
}

/// Sends what `event` tells the watcher's thread; access is not a
/// change.
fn forward(event: notify::Event, events: &Sender<Message>) {
    if event.need_rescan() {
        let _ = events.send(Message::Rescan);
    }
    if matches!(event.kind, EventKind::Access(_)) {
        return;
    }
    for path in event.paths {
        let _ = events.send(Message::Touched(path));
    }
}

/// Reports changes to the files under a directory, except what the
/// project's ignore rules leave out. Dropping it ends the watch.
pub struct TreeWatcher {
    status: Arc<Mutex<Status>>,
    stopping: Arc<AtomicBool>,
    stop: Sender<Message>,
    thread: Option<JoinHandle<()>>,
}

impl TreeWatcher {
    /// Watches `root` and returns; the rest of the tree is walked on the
    /// watcher's thread. `on_change` is called from that thread, once per
    /// `DEBOUNCE` window, files only. The error is the root's: not a
    /// directory, or not watchable, or a system watcher that cannot
    /// watch a tree.
    pub fn new(
        root: &Path,
        on_change: impl Fn(Vec<Change>) + Send + 'static,
    ) -> io::Result<TreeWatcher> {
        TreeWatcher::new_in(Sight::default(), root, on_change)
    }

    /// [`TreeWatcher::new`] in `sight`, which says whether a directory that
    /// changed leads away: it is then no longer one of the tree.
    pub fn new_in(
        sight: Sight,
        root: &Path,
        on_change: impl Fn(Vec<Change>) + Send + 'static,
    ) -> io::Result<TreeWatcher> {
        refuse(<RecommendedWatcher as notify::Watcher>::kind())?;
        let root = std::path::absolute(root)?;
        let metadata = fs::metadata(&root).map_err(|error| {
            io::Error::new(error.kind(), format!("{}: {error}", root.display()))
        })?;
        if !metadata.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::NotADirectory,
                format!("{} is not a directory", root.display()),
            ));
        }
        let root = paths::literal(&root);
        let (tx, rx) = mpsc::channel();
        let events = tx.clone();
        let mut notify =
            notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
                if let Ok(event) = event {
                    forward(event, &events);
                }
            })
            .map_err(into_io)?;
        Watch::watch(&mut notify, &root)?;
        let status = Arc::new(Mutex::new(Status {
            watched: 1,
            scanning: true,
            unwatched: None,
        }));
        let stopping = Arc::new(AtomicBool::new(false));
        let thread = {
            let status = Arc::clone(&status);
            let stopping = Arc::clone(&stopping);
            std::thread::Builder::new()
                .name("pathlamp-tree-watch".into())
                .spawn(move || run(sight, &root, notify, &rx, &status, stopping, on_change))?
        };
        Ok(TreeWatcher {
            status,
            stopping,
            stop: tx,
            thread: Some(thread),
        })
    }

    /// How many directories are watched, the root included.
    pub fn watched_directories(&self) -> usize {
        locked(&self.status).watched
    }

    /// True until the first walk has ended.
    pub fn is_scanning(&self) -> bool {
        locked(&self.status).scanning
    }

    /// Why part of the tree is not watched, if so.
    pub fn unwatched(&self) -> Option<String> {
        locked(&self.status).unwatched.clone()
    }
}

impl Drop for TreeWatcher {
    fn drop(&mut self) {
        self.stopping.store(true, Ordering::Relaxed);
        let _ = self.stop.send(Message::Stop);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The watcher's thread: the first walk, then one settled window after
/// another until the stop message.
fn run(
    sight: Sight,
    root: &Path,
    mut watcher: impl Watch,
    rx: &Receiver<Message>,
    status: &Mutex<Status>,
    stopping: Arc<AtomicBool>,
    on_change: impl Fn(Vec<Change>),
) {
    let mut tree = Tree::new(root);
    tree.sight = sight;
    tree.stopping = Arc::clone(&stopping);
    tree.scan(root, &mut watcher, &|| !stopping.load(Ordering::Relaxed));
    publish(&tree, status);
    while let Ok(first) = rx.recv() {
        let mut events = Events::default();
        if !events.take(first) {
            return;
        }
        let began = Instant::now();
        while let Some(left) = DEBOUNCE.checked_sub(began.elapsed()) {
            match rx.recv_timeout(left) {
                Ok(message) => {
                    if !events.take(message) {
                        return;
                    }
                }
                Err(RecvTimeoutError::Disconnected) => return,
                Err(RecvTimeoutError::Timeout) => break,
            }
        }
        let changes = tree.settle(&events.touched, events.rescan, &mut watcher);
        publish(&tree, status);
        if !changes.is_empty() {
            on_change(changes);
        }
    }
}

/// The messages of one window: the paths named, in the order first
/// named, and whether a rescan was asked for.
#[derive(Default)]
struct Events {
    touched: Vec<PathBuf>,
    seen: HashSet<PathBuf>,
    rescan: bool,
}

impl Events {
    /// Takes `message` into the window; false for the end.
    fn take(&mut self, message: Message) -> bool {
        match message {
            Message::Touched(path) => {
                if self.seen.insert(path.clone()) {
                    self.touched.push(path);
                }
            }
            Message::Rescan => self.rescan = true,
            Message::Stop => return false,
        }
        true
    }
}

/// Tells the handle what the thread knows, the first walk being over.
fn publish(tree: &Tree, status: &Mutex<Status>) {
    let mut status = locked(status);
    status.watched = tree.watched();
    status.scanning = false;
    status.unwatched.clone_from(&tree.unwatched);
}

/// What the walk and the window need of the system's watcher, so that a
/// test can make a watch fail.
trait Watch {
    fn watch(&mut self, dir: &Path) -> io::Result<()>;
    fn unwatch(&mut self, dir: &Path);
}

impl Watch for RecommendedWatcher {
    fn watch(&mut self, dir: &Path) -> io::Result<()> {
        notify::Watcher::watch(self, dir, RecursiveMode::NonRecursive).map_err(into_io)
    }

    fn unwatch(&mut self, dir: &Path) {
        // The directory may be gone, and its watch with it.
        let _ = notify::Watcher::unwatch(self, dir);
    }
}

/// What the watcher's thread knows of the tree: the directories it
/// watches and the files it has listed in them, with their stamps.
struct Tree {
    /// By which it is told whether a directory leads away by now.
    sight: Sight,
    dirs: HashSet<PathBuf>,
    known: HashMap<PathBuf, Stamp>,
    unwatched: Option<String>,
    /// Ends a walk of a directory that appears when the watcher drops.
    stopping: Arc<AtomicBool>,
}

impl Tree {
    /// A tree whose root is watched and nothing listed yet.
    fn new(root: &Path) -> Tree {
        Tree {
            sight: Sight::default(),
            dirs: HashSet::from([root.to_path_buf()]),
            known: HashMap::new(),
            unwatched: None,
            stopping: Arc::default(),
        }
    }

    fn watched(&self) -> usize {
        self.dirs.len()
    }

    /// Whether the watched `dir` is still a directory. A link that leads away
    /// may have come in its place, or in that of one above it: then it is
    /// none, and is not looked at.
    fn is_still_there(&self, dir: &Path) -> bool {
        self.sight.leads_by_now(dir).away().is_none() && dir.is_dir()
    }

    /// Watches the directories under `dir`, which is watched, and lists
    /// their files; returns the files it did not know. A watch that
    /// fails ends the walk, and its reason is kept.
    fn scan(
        &mut self,
        dir: &Path,
        watcher: &mut impl Watch,
        keep_going: &dyn Fn() -> bool,
    ) -> Vec<PathBuf> {
        let mut found = Vec::new();
        let patience = Patience::default();
        for entry in builder(dir, WalkOptions::default(), &patience).build() {
            if !keep_going() {
                break;
            }
            let entry = match entry {
                Ok(entry) => entry,
                Err(error) => {
                    if let Some((path, error)) = unreadable_directory(&error) {
                        self.cannot_watch(&path, &error);
                    }
                    continue;
                }
            };
            let Some(file_type) = entry.file_type() else {
                continue;
            };
            if entry.depth() == 0 {
                continue;
            }
            let path = entry.path().to_path_buf();
            if file_type.is_dir() {
                if self.dirs.contains(&path) {
                    continue;
                }
                if let Err(error) = watcher.watch(&path) {
                    self.cannot_watch(&path, &error);
                    break;
                }
                self.dirs.insert(path);
            } else if file_type.is_file() && is_listed_file(&path, &patience) {
                let stamp = Stamp::of(entry.metadata().ok());
                if self.known.insert(path.clone(), stamp).is_none() {
                    found.push(path);
                }
            }
        }
        found
    }

    /// The changes made by a window whose events named `touched`, in
    /// the order they were first named; with `rescan`, also those found
    /// by listing every watched directory again.
    fn settle(
        &mut self,
        touched: &[PathBuf],
        rescan: bool,
        watcher: &mut impl Watch,
    ) -> Vec<Change> {
        let mut window = Window::default();
        let mut listings: HashMap<PathBuf, Listing> = HashMap::new();
        for path in touched {
            if self.dirs.contains(path) {
                if self.is_still_there(path) {
                    continue;
                }
                self.forget(path, watcher, &mut window);
            }
            let Some(parent) = path.parent() else {
                continue;
            };
            if !self.dirs.contains(parent) {
                continue;
            }
            // Off Windows nothing leads away.
            if !listings.contains_key(parent) && self.sight.leads_by_now(parent).away().is_some() {
                let parent = parent.to_path_buf();
                self.forget(&parent, watcher, &mut window);
                continue;
            }
            let listing = listings
                .entry(parent.to_path_buf())
                .or_insert_with(|| Listing::of(parent));
            if listing.dirs.contains(path) {
                if self.known.remove(path).is_some() {
                    window.note(path, true, Some(false));
                }
                if !self.dirs.contains(path) {
                    self.add(path, watcher, &mut window);
                }
                continue;
            }
            let before = self.known.contains_key(path);
            let there = if let Some(&stamp) = listing.files.get(path) {
                self.known.insert(path.clone(), stamp);
                Some(true)
            } else {
                self.known.remove(path);
                // There, but left out by the rules: not a change to tell.
                (!is_file(path)).then_some(false)
            };
            window.note(path, before, there);
        }
        if rescan {
            self.rescan(watcher, &mut window);
        }
        window.changes()
    }

    /// Lists every watched directory again and notes what differs from
    /// what is known: a file not known is created, a known file whose
    /// stamp changed is modified, a known file gone is removed, and a
    /// directory that appeared is watched and walked. The watcher
    /// dropping ends it.
    fn rescan(&mut self, watcher: &mut impl Watch, window: &mut Window) {
        let mut dirs: Vec<PathBuf> = self.dirs.iter().cloned().collect();
        dirs.sort();
        let mut listings = Vec::new();
        for dir in dirs {
            if self.stopping.load(Ordering::Relaxed) {
                return;
            }
            if !self.dirs.contains(&dir) {
                continue;
            }
            if self.is_still_there(&dir) {
                let listing = Listing::of(&dir);
                listings.push((dir, listing));
            } else {
                self.forget(&dir, watcher, window);
            }
        }
        let listed: HashMap<&Path, &Listing> = listings
            .iter()
            .map(|(dir, listing)| (dir.as_path(), listing))
            .collect();
        let mut gone: Vec<PathBuf> = self
            .known
            .keys()
            .filter(|file| {
                file.parent()
                    .and_then(|dir| listed.get(dir))
                    .is_some_and(|listing| !listing.files.contains_key(*file))
            })
            .cloned()
            .collect();
        gone.sort();
        for file in gone {
            self.known.remove(&file);
            // There, but left out by the rules: not a change to tell.
            window.note(&file, true, (!is_file(&file)).then_some(false));
        }
        for (_, listing) in &listings {
            let mut files: Vec<(&PathBuf, &Stamp)> = listing.files.iter().collect();
            files.sort_by_key(|(file, _)| *file);
            for (file, &stamp) in files {
                match self.known.insert(file.clone(), stamp) {
                    None => window.note(file, false, Some(true)),
                    Some(before) if before != stamp => window.note(file, true, Some(true)),
                    Some(_) => {}
                }
            }
        }
        for (_, listing) in &listings {
            let mut appeared: Vec<&PathBuf> = listing
                .dirs
                .iter()
                .filter(|dir| !self.dirs.contains(*dir))
                .collect();
            appeared.sort();
            for dir in appeared {
                self.add(dir, watcher, window);
            }
        }
    }

    /// Watches the directory `dir` that appeared and walks it; the files
    /// in it are created.
    fn add(&mut self, dir: &Path, watcher: &mut impl Watch, window: &mut Window) {
        if let Err(error) = watcher.watch(dir) {
            self.cannot_watch(dir, &error);
            return;
        }
        self.dirs.insert(dir.to_path_buf());
        let stopping = Arc::clone(&self.stopping);
        for file in self.scan(dir, watcher, &|| !stopping.load(Ordering::Relaxed)) {
            window.note(&file, false, Some(true));
        }
    }

    /// Forgets the watched directory `dir`, which is gone, and what is
    /// under it; the files known there are removed.
    fn forget(&mut self, dir: &Path, watcher: &mut impl Watch, window: &mut Window) {
        let gone: Vec<PathBuf> = self
            .dirs
            .iter()
            .filter(|watched| watched.starts_with(dir))
            .cloned()
            .collect();
        for watched in gone {
            watcher.unwatch(&watched);
            self.dirs.remove(&watched);
        }
        let mut files: Vec<PathBuf> = self
            .known
            .keys()
            .filter(|file| file.starts_with(dir))
            .cloned()
            .collect();
        files.sort();
        for file in files {
            self.known.remove(&file);
            window.note(&file, true, Some(false));
        }
    }

    /// Keeps the first reason a directory could not be watched.
    fn cannot_watch(&mut self, dir: &Path, error: &io::Error) {
        if self.unwatched.is_none() {
            let dir = paths::plain(dir.to_path_buf());
            self.unwatched = Some(format!("{}: {error}", dir.display()));
        }
    }
}

/// A file's modification time and size, which tell a rescan whether a
/// known file changed. Either is missing when it cannot be read.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Stamp {
    modified: Option<SystemTime>,
    len: Option<u64>,
}

impl Stamp {
    fn of(metadata: Option<fs::Metadata>) -> Stamp {
        Stamp {
            modified: metadata.as_ref().and_then(|m| m.modified().ok()),
            len: metadata.map(|m| m.len()),
        }
    }
}

/// The directory a walk error says it was not allowed to read, with the
/// reason. Other errors (a file that vanished, a broken link, a loop)
/// are not about watching and name nothing.
fn unreadable_directory(error: &ignore::Error) -> Option<(PathBuf, io::Error)> {
    match error {
        ignore::Error::WithDepth { err, .. } => unreadable_directory(err),
        ignore::Error::Partial(errors) => errors.iter().find_map(unreadable_directory),
        ignore::Error::WithPath { path, err } => {
            let io_error = err.io_error()?;
            let is_dir = fs::symlink_metadata(path).is_ok_and(|meta| meta.is_dir());
            (is_dir && io_error.kind() == io::ErrorKind::PermissionDenied)
                .then(|| (path.clone(), io::Error::from(io_error.kind())))
        }
        _ => None,
    }
}

/// A watched directory's entries as the walk lets them through, its
/// files with their stamps.
struct Listing {
    files: HashMap<PathBuf, Stamp>,
    dirs: HashSet<PathBuf>,
}

impl Listing {
    /// Lists `dir` at depth one with the walk's filters, whose rules
    /// include those of the directories above it. A directory that cannot
    /// be read lists nothing.
    fn of(dir: &Path) -> Listing {
        let mut listing = Listing {
            files: HashMap::new(),
            dirs: HashSet::new(),
        };
        let patience = Patience::default();
        let entries = builder(dir, WalkOptions::default(), &patience)
            .max_depth(Some(1))
            .build()
            .filter_map(Result::ok)
            .filter(|entry| entry.depth() == 1);
        for entry in entries {
            let Some(file_type) = entry.file_type() else {
                continue;
            };
            let path = entry.path().to_path_buf();
            if file_type.is_dir() {
                listing.dirs.insert(path);
            } else if file_type.is_file() && is_listed_file(&path, &patience) {
                listing.files.insert(path, Stamp::of(entry.metadata().ok()));
            }
        }
        listing
    }
}

/// The files a window touched, in the order first touched, with whether
/// each was known when the window began and whether it is there at its
/// end (`None`: there, but not to be told).
#[derive(Default)]
struct Window {
    order: Vec<PathBuf>,
    before: HashMap<PathBuf, bool>,
    after: HashMap<PathBuf, Option<bool>>,
}

impl Window {
    /// What is known of `path` now; `before` counts only the first time.
    fn note(&mut self, path: &Path, before: bool, there: Option<bool>) {
        if !self.before.contains_key(path) {
            self.before.insert(path.to_path_buf(), before);
            self.order.push(path.to_path_buf());
        }
        self.after.insert(path.to_path_buf(), there);
    }

    fn changes(self) -> Vec<Change> {
        self.order
            .into_iter()
            .filter_map(|path| {
                let there = self.after.get(&path).copied().flatten()?;
                let kind = kind_of(self.before[&path], there)?;
                Some(Change {
                    path: paths::plain(path),
                    kind,
                })
            })
            .collect()
    }
}

/// A regular file is at `path`, links not followed.
fn is_file(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_file())
}

/// The kind of change of a file, from whether it was known before the
/// window and whether it is there after it.
fn kind_of(known: bool, there: bool) -> Option<ChangeKind> {
    match (known, there) {
        (false, true) => Some(ChangeKind::Created),
        (true, true) => Some(ChangeKind::Modified),
        (true, false) => Some(ChangeKind::Removed),
        (false, false) => None,
    }
}

/// Refuses a backend that cannot watch a tree by its directories:
/// kqueue (the BSDs; macOS uses FSEvents) reports a write to a file only
/// when the file itself is watched, one descriptor per file.
fn refuse(kind: notify::WatcherKind) -> io::Result<()> {
    if kind == notify::WatcherKind::Kqueue {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "the kqueue file watcher cannot watch a tree by its directories",
        ));
    }
    Ok(())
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
        let tmp = tempfile::Builder::new()
            .prefix("pathlamp-fs-tree-unit-")
            .tempdir()
            .unwrap();
        let root = fs::canonicalize(tmp.path()).unwrap();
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
            tree.settle(std::slice::from_ref(&file), false, &mut watcher),
            [Change {
                path: file,
                kind: ChangeKind::Created
            }]
        );
    }

    /// Watches every directory.
    struct Quiet;

    impl Watch for Quiet {
        fn watch(&mut self, _dir: &Path) -> io::Result<()> {
            Ok(())
        }

        fn unwatch(&mut self, _dir: &Path) {}
    }

    #[cfg(unix)]
    #[test]
    fn an_unreadable_directory_is_a_reason_though_the_watcher_never_fails() {
        use std::os::unix::fs::PermissionsExt;

        struct Restore(PathBuf);
        impl Drop for Restore {
            fn drop(&mut self) {
                let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o755));
            }
        }

        let tmp = tempfile::Builder::new()
            .prefix("pathlamp-fs-tree-unreadable-")
            .tempdir()
            .unwrap();
        let root = fs::canonicalize(tmp.path()).unwrap();
        let locked = root.join("locked");
        fs::create_dir_all(&locked).unwrap();
        let _restore = Restore(locked.clone());
        fs::create_dir_all(root.join("open")).unwrap();
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
        if fs::read_dir(&locked).is_ok() {
            // Permissions do not bind this process (root).
            return;
        }
        let mut tree = Tree::new(&root);

        tree.scan(&root, &mut Quiet, &|| true);

        let reason = tree.unwatched.clone().expect("a reason");
        assert!(reason.contains("locked"), "{reason}");
    }

    /// A scanned tree in a temporary directory, whose window the test
    /// closes itself: whatever it did before `settle` is one window.
    fn scanned(name: &str, build: impl FnOnce(&Path)) -> (tempfile::TempDir, PathBuf, Tree) {
        let tmp = tempfile::Builder::new()
            .prefix(&format!("pathlamp-fs-tree-window-{name}-"))
            .tempdir()
            .unwrap();
        let root = fs::canonicalize(tmp.path()).unwrap();
        build(&root);
        let mut tree = Tree::new(&root);
        tree.scan(&root, &mut Quiet, &|| true);
        (tmp, root, tree)
    }

    fn settled(tree: &mut Tree, file: &Path) -> Vec<Change> {
        tree.settle(std::slice::from_ref(&file.to_path_buf()), false, &mut Quiet)
    }

    fn change(path: &Path, kind: ChangeKind) -> Change {
        Change {
            path: path.to_path_buf(),
            kind,
        }
    }

    #[test]
    fn many_writes_in_one_window_are_one_modified() {
        let (_tmp, root, mut tree) = scanned("writes", |root| {
            fs::write(root.join("busy.md"), "0\n").unwrap();
        });
        let file = root.join("busy.md");
        for n in 1..=10 {
            fs::write(&file, format!("{n}\n")).unwrap();
        }
        assert_eq!(
            tree.settle(&[file.clone(), file.clone()], false, &mut Quiet),
            [change(&file, ChangeKind::Modified)]
        );
    }

    #[test]
    fn a_file_created_and_removed_in_one_window_is_not_reported() {
        let (_tmp, root, mut tree) = scanned("fleeting", |_| {});
        let file = root.join("fleeting.md");
        fs::write(&file, "here\n").unwrap();
        fs::remove_file(&file).unwrap();
        assert_eq!(settled(&mut tree, &file), []);
        assert!(!tree.known.contains_key(&file));
    }

    #[test]
    fn a_file_created_and_written_in_one_window_is_created() {
        let (_tmp, root, mut tree) = scanned("created", |_| {});
        let file = root.join("new.md");
        fs::write(&file, "one\n").unwrap();
        fs::write(&file, "two\n").unwrap();
        assert_eq!(
            settled(&mut tree, &file),
            [change(&file, ChangeKind::Created)]
        );
    }

    #[test]
    fn a_known_file_removed_and_made_again_in_one_window_is_modified() {
        let (_tmp, root, mut tree) = scanned("again", |root| {
            fs::write(root.join("saved.md"), "old\n").unwrap();
        });
        let file = root.join("saved.md");
        fs::remove_file(&file).unwrap();
        fs::write(&file, "new\n").unwrap();
        assert_eq!(
            settled(&mut tree, &file),
            [change(&file, ChangeKind::Modified)]
        );
    }

    #[test]
    fn a_known_file_written_and_removed_in_one_window_is_removed() {
        let (_tmp, root, mut tree) = scanned("gone", |root| {
            fs::write(root.join("gone.md"), "old\n").unwrap();
        });
        let file = root.join("gone.md");
        fs::write(&file, "new\n").unwrap();
        fs::remove_file(&file).unwrap();
        assert_eq!(
            settled(&mut tree, &file),
            [change(&file, ChangeKind::Removed)]
        );
    }

    #[test]
    fn windows_that_split_report_each_window() {
        let (_tmp, root, mut tree) = scanned("split", |_| {});
        let file = root.join("split.md");
        fs::write(&file, "one\n").unwrap();
        assert_eq!(
            settled(&mut tree, &file),
            [change(&file, ChangeKind::Created)]
        );
        fs::remove_file(&file).unwrap();
        assert_eq!(
            settled(&mut tree, &file),
            [change(&file, ChangeKind::Removed)]
        );
    }

    /// Watches every directory and keeps which.
    #[derive(Default)]
    struct Recording {
        watched: Vec<PathBuf>,
    }

    impl Watch for Recording {
        fn watch(&mut self, dir: &Path) -> io::Result<()> {
            self.watched.push(dir.to_path_buf());
            Ok(())
        }

        fn unwatch(&mut self, _dir: &Path) {}
    }

    /// A window with no event but the rescan flag.
    fn rescanned(tree: &mut Tree, watcher: &mut impl Watch) -> Vec<Change> {
        let mut changes = tree.settle(&[], true, watcher);
        changes.sort_by(|a, b| a.path.cmp(&b.path));
        changes
    }

    #[test]
    fn an_event_with_the_rescan_flag_asks_for_a_rescan() {
        let (tx, rx) = mpsc::channel();
        forward(
            notify::Event::new(EventKind::Other).set_flag(notify::event::Flag::Rescan),
            &tx,
        );
        drop(tx);
        let messages: Vec<Message> = rx.iter().collect();
        assert!(
            matches!(messages[..], [Message::Rescan]),
            "{} messages",
            messages.len()
        );
    }

    #[test]
    fn a_rescan_reports_each_change_whose_events_were_lost() {
        let (_tmp, root, mut tree) = scanned("rescan", |root| {
            fs::create_dir_all(root.join("sub")).unwrap();
            fs::write(root.join("kept.md"), "kept\n").unwrap();
            fs::write(root.join("changed.md"), "old\n").unwrap();
            fs::write(root.join("gone.md"), "gone\n").unwrap();
            fs::write(root.join("sub/changed.md"), "old\n").unwrap();
            fs::write(root.join("sub/gone.md"), "gone\n").unwrap();
        });
        fs::write(root.join("changed.md"), "new and longer\n").unwrap();
        fs::write(root.join("sub/changed.md"), "new and longer\n").unwrap();
        fs::write(root.join("new.md"), "new\n").unwrap();
        fs::write(root.join("sub/new.md"), "new\n").unwrap();
        fs::remove_file(root.join("gone.md")).unwrap();
        fs::remove_file(root.join("sub/gone.md")).unwrap();
        assert_eq!(
            rescanned(&mut tree, &mut Quiet),
            [
                change(&root.join("changed.md"), ChangeKind::Modified),
                change(&root.join("gone.md"), ChangeKind::Removed),
                change(&root.join("new.md"), ChangeKind::Created),
                change(&root.join("sub/changed.md"), ChangeKind::Modified),
                change(&root.join("sub/gone.md"), ChangeKind::Removed),
                change(&root.join("sub/new.md"), ChangeKind::Created),
            ]
        );
        assert_eq!(rescanned(&mut tree, &mut Quiet), [], "nothing twice");
    }

    #[test]
    fn a_directory_made_during_the_lost_events_is_watched_after_a_rescan() {
        let (_tmp, root, mut tree) = scanned("rescan-dir", |_| {});
        let dir = root.join("fresh");
        fs::create_dir_all(dir.join("deeper")).unwrap();
        fs::write(dir.join("a.md"), "a\n").unwrap();
        fs::write(dir.join("deeper/b.md"), "b\n").unwrap();
        let mut watcher = Recording::default();
        assert_eq!(
            rescanned(&mut tree, &mut watcher),
            [
                change(&dir.join("a.md"), ChangeKind::Created),
                change(&dir.join("deeper/b.md"), ChangeKind::Created),
            ]
        );
        assert_eq!(watcher.watched, [dir.clone(), dir.join("deeper")]);

        let later = dir.join("deeper/later.md");
        fs::write(&later, "later\n").unwrap();
        assert_eq!(
            settled(&mut tree, &later),
            [change(&later, ChangeKind::Created)]
        );
    }

    #[test]
    fn a_rescan_reports_a_file_whose_size_or_time_changed_and_no_other() {
        let (_tmp, root, mut tree) = scanned("stamps", |root| {
            for name in ["same.md", "sized.md", "timed.md"] {
                fs::write(root.join(name), "text\n").unwrap();
            }
        });
        fs::write(root.join("sized.md"), "longer text\n").unwrap();
        let timed = fs::File::options()
            .write(true)
            .open(root.join("timed.md"))
            .unwrap();
        timed
            .set_modified(std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1))
            .unwrap();
        drop(timed);
        assert_eq!(
            rescanned(&mut tree, &mut Quiet),
            [
                change(&root.join("sized.md"), ChangeKind::Modified),
                change(&root.join("timed.md"), ChangeKind::Modified),
            ]
        );
    }

    #[test]
    fn a_rescan_ends_when_the_watcher_drops() {
        let (_tmp, root, mut tree) = scanned("rescan-stop", |_| {});
        fs::write(root.join("new.md"), "new\n").unwrap();
        tree.stopping.store(true, Ordering::Relaxed);
        assert_eq!(rescanned(&mut tree, &mut Quiet), []);
    }

    #[test]
    fn a_rescan_message_is_settled_by_the_watchers_thread() {
        let (_tmp, root, _) = scanned("rescan-thread", |root| {
            fs::write(root.join("first.md"), "first\n").unwrap();
        });
        let (tx, rx) = mpsc::channel();
        let (reports, reported) = mpsc::channel();
        let thread = {
            let root = root.clone();
            std::thread::spawn(move || {
                let status = Mutex::new(Status {
                    watched: 1,
                    scanning: true,
                    unwatched: None,
                });
                let sight = Sight::default();
                run(
                    sight,
                    &root,
                    Quiet,
                    &rx,
                    &status,
                    Arc::default(),
                    |changes| {
                        let _ = reports.send(changes);
                    },
                );
            })
        };
        let wait = std::time::Duration::from_secs(10);
        // A report shows the first walk is over.
        let first = root.join("first.md");
        tx.send(Message::Touched(first.clone())).unwrap();
        assert_eq!(
            reported.recv_timeout(wait).unwrap(),
            [change(&first, ChangeKind::Modified)]
        );
        fs::remove_file(&first).unwrap();
        tx.send(Message::Rescan).unwrap();
        assert_eq!(
            reported.recv_timeout(wait).unwrap(),
            [change(&first, ChangeKind::Removed)]
        );
        tx.send(Message::Stop).unwrap();
        thread.join().unwrap();
    }

    /// Watches every directory and keeps which, and which were let go.
    #[derive(Default)]
    struct Logging {
        watched: Vec<PathBuf>,
        unwatched: Vec<PathBuf>,
    }

    impl Watch for Logging {
        fn watch(&mut self, dir: &Path) -> io::Result<()> {
            self.watched.push(dir.to_path_buf());
            Ok(())
        }

        fn unwatch(&mut self, dir: &Path) {
            self.unwatched.push(dir.to_path_buf());
        }
    }

    #[test]
    fn a_directory_that_is_gone_is_unwatched_with_those_under_it_and_its_files_are_removed() {
        let (_tmp, root, mut tree) = scanned("forget", |root| {
            fs::create_dir_all(root.join("sub/deeper")).unwrap();
            fs::create_dir_all(root.join("subway")).unwrap();
            fs::write(root.join("sub/a.md"), "a\n").unwrap();
            fs::write(root.join("sub/deeper/b.md"), "b\n").unwrap();
            fs::write(root.join("subway/c.md"), "c\n").unwrap();
        });
        assert_eq!(tree.watched(), 4);
        fs::remove_dir_all(root.join("sub")).unwrap();
        let mut watcher = Logging::default();
        let mut changes = tree.settle(&[root.join("sub")], false, &mut watcher);
        changes.sort_by(|a, b| a.path.cmp(&b.path));
        assert_eq!(
            changes,
            [
                change(&root.join("sub/a.md"), ChangeKind::Removed),
                change(&root.join("sub/deeper/b.md"), ChangeKind::Removed),
            ]
        );
        watcher.unwatched.sort();
        assert_eq!(
            watcher.unwatched,
            [root.join("sub"), root.join("sub/deeper")]
        );
        assert_eq!(tree.watched(), 2, "the root and subway");
        assert!(tree.known.contains_key(&root.join("subway/c.md")));
        assert!(!tree.known.contains_key(&root.join("sub/a.md")));
    }

    #[test]
    fn a_directory_gone_during_lost_events_is_unwatched_by_a_rescan() {
        let (_tmp, root, mut tree) = scanned("forget-rescan", |root| {
            fs::create_dir_all(root.join("sub")).unwrap();
            fs::write(root.join("sub/a.md"), "a\n").unwrap();
        });
        fs::remove_dir_all(root.join("sub")).unwrap();
        let mut watcher = Logging::default();
        assert_eq!(
            rescanned(&mut tree, &mut watcher),
            [change(&root.join("sub/a.md"), ChangeKind::Removed)]
        );
        assert_eq!(watcher.unwatched, [root.join("sub")]);
        assert_eq!(tree.watched(), 1);
    }

    #[test]
    fn the_walk_lists_a_regular_text_file_and_neither_a_link_nor_a_binary_file() {
        let (_tmp, root, tree) = scanned("scan-kinds", |root| {
            fs::write(root.join("text.md"), "text\n").unwrap();
            fs::write(root.join("binary"), b"\0\x01\x02").unwrap();
            #[cfg(unix)]
            std::os::unix::fs::symlink(root.join("text.md"), root.join("link.md")).unwrap();
        });
        let mut known: Vec<&PathBuf> = tree.known.keys().collect();
        known.sort();
        assert_eq!(known, [&root.join("text.md")]);
    }

    #[test]
    fn a_known_file_that_became_binary_is_there_but_not_a_change_to_tell() {
        let (_tmp, root, mut tree) = scanned("became-binary", |root| {
            fs::write(root.join("was"), "text\n").unwrap();
        });
        let file = root.join("was");
        fs::write(&file, b"\0\x01\x02").unwrap();
        assert_eq!(settled(&mut tree, &file), []);
        assert!(!tree.known.contains_key(&file));
        let (_tmp, root, mut tree) = scanned("became-binary-rescan", |root| {
            fs::write(root.join("was"), "text\n").unwrap();
        });
        fs::write(root.join("was"), b"\0\x01\x02").unwrap();
        assert_eq!(rescanned(&mut tree, &mut Quiet), []);
    }

    #[test]
    fn a_watch_that_is_let_go_reports_no_more_events() {
        let tmp = tempfile::Builder::new()
            .prefix("pathlamp-fs-tree-unwatch-")
            .tempdir()
            .unwrap();
        let root = fs::canonicalize(tmp.path()).unwrap();
        let (tx, rx) = mpsc::channel();
        let mut watcher =
            notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
                if let Ok(event) = event {
                    let _ = tx.send(event.paths);
                }
            })
            .unwrap();
        Watch::watch(&mut watcher, &root).unwrap();
        let wait = std::time::Duration::from_secs(10);
        let first = root.join("first.md");
        fs::write(&first, "1\n").unwrap();
        loop {
            let paths = rx.recv_timeout(wait).expect("an event while watched");
            if paths.contains(&first) {
                break;
            }
        }

        Watch::unwatch(&mut watcher, &root);
        let second = root.join("second.md");
        fs::write(&second, "2\n").unwrap();
        let quiet = std::time::Duration::from_millis(400);
        while let Ok(paths) = rx.recv_timeout(quiet) {
            assert!(!paths.contains(&second), "an event after the unwatch");
        }
    }
}
