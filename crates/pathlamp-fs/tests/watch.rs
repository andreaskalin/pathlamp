//! The watcher's debounce: the pure coalescing of timestamped events,
//! and one real watch on a temporary directory (generous timeouts; the
//! settle windows only bound what must not happen).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use pathlamp_fs::{DEBOUNCE, Read, Watcher, coalesce, stamp_of};
use proptest::prelude::*;

const WAIT: Duration = Duration::from_secs(10);
/// Several debounce windows: long enough that a second report, if one
/// is coming, has come.
const SETTLE: Duration = Duration::from_millis(700);

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

fn at(n: u64, path: &str) -> (Duration, PathBuf) {
    (ms(n), PathBuf::from(path))
}

fn paths(names: &[&str]) -> Vec<PathBuf> {
    names.iter().map(PathBuf::from).collect()
}

// The pure coalescing.

#[test]
fn the_debounce_is_100_ms() {
    assert_eq!(DEBOUNCE, ms(100));
}

#[test]
fn no_events_make_no_batches() {
    assert!(coalesce(&[], ms(100)).is_empty());
}

#[test]
fn events_within_the_window_of_the_first_are_one_batch_of_distinct_paths() {
    let events = [at(0, "a"), at(10, "a"), at(40, "b"), at(99, "a")];
    assert_eq!(coalesce(&events, ms(100)), vec![paths(&["a", "b"])]);
}

#[test]
fn an_event_at_exactly_the_window_starts_the_next_batch() {
    let events = [at(0, "a"), at(100, "a")];
    assert_eq!(
        coalesce(&events, ms(100)),
        vec![paths(&["a"]), paths(&["a"])]
    );
}

#[test]
fn the_window_starts_at_the_first_event_and_does_not_slide() {
    // 60 ms steps: a sliding window would make one batch of all four.
    let events = [at(0, "a"), at(60, "a"), at(120, "a"), at(180, "a")];
    assert_eq!(
        coalesce(&events, ms(100)),
        vec![paths(&["a"]), paths(&["a"])]
    );
}

#[test]
fn a_late_event_is_a_batch_of_its_own() {
    let events = [at(0, "a"), at(5, "a"), at(5, "a"), at(500, "b")];
    assert_eq!(
        coalesce(&events, ms(100)),
        vec![paths(&["a"]), paths(&["b"])]
    );
}

#[test]
fn paths_keep_the_order_of_their_first_event() {
    let events = [at(0, "b"), at(1, "a"), at(2, "b"), at(3, "c")];
    assert_eq!(coalesce(&events, ms(100)), vec![paths(&["b", "a", "c"])]);
}

proptest! {
    /// Nothing is lost and nothing is reported twice within a batch: the
    /// distinct paths of all batches, taken together, are the distinct
    /// paths of the events; no batch is empty or repeats a path.
    #[test]
    fn coalescing_keeps_every_path_and_repeats_none_within_a_batch(
        steps in proptest::collection::vec((0u64..300, 0usize..4), 0..40),
        window in 1u64..250,
    ) {
        let names = ["a", "b", "c", "d"];
        let mut now = 0;
        let events: Vec<(Duration, PathBuf)> = steps
            .iter()
            .map(|&(step, name)| {
                now += step;
                at(now, names[name])
            })
            .collect();
        let batches = coalesce(&events, ms(window));
        let mut reported: Vec<&PathBuf> = Vec::new();
        for batch in &batches {
            prop_assert!(!batch.is_empty());
            let mut distinct = batch.clone();
            distinct.sort();
            distinct.dedup();
            prop_assert_eq!(distinct.len(), batch.len());
            reported.extend(batch);
        }
        for (_, path) in &events {
            prop_assert!(reported.contains(&path));
        }
        for path in reported {
            prop_assert!(events.iter().any(|(_, p)| p == path));
        }
        prop_assert!(batches.len() <= events.len());
        if !events.is_empty() {
            prop_assert!(!batches.is_empty());
        }
    }

    /// A batch is never longer than the window: with events no closer
    /// than the window, each is a batch of its own.
    #[test]
    fn events_a_window_apart_are_each_a_batch(count in 1usize..20, window in 1u64..200) {
        let events: Vec<(Duration, PathBuf)> =
            (0..count as u64).map(|i| at(i * window, "a")).collect();
        prop_assert_eq!(coalesce(&events, ms(window)).len(), count);
    }
}

// One real watch.

fn scratch(name: &str) -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::Builder::new()
        .prefix(&format!("pathlamp-fs-watch-{name}-"))
        .tempdir()
        .unwrap();
    let dir = fs::canonicalize(tmp.path()).unwrap();
    (tmp, dir)
}

fn watcher() -> (Watcher, Receiver<Vec<PathBuf>>) {
    let (tx, rx) = mpsc::channel();
    let watcher = Watcher::new(move |changed| {
        let _ = tx.send(changed);
    })
    .unwrap();
    (watcher, rx)
}

fn reported(rx: &Receiver<Vec<PathBuf>>, what: &str) -> Vec<PathBuf> {
    rx.recv_timeout(WAIT)
        .unwrap_or_else(|_| panic!("timed out waiting for {what}"))
}

fn quiet(rx: &Receiver<Vec<PathBuf>>, what: &str) {
    if let Ok(changed) = rx.recv_timeout(SETTLE) {
        panic!("{what}: unexpected report {changed:?}");
    }
}

fn write(path: &Path, text: &str) {
    fs::write(path, text).unwrap();
}

