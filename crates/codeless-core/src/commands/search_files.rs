//! `search.files`: finding a file by a few characters of its path
//! (`docs/command-api.md`, Jobs). The list of the text files under a
//! root is walked once, by a job, and kept for the session: a call
//! answers at once from the list as it is, scored by
//! [`codeless_search::fuzzy`], so retyping a character never walks the
//! tree again. The first call for a root, `refresh=true` or another
//! root drops the list, cancels a walk still running and starts a new
//! one; its paths arrive in batches as `search.progressed`, and the
//! hook the handler leaves with `Jobs::on_progress` appends them to the
//! list on the main thread before the event is published. While the
//! walk runs every answer carries its `job` and `state`, so a client
//! can wait on any of them. A list longer than [`SCORED_AT_ONCE`] is
//! scored by a job of its own, so no answer keeps the loop longer than
//! a frame: the answer is then that job's handle. With no loop
//! (`codeless run`) the handler walks and scores in the calling thread
//! and answers complete.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use codeless_command::{CommandSpec, Context, Error, Layer, RegisterError, Registry, Stability};
use codeless_fs::WalkOptions;
use codeless_search::fuzzy::fuzzy_match;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::open::Open;
use super::search_tree::{base_of, current_project, relative, search_root};
use crate::jobs::{Jobs, State, Worker, id, number};

/// The most paths the list holds: the walk stops at the first beyond.
const FILE_CAP: usize = 100_000;

/// The longest a listed path waits before `search.progressed` reports
/// it, unless [`BATCH_PATHS`] fill a batch sooner.
const BATCH_INTERVAL: Duration = Duration::from_millis(50);

/// The most paths one `search.progressed` reports.
const BATCH_PATHS: usize = 500;

/// The most paths an answer scores on the main loop; a longer list is
/// scored by a job. In a debug build the slowest pattern measured (all
/// of 100 000 paths of about 50 characters match) took about 4.5 µs a
/// path on 2026-10-25, so this many take about 9 ms of a 16 ms frame.
const SCORED_AT_ONCE: usize = 2_000;

fn default_limit() -> usize {
    100
}

#[derive(Deserialize, JsonSchema)]
struct FilesParams {
    /// The characters to look for, in order, in each file's path; case
    /// is smart. The empty pattern lists the files in walk order.
    pattern: String,
    /// The directory whose files are listed. Omitted: the project root
    /// of the current document, else of the working directory.
    #[serde(default)]
    path: Option<String>,
    /// Walk the tree again, though a list of it is kept.
    #[serde(default)]
    refresh: bool,
    /// The most matches to give, at least 1.
    #[serde(default = "default_limit")]
    limit: usize,
}

/// A file whose path matches.
#[derive(Serialize, JsonSchema)]
struct Match {
    /// The path relative to `root`, `/`-separated.
    path: String,
    /// Higher is better.
    score: i64,
    /// The indices of the matched characters of `path`.
    positions: Vec<usize>,
}

/// What `search.files` answers, and its walk's job gives.
#[derive(Serialize, JsonSchema)]
struct Found {
    /// The best matches, ties in walk order.
    matches: Vec<Match>,
    /// The absolute directory the `path`s are relative to.
    root: String,
    /// How many files the list holds so far.
    files: usize,
    /// The walk is done.
    complete: bool,
    /// The list stopped at its cap.
    capped: bool,
    /// The job of the walk or of the scoring, while it runs.
    #[serde(skip_serializing_if = "Option::is_none")]
    job: Option<String>,
    /// `running`, while the walk or the scoring runs.
    #[serde(skip_serializing_if = "Option::is_none")]
    state: Option<State>,
}

/// The files of the root walked last. Cloning it shares the paths: a
/// job scoring the list takes a clone.
#[derive(Default, Clone)]
struct Listing {
    /// The paths in walk order, in the batches they were listed in.
    batches: Vec<Arc<[String]>>,
    /// How many paths the batches hold.
    files: usize,
    complete: bool,
    capped: bool,
}

impl Listing {
    fn push(&mut self, batch: Vec<String>) {
        if !batch.is_empty() {
            self.files += batch.len();
            self.batches.push(batch.into());
        }
    }

    fn paths(&self) -> impl Iterator<Item = &str> {
        self.batches
            .iter()
            .flat_map(|batch| batch.iter().map(String::as_str))
    }
}

/// The session's list, one root at a time.
#[derive(Default)]
struct Cache {
    /// The directory walked, canonical.
    walked: Option<PathBuf>,
    /// What the paths are relative to.
    base: PathBuf,
    /// Shared with the hook of the walk filling it.
    listing: Arc<Mutex<Listing>>,
    /// The walk's job.
    job: Option<u64>,
    /// The job scoring the list for the last call, if it had one.
    scoring: Option<u64>,
}

