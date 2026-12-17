//! Watching files for changes, debounced.
//!
//! A [`Watcher`] watches the *parent directory* of each file it is given
//! and filters the events by name: an editor's atomic save replaces the
//! file's inode, which would end a watch on the file itself, and a file
//! that does not exist yet can be watched. A thread of its own collects
//! the events of a [`DEBOUNCE`] window and reports the distinct paths
//! once.

use std::collections::{HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher as _};

/// How long the watcher collects after the first event before it reports:
/// short enough that a reader of a file being rewritten feels no lag, long
/// enough that a save made of several writes has finished.
pub const DEBOUNCE: Duration = Duration::from_millis(100);

/// Groups timestamped change events (time since some origin, in order)
/// into reports: a batch starts at its first event and takes every event
/// strictly less than `window` after it; the next event starts a new
/// batch. Each batch holds the distinct paths, in order of first event.
pub fn coalesce(events: &[(Duration, PathBuf)], window: Duration) -> Vec<Vec<PathBuf>> {
    let mut batches: Vec<Vec<PathBuf>> = Vec::new();
    let mut start = None;
    for (at, path) in events {
        match (start, batches.last_mut()) {
            (Some(first), Some(batch)) if *at - first < window => {
                if !batch.contains(path) {
                    batch.push(path.clone());
                }
            }
            _ => {
                start = Some(*at);
                batches.push(vec![path.clone()]);
            }
        }
    }
    batches
}

/// The files being watched, shared with the thread that filters by them.
type Files = Arc<Mutex<HashSet<PathBuf>>>;

/// What a watched file looked like when last seen: enough to tell
/// whether an event describes a change after that.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stamp {
    pub(crate) modified: std::time::SystemTime,
    pub(crate) len: u64,
}

/// Whether an event for a file describes a change from before the file
/// was last seen (FSEvents delivers the event of a write made just before
/// the watch began): the file is there and looks as it did.
pub(crate) fn is_stale(recorded: Option<&Stamp>, current: Option<&Stamp>) -> bool {
    recorded.is_some() && recorded == current
}

/// The file as read, and when the watch of it began.
pub(crate) struct Record {
    pub(crate) stamp: Option<Stamp>,
    pub(crate) began: Instant,
}

/// The records taken when files were watched, until they are spent.
type Recorded = HashMap<PathBuf, Record>;

/// How long after the watch began an event that looks as the file was
/// read is dropped as stale.
pub(crate) const GRACE: Duration = Duration::from_millis(100);

/// Whether the first event for `path` since it was watched is stale. The
/// record is used up by it, so that a later event is never compared: a
/// real rewrite of the same size within one modification-time tick would
/// otherwise be dropped.
#[cfg(test)]
fn first_event_is_stale(
    recorded: &mut HashMap<PathBuf, Option<Stamp>>,
    path: &Path,
    current: Option<&Stamp>,
) -> bool {
    recorded
        .remove(path)
        .is_some_and(|recorded| is_stale(recorded.as_ref(), current))
}

/// Whether an event for `path` at `now` is stale, taking the lock of
/// `recorded` only to use the record up. `read` gives the file's current
/// stamp; it is called only for a path with a record, and with the lock
/// released.
fn event_is_stale(
    recorded: &Mutex<Recorded>,
    path: &Path,
    _now: Instant,
    _grace: Duration,
    read: impl FnOnce() -> Option<Stamp>,
) -> bool {
    // The guard is a temporary of this statement: gone before `read` runs.
    let record = locked(recorded).remove(path);
    record.is_some_and(|record| {
        // Stub: the implementer decides by `record.began`, `now` and `grace`.
        let _began = record.began;
        is_stale(record.stamp.as_ref(), read().as_ref())
    })
}

/// The stamp of the file at `path`, or `None` if it cannot be read.
pub fn stamp_of(path: &Path) -> Option<Stamp> {
    let metadata = std::fs::metadata(path).ok()?;
    Some(Stamp {
        modified: metadata.modified().ok()?,
        len: metadata.len(),
    })
}

pub(crate) fn locked<T>(files: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    files.lock().unwrap_or_else(|e| e.into_inner())
}

