//! `user.changes`: the change feed. The files that change under the
//! project root, collected and published as `user.changed`.
//!
//! The tree watcher (`pathlamp_fs::TreeWatcher`, or a test's fake,
//! through [`TreeWatcherFactory`]) calls a [`ChangeSink`] from its own
//! thread once per window. The sink only pushes the changes onto a
//! queue and wakes the main loop through the job waker; everything
//! else happens on the main thread, in [`drain`], which every turn of
//! the loop runs (`Session::settle`). The event carries `line`, which
//! is known only there.
//!
//! The line of a change to an open document is the one its reload
//! found (`doc.reload`'s `line`), so the event comes after
//! `doc.reloaded`, whichever of the change and the reload reached the
//! session first. A reload is *noted* in the slot when it happens
//! while the feed runs. A change that arrives after the file was read for it
//! is in that text when the file looks as it did then ([`ReadAt`]), and
//! waits for a later reload when it does not. A change to a document the file watcher
//! watches waits for its reload (held); one whose file the file
//! watcher does not watch, or whose reload has not come within
//! [`HOLD`], is reloaded by the drain itself. While a job reads the file
//! (`crate::reading`) the change waits for as long as that takes, and its
//! reload is where the job's document is taken in. When the file is not read
//! after all, the change is published without a wait ([`note_unread`]).
//!
//! Shipped in the `user` namespace (`user::SHIPPED`): a declaration
//! `[commands.changes]` replaces it.

use std::collections::{HashMap, VecDeque};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, UNIX_EPOCH};

use pathlamp_command::{CommandSpec, Context, Error, Layer, RegisterError, Registry, Stability};
use pathlamp_fs::{Change, ChangeKind, TreeWatcher};
use pathlamp_fs::{LinePos, stamp_in, target_of};
use pathlamp_model::INITIAL_REVISION;
use pathlamp_platform::regular::with_time_of_its_own;
use pathlamp_platform::sight::Sight;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::fs::default_root;
use super::open::Open;
use super::search::{Entry, results_document};
use crate::config_files::ConfigLoad;
use crate::jobs::Jobs;
use crate::reading::{self, ReadAt};
use crate::watch::Watch;

const NAME: &str = "user.changes";

/// The id of the results document the list opens.
const DOCUMENT: &str = "results:user.changes";

/// How long a change to a document the file watcher watches waits for
/// its reload before the feed reloads it itself, and how far back a
/// reload counts for a change that arrives after it.
const HOLD: Duration = Duration::from_secs(1);

/// What the tree watcher calls, from its own thread, once per window
/// with the files that changed.
pub type ChangeSink = Box<dyn Fn(Vec<Change>) + Send>;

/// What the session needs of a tree watcher: the seam where a test
/// replaces the system's watcher. Dropping it ends the watch.
pub trait TreeWatch: Send {
    /// True until the first walk of the tree has ended.
    fn is_scanning(&self) -> bool;
    /// Why part of the tree is not watched, if so.
    fn unwatched(&self) -> Option<String>;
}

/// Starts a tree watcher on a root that calls the sink it is given, or
/// says why the root cannot be watched.
pub type TreeWatcherFactory =
    Box<dyn FnMut(&Path, ChangeSink) -> io::Result<Box<dyn TreeWatch>> + Send>;

impl TreeWatch for TreeWatcher {
    fn is_scanning(&self) -> bool {
        TreeWatcher::is_scanning(self)
    }

    fn unwatched(&self) -> Option<String> {
        TreeWatcher::unwatched(self)
    }
}

/// The system's tree watcher.
fn system_watcher(root: &Path, sink: ChangeSink) -> io::Result<Box<dyn TreeWatch>> {
    Ok(Box::new(TreeWatcher::new(root, sink)?))
}

/// A change as the watcher's thread handed it over.
struct Pending {
    change: Change,
    arrived: Instant,
}