/// Gives `found` the text files under `root`, relative to `base`, in
/// walk order, at most `cap`; true when there were more. `keep_going`
/// is asked at every entry of the walk.
fn list_files(
    root: &Path,
    base: &Path,
    cap: usize,
    keep_going: impl FnMut() -> bool,
    mut found: impl FnMut(String),
) -> bool {
    for (listed, path) in
        codeless_fs::walk_while(root, WalkOptions::default(), keep_going).enumerate()
    {
        if listed == cap {
            return true;
        }
        found(relative(base, &path));
    }
    false
}

/// The answer for `pattern` and `limit` from `listing`, or `None` when
/// `keep_going`, asked before each path, says to stop.
fn scored(
    listing: &Listing,
    pattern: &str,
    limit: usize,
    base: &Path,
    keep_going: impl Fn() -> bool,
) -> Option<Found> {
    let paths: Vec<&str> = listing.paths().collect();
    let mut stopped = false;
    let mut matches = fuzzy_match(
        pattern,
        paths.iter().copied().take_while(|_| {
            stopped = !keep_going();
            !stopped
        }),
    );
    if stopped {
        return None;
    }
    matches.truncate(limit);
    Some(Found {
        matches: matches
            .into_iter()
            .map(|found| Match {
                path: paths[found.index].to_owned(),
                score: found.score,
                positions: found.positions,
            })
            .collect(),
        root: base.to_string_lossy().into_owned(),
        files: listing.files,
        complete: listing.complete,
        capped: listing.capped,
        job: None,
        state: None,
    })
}

/// [`scored`] to the end.
fn answer(listing: &Listing, pattern: &str, limit: usize, base: &Path) -> Found {
    scored(listing, pattern, limit, base, || true).expect("scoring to the end")
}

/// The paths listed and not yet reported: they go to the worker's
/// progress at most every [`BATCH_INTERVAL`] or [`BATCH_PATHS`].
struct Batch<'a> {
    worker: &'a Worker,
    files: usize,
    paths: Vec<String>,
    reported: Instant,
}

impl Batch<'_> {
    fn take(&mut self, path: String) {
        self.files += 1;
        self.paths.push(path);
        if self.paths.len() >= BATCH_PATHS {
            self.report();
        }
    }

    fn tick(&mut self) {
        if self.reported.elapsed() >= BATCH_INTERVAL {
            self.report();
        }
    }

    fn report(&mut self) {
        if self.paths.is_empty() {
            return;
        }
        let batch = std::mem::take(&mut self.paths);
        self.worker
            .progress(json!({"files": self.files, "batch": batch}));
        self.reported = Instant::now();
    }
}

/// The walk on the worker: the list, reported in batches, and the
/// answer for `pattern` and `limit` once it is complete.
fn walk(worker: &Worker, root: &Path, base: &Path, pattern: &str, limit: usize) -> (Found, bool) {
    let batch = RefCell::new(Batch {
        worker,
        files: 0,
        paths: Vec::new(),
        reported: Instant::now(),
    });
    let mut files = Vec::new();
    let capped = list_files(
        root,
        base,
        FILE_CAP,
        || {
            batch.borrow_mut().tick();
            !worker.is_cancelled()
        },
        |path| {
            files.push(path.clone());
            batch.borrow_mut().take(path);
        },
    );
    batch.into_inner().report();
    let mut listing = Listing::default();
    listing.push(files);
    listing.complete = true;
    listing.capped = capped;
    (answer(&listing, pattern, limit, base), capped)
}

fn lock(listing: &Mutex<Listing>) -> std::sync::MutexGuard<'_, Listing> {
    listing.lock().unwrap_or_else(|e| e.into_inner())
}