/// Reports changes to the files it watches.
pub struct Watcher {
    notify: RecommendedWatcher,
    files: Files,
    /// The stamps taken at watch time, until the first event of each file.
    recorded: Arc<Mutex<Recorded>>,
    /// How many watched files each watched directory serves.
    directories: HashMap<PathBuf, usize>,
    /// Tells the thread to end; it also ends when the senders are gone.
    stop: Sender<Option<PathBuf>>,
    thread: Option<JoinHandle<()>>,
}

impl Watcher {
    /// A watcher that calls `on_change` from a thread of its own, once per
    /// debounce window, with the distinct paths that changed.
    pub fn new(on_change: impl Fn(Vec<PathBuf>) + Send + 'static) -> io::Result<Watcher> {
        let (tx, rx) = mpsc::channel::<Option<PathBuf>>();
        let files: Files = Arc::default();
        let events = tx.clone();
        let notify = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
            if let Ok(event) = event
                && !matches!(event.kind, EventKind::Access(_))
            {
                for path in event.paths {
                    let _ = events.send(Some(path));
                }
            }
        })
        .map_err(into_io)?;
        let known = Arc::clone(&files);
        let recorded = Arc::<Mutex<Recorded>>::default();
        let first_events = Arc::clone(&recorded);
        let thread = std::thread::Builder::new()
            .name("pathlamp-watch".into())
            .spawn(move || {
                // `None` is the stop message.
                while let Ok(Some(first)) = rx.recv() {
                    let mut batch = Vec::new();
                    let mut stopped = false;
                    let take = |path: PathBuf, batch: &mut Vec<PathBuf>| {
                        // The guard is dropped here, before any metadata is read.
                        let is_known = locked(&known).contains(&path);
                        if is_known
                            && !batch.contains(&path)
                            && !event_is_stale(&first_events, &path, Instant::now(), GRACE, || {
                                stamp_of(&path)
                            })
                        {
                            batch.push(path);
                        }
                    };
                    let began = Instant::now();
                    take(first, &mut batch);
                    if batch.is_empty() {
                        continue;
                    }
                    while let Some(left) = DEBOUNCE.checked_sub(began.elapsed()) {
                        match rx.recv_timeout(left) {
                            Ok(Some(path)) => take(path, &mut batch),
                            Ok(None) | Err(RecvTimeoutError::Disconnected) => {
                                stopped = true;
                                break;
                            }
                            Err(RecvTimeoutError::Timeout) => break,
                        }
                    }
                    if stopped {
                        return;
                    }
                    batch.retain(|path| locked(&known).contains(path));
                    if !batch.is_empty() {
                        on_change(batch);
                    }
                }
            })?;
        Ok(Watcher {
            notify,
            files,
            recorded,
            directories: HashMap::new(),
            stop: tx,
            thread: Some(thread),
        })
    }

    /// Watches the file `path`, which need not exist yet. Watching a file
    /// twice is watching it once.
    pub fn watch(&mut self, path: &Path) -> io::Result<()> {
        self.watch_since(path, None)
    }

    /// Watches the file `path` as [`watch`](Watcher::watch) does, for a
    /// file whose content was read when it looked like `read`. The first
    /// event is compared with `read`, not with the file as it is now; and
    /// a file that already differs from `read` is reported at once.
    pub fn watch_as_read(&mut self, path: &Path, read: Stamp) -> io::Result<()> {
        self.watch_since(path, Some(read))
    }

    fn watch_since(&mut self, path: &Path, read: Option<Stamp>) -> io::Result<()> {
        let directory = parent_of(path);
        let path = &keyed(path);
        if locked(&self.files).contains(path) {
            return Ok(());
        }
        if !self.directories.contains_key(&directory) {
            self.notify
                .watch(&directory, RecursiveMode::NonRecursive)
                .map_err(into_io)?;
        }
        *self.directories.entry(directory).or_insert(0) += 1;
        // Compared after the watch began: a write from now on is an event.
        let current = stamp_of(path);
        let changed = read.is_some() && read != current;
        if !changed {
            // A change since the read has no record: its report is never
            // dropped as stale.
            locked(&self.recorded).insert(
                path.to_path_buf(),
                Record {
                    stamp: read.or(current),
                    began: Instant::now(),
                },
            );
        }
        locked(&self.files).insert(path.to_path_buf());
        if changed {
            let _ = self.stop.send(Some(path.to_path_buf()));
        }
        Ok(())
    }

    /// How many directories are being watched: a measure for tests and
    /// diagnostics. Files in one directory share one directory watch.
    pub fn watched_directories(&self) -> usize {
        self.directories.len()
    }

    /// Stops watching `path`.
    pub fn unwatch(&mut self, path: &Path) {
        let path = &keyed(path);
        if !locked(&self.files).remove(path) {
            return;
        }
        locked(&self.recorded).remove(path);
        let directory = parent_of(path);
        if let Some(count) = self.directories.get_mut(&directory) {
            *count -= 1;
            if *count == 0 {
                self.directories.remove(&directory);
                // The directory may be gone already.
                let _ = self.notify.unwatch(&directory);
            }
        }
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        let _ = self.stop.send(None);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The directory that holds `path`; for a bare file name, the current
/// directory, absolute (events name it so).
fn parent_of(path: &Path) -> PathBuf {
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.to_path_buf(),
        _ => std::path::absolute(".").unwrap_or_else(|_| PathBuf::from(".")),
    }
}