/// A reload seen while the feed ran: the line it found.
struct Noted {
    line: Option<usize>,
    /// The read of the file for it.
    read: ReadAt,
    at: Instant,
    /// Whether a change was told with it.
    told: bool,
}

/// A change that was published, as the list shows it.
struct Recorded {
    path: String,
    kind: ChangeKind,
    line: Option<usize>,
}

/// A change as it was published, for what acts on the feed's events
/// the turn they come (follow mode).
pub(super) struct Published {
    pub(super) path: String,
    pub(super) kind: ChangeKind,
    pub(super) line: Option<usize>,
}

/// A feed that is watching.
struct Running {
    watcher: Box<dyn TreeWatch>,
    /// Pushed by the watcher's thread, taken by the drain.
    queue: Arc<Mutex<Vec<Pending>>>,
    /// Cleared on stop, so that a window the thread had in hand does
    /// not reach the queue or wake the loop.
    active: Arc<AtomicBool>,
    wake: Arc<dyn Fn() + Send + Sync>,
}

/// The feed's slot.
pub(super) struct Changes {
    factory: TreeWatcherFactory,
    running: Option<Running>,
    /// The root of the feed last started.
    root: PathBuf,
    /// Newest first.
    entries: VecDeque<Recorded>,
    /// Changes whose event waits for a reload, in the order they came.
    held: Vec<Pending>,
    reloads: HashMap<String, Noted>,
    /// A thread is about to wake the loop for the held changes.
    timer: Arc<AtomicBool>,
}

impl Default for Changes {
    fn default() -> Self {
        Changes {
            factory: Box::new(system_watcher),
            running: None,
            root: PathBuf::new(),
            entries: VecDeque::new(),
            held: Vec::new(),
            reloads: HashMap::new(),
            timer: Arc::default(),
        }
    }
}

impl Changes {
    /// A reload of `path`, whose file was read as `read` says, found `line`
    /// as the first line that changed (`None`: none, or the reload failed).
    /// Kept only while the feed runs. A reload that finds none keeps the line
    /// of the one before, when that has not been told or the file looked the
    /// same: it is the line of the text there is.
    pub(super) fn note_reload(&mut self, path: &str, line: Option<usize>, read: impl Into<ReadAt>) {
        if self.running.is_none() {
            return;
        }
        let now = Instant::now();
        let read = read.into();
        // Asked before the old notes are dropped: a job may take longer than
        // one is kept.
        let line = line.or_else(|| {
            let before = self.reloads.get(path)?;
            let same = read.stamp.is_some() && before.read.stamp == read.stamp;
            (same || !before.told).then_some(before.line)?
        });
        self.reloads.retain(|_, noted| noted.at + HOLD * 2 > now);
        let noted = Noted {
            line,
            read,
            at: now,
            told: false,
        };
        self.reloads.insert(path.to_owned(), noted);
    }

    /// The line of the reload noted for `path` that counts for a change that
    /// arrived at `arrived`: any change from before the file was read is in
    /// that text. One that arrived later is in it when the file, which `path`
    /// names, looks as it did at that read, and it is not `reading` again, for
    /// that text is newer; one that leads away by now, in `sight`, is not looked
    /// at. Where the look of the file was not taken, or cannot tell
    /// ([`stamp_tells_writes_apart`]), it is the one the reload was for when no
    /// other was and it arrived not long after. `None` when the change is in no
    /// reload yet.
    fn line_of(
        &mut self,
        sight: &Sight,
        path: &str,
        arrived: Instant,
        reading: bool,
    ) -> Option<Option<usize>> {
        let noted = self.reloads.get_mut(path)?;
        if arrived > noted.read.at {
            let is_the_one = !noted.told && noted.at + HOLD >= arrived;
            let is_in_it = match &noted.read.stamp {
                Some(stamp) => {
                    let file = Path::new(path);
                    stamp_in(sight, file).as_ref() == Some(stamp)
                        && (stamp_tells_writes_apart(file) || is_the_one)
                }
                None => is_the_one,
            };
            if reading || !is_in_it {
                return None;
            }
        }
        noted.told = true;
        Some(noted.line)
    }