/// Drops the list, cancels the walk running, and lists `walked` anew:
/// in a job with a loop, at once without.
fn start(context: &mut Context<'_, Open>, walked: PathBuf, pattern: &str, limit: usize) -> Found {
    if let Some(job) = cache(context).job.take() {
        jobs(context).cancel(job);
    }
    let base = base_of(&walked);
    let listing = Arc::new(Mutex::new(Listing::default()));
    *cache(context) = Cache {
        walked: Some(walked.clone()),
        base: base.clone(),
        listing: Arc::clone(&listing),
        job: None,
        scoring: cache(context).scoring.take(),
    };
    if !jobs(context).has_loop() {
        let mut files = Vec::new();
        let capped = list_files(&walked, &base, FILE_CAP, || true, |path| files.push(path));
        let mut listed = lock(&listing);
        listed.push(files);
        listed.complete = true;
        listed.capped = capped;
        return answer(&listed, pattern, limit, &base);
    }
    let capped = Arc::new(AtomicBool::new(false));
    let found_capped = Arc::clone(&capped);
    let owned = pattern.to_owned();
    let worker_base = base.clone();
    let handle = jobs(context).spawn_collecting(
        "search.files",
        Box::new(move |worker: &Worker| {
            let (found, capped) = walk(worker, &walked, &worker_base, &owned, limit);
            found_capped.store(capped, Ordering::SeqCst);
            Ok(serde_json::to_value(found).expect("a result serialises"))
        }),
    );
    if let Some(started) = number(&handle.job) {
        let into = Arc::clone(&listing);
        let hook = Box::new(move |progress: &Value| {
            let batch = progress["batch"].as_array().map_or(&[][..], Vec::as_slice);
            lock(&into).push(
                batch
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect(),
            );
        });
        jobs(context).on_progress(started, hook);
        let done = Arc::clone(&listing);
        jobs(context).when_done(
            started,
            Box::new(move || {
                let mut done = lock(&done);
                done.complete = true;
                done.capped = capped.load(Ordering::SeqCst);
            }),
        );
        cache(context).job = Some(started);
    }
    running_answer(context, pattern, limit)
}

/// The answer from the list kept, with the walk's `job` and `state`
/// while it runs. A scoring still running for an earlier call is
/// cancelled; a list longer than [`SCORED_AT_ONCE`] is scored by a new
/// one, in a session with a loop.
fn running_answer(context: &mut Context<'_, Open>, pattern: &str, limit: usize) -> Found {
    if let Some(job) = cache(context).scoring.take() {
        jobs(context).cancel(job);
    }
    let running = running_job(context);
    let (listing, base) = {
        let cache = cache(context);
        (lock(&cache.listing).clone(), cache.base.clone())
    };
    if listing.files > SCORED_AT_ONCE && jobs(context).has_loop() {
        return score_in_job(context, listing, pattern, limit, base);
    }
    let mut found = answer(&listing, pattern, limit, &base);
    if let Some(job) = running {
        found.job = Some(id(job));
        found.state = Some(State::Running);
    }
    found
}

/// Scores `listing` in a job `search.files`: the answer is its handle,
/// with no matches yet, and its result the answer for `pattern` and
/// `limit` from `listing`.
fn score_in_job(
    context: &mut Context<'_, Open>,
    listing: Listing,
    pattern: &str,
    limit: usize,
    base: PathBuf,
) -> Found {
    let mut found = Found {
        matches: Vec::new(),
        root: base.to_string_lossy().into_owned(),
        files: listing.files,
        complete: listing.complete,
        capped: listing.capped,
        job: None,
        state: None,
    };
    let owned = pattern.to_owned();
    let handle = jobs(context).spawn(
        "search.files",
        Box::new(move |worker: &Worker| {
            let found = scored(&listing, &owned, limit, &base, || !worker.is_cancelled());
            Ok(found.map_or(Value::Null, |found| {
                serde_json::to_value(found).expect("a result serialises")
            }))
        }),
    );
    cache(context).scoring = number(&handle.job);
    found.job = Some(handle.job);
    found.state = Some(handle.state);
    found
}

/// The walk of the list kept, if it is still running.
fn running_job(context: &mut Context<'_, Open>) -> Option<u64> {
    let job = cache(context).job?;
    (jobs(context).table().state(job) == Some(State::Running)).then_some(job)
}

fn find(context: &mut Context<'_, Open>, p: FilesParams) -> Result<Found, Error> {
    if p.limit == 0 {
        return Err(Error::invalid_params(
            "rpc.invalid_params",
            "`limit` is at least 1",
        ));
    }
    let walked = match p.path.as_deref() {
        Some(path) => search_root(context.state_mut(), Some(path), None)?,
        None => current_project(context),
    };
    let kept = {
        let running = running_job(context).is_some();
        let cache = cache(context);
        cache.walked.as_ref() == Some(&walked) && (running || lock(&cache.listing).complete)
    };
    if kept && !p.refresh {
        return Ok(running_answer(context, &p.pattern, p.limit));
    }
    Ok(start(context, walked, &p.pattern, p.limit))
}

fn cache<'a>(context: &'a mut Context<'_, Open>) -> &'a mut Cache {
    context
        .other_state::<Cache>()
        .expect("the file list slot is inserted at registration")
}

fn jobs<'a>(context: &'a mut Context<'_, Open>) -> &'a mut Jobs {
    context
        .other_state::<Jobs>()
        .expect("the jobs slot is inserted at registration")
}

pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.insert_state(Cache::default())?;
    registry.register_with_context(
        CommandSpec::new(
            "search.files",
            Layer::Session,
            Stability::Unstable,
            "Finds files by a few characters of their paths: the text \
             files under the directory `path` whose path relative to the \
             project root holds the characters of `pattern` in order, \
             scored as `text.fuzzy` scores them (case is smart). Without \
             `path` the project root of the current document is listed, \
             else that of the working directory; from the results document \
             of a project search, the project it searched. The ignore \
             rules hold, hidden files are left out and `.git` is never \
             entered, as for `search.tree`. The list of files is walked \
             once and kept for the session, one root at a time: the first \
             call for a root, `refresh=true`, or a `path` naming another \
             root drops it, cancels a walk still running and starts the \
             walk as a job `search.files`. The answer comes at once from \
             the list as it is: the first `limit` (default 100, at least \
             1, -32602 otherwise) `matches` by score, ties in walk order, \
             each its `path`, `score` and the `positions` of the matched \
             characters in `path` (the empty pattern lists the files in \
             walk order, with no positions); `root`, the absolute directory \
             the paths are relative to; `files`, how many the list holds \
             so far; `complete`, whether the walk is done; and `capped`, \
             whether the list stopped at 100 000 paths. While the walk \
             runs the answer also carries its `job` and `state` \
             `running`, so it is the job's handle: the job's result is \
             the answer for the `pattern` and `limit` of the call that \
             started it, complete. A list of more than 2 000 paths is \
             scored by a job `search.files` of its own, so no call holds \
             the loop for long: the answer then has no `matches` and is \
             that job's handle, and its result is the answer from the \
             list as it was at the call. A call cancels the scoring of \
             an earlier call still running. The walk reports its paths as \
             `search.progressed`, at most every 50 ms or 500 paths: \
             `files` so far and the `batch` of paths since the last \
             report. Nothing watches the tree: `refresh=true` gets a fresh \
             list. In a session with no loop (`codeless run`) the walk \
             runs at once and the answer is complete, with no job. A \
             `path` that does not exist is 1001 `search.root_not_found`, \
             one that is no directory 1003 `search.not_a_directory`.",
        ),
        find,
    )
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use codeless_command::Bus;

    use super::*;

    /// A throwaway tree of the text files `a.txt` to `e.txt`.
    fn tree(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("cl-search-files-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        for file in ["a", "b", "c", "d", "e"] {
            fs::write(dir.join(format!("{file}.txt")), "text\n").unwrap();
        }
        fs::canonicalize(dir).unwrap()
    }

    fn listed(root: &Path, cap: usize) -> (Vec<String>, bool) {
        let mut files = Vec::new();
        let capped = list_files(root, root, cap, || true, |path| files.push(path));
        (files, capped)
    }

    #[test]
    fn the_list_stops_at_the_cap_and_says_it_is_capped() {
        let root = tree("cap");
        let (files, capped) = listed(&root, 3);
        fs::remove_dir_all(&root).unwrap();
        assert_eq!(files, ["a.txt", "b.txt", "c.txt"]);
        assert!(capped);
    }

    #[test]
    fn a_tree_that_fits_the_cap_is_listed_whole_and_not_capped() {
        let root = tree("fits");
        let (files, capped) = listed(&root, 5);
        fs::remove_dir_all(&root).unwrap();
        assert_eq!(files, ["a.txt", "b.txt", "c.txt", "d.txt", "e.txt"]);
        assert!(!capped);
    }

    #[test]
    fn the_cap_of_the_session_is_a_hundred_thousand_paths() {
        assert_eq!(FILE_CAP, 100_000);
    }

    /// The `files` of each `search.progressed` that `tick` makes on a
    /// batch of one path last reported at `reported`.
    fn ticked(reported: Instant) -> Vec<Value> {
        let bus = Bus::new();
        let events = bus.subscribe("search.*");
        let mut jobs = Jobs::new(bus);
        let (done, finished) = std::sync::mpsc::channel();
        jobs.spawn(
            "search.files",
            Box::new(move |worker: &Worker| {
                let mut batch = Batch {
                    worker,
                    files: 1,
                    paths: vec!["a.txt".to_owned()],
                    reported,
                };
                batch.tick();
                done.send(()).unwrap();
                Ok(Value::Null)
            }),
        );
        finished.recv_timeout(Duration::from_secs(20)).unwrap();
        events
            .try_iter()
            .map(|event| event.data["progress"].clone())
            .collect()
    }

    #[test]
    fn a_tick_after_the_interval_reports_the_paths_listed() {
        let reports = ticked(Instant::now() - BATCH_INTERVAL);
        assert_eq!(reports, [json!({"files": 1, "batch": ["a.txt"]})]);
    }

    #[test]
    fn a_tick_inside_the_interval_reports_nothing() {
        // An instant in the future has no time elapsed.
        let reports = ticked(Instant::now() + Duration::from_secs(3600));
        assert!(reports.is_empty(), "{reports:?}");
    }
}