/// The path as events name it: a bare file name is in the current
/// directory.
fn keyed(path: &Path) -> PathBuf {
    match path.file_name() {
        Some(name) => parent_of(path).join(name),
        None => path.to_path_buf(),
    }
}

pub(crate) fn into_io(error: notify::Error) -> io::Error {
    if matches!(error.kind, notify::ErrorKind::MaxFilesWatch) {
        return io::Error::other("inotify watch limit reached");
    }
    io::Error::other(error)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stamp(secs: u64, len: u64) -> Stamp {
        Stamp {
            modified: std::time::UNIX_EPOCH + Duration::from_secs(secs),
            len,
        }
    }

    #[test]
    fn an_event_for_a_file_that_looks_as_recorded_is_stale() {
        assert!(is_stale(Some(&stamp(5, 2)), Some(&stamp(5, 2))));
    }

    #[test]
    fn a_new_modification_time_or_size_is_not_stale() {
        assert!(!is_stale(Some(&stamp(5, 2)), Some(&stamp(6, 2))));
        assert!(!is_stale(Some(&stamp(5, 2)), Some(&stamp(5, 3))));
    }

    #[test]
    fn a_file_that_appeared_or_vanished_is_not_stale() {
        assert!(!is_stale(None, Some(&stamp(5, 2))));
        assert!(!is_stale(Some(&stamp(5, 2)), None));
        assert!(!is_stale(None, None));
    }

    #[test]
    fn only_the_first_event_after_the_watch_is_compared() {
        let mut recorded = HashMap::from([(PathBuf::from("/d/f"), Some(stamp(5, 2)))]);
        let path = Path::new("/d/f");
        assert!(first_event_is_stale(
            &mut recorded,
            path,
            Some(&stamp(5, 2))
        ));
        assert!(!first_event_is_stale(
            &mut recorded,
            path,
            Some(&stamp(5, 2))
        ));
    }

    #[test]
    fn a_first_event_that_is_not_stale_also_uses_up_the_record() {
        let mut recorded = HashMap::from([(PathBuf::from("/d/f"), Some(stamp(5, 2)))]);
        let path = Path::new("/d/f");
        assert!(!first_event_is_stale(
            &mut recorded,
            path,
            Some(&stamp(6, 2))
        ));
        assert!(!first_event_is_stale(
            &mut recorded,
            path,
            Some(&stamp(6, 2))
        ));
        assert!(!first_event_is_stale(
            &mut recorded,
            path,
            Some(&stamp(5, 2))
        ));
    }

    const TEST_GRACE: Duration = Duration::from_millis(100);

    /// A record of `/d/f` as read with `stamp(5, 2)`, the watch begun at the
    /// returned instant.
    fn recorded_at_5_2() -> (Mutex<Recorded>, Instant) {
        let began = Instant::now();
        let recorded = Mutex::new(Recorded::from([(
            PathBuf::from("/d/f"),
            Record {
                stamp: Some(stamp(5, 2)),
                began,
            },
        )]));
        (recorded, began)
    }

    /// Whether an event for `/d/f` at `now`, with the file looking as
    /// `current`, is stale.
    fn stale(recorded: &Mutex<Recorded>, now: Instant, current: Stamp) -> bool {
        event_is_stale(recorded, Path::new("/d/f"), now, TEST_GRACE, || {
            Some(current)
        })
    }

    #[test]
    fn every_event_with_the_read_stamp_within_the_grace_is_dropped() {
        let (recorded, began) = recorded_at_5_2();
        for after in [1, 20, 40, 99] {
            let now = began + Duration::from_millis(after);
            assert!(
                stale(&recorded, now, stamp(5, 2)),
                "the event at {after} ms was reported"
            );
        }
    }

    #[test]
    fn an_event_with_a_new_stamp_within_the_grace_is_reported_and_spends_the_record() {
        let (recorded, began) = recorded_at_5_2();
        let now = began + Duration::from_millis(10);
        assert!(!stale(&recorded, now, stamp(6, 2)), "the new stamp");
        let later = began + Duration::from_millis(20);
        assert!(
            !stale(&recorded, later, stamp(5, 2)),
            "the record was spent: an old stamp is reported"
        );
    }

    #[test]
    fn an_event_with_the_read_stamp_after_the_grace_is_reported() {
        let (recorded, began) = recorded_at_5_2();
        let now = began + TEST_GRACE + Duration::from_millis(1);
        assert!(!stale(&recorded, now, stamp(5, 2)));
    }

    #[test]
    fn an_event_at_exactly_the_end_of_the_grace_is_reported() {
        let (recorded, began) = recorded_at_5_2();
        assert!(!stale(&recorded, began + TEST_GRACE, stamp(5, 2)));
    }

    #[test]
    fn the_metadata_is_read_only_while_a_record_exists() {
        let (recorded, began) = recorded_at_5_2();
        let reads = std::cell::Cell::new(0);
        let read = |s: Stamp| {
            reads.set(reads.get() + 1);
            Some(s)
        };
        let at = |after: u64, path: &str, s: Stamp| {
            event_is_stale(
                &recorded,
                Path::new(path),
                began + Duration::from_millis(after),
                TEST_GRACE,
                || read(s),
            )
        };
        assert!(!at(1, "/d/other", stamp(5, 2)));
        assert_eq!(reads.get(), 0, "no record: no read");
        assert!(at(2, "/d/f", stamp(5, 2)));
        assert_eq!(reads.get(), 1);
        assert!(at(3, "/d/f", stamp(5, 2)));
        assert_eq!(reads.get(), 2, "the record still exists: read");
        assert!(!at(4, "/d/f", stamp(6, 2)));
        assert_eq!(reads.get(), 3);
        assert!(!at(5, "/d/f", stamp(5, 2)));
        assert_eq!(reads.get(), 3, "the record was spent: no read");
    }

    #[test]
    fn the_metadata_is_not_read_after_the_grace_has_ended() {
        let (recorded, began) = recorded_at_5_2();
        let mut read = false;
        event_is_stale(
            &recorded,
            Path::new("/d/f"),
            began + TEST_GRACE + Duration::from_millis(1),
            TEST_GRACE,
            || {
                read = true;
                Some(stamp(5, 2))
            },
        );
        assert!(!read, "the grace had ended: the record is spent unread");
    }

    #[test]
    fn the_metadata_is_read_with_the_record_lock_free() {
        let (recorded, began) = recorded_at_5_2();
        let mut was_free = false;
        event_is_stale(
            &recorded,
            Path::new("/d/f"),
            began + Duration::from_millis(1),
            TEST_GRACE,
            || {
                was_free = recorded.try_lock().is_ok();
                None
            },
        );
        assert!(was_free, "the lock was held while the metadata was read");
    }

    #[test]
    fn the_watch_limit_is_told_in_plain_words() {
        let error = into_io(notify::Error::new(notify::ErrorKind::MaxFilesWatch));
        assert_eq!(error.to_string(), "inotify watch limit reached");
    }

    #[test]
    fn another_error_keeps_its_own_text() {
        let error = into_io(notify::Error::generic("no such thing"));
        assert_eq!(error.to_string(), "no such thing");
    }
}
