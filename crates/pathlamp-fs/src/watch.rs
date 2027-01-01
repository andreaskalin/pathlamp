//! Watching files for changes, debounced.
//!
//! A [`Watcher`] watches the *parent directory* of each file it is given
//! and filters the events by name: an editor's atomic save replaces the
//! file's inode, which would end a watch on the file itself, and a file
//! that does not exist yet can be watched. A thread of its own collects
//! the events of a [`DEBOUNCE`] window and reports the distinct paths
//! once.

use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hasher};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher as _};
use pathlamp_platform::regular;
use pathlamp_platform::sight::Sight;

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

/// How much older than the start of a read a file's modification time must
/// be for its stamp to settle whether the file was rewritten (git's
/// "racily clean" rule). 2 s covers the 1 s and 2 s time stamps of FAT and
/// HFS+, and the coarse ticks of Linux.
pub const RACY_MARGIN: Duration = Duration::from_secs(2);

/// Whether a stamp with modification time `modified`, taken when a read
/// began at `read_start`, is racy: a rewrite of the same size within one
/// tick of `modified` would leave the stamp as it is. It is racy when
/// `modified` is not older than `read_start` by `margin`; a modification
/// time exactly `margin` before the start is racy (the bound is inclusive).
pub fn is_racy(
    modified: std::time::SystemTime,
    read_start: std::time::SystemTime,
    margin: Duration,
) -> bool {
    modified + margin >= read_start
}

thread_local! {
    static HASHES_MADE: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// How many times [`hash_of`] ran on this thread: a measure for tests,
/// of whether a read was hashed, without timing.
pub fn hashes_made_on_this_thread() -> u64 {
    HASHES_MADE.with(std::cell::Cell::get)
}

/// A hash of `bytes`, to tell whether a file's content is what was read.
/// Stable within a process, which is all that is needed.
pub fn hash_of(bytes: &[u8]) -> u64 {
    HASHES_MADE.with(|made| made.set(made.get() + 1));
    let mut hasher = DefaultHasher::new();
    hasher.write(bytes);
    hasher.finish()
}

/// What was read from a file: the stamp it had just before the read,
/// whether the stamp is racy (see [`is_racy`]), and for a racy read a
/// hash of the bytes read. For a racy read an equal stamp does not show
/// that the file is unchanged; the hash does. A read that is not racy is
/// not hashed: its stamp decides, and opening a large file costs no
/// second pass over its bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Read {
    pub stamp: Stamp,
    pub hash: Option<u64>,
    pub racy: bool,
}

impl Read {
    /// The read of `bytes` from a file that had `stamp` when the read
    /// began at `read_start`; racy by [`is_racy`] with [`RACY_MARGIN`].
    pub fn of(stamp: Stamp, bytes: &[u8], read_start: std::time::SystemTime) -> Read {
        let racy = is_racy(stamp.modified, read_start, RACY_MARGIN);
        Read {
            stamp,
            hash: racy.then(|| hash_of(bytes)),
            racy,
        }
    }
}

/// The file as read, and when the watch of it began.
pub(crate) struct Record {
    pub(crate) stamp: Option<Stamp>,
    /// The hash of the bytes read, only for a racy read: the content then
    /// decides when the stamp is equal. `None`: the stamp decides.
    pub(crate) racy_hash: Option<u64>,
    pub(crate) began: Instant,
}

/// Whether the file, which `current` and `hash` read (the stamp now, the
/// hash of the content now), is as the `record` says it was read. Stamps
/// that differ, or a file that is missing, are not. Equal stamps are the
/// same file unless the record is racy: then the hash of the content
/// decides, and it is read only for that.
pub(crate) fn looks_as_recorded(
    record: &Record,
    current: impl FnOnce() -> Option<Stamp>,
    hash: impl FnOnce() -> Option<u64>,
) -> bool {
    if !is_stale(record.stamp.as_ref(), current().as_ref()) {
        return false;
    }
    match record.racy_hash {
        None => true,
        Some(recorded) => hash() == Some(recorded),
    }
}