    /// The file at `path` will not be read again for the changes there are:
    /// they are published without a wait, with the line of the last reload
    /// when that has not been told. After a `reload` one that arrives soon
    /// counts too, for it may be the one the reload was for.
    fn note_unread(&mut self, path: &str, reload: bool) {
        let now = Instant::now();
        match self.reloads.get_mut(path) {
            Some(noted) if !noted.told && noted.at + HOLD >= now => noted.read = now.into(),
            _ => self.note_reload(path, None, now),
        }
        if !reload && let Some(noted) = self.reloads.get_mut(path) {
            noted.told = true;
        }
    }

    /// What the watcher's thread queued, now held; with no feed, what
    /// was queued is dropped.
    fn collect(&mut self) {
        let Some(running) = &self.running else {
            self.held.clear();
            return;
        };
        let queued = std::mem::take(&mut *lock(&running.queue));
        self.held.extend(queued);
    }

    /// Wakes the loop once the held changes have waited [`HOLD`], for
    /// nothing else may.
    fn arm_timer(&self) {
        let Some(running) = &self.running else {
            return;
        };
        if self.timer.swap(true, Ordering::SeqCst) {
            return;
        }
        let (timer, wake) = (Arc::clone(&self.timer), Arc::clone(&running.wake));
        std::thread::spawn(move || {
            std::thread::sleep(HOLD);
            timer.store(false, Ordering::SeqCst);
            wake();
        });
    }

    fn status(&self) -> ChangesResult {
        ChangesResult {
            watching: self.running.is_some(),
            scanning: self
                .running
                .as_ref()
                .is_some_and(|running| running.watcher.is_scanning()),
            unwatched: self
                .running
                .as_ref()
                .and_then(|running| running.watcher.unwatched()),
            entries: self
                .entries
                .iter()
                .map(|recorded| EntryResult {
                    path: recorded.path.clone(),
                    kind: kind_name(recorded.kind),
                    line: recorded.line,
                })
                .collect(),
        }
    }
}

/// Whether the stamp of `file` can tell two writes of one length apart. It
/// cannot where the file system counts whole seconds (FAT, HFS+, some network
/// mounts), which shows as a modification time of whole seconds. On a fine
/// clock a time is rarely one by chance, and the rule for no stamp is then
/// right enough. Asked of a file that has the stamp in question, so that its
/// time is that of the stamp.
fn stamp_tells_writes_apart(file: &Path) -> bool {
    std::fs::metadata(file)
        .and_then(|metadata| metadata.modified())
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .is_some_and(|since| since.subsec_nanos() != 0)
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

fn kind_name(kind: ChangeKind) -> &'static str {
    match kind {
        ChangeKind::Created => "created",
        ChangeKind::Modified => "modified",
        ChangeKind::Removed => "removed",
    }
}

