//! What is watched is not looked at through a link to another server that
//! has come in its place: it is told as changed, or its files as gone. By
//! Windows' rules for paths, on a Unix system, where such a link leads to
//! what is beside it.
#![cfg(unix)]

#[path = "../../../test-support/links_away.rs"]
mod links_away;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant, SystemTime};

use links_away::{Place, SHARE, Watched, link_to, link_to_share};
use pathlamp_fs::{Change, ChangeKind, Read, TreeWatcher, Watcher, stamp_of};

/// How long a report may take.
const WAIT: Duration = Duration::from_secs(10);
/// Several debounce windows: what has not come then does not come.
const SETTLE: Duration = Duration::from_millis(700);

// An open file.

/// Watches `file` as it was read, and puts in its place the link that
/// `make` makes, to a file that looks the same: what is reported.
fn reported(place: &Place, make: impl FnOnce(&Path) -> PathBuf) -> Option<Vec<PathBuf>> {
    let text = "# A\n";
    let old = SystemTime::now() - Duration::from_secs(3600);
    let look_old = |path: &Path| {
        let file = fs::File::options().write(true).open(path).unwrap();
        file.set_modified(old).unwrap();
    };
    let file = place.write("a.md", text);
    look_old(&file);
    let read = Read::of(stamp_of(&file).unwrap(), text.as_bytes(), SystemTime::now());

    let (send, reports) = mpsc::channel();
    let sight = Arc::new(Watched::default()).sight();
    let mut watcher = Watcher::new_in(sight, move |changed| {
        let _ = send.send(changed);
    })
    .unwrap();
    let made = place.write("same.md", text);
    look_old(&made);
    watcher.watch_as_read(&file, read).unwrap();
    // At once, so that there is no moment without either.
    let link = place.dir.join("link");
    fs::rename(&made, make(&link)).unwrap();
    fs::rename(&link, &file).unwrap();
    reports.recv_timeout(SETTLE).ok()
}

/// To see that the file looks as it was read is to look behind the link.
#[test]
fn a_file_replaced_by_a_link_that_leads_away_is_reported_whatever_it_leads_to() {
    let place = Place::new();
    let reported = reported(&place, link_to_share);
    assert_eq!(reported, Some(vec![place.dir.join("a.md")]));
}

#[test]
fn guard_a_file_replaced_by_a_link_that_stays_is_looked_at() {
    let place = Place::new();
    let reported = reported(&place, |link| {
        link_to(link, "real.md");
        link.with_file_name("real.md")
    });
    assert_eq!(reported, None, "it looks as it was read");
}

// A tree.

struct Tree {
    watcher: TreeWatcher,
    reports: Receiver<Vec<Change>>,
}

impl Tree {
    /// Watches `root`, its first walk ended.
    fn new(root: &Path) -> Tree {
        let (send, reports) = mpsc::channel();
        let sight = Arc::new(Watched::default()).sight();
        let watcher = TreeWatcher::new_in(sight, root, move |changes| {
            let _ = send.send(changes);
        })
        .unwrap();
        let began = Instant::now();
        while watcher.is_scanning() {
            assert!(began.elapsed() < WAIT, "the first walk did not end");
            std::thread::sleep(Duration::from_millis(5));
        }
        Tree { watcher, reports }
    }

    /// The changes that are reported until none has come for a while.
    fn changes(&self) -> Vec<Change> {
        let mut changes = Vec::new();
        while let Ok(more) = self.reports.recv_timeout(SETTLE) {
            changes.extend(more);
        }
        changes
    }
}

/// The directory is no longer one of the tree, so its files are gone from
/// it, and what is made behind the link is not told.
#[test]
fn the_files_of_a_directory_replaced_by_a_link_that_leads_away_are_gone() {
    let place = Place::new();
    let root = place.directory("tree");
    let file = place.write("tree/sub/x.md", "x\n");
    let tree = Tree::new(&root);
    assert_eq!(tree.watcher.watched_directories(), 2);

    // What it leads to is there first, by way of a link, which is no part
    // of the tree.
    let share = place.write("share/x.md", "x\n");
    link_to(&root.join(SHARE), share.parent().unwrap());
    let link = place.dir.join("link");
    link_to(&link, SHARE);
    let sub = root.join("sub");
    fs::rename(&sub, place.dir.join("before")).unwrap();
    fs::rename(&link, &sub).unwrap();

    let changes = tree.changes();
    let gone = Change {
        path: file,
        kind: ChangeKind::Removed,
    };
    assert_eq!(changes, [gone]);
    assert_eq!(tree.watcher.watched_directories(), 1);
}