/// The record to keep for a file whose watch begins at `watch_start`
/// (`began` on the monotonic clock), which looks as `current` now. `read`
/// is what was read of it, if anything was. A read always carries its
/// hash, so a racy read can always be decided by content; a plain watch
/// of a racy stamp has none and keeps no record.
fn initial_record(
    read: Option<&Read>,
    current: Option<Stamp>,
    watch_start: std::time::SystemTime,
    began: Instant,
) -> Option<Record> {
    match read {
        Some(read) if Some(&read.stamp) != current.as_ref() => None,
        Some(read) => Some(Record {
            stamp: Some(read.stamp.clone()),
            racy_hash: read.hash,
            began,
        }),
        // No hash to tell a same-size rewrite within the tick of the
        // stamp: keep no record, and every event is reported.
        None if current
            .as_ref()
            .is_some_and(|stamp| is_racy(stamp.modified, watch_start, RACY_MARGIN)) =>
        {
            None
        }
        None => Some(Record {
            stamp: current,
            racy_hash: None,
            began,
        }),
    }
}

/// The records taken when files were watched, until they are spent.
type Recorded = HashMap<PathBuf, Record>;

/// How long after the watch began an event that looks as the file was
/// read is dropped as stale.
///
/// An event is dropped only while the file's stamp equals the stamp at the
/// read (or watch), which a real change can match only by a same-size
/// rewrite within one modification-time tick of that read. So the length of
/// the grace does not widen that risk; it only bounds how late an event for
/// a write made before the watch may arrive. FSEvents was seen delivering
/// one late within a 700 ms wait on the macOS runner.
pub(crate) const GRACE: Duration = Duration::from_secs(1);

/// Whether an event for `path` at `now` is stale. A record is kept for
/// `grace` after the watch began: every event in that time for a file that
/// still looks as it was read is stale. An event for a changed or missing
/// file, or one at or after the end of the grace, is not stale and spends
/// the record. `read` gives the file's current stamp; it is called only for
/// a path with a record still within its grace, and with the lock of
/// `recorded` released.
fn event_is_stale(
    recorded: &Mutex<Recorded>,
    path: &Path,
    now: Instant,
    grace: Duration,
    read: impl FnOnce() -> Option<Stamp>,
    read_hash: impl FnOnce() -> Option<u64>,
) -> bool {
    // The guard is a temporary of this statement: gone before `read` runs.
    let Some((began, stamp, racy_hash)) = locked(recorded)
        .get(path)
        .map(|record| (record.began, record.stamp.clone(), record.racy_hash))
    else {
        return false;
    };
    if now.saturating_duration_since(began) >= grace {
        spend(recorded, path, began);
        return false;
    }
    let record = Record {
        stamp,
        racy_hash,
        began,
    };
    if looks_as_recorded(&record, read, read_hash) {
        return true;
    }
    spend(recorded, path, record.began);
    false
}

/// Removes the record of `path` only while it is the one that began at
/// `began`: the path may have been unwatched and watched again since it
/// was judged, and the newer record is not spent.
fn spend(recorded: &Mutex<Recorded>, path: &Path, began: Instant) {
    let mut recorded = locked(recorded);
    if recorded
        .get(path)
        .is_some_and(|record| record.began == began)
    {
        recorded.remove(path);
    }
}

/// The hash of the content of the file at `path`, or `None` if it cannot
/// be read, or is a pipe, a socket or a device by now: opening one may
/// hold the thread for ever. It is [`hash_of`] the content, which is read
/// block by block: a watched file may have any size.
pub(crate) fn hash_of_file(path: &Path) -> Option<u64> {
    let mut hasher = DefaultHasher::new();
    regular::read_in_blocks(path, |block| hasher.write(block)).ok()?;
    Some(hasher.finish())
}

/// The stamp of the file at `path`, or `None` if it cannot be read.
pub fn stamp_of(path: &Path) -> Option<Stamp> {
    let metadata = std::fs::metadata(path).ok()?;
    Some(Stamp {
        modified: metadata.modified().ok()?,
        len: metadata.len(),
    })
}