/// Replaces what starts the tree watcher.
pub(crate) fn set_factory(registry: &mut Registry, factory: TreeWatcherFactory) {
    if let Some(changes) = registry.state_mut::<Changes>() {
        changes.factory = factory;
    }
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum State {
    Start,
    Stop,
}

#[derive(Deserialize, JsonSchema)]
struct Params {
    /// `start` or `stop` the feed; omitted: list the entries and open
    /// them as `results:user.changes`.
    state: Option<State>,
}

/// One change in the feed.
#[derive(Serialize, JsonSchema)]
struct EntryResult {
    path: String,
    /// `created`, `modified` or `removed`.
    kind: &'static str,
    /// For an open document the line its reload found, else 1; absent
    /// for `removed`.
    #[serde(skip_serializing_if = "Option::is_none")]
    line: Option<usize>,
}

/// What `user.changes` says.
#[derive(Serialize, JsonSchema)]
struct ChangesResult {
    /// The feed is running.
    watching: bool,
    /// True until the tree has been walked once.
    scanning: bool,
    /// Why part of the tree is not watched, when the watcher says so.
    #[serde(skip_serializing_if = "Option::is_none")]
    unwatched: Option<String>,
    /// The changes, most recent first.
    entries: Vec<EntryResult>,
}

/// Registers `user.changes`, and the feed's slot the first time.
/// Called again when a declaration of the same name is removed.
pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    if registry.state::<Changes>().is_none() {
        registry.insert_state(Changes::default())?;
    }
    registry.register_with_context(
        CommandSpec::new(
            NAME,
            Layer::Session,
            Stability::Unstable,
            "The change feed. `state=start` starts watching the project root \
             of the current document, else of the working directory, and \
             returns once the root is watched; `state=stop` stops it and \
             keeps the entries. Every call returns `watching`, `scanning` \
             (true until the tree has been walked once), `unwatched` (why \
             part of the tree is not watched, when the watcher says so) and \
             `entries`, the changes most recent first: `path`, `kind` \
             (`created`, `modified` or `removed`) and `line`, at most the \
             option `changes.limit`, the oldest dropping off. With no \
             `state` it also opens `results:user.changes` as the current \
             document, one line per entry linking to that line of the file, \
             refreshed in place when it is already current. While watching, each \
             change is published as `user.changed` (`path`, `kind`, `line`: \
             1 for a file that is not open, the line its reload found for \
             an open document, published after that `doc.reloaded`, however \
             long a job parses the file for it; none for `removed`). Files the project's ignore rules match make no \
             change. 1004 `changes.unwatchable` when the root cannot be \
             watched. A declaration `[commands.changes]` replaces this \
             command.",
        ),
        |context: &mut Context<'_, Open>, p: Params| -> Result<ChangesResult, Error> {
            match p.state {
                Some(State::Start) => start(context)?,
                Some(State::Stop) => stop(context),
                None => list(context),
            }
            Ok(feed(context).status())
        },
    )
}

fn feed<'a>(context: &'a mut Context<'_, Open>) -> &'a mut Changes {
    context
        .other_state::<Changes>()
        .expect("the feed's slot is inserted at registration")
}

/// `state=start`: watches the root, unless the feed already runs.
fn start(context: &mut Context<'_, Open>) -> Result<(), Error> {
    if feed(context).running.is_some() {
        return Ok(());
    }
    let root = default_root(context.state_mut());
    let wake = context.other_state::<Jobs>().map_or_else(
        || Arc::new(|| {}) as Arc<dyn Fn() + Send + Sync>,
        |jobs| jobs.waker(),
    );
    let queue: Arc<Mutex<Vec<Pending>>> = Arc::default();
    let active = Arc::new(AtomicBool::new(true));
    let sink: ChangeSink = {
        let (queue, active, wake) = (Arc::clone(&queue), Arc::clone(&active), Arc::clone(&wake));
        Box::new(move |changes| {
            if !active.load(Ordering::SeqCst) {
                return;
            }
            let arrived = Instant::now();
            lock(&queue).extend(
                changes
                    .into_iter()
                    .map(|change| Pending { change, arrived }),
            );
            wake();
        })
    };
    let changes = feed(context);
    let watcher = (changes.factory)(&root, sink).map_err(|error| {
        Error::unavailable(
            "changes.unwatchable",
            format!("cannot watch {}: {error}", root.display()),
        )
    })?;
    changes.root = root;
    changes.running = Some(Running {
        watcher,
        queue,
        active,
        wake,
    });
    Ok(())
}

/// `state=stop`: ends the watch; the entries stay.
fn stop(context: &mut Context<'_, Open>) {
    let changes = feed(context);
    if let Some(running) = changes.running.take() {
        running.active.store(false, Ordering::SeqCst);
    }
    changes.held.clear();
    changes.reloads.clear();
}