/// Watches a file this test has just written, as it is now. FSEvents may
/// deliver that write's event after the watch began; a plain watch of a
/// file this new would report it, one that knows the content does not.
fn watch_as_written(watcher: &mut Watcher, path: &Path) {
    let began = std::time::SystemTime::now();
    let stamp = stamp_of(path).unwrap();
    let read = Read::of(stamp, &fs::read(path).unwrap(), began);
    watcher.watch_as_read(path, read).unwrap();
}

#[test]
fn a_write_to_a_watched_file_is_reported_with_its_path() {
    let (_tmp, dir) = scratch("write");
    let file = dir.join("a.md");
    write(&file, "one\n");
    let (mut watcher, rx) = watcher();
    watcher.watch(&file).unwrap();
    write(&file, "two\n");
    assert_eq!(reported(&rx, "the write"), vec![file]);
    quiet(&rx, "after the one write");
}

/// A write made just before the watch began is not a change after it
/// (FSEvents on macOS delivers such an event late).
#[test]
fn a_write_made_just_before_the_watch_is_not_reported() {
    let (_tmp, dir) = scratch("before");
    let file = dir.join("a.md");
    write(&file, "one\n");
    let (mut watcher, rx) = watcher();
    watch_as_written(&mut watcher, &file);
    quiet(&rx, "after a write before the watch");
    write(&file, "two\n");
    assert_eq!(reported(&rx, "the write after the watch"), vec![file]);
}

/// Which windows the three writes fall in is up to the scheduler: a
/// loaded run may split them across two, and two reports are then
/// right. One report per window is `coalesce`'s rule, tested by
/// construction above. What holds whatever the windows: at least one
/// report, and a write after a pause past the window reports again.
#[test]
fn three_writes_are_reported_and_a_later_write_is_reported_again() {
    let (_tmp, dir) = scratch("three");
    let file = dir.join("a.md");
    write(&file, "0\n");
    let (mut watcher, rx) = watcher();
    watcher.watch(&file).unwrap();
    for n in 1..=3 {
        write(&file, &format!("{n}\n"));
    }
    assert_eq!(reported(&rx, "the three writes"), vec![file.clone()]);
    // Let any report of a second window arrive.
    while rx.recv_timeout(SETTLE).is_ok() {}
    write(&file, "4\n");
    assert_eq!(reported(&rx, "the write after the window"), vec![file]);
}

#[test]
fn an_atomic_rename_save_is_a_change() {
    let (_tmp, dir) = scratch("rename");
    let file = dir.join("a.md");
    write(&file, "old\n");
    let (mut watcher, rx) = watcher();
    watcher.watch(&file).unwrap();
    for n in 0..2 {
        // The inode is replaced each time: a watch on the file itself
        // would be lost after the first.
        let temp = dir.join(format!(".a.md.{n}.tmp"));
        write(&temp, &format!("new {n}\n"));
        fs::rename(&temp, &file).unwrap();
        assert_eq!(reported(&rx, "the renamed save"), vec![file.clone()]);
        // A rename may raise more than one event for the file, and a
        // loaded run may put them in two windows, so a second report is
        // not an error; let it arrive before the next save.
        while rx.recv_timeout(SETTLE).is_ok() {}
    }
}

#[test]
fn creating_a_file_after_removing_it_is_a_change() {
    let (_tmp, dir) = scratch("recreate");
    let file = dir.join("a.md");
    write(&file, "old\n");
    let (mut watcher, rx) = watcher();
    watcher.watch(&file).unwrap();
    fs::remove_file(&file).unwrap();
    reported(&rx, "the removal");
    quiet(&rx, "after the removal");
    write(&file, "again\n");
    assert_eq!(reported(&rx, "the re-creation"), vec![file]);
}

#[test]
fn a_file_that_does_not_exist_yet_can_be_watched() {
    let (_tmp, dir) = scratch("later");
    let file = dir.join("later.md");
    let (mut watcher, rx) = watcher();
    watcher.watch(&file).unwrap();
    write(&file, "here\n");
    assert_eq!(reported(&rx, "the creation"), vec![file]);
}

#[test]
fn other_files_in_the_directory_are_not_reported() {
    let (_tmp, dir) = scratch("others");
    let watched = dir.join("a.md");
    let other = dir.join("b.md");
    write(&watched, "a\n");
    write(&other, "b\n");
    let (mut watcher, rx) = watcher();
    watch_as_written(&mut watcher, &watched);
    write(&other, "b changed\n");
    quiet(&rx, "a neighbour changed");
    write(&other, "b again\n");
    write(&watched, "a changed\n");
    assert_eq!(reported(&rx, "the watched file"), vec![watched]);
}

#[test]
fn two_files_changed_in_one_window_are_one_report_of_both() {
    let (_tmp, dir) = scratch("two");
    let a = dir.join("a.md");
    let b = dir.join("b.md");
    write(&a, "a\n");
    write(&b, "b\n");
    let (mut watcher, rx) = watcher();
    watcher.watch(&a).unwrap();
    watcher.watch(&b).unwrap();
    write(&a, "a2\n");
    write(&b, "b2\n");
    let mut changed = reported(&rx, "both files");
    changed.sort();
    assert_eq!(changed, vec![a, b]);
    quiet(&rx, "both files made more than one report");
}

#[test]
fn an_unwatched_file_is_no_longer_reported() {
    let (_tmp, dir) = scratch("unwatch");
    let file = dir.join("a.md");
    let other = dir.join("b.md");
    write(&file, "a\n");
    write(&other, "b\n");
    let (mut watcher, rx) = watcher();
    watch_as_written(&mut watcher, &file);
    watch_as_written(&mut watcher, &other);
    watcher.unwatch(&file);
    write(&file, "a2\n");
    quiet(&rx, "an unwatched file changed");
    write(&other, "b2\n");
    assert_eq!(reported(&rx, "the file still watched"), vec![other]);
}