/// [`stamp_of`] the file at `path`, or `None` if it leads away by now: what
/// is there is not looked at.
pub fn stamp_in(sight: &Sight, path: &Path) -> Option<Stamp> {
    match sight.leads_by_now(path).away() {
        Some(_) => None,
        None => stamp_of(path),
    }
}

pub(crate) fn locked<T>(files: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    files.lock().unwrap_or_else(|e| e.into_inner())
}

/// Reports changes to the files it watches.
pub struct Watcher {
    /// By which it is told whether a file leads away by now.
    sight: Sight,
    notify: RecommendedWatcher,
    files: Files,
    /// The stamps taken at watch time, until their grace ends or an event shows a change.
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
        Watcher::new_in(Sight::default(), on_change)
    }

    /// [`Watcher::new`] in `sight`, which says whether a file that changed
    /// leads away: that is reported as if the file were gone.
    pub fn new_in(
        sight: Sight,
        on_change: impl Fn(Vec<PathBuf>) + Send + 'static,
    ) -> io::Result<Watcher> {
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
        let seen_in = sight.clone();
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
                            && !event_is_stale(
                                &first_events,
                                &path,
                                Instant::now(),
                                GRACE,
                                || stamp_in(&seen_in, &path),
                                || hash_of_file(&path),
                            )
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
            sight,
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
    /// file whose content was read when it looked like `read`. Every event
    /// within the grace after the watch began is compared with `read`, not
    /// with the file as it is now; and a file that already differs from `read` is reported at once.
    pub fn watch_as_read(&mut self, path: &Path, read: Read) -> io::Result<()> {
        self.watch_since(path, Some(read))
    }

    fn watch_since(&mut self, path: &Path, read: Option<Read>) -> io::Result<()> {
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
        let watch_start = std::time::SystemTime::now();
        let current = stamp_in(&self.sight, path);
        let changed = read
            .as_ref()
            .is_some_and(|read| Some(&read.stamp) != current.as_ref());
        // A racy read whose stamp is still the file's cannot say whether
        // the file changed: the thread compares the content.
        let check = !changed && read.as_ref().is_some_and(|read| read.racy);
        // A change since the read has no record: its report is never
        // dropped as stale.
        if let Some(record) = initial_record(read.as_ref(), current, watch_start, Instant::now()) {
            locked(&self.recorded).insert(path.to_path_buf(), record);
        }
        locked(&self.files).insert(path.to_path_buf());
        if changed || check {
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

    /// It says it has no bytes and gives them without end.
    #[cfg(target_os = "linux")]
    #[test]
    fn guard_a_file_without_an_end_has_no_hash() {
        assert_eq!(hash_of_file(Path::new("/proc/self/pagemap")), None);
        assert!(hash_of_file(Path::new("/proc/self/status")).is_some());
    }

    /// Whatever the blocks are that the file is read in.
    #[test]
    fn guard_the_hash_of_a_file_is_that_of_its_bytes() {
        let temp = tempfile::Builder::new()
            .prefix("pathlamp-watch-hash-")
            .tempdir()
            .unwrap();
        let path = temp.path().join("a");
        for size in [0, 1, 7, 65_535, 65_536, 65_537, 200_003] {
            let bytes: Vec<u8> = (0..size).map(|n| (n % 251) as u8).collect();
            std::fs::write(&path, &bytes).unwrap();
            assert_eq!(hash_of_file(&path), Some(hash_of(&bytes)), "{size}");
        }
    }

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

    const TEST_GRACE: Duration = Duration::from_millis(100);

    /// A record of `/d/f` as read with `stamp(5, 2)`, the watch begun at the
    /// returned instant.
    fn recorded_at_5_2() -> (Mutex<Recorded>, Instant) {
        let began = Instant::now();
        let recorded = Mutex::new(Recorded::from([(
            PathBuf::from("/d/f"),
            Record {
                stamp: Some(stamp(5, 2)),
                racy_hash: None,
                began,
            },
        )]));
        (recorded, began)
    }

    /// Whether an event for `/d/f` at `now`, with the file looking as
    /// `current`, is stale.
    fn stale(recorded: &Mutex<Recorded>, now: Instant, current: Stamp) -> bool {
        event_is_stale(
            recorded,
            Path::new("/d/f"),
            now,
            TEST_GRACE,
            || Some(current),
            || None,
        )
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
    fn a_spent_record_removed_late_keeps_a_newer_record_of_the_path() {
        let (recorded, began) = recorded_at_5_2();
        let newer = began + Duration::from_millis(5);
        let now = began + Duration::from_millis(10);
        // While the file is read, with the lock released, the path is
        // unwatched and watched again: a newer record replaces the one
        // this event judges.
        let stale = event_is_stale(
            &recorded,
            Path::new("/d/f"),
            now,
            TEST_GRACE,
            || {
                locked(&recorded).insert(
                    PathBuf::from("/d/f"),
                    Record {
                        stamp: Some(stamp(7, 2)),
                        racy_hash: None,
                        began: newer,
                    },
                );
                Some(stamp(6, 2))
            },
            || None,
        );
        assert!(!stale, "the file changed since the old record");
        let kept = locked(&recorded)
            .get(Path::new("/d/f"))
            .map(|record| record.began);
        assert_eq!(kept, Some(newer), "the newer record survives");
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
                || None,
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
            || None,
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
            || None,
        );
        assert!(was_free, "the lock was held while the metadata was read");
    }

    fn at_secs(secs: u64) -> std::time::SystemTime {
        std::time::UNIX_EPOCH + Duration::from_secs(secs)
    }

    #[test]
    fn a_modification_time_newer_than_the_margin_before_the_read_is_racy() {
        assert!(is_racy(at_secs(99), at_secs(100), RACY_MARGIN));
        assert!(is_racy(at_secs(100), at_secs(100), RACY_MARGIN));
        assert!(is_racy(at_secs(150), at_secs(100), RACY_MARGIN), "future");
    }

    #[test]
    fn a_modification_time_older_than_the_margin_before_the_read_is_not_racy() {
        assert!(!is_racy(at_secs(97), at_secs(100), RACY_MARGIN));
        assert!(!is_racy(at_secs(0), at_secs(100), RACY_MARGIN));
    }

    #[test]
    fn a_modification_time_exactly_the_margin_before_the_read_is_racy() {
        assert_eq!(RACY_MARGIN, Duration::from_secs(2));
        assert!(is_racy(at_secs(98), at_secs(100), RACY_MARGIN), "inclusive");
        assert!(
            !is_racy(
                at_secs(98) - Duration::from_nanos(1),
                at_secs(100),
                RACY_MARGIN
            ),
            "a nanosecond older"
        );
    }

    #[test]
    fn a_read_is_racy_by_the_margin_and_carries_the_hash_of_its_bytes() {
        let racy = Read::of(stamp(99, 3), b"abc", at_secs(100));
        assert!(racy.racy);
        assert_eq!(racy.hash, Some(hash_of(b"abc")));
        assert_ne!(racy.hash, Some(hash_of(b"abd")));
        assert!(!Read::of(stamp(10, 3), b"abc", at_secs(100)).racy);
    }

    #[test]
    fn a_read_that_is_not_racy_is_not_hashed() {
        let start = std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(100);
        let stamp = Stamp {
            modified: start - RACY_MARGIN - Duration::from_secs(1),
            len: 3,
        };
        let read = Read::of(stamp, b"abc", start);
        assert!(!read.racy);
        assert_eq!(read.hash, None);
    }

    fn record(racy_hash: Option<u64>) -> Record {
        Record {
            stamp: Some(stamp(5, 2)),
            racy_hash,
            began: Instant::now(),
        }
    }

    #[test]
    fn a_racy_record_with_an_equal_stamp_and_a_different_hash_is_not_as_recorded() {
        assert!(!looks_as_recorded(
            &record(Some(1)),
            || Some(stamp(5, 2)),
            || Some(2)
        ));
    }

    #[test]
    fn a_racy_record_with_an_equal_stamp_and_the_same_hash_is_as_recorded() {
        assert!(looks_as_recorded(
            &record(Some(1)),
            || Some(stamp(5, 2)),
            || Some(1)
        ));
    }

    #[test]
    fn a_racy_record_whose_file_cannot_be_hashed_is_not_as_recorded() {
        assert!(!looks_as_recorded(
            &record(Some(1)),
            || Some(stamp(5, 2)),
            || None
        ));
    }

    #[test]
    fn the_hash_is_not_read_when_the_stamp_differs() {
        let hashed = std::cell::Cell::new(false);
        let hash = || {
            hashed.set(true);
            Some(1)
        };
        assert!(!looks_as_recorded(
            &record(Some(1)),
            || Some(stamp(6, 2)),
            hash
        ));
        assert!(!hashed.get(), "a different stamp decides alone");
    }

    #[test]
    fn a_record_that_is_not_racy_is_decided_by_the_stamp_without_the_hash() {
        let hashed = std::cell::Cell::new(false);
        let hash = || {
            hashed.set(true);
            Some(2)
        };
        assert!(looks_as_recorded(&record(None), || Some(stamp(5, 2)), hash));
        assert!(!hashed.get(), "no racy hash: the hash is not read");
    }

    #[test]
    fn an_event_for_a_racy_record_with_new_content_is_reported_and_spends_the_record() {
        let (recorded, began) = recorded_at_5_2();
        locked(&recorded)
            .get_mut(Path::new("/d/f"))
            .unwrap()
            .racy_hash = Some(1);
        let at = |after: u64, hash: u64| {
            event_is_stale(
                &recorded,
                Path::new("/d/f"),
                began + Duration::from_millis(after),
                TEST_GRACE,
                || Some(stamp(5, 2)),
                || Some(hash),
            )
        };
        assert!(at(1, 1), "the same content is the old event");
        assert!(!at(2, 2), "new content with an equal stamp is a change");
        assert!(!at(3, 1), "the record was spent");
    }

    fn initial(read: Option<&Read>, current: Stamp, watch_start: u64) -> Option<Record> {
        initial_record(read, Some(current), at_secs(watch_start), Instant::now())
    }

    #[test]
    fn a_plain_watch_of_a_racy_file_keeps_no_record() {
        // Modified 1 s before the watch: a same-size rewrite in the tick
        // cannot be told by the stamp, and there is no hash.
        assert!(initial(None, stamp(99, 3), 100).is_none());
    }

    #[test]
    fn a_plain_watch_of_a_file_that_is_not_racy_keeps_its_stamp() {
        let record = initial(None, stamp(10, 3), 100).expect("a record");
        assert_eq!(record.stamp, Some(stamp(10, 3)));
        assert_eq!(record.racy_hash, None);
    }

    #[test]
    fn a_racy_read_keeps_a_record_with_its_hash() {
        let read = Read::of(stamp(99, 3), b"abc", at_secs(100));
        let record = initial(Some(&read), stamp(99, 3), 100).expect("a record");
        assert_eq!(record.racy_hash, Some(hash_of(b"abc")));
    }

    #[test]
    fn a_read_that_is_not_racy_keeps_a_record_without_a_hash() {
        let read = Read::of(stamp(10, 3), b"abc", at_secs(100));
        let record = initial(Some(&read), stamp(10, 3), 100).expect("a record");
        assert_eq!(record.stamp, Some(stamp(10, 3)));
        assert_eq!(record.racy_hash, None);
    }

    #[test]
    fn a_file_changed_since_it_was_read_keeps_no_record() {
        let read = Read::of(stamp(10, 3), b"abc", at_secs(100));
        assert!(initial(Some(&read), stamp(11, 3), 100).is_none());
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