/// Opens the entries as `results:user.changes`, in place when it is
/// the current document.
fn list(context: &mut Context<'_, Open>) {
    let entries: Vec<Entry> = feed(context)
        .entries
        .iter()
        .map(|recorded| match recorded.line {
            Some(line) => Entry {
                text: format!("{}  {}:{line}", kind_name(recorded.kind), recorded.path),
                target: Some(target_of(&recorded.path, Some(LinePos { line, col: 1 }))),
            },
            None => Entry {
                text: format!("{}  {}", kind_name(recorded.kind), recorded.path),
                target: None,
            },
        })
        .collect();
    let root = feed(context).root.clone();
    let open = context.state_mut();
    let mut document = results_document(DOCUMENT.to_owned(), &entries);
    document.revision = open
        .get(DOCUMENT)
        .map_or(INITIAL_REVISION, |shown| shown.revision + 1);
    if open.current().is_some_and(|shown| shown.path == DOCUMENT) {
        open.replace_derived(document);
    } else {
        open.jump_derived_for(document, &root);
    }
}

/// What to do with a held change.
enum Verdict {
    /// Publish it, with this line.
    Publish(Option<usize>),
    /// It waits for the reload of its document.
    Wait,
}

/// The drain: publishes `user.changed` for the changes the watcher's
/// thread queued, once their line is known. Run by every turn of the
/// main loop; returns what it published, in order (when it published
/// anything the turn has opened documents to watch).
pub(super) fn drain(registry: &mut Registry) -> Vec<Published> {
    let Some(changes) = registry.state_mut::<Changes>() else {
        return Vec::new();
    };
    changes.collect();
    if changes.held.is_empty() {
        return Vec::new();
    }
    let held = std::mem::take(&mut changes.held);
    let limit = limit(registry.state::<ConfigLoad>());
    let mut waiting: Vec<Pending> = Vec::new();
    let mut published: Vec<Published> = Vec::new();
    for pending in held {
        let path = pending.change.path.to_string_lossy().into_owned();
        // A path with a change waiting keeps its later changes in order.
        let verdict = if waiting.iter().any(|w| w.change.path == pending.change.path) {
            Verdict::Wait
        } else {
            decide(registry, &pending, &path)
        };
        match verdict {
            Verdict::Wait => waiting.push(pending),
            Verdict::Publish(line) => {
                publish(registry, &path, pending.change.kind, line, limit);
                published.push(Published {
                    path,
                    kind: pending.change.kind,
                    line,
                });
            }
        }
    }
    if let Some(changes) = registry.state_mut::<Changes>() {
        changes.held = waiting;
        if !changes.held.is_empty() {
            changes.arm_timer();
        }
    }
    published
}

fn decide(registry: &mut Registry, pending: &Pending, path: &str) -> Verdict {
    if pending.change.kind == ChangeKind::Removed {
        return Verdict::Publish(None);
    }
    let open_file = registry.state::<Open>().is_some_and(|open| {
        open.get(path)
            .is_some_and(|document| open.has_file(document))
    });
    if !open_file {
        return Verdict::Publish(Some(1));
    }
    if let Some(line) = line_of(registry, pending, path) {
        return Verdict::Publish(line);
    }
    if reading::job(registry, path).is_some() {
        return Verdict::Wait;
    }
    let watched = registry
        .state::<Watch>()
        .is_some_and(|watch| watch.is_watched(path));
    if watched && pending.arrived.elapsed() < HOLD {
        return Verdict::Wait;
    }
    // The reload notes its line, also when it fails; or a job does, later.
    let _ = with_time_of_its_own(|| registry.dispatch("doc.reload", json!({"path": path})));
    if reading::job(registry, path).is_some() {
        return Verdict::Wait;
    }
    Verdict::Publish(line_of(registry, pending, path).unwrap_or(Some(1)))
}

/// The line to publish the change `pending` to `path` with, once its reload
/// has been made.
fn line_of(registry: &mut Registry, pending: &Pending, path: &str) -> Option<Option<usize>> {
    let reading = reading::job(registry, path).is_some();
    let sight = registry.state::<Open>()?.sight().clone();
    let changes = registry.state_mut::<Changes>()?;
    let line = changes.line_of(&sight, path, pending.arrived, reading)?;
    Some(Some(line.unwrap_or(1)))
}

/// The file at `path` was not read, by a `reload` or else by the job of its
/// opening: what changed in it is published without a wait, unless a job
/// reads it still.
pub(crate) fn note_unread(registry: &mut Registry, path: &str, reload: bool) {
    if reading::job(registry, path).is_some() {
        return;
    }
    if let Some(changes) = registry.state_mut::<Changes>() {
        changes.note_unread(path, reload);
    }
}

/// Records the change in the list and publishes it.
fn publish(
    registry: &mut Registry,
    path: &str,
    kind: ChangeKind,
    line: Option<usize>,
    limit: usize,
) {
    let mut data = json!({"path": path, "kind": kind_name(kind)});
    if let Some(line) = line {
        data["line"] = json!(line);
    }
    if let Some(changes) = registry.state_mut::<Changes>() {
        changes.entries.push_front(Recorded {
            path: path.to_owned(),
            kind,
            line,
        });
        changes.entries.truncate(limit);
    }
    registry.bus().publish("user.changed", data);
}

/// The option `changes.limit`.
fn limit(config: Option<&ConfigLoad>) -> usize {
    let limit = config
        .and_then(|config| config.options.get("changes.limit").ok())
        .and_then(|value| value.as_u64())
        .unwrap_or(pathlamp_config::DEFAULT_CHANGES_LIMIT);
    usize::try_from(limit.max(1)).unwrap_or(usize::MAX)
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    use pathlamp_platform::os::Os;
    #[cfg(unix)]
    use pathlamp_platform::sight::Look;

    use super::*;

    struct Tree;

    impl TreeWatch for Tree {
        fn is_scanning(&self) -> bool {
            false
        }

        fn unwatched(&self) -> Option<String> {
            None
        }
    }

    /// A feed that is watching, and a moment some time ago.
    fn feed() -> (Changes, Instant) {
        let changes = Changes {
            running: Some(Running {
                watcher: Box::new(Tree),
                queue: Arc::default(),
                active: Arc::default(),
                wake: Arc::new(|| {}),
            }),
            ..Changes::default()
        };
        let long_ago = Instant::now() - Duration::from_millis(500);
        (changes, long_ago)
    }

    const PATH: &str = "/a.md";

    /// [`Changes::line_of`] where no link leads away.
    fn line_of(
        changes: &mut Changes,
        path: &str,
        arrived: Instant,
        reading: bool,
    ) -> Option<Option<usize>> {
        changes.line_of(&Sight::default(), path, arrived, reading)
    }

    #[test]
    fn every_change_from_before_the_read_is_in_the_reload() {
        let (mut changes, arrived) = feed();
        let read = arrived + Duration::from_millis(100);
        changes.note_reload(PATH, Some(3), read);
        for _ in 0..3 {
            assert_eq!(line_of(&mut changes, PATH, arrived, false), Some(Some(3)));
        }
        // It was told with those: a later one waits for its own.
        let later = read + Duration::from_millis(1);
        assert_eq!(line_of(&mut changes, PATH, later, false), None);
    }

    #[test]
    fn one_change_that_is_told_after_its_reload_is_in_it() {
        let (mut changes, read) = feed();
        changes.note_reload(PATH, Some(3), read);
        let later = Instant::now();
        assert_eq!(line_of(&mut changes, "/b.md", later, false), None);
        assert_eq!(line_of(&mut changes, PATH, later, false), Some(Some(3)));
        assert_eq!(line_of(&mut changes, PATH, later, false), None);
        changes.note_reload(PATH, Some(3), read);
        assert_eq!(
            line_of(&mut changes, PATH, later + 2 * HOLD, false),
            None,
            "too late"
        );
    }

    #[test]
    fn while_the_file_is_read_a_later_change_waits_for_that_text() {
        let (mut changes, read) = feed();
        changes.note_reload(PATH, Some(3), read);
        let later = Instant::now();
        assert_eq!(line_of(&mut changes, PATH, later, true), None);
        assert_eq!(line_of(&mut changes, PATH, read, true), Some(Some(3)));
    }

    #[test]
    fn a_file_that_is_not_read_again_keeps_the_line_that_was_not_told() {
        let (mut changes, read) = feed();
        changes.note_reload(PATH, Some(3), read);
        let arrived = [(); 2].map(|()| Instant::now());
        changes.note_unread(PATH, true);
        for arrived in arrived {
            assert_eq!(line_of(&mut changes, PATH, arrived, false), Some(Some(3)));
        }
        let next = Instant::now();
        changes.note_unread(PATH, true);
        assert_eq!(line_of(&mut changes, PATH, next, false), Some(None));
    }

    /// Makes the note of `path` as old as if it were made `age` ago.
    fn age(changes: &mut Changes, path: &str, age: Duration) {
        let noted = changes.reloads.get_mut(path).unwrap();
        noted.at = noted.at.checked_sub(age).unwrap();
    }

    /// A job may take so long that the reload before it counts for no change
    /// that arrives now; its line, told with none, is still that of the text.
    #[test]
    fn a_reload_long_after_keeps_the_line_that_was_not_told() {
        let (mut changes, read) = feed();
        changes.note_reload("/b.md", Some(1), read);
        changes.note_reload(PATH, Some(3), read);
        for path in [PATH, "/b.md"] {
            age(&mut changes, path, 3 * HOLD);
        }
        changes.note_reload(PATH, None, Instant::now());
        assert_eq!(line_of(&mut changes, PATH, read, false), Some(Some(3)));
        // The old notes of other files are dropped still.
        assert_eq!(changes.reloads.len(), 1);
    }

    #[test]
    fn after_an_opening_that_failed_only_the_changes_there_are_count() {
        let (mut changes, arrived) = feed();
        changes.note_unread(PATH, false);
        assert_eq!(line_of(&mut changes, PATH, arrived, false), Some(None));
        assert_eq!(line_of(&mut changes, PATH, Instant::now(), false), None);
    }

    /// What is behind the link looks as the file did when it was read, which
    /// says here whether it was looked at.
    #[cfg(unix)]
    #[test]
    fn a_file_that_leads_away_by_now_is_not_compared_with_what_was_read() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.md");
        std::fs::write(&file, "text").unwrap();
        let (mut changes, at) = feed();
        let stamp = pathlamp_fs::stamp_of(&file);
        assert!(stamp.is_some());
        let path = file.to_str().unwrap();
        changes.note_reload(path, Some(3), ReadAt { stamp, at });
        let later = Instant::now();
        let windows = Sight::new(Os::Windows, Arc::new(Disk));
        let mut line = || changes.line_of(&windows, path, later, false);
        assert_eq!(line(), Some(Some(3)), "the file itself");

        let share = r"\\srv\share";
        std::fs::rename(&file, file.with_file_name(share)).unwrap();
        std::os::unix::fs::symlink(share, &file).unwrap();
        assert_eq!(line(), None);
    }

    /// The disk, looked at by the rules of another system.
    #[cfg(unix)]
    struct Disk;

    #[cfg(unix)]
    impl Look for Disk {
        fn exists(&self, path: &Path) -> bool {
            path.exists()
        }

        fn canonicalize(&self, path: &Path) -> io::Result<PathBuf> {
            pathlamp_platform::paths::canonicalize(path)
        }
    }
}
