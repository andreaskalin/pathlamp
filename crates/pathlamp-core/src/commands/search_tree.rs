//! `search.tree`: searching a directory tree as a job
//! (`docs/command-api.md`, Jobs). The walk, read and match is
//! [`pathlamp_search::tree`]; this handler checks the parameters on the
//! main thread, cancels the search already running, makes the session's
//! one `results` document of a project search current, and leaves the
//! walk to a worker whose progress is collected on the main thread, so
//! that `search.progressed` is published there, in order, before
//! `search.finished`.
//!
//! **The document grows with the search.** The hook the handler leaves
//! with `Jobs::on_progress` cannot reach the session's documents, which
//! are another state slot; it queues the progress it is given, and
//! [`grow`], which the session runs after it has collected jobs, lets
//! each queued batch into the entries held, rebuilds the `results`
//! document once and puts it in place with `Open::reload`, one revision
//! higher for what it collected: building a document per batch held
//! them all at once. So the blocks are in place before any client that
//! heard `search.progressed` can ask for them. No `doc.reloaded` is
//! published for that.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use pathlamp_command::{CommandSpec, Context, Error, Layer, RegisterError, Registry, Stability};
use pathlamp_fs::{FileTypes, LinePos, WalkOptions, target_of};
use pathlamp_model::DocumentKind;
use pathlamp_platform::paths;
use pathlamp_search::{MatchedLine, Matcher, tree};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::fs::canonical_root;
use super::fs::default_root;
use super::open::Open;
use super::search::{Entry, flat, results_document};
use super::search_history;
use super::text::{CaseParam, ModeParam, invalid_pattern, query};
use crate::config_files::ConfigLoad;
use crate::jobs::{Handle, Jobs, State, Worker, number};

/// The id of the `results` document of a project search: one per
/// session, replaced by the next search.
const DOCUMENT: &str = "results:search.tree";

/// The longest a found match waits before `search.progressed` reports
/// it, unless [`BATCH_MATCHES`] fill a batch sooner.
const BATCH_INTERVAL: Duration = Duration::from_millis(50);

/// The most matches one `search.progressed` reports.
const BATCH_MATCHES: usize = 200;

/// Which files are searched.
#[derive(Deserialize, JsonSchema, Clone, Copy, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum ScopeParam {
    /// The text files under `path`, by the ignore rules.
    #[default]
    Subtree,
    /// The text files under `path` of the file types `types`.
    Types,
    /// Every text file under `path`: what `subtree` is.
    Text,
    /// The files visited in this session.
    Visited,
}

#[derive(Deserialize, JsonSchema)]
struct TreeParams {
    /// What to look for; an empty pattern matches nothing.
    pattern: String,
    /// `plain` (the default) or `regex`.
    #[serde(default)]
    mode: ModeParam,
    /// `smart` (the default), `sensitive` or `insensitive`.
    #[serde(default)]
    case: CaseParam,
    /// Match only on word boundaries.
    #[serde(default)]
    word: bool,
    /// `subtree` (the default): the files under `path`; `types`: those
    /// of the file types `types`; `text`: every file that is not
    /// binary under `path`; `visited`: the files opened in this
    /// session, which takes neither `path` nor `ignore`.
    #[serde(default)]
    scope: ScopeParam,
    /// With `scope=types` (and only then), the names of the types, as
    /// the `ignore` crate defines them: `rust`, `markdown`, `py`, ...
    #[serde(default)]
    types: Option<Vec<String>>,
    /// Honour `.gitignore`, `.ignore` and leave hidden files out (the
    /// default, true); false searches them too. `.git` is never
    /// searched.
    #[serde(default)]
    ignore: Option<bool>,
    /// The directory to search. Omitted: the project root of the
    /// current document, else of the working directory.
    #[serde(default)]
    path: Option<String>,
}

/// A file with matching lines.
#[derive(Serialize, JsonSchema)]
struct File {
    /// The file's path relative to the project root.
    path: String,
    /// How many of its lines match.
    matches: usize,
}

/// What a finished `search.tree` job gives.
#[derive(Serialize, JsonSchema)]
struct Searched {
    /// The id of the `results` document.
    document: &'static str,
    /// The files with matching lines, in walk order.
    files: Vec<File>,
    /// How many lines match, in all the files.
    matches: usize,
    /// How many files were read.
    searched: usize,
    /// More lines match than `search.result_cap`: the search stopped at
    /// the first beyond it, and `matches` is the cap.
    capped: bool,
    /// How many files were over `search.max_file_size` and not
    /// searched.
    skipped_large: usize,
    /// The directory searched besides the project, because the current
    /// document lies in it and the ignore rules leave it out: its path
    /// relative to the project root. Absent when none was.
    #[serde(skip_serializing_if = "Option::is_none")]
    also: Option<String>,
}

/// A matching line, as `search.progressed` reports it.
#[derive(Serialize)]
struct Found {
    path: String,
    line: usize,
    /// The 1-based column of the line's first match; 1 when the match
    /// began on an earlier line.
    col: usize,
    text: String,
}

/// The `search.tree` job running, if any: the next search cancels it.
#[derive(Default)]
struct Running {
    /// The job of the search running.
    job: Option<u64>,
    /// The project the last search searched.
    root: Option<PathBuf>,
    hold: Option<Hold>,
}

/// A hook the worker calls after each report of matches; a test holds
/// it.
type Hold = Arc<dyn Fn() + Send + Sync>;

/// See [`crate::Session::hold_tree_search`].
pub(crate) fn hold(registry: &mut Registry, hook: impl Fn() + Send + Sync + 'static) {
    registry
        .state_mut::<Running>()
        .expect("the running search slot is inserted at registration")
        .hold = Some(Arc::new(hook));
}

/// The progress the hook of a job has been given and [`grow`] has not
/// yet taken.
type Queue = Arc<Mutex<Vec<Value>>>;

/// What the `results` document of the last search is built from.
struct Growth {
    queue: Queue,
    /// The search's job, until it has finished and the notice is
    /// settled.
    job: Option<u64>,
    /// The search's `search.result_cap`.
    cap: usize,
    /// The search's `search.max_file_size`.
    max_file_size: u64,
    /// What the paths of the batches are relative to.
    base: PathBuf,
    /// The lines of the document, without the notice.
    entries: Vec<Entry>,
    /// The file the last file line names.
    file: Option<String>,
    /// The search finished `capped`.
    capped: bool,
    /// How many files the search did not read for their size.
    skipped_large: usize,
    /// The ignored directory the search also searched.
    also: Option<String>,
}

impl Growth {
    fn new(base: PathBuf, cap: usize, max_file_size: u64) -> Self {
        Growth {
            queue: Queue::default(),
            job: None,
            cap,
            max_file_size,
            base,
            entries: Vec::new(),
            file: None,
            capped: false,
            skipped_large: 0,
            also: None,
        }
    }

    /// Takes the matches of one `search.progressed`'s `progress`: a line
    /// naming a file when the file is a new one, then a line per match.
    fn take(&mut self, progress: &Value) {
        let found = progress["batch"].as_array().map_or(&[][..], Vec::as_slice);
        for found in found {
            let (Some(path), Some(line), Some(col), Some(text)) = (
                found["path"].as_str(),
                found["line"].as_u64(),
                found["col"].as_u64(),
                found["text"].as_str(),
            ) else {
                continue;
            };
            let at = paths::join(&self.base, path);
            let at = at.to_string_lossy();
            if self.file.as_deref() != Some(path) {
                self.entries.push(Entry {
                    text: path.to_owned(),
                    target: Some(target_of(&at, None)),
                });
                self.file = Some(path.to_owned());
            }
            self.entries.push(Entry {
                text: format!("  {line}: {text}"),
                target: Some(target_of(
                    &at,
                    Some(LinePos {
                        line: line as usize,
                        col: col as usize,
                    }),
                )),
            });
        }
    }

    /// The document of what has been taken, with the notices last: when
    /// the cap was reached, and when files were over the size limit.
    fn document(&mut self) -> pathlamp_model::Document {
        let kept = self.entries.len();
        if self.capped {
            self.entries.push(Entry {
                text: format!("not listed: more than {} matches", self.cap),
                target: None,
            });
        }
        if self.skipped_large > 0 {
            self.entries.push(Entry {
                text: skipped_notice(self.skipped_large, self.max_file_size),
                target: None,
            });
        }
        if let Some(also) = &self.also {
            self.entries.push(Entry {
                text: format!("also searched: {also} (ignored, the document is in it)"),
                target: None,
            });
        }
        let document = results_document(DOCUMENT.to_owned(), &self.entries);
        self.entries.truncate(kept);
        document
    }
}

/// The notice line for `count` files over `limit` bytes: `3 files over
/// 8 MiB not searched`; a limit that is no whole number of MiB is given
/// in bytes.
fn skipped_notice(count: usize, limit: u64) -> String {
    const MIB: u64 = 1 << 20;
    let files = if count == 1 { "file" } else { "files" };
    let limit = if limit.is_multiple_of(MIB) {
        format!("{} MiB", limit / MIB)
    } else {
        format!("{limit} bytes")
    };
    format!("{count} {files} over {limit} not searched")
}

/// The growth of the document of the last search, if there has been one.
#[derive(Default)]
struct Growing(Option<Growth>);

/// Lets what the hook of the search has queued into the document, which
/// is rebuilt once and put in place one revision higher, however many
/// batches were queued; once the search has finished `capped`, the
/// notice ends it. Nothing when the document is no longer open.
pub(crate) fn grow(registry: &mut Registry) {
    let finished = registry
        .state::<Growing>()
        .and_then(|growing| growing.0.as_ref()?.job)
        .and_then(|job| {
            let table = registry.state::<Jobs>()?.table();
            (table.state(job)? != State::Running).then(|| table.status(job))?
        });
    let Some(growth) = registry
        .state_mut::<Growing>()
        .and_then(|growing| growing.0.as_mut())
    else {
        return;
    };
    let queued = std::mem::take(&mut *growth.queue.lock().unwrap_or_else(|e| e.into_inner()));
    for progress in &queued {
        growth.take(progress);
    }
    let mut changed = !queued.is_empty();
    if let Some(status) = finished {
        growth.job = None;
        if let Some(result) = &status.result {
            let skipped = result["skipped_large"]
                .as_u64()
                .map_or(0, |n| usize::try_from(n).unwrap_or(usize::MAX));
            let also = result["also"].as_str().map(str::to_owned);
            if result["capped"] == true || skipped > 0 || also.is_some() {
                growth.capped = result["capped"] == true;
                growth.skipped_large = skipped;
                growth.also = also;
                changed = true;
            }
        }
    }
    let document = changed.then(|| growth.document());
    if let (Some(document), Some(open)) = (document, registry.state_mut::<Open>()) {
        open.reload(document, &[], &[]);
    }
}

/// The directory `path` names, canonical, or the default root; a path
/// that does not exist is 1001, one that is no directory 1003.
pub(super) fn search_root(
    open: &Open,
    path: Option<&str>,
    last: Option<&Path>,
) -> Result<PathBuf, Error> {
    let Some(path) = path else {
        return Ok(root_without_path(open, last));
    };
    let root = paths::canonicalize(path).map_err(|e| {
        let message = format!("cannot search `{path}`: {e}");
        if e.kind() == std::io::ErrorKind::NotFound {
            Error::not_found("search.root_not_found", message)
        } else {
            Error::not_permitted("search.unreadable", message)
        }
        .with_data("path", path.into())
    })?;
    if !root.is_dir() {
        return Err(Error::not_permitted(
            "search.not_a_directory",
            format!("cannot search `{path}`: it is not a directory"),
        )
        .with_data("path", path.into()));
    }
    Ok(root)
}

/// The directory searched when no `path` is given. From the results
/// document of the last search, the project that search searched, as
/// the working directory's project is not what its list is about;
/// anywhere else the project root of the current document, else of the
/// working directory.
fn root_without_path(open: &Open, last: Option<&Path>) -> PathBuf {
    let in_results = open.current().is_some_and(|d| d.path == DOCUMENT);
    match last {
        Some(last) if in_results => last.to_path_buf(),
        _ => default_root(open),
    }
}

/// The project whose history is current: that of the current document,
/// else of the working directory; while the `results` of a search are
/// current, the project that search searched.
pub(super) fn current_project(context: &mut Context<'_, Open>) -> PathBuf {
    let last = running(context).root.clone();
    root_without_path(context.state_mut(), last.as_deref())
}

/// The files visited in this session that still exist, the current
/// document first and then the most recently visited first. A
/// `results` or `help` document and a directory are not files visited. One
/// that leads away by now is as one that is gone.
fn visited(open: &Open) -> Vec<PathBuf> {
    let derived = |path: &str| {
        open.get(path).is_some_and(|d| {
            matches!(
                d.kind,
                DocumentKind::Results
                    | DocumentKind::Help
                    | DocumentKind::Directory
                    | DocumentKind::Blame
                    | DocumentKind::Diff
            )
        })
    };
    let current = open.current().map(|d| d.path.as_str());
    let history = open
        .history()
        .entries()
        .iter()
        .rev()
        .map(|l| l.path.as_str());
    let documents = open.documents().iter().map(|d| d.path.as_str());
    let mut seen = std::collections::HashSet::new();
    current
        .into_iter()
        .chain(history)
        .chain(documents)
        .filter(|path| !derived(path) && seen.insert(*path))
        .map(PathBuf::from)
        .filter(|path| open.sight().leads_by_now(path).away().is_none() && path.is_file())
        .collect()
}

/// What the paths of the results are relative to: the project root of
/// `root`, or `root` itself when it lies outside that.
pub(super) fn base_of(root: &Path) -> PathBuf {
    let base = canonical_root(root);
    if paths::below(root, &base).is_some() {
        base
    } else {
        root.to_path_buf()
    }
}

/// `path` relative to `base`, with `/` between its components.
pub(super) fn relative(base: &Path, path: &Path) -> String {
    let path = paths::below(path, base).unwrap_or(path);
    path.components()
        .map(|component| component.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

/// What the worker has found so far, and the matches not yet reported:
/// they go to `report` as `search.progressed`'s `progress`, by the
/// time `clock` gives.
struct Progress<R, C> {
    report: R,
    clock: C,
    files: Vec<File>,
    matches: usize,
    batch: Vec<Found>,
    reported: Instant,
}

impl<R: FnMut(Value), C: FnMut() -> Instant> Progress<R, C> {
    fn new(report: R, mut clock: C) -> Self {
        let reported = clock();
        Progress {
            report,
            clock,
            files: Vec::new(),
            matches: 0,
            batch: Vec::new(),
            reported,
        }
    }

    /// Takes the matching `lines` of the file at `path`: a batch is
    /// reported as soon as it holds [`BATCH_MATCHES`], and what is left
    /// once the interval has passed.
    fn file(&mut self, path: String, lines: &[MatchedLine]) {
        self.files.push(File {
            path: path.clone(),
            matches: 0,
        });
        for line in lines {
            let col = line
                .ranges
                .iter()
                .find(|range| range.start.line == line.line)
                .map_or(1, |range| range.start.col);
            self.batch.push(Found {
                path: path.clone(),
                line: line.line,
                col,
                text: flat(&line.text),
            });
            self.matches += 1;
            if let Some(file) = self.files.last_mut() {
                file.matches += 1;
            }
            if self.batch.len() >= BATCH_MATCHES {
                self.report();
            }
        }
        self.tick();
    }

    /// Reports the matches pending once [`BATCH_INTERVAL`] has passed
    /// since the last report: called at every entry of the walk, so a
    /// match waits no longer while files without one are read.
    fn tick(&mut self) {
        if !self.batch.is_empty() && (self.clock)() - self.reported >= BATCH_INTERVAL {
            self.report();
        }
    }

    /// Reports the matches not yet reported, if there are any.
    fn report(&mut self) {
        if self.batch.is_empty() {
            return;
        }
        let batch = std::mem::take(&mut self.batch);
        (self.report)(json!({
            "files": self.files.len(),
            "matches": self.matches,
            "batch": batch,
        }));
        self.reported = (self.clock)();
    }
}

/// Which files a search reads.
enum Files {
    /// The text files under `root`, those of `types` when given.
    Walk {
        root: PathBuf,
        options: WalkOptions,
        types: Option<FileTypes>,
        /// The document that is read, in the project: when it is in a
        /// directory that the ignore rules leave out, that is searched
        /// too, with the rules off.
        reading: Option<PathBuf>,
    },
    /// These files, as they are.
    List(Vec<PathBuf>),
}

/// Searches `files` with `matcher` on the worker, up to `cap` matching
/// lines.
fn walk(
    worker: &Worker,
    files: &Files,
    base: &Path,
    matcher: &Matcher,
    limits: tree::Limits,
    hold: Option<&Hold>,
) -> Searched {
    let progress = RefCell::new(Progress::new(
        |progress| {
            worker.progress(progress);
            if let Some(hold) = hold {
                hold();
            }
        },
        Instant::now,
    ));
    let keep_going = || {
        progress.borrow_mut().tick();
        !worker.is_cancelled()
    };
    let mut also = None;
    let searched = match files {
        Files::Walk {
            root,
            options,
            types,
            reading,
        } => {
            also = reading
                .as_deref()
                .and_then(|file| pathlamp_fs::ignored_ancestor(root, file));
            let mut searched = tree::search(
                root,
                *options,
                types.as_ref(),
                matcher,
                limits,
                keep_going,
                |path, lines| progress.borrow_mut().file(relative(base, path), &lines),
            );
            if let Some(also) = also.as_ref().filter(|_| !searched.capped) {
                let left = tree::Limits::new(
                    limits.cap.saturating_sub(progress.borrow().matches),
                    limits.max_file_size,
                );
                let more = tree::search(
                    also,
                    WalkOptions {
                        ignore: false,
                        hidden: true,
                    },
                    types.as_ref(),
                    matcher,
                    left,
                    keep_going,
                    |path, lines| progress.borrow_mut().file(relative(base, path), &lines),
                );
                searched.files += more.files;
                searched.capped = more.capped;
                searched.skipped_large += more.skipped_large;
            }
            searched
        }
        Files::List(paths) => {
            tree::search_list(paths, matcher, limits, keep_going, |path, lines| {
                progress.borrow_mut().file(relative(base, path), &lines);
            })
        }
    };
    let mut progress = progress.into_inner();
    progress.report();
    Searched {
        document: DOCUMENT,
        files: progress.files,
        matches: progress.matches,
        searched: searched.files,
        capped: searched.capped,
        skipped_large: searched.skipped_large,
        also: also.map(|also| relative(base, &also)),
    }
}

fn invalid(message: &str) -> Error {
    Error::invalid_params("rpc.invalid_params", message)
}

/// The files `p` selects, checked before anything starts; and the
/// project a search of them searches, if it has one.
fn files_of(
    open: &Open,
    p: &TreeParams,
    last: Option<&Path>,
) -> Result<(Files, PathBuf, Option<PathBuf>), Error> {
    if p.scope != ScopeParam::Types && p.types.is_some() {
        return Err(invalid("`types` goes with `scope=types` only"));
    }
    if p.scope == ScopeParam::Visited {
        if p.path.is_some() || p.ignore.is_some() {
            return Err(invalid(
                "`scope=visited` searches the files visited: it takes neither `path` nor `ignore`",
            ));
        }
        return Ok((
            Files::List(visited(open)),
            root_without_path(open, last),
            None,
        ));
    }
    let types = match (p.scope, &p.types) {
        (ScopeParam::Types, Some(names)) if !names.is_empty() => {
            let types = FileTypes::new(names).map_err(|unknown| {
                Error::invalid_params(
                    "search.unknown_type",
                    format!("unknown file type: {}", unknown.join(", ")),
                )
                .with_data("types", json!(unknown))
            })?;
            Some(types)
        }
        (ScopeParam::Types, _) => {
            return Err(invalid("`scope=types` needs `types`, at least one name"));
        }
        _ => None,
    };
    let root = search_root(open, p.path.as_deref(), last)?;
    let options = if p.ignore.unwrap_or(true) {
        WalkOptions::default()
    } else {
        WalkOptions {
            ignore: false,
            hidden: true,
        }
    };
    let project = base_of(&root);
    let reading = (p.path.is_none() && p.ignore.is_none() && p.scope != ScopeParam::Visited)
        .then(|| reading_place(open, &root, &project))
        .flatten();
    Ok((
        Files::Walk {
            root,
            options,
            types,
            reading,
        },
        project.clone(),
        Some(project),
    ))
}

/// The file of the current document, when it is in the project searched:
/// a search with the defaults also searches the ignored directory that it
/// lies in. Which one that is, if any, is for the job to find out, as
/// that reads ignore files.
fn reading_place(open: &Open, root: &Path, project: &Path) -> Option<PathBuf> {
    let document = open.current()?;
    let file = paths::canonicalize(&document.path).ok()?;
    (paths::below(&file, root).is_some() && paths::below(&file, project).is_some()).then_some(file)
}

/// Starts `search.tree`: checks `p`, cancels the search running, makes
/// the empty results document current as a jump, and spawns the walk.
fn start(context: &mut Context<'_, Open>, p: TreeParams) -> Result<Handle, Error> {
    let matcher =
        Matcher::new(&query(p.pattern.clone(), p.mode, p.case, p.word)).map_err(invalid_pattern)?;
    let last = running(context).root.clone();
    let (files, base, project) = files_of(context.state_mut(), &p, last.as_deref())?;
    search_history::record(
        context,
        project.as_deref().unwrap_or(&base),
        &search_history::Query {
            pattern: &p.pattern,
            mode: match p.mode {
                ModeParam::Plain => "plain",
                ModeParam::Regex => "regex",
            },
            case: match p.case {
                CaseParam::Smart => "smart",
                CaseParam::Sensitive => "sensitive",
                CaseParam::Insensitive => "insensitive",
            },
            word: p.word,
            scope: match p.scope {
                ScopeParam::Subtree => "subtree",
                ScopeParam::Types => "types",
                ScopeParam::Text => "text",
                ScopeParam::Visited => "visited",
            },
            path: match &files {
                Files::Walk { root, .. } if p.path.is_some() => Some(root.as_path()),
                _ => None,
            },
            types: p.types.as_deref().filter(|_| p.scope == ScopeParam::Types),
            ignore: p.ignore.unwrap_or(true),
        },
    );
    let before = running(context).job.take();
    if let Some(before) = before {
        jobs(context).cancel(before);
    }
    context
        .state_mut()
        .jump_derived_for(results_document(DOCUMENT.to_owned(), &[]), &base);
    let fallback_project = base.clone();
    let cap = context
        .other_state::<ConfigLoad>()
        .map_or(pathlamp_config::DEFAULT_RESULT_CAP as usize, |config| {
            config.result_cap()
        });
    let max_file_size = context
        .other_state::<ConfigLoad>()
        .map_or(pathlamp_config::DEFAULT_MAX_FILE_SIZE, |config| {
            config.max_file_size()
        });
    let growth = Growth::new(base.clone(), cap, max_file_size);
    let limits = tree::Limits::new(cap, max_file_size);
    let queue = Arc::clone(&growth.queue);
    let hold = running(context).hold.clone();
    let handle = jobs(context).spawn_collecting(
        "search.tree",
        Box::new(move |worker: &Worker| {
            let searched = walk(worker, &files, &base, &matcher, limits, hold.as_ref());
            Ok(serde_json::to_value(searched).expect("a result serialises"))
        }),
    );
    let started = number(&handle.job);
    if let Some(started) = started {
        let hook = Box::new(move |progress: &Value| {
            queue
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(progress.clone());
        });
        jobs(context).on_progress(started, hook);
    }
    context
        .other_state::<Growing>()
        .expect("the growing slot is inserted at registration")
        .0 = Some(Growth {
        job: started,
        ..growth
    });
    let running = running(context);
    running.job = started;
    if project.is_some() {
        running.root = project;
    } else if running.root.is_none() {
        // A search of the files visited names the project too when no
        // search has: the history it was recorded in is found by it.
        running.root = Some(fallback_project);
    }
    Ok(handle)
}

fn running<'a>(context: &'a mut Context<'_, Open>) -> &'a mut Running {
    context
        .other_state::<Running>()
        .expect("the running search slot is inserted at registration")
}

fn jobs<'a>(context: &'a mut Context<'_, Open>) -> &'a mut Jobs {
    context
        .other_state::<Jobs>()
        .expect("the jobs slot is inserted at registration")
}

pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.insert_state(Running::default())?;
    registry.insert_state(Growing::default())?;
    registry.register_with_context(
        CommandSpec::new(
            "search.tree",
            Layer::Session,
            Stability::Unstable,
            "Searches the text files under the directory `path` for \
             `pattern`, with `mode`, `case` and `word` as `text.search` \
             takes them (an empty line is found as there), as a job: it \
             returns the job's handle at once. \
             Without `path` the project root of the current document is \
             searched, else that of the working directory; from the \
             results document of the last search, the project that \
             search searched. `scope` chooses the files: `subtree`, the \
             default, is every file under `path` that is not binary; \
             `types` those of the file types named in `types` (`rust`, \
             `markdown`, ... as the `ignore` crate defines them); `text` \
             every file under `path` that is not binary; `visited` the \
             files opened in this session, the current one first and then \
             the latest first, which takes neither `path` nor `ignore`. \
             The ignore rules (`.gitignore`, `.ignore`, hidden files left \
             out) hold unless `ignore` is false; `.git` is never entered. \
             `types` without `scope=types`, `scope=types` without a name \
             in `types`, and `path` or `ignore` with `scope=visited` are \
             -32602; an unknown type is -32602 `search.unknown_type`, \
             naming the unknown ones in `data.types`. A search already running is \
             cancelled. The `results` document `results:search.tree` \
             becomes the current document at once, a jump, so `nav.back` \
             returns to where the search started. It lists the matches \
             as they are found, grouped by file: a line with the file's \
             path, a link to the file, then a line `  <line>: <text>` per \
             match, a link to its line and column, so that the document \
             grows in place, one revision higher each time batches are \
             collected, with no \
             `doc.reloaded`. The search stops at the first matching line \
             beyond `search.result_cap` (default 5 000), and a last line \
             without a link says `not listed: more than <cap> matches`. \
             As lines match, \
             `search.progressed` reports them, at most every 50 ms or 200 \
             matching lines: `files` and `matches` so far, and the `batch` \
             of lines since the last report, each its `path`, `line`, the \
             `col` of its first match and its `text`. The result is the \
             `document`'s id, the `files` with matching lines in walk \
             order, each its `path` and how many lines `matches`, the \
             number of matching lines `matches`, how many files were \
             `searched`, and whether the search was `capped`, when \
             `matches` is the cap, and how many files were over \
             `search.max_file_size` (default 8 MiB, `0` for no limit) and \
             not searched, `skipped_large`, which a last line of the \
             results document names (`3 files over 8 MiB not searched`). \
             With the default `path` and `ignore`, when the current \
             document lies in a directory the ignore rules leave out, \
             the outermost such directory below the project root is \
             searched too, with the ignore rules off inside it only; the \
             result names it as `also` and a line of the results document \
             says so. \
             Each file is matched line by line; a pattern that can match a \
             newline reads the file whole. Paths are relative to the project root of `path`. \
             No match is a result with no files, not an error. A pattern \
             that does not compile is -32602 `search.invalid_pattern` and \
             starts nothing; a `path` that does not exist is 1001 \
             `search.root_not_found`, one that is no directory 1003 \
             `search.not_a_directory`.",
        ),
        start,
    )
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    use pathlamp_text::{Pos, Range};

    use super::*;

    /// `count` matching lines, each with its match at column 1.
    fn lines(count: usize) -> Vec<MatchedLine> {
        (1..=count)
            .map(|line| {
                let pos = Pos {
                    offset: 0,
                    line,
                    col: 1,
                };
                MatchedLine {
                    line,
                    text: format!("line {line}"),
                    ranges: vec![Range {
                        start: pos,
                        end: pos,
                    }],
                }
            })
            .collect()
    }

    /// A `Progress` on a clock the test sets, and what it reported.
    #[allow(clippy::type_complexity)]
    fn progress() -> (
        Progress<impl FnMut(Value), impl FnMut() -> Instant>,
        Rc<RefCell<Vec<Value>>>,
        Rc<Cell<Instant>>,
    ) {
        let reported: Rc<RefCell<Vec<Value>>> = Rc::default();
        let now = Rc::new(Cell::new(Instant::now()));
        let (into, clock) = (Rc::clone(&reported), Rc::clone(&now));
        let progress = Progress::new(
            move |progress| into.borrow_mut().push(progress),
            move || clock.get(),
        );
        (progress, reported, now)
    }

    fn sizes(reported: &RefCell<Vec<Value>>) -> Vec<usize> {
        reported
            .borrow()
            .iter()
            .map(|progress| progress["batch"].as_array().unwrap().len())
            .collect()
    }

    #[test]
    fn a_file_with_more_matches_than_a_batch_holds_is_reported_in_full_batches() {
        let (mut progress, reported, _) = progress();
        progress.file("big.rs".into(), &lines(2 * BATCH_MATCHES + 50));
        assert_eq!(sizes(&reported), [BATCH_MATCHES, BATCH_MATCHES]);
        assert_eq!(reported.borrow()[0]["files"], 1);
        assert_eq!(reported.borrow()[0]["matches"], BATCH_MATCHES);
        assert_eq!(reported.borrow()[1]["matches"], 2 * BATCH_MATCHES);
        progress.report();
        assert_eq!(sizes(&reported), [BATCH_MATCHES, BATCH_MATCHES, 50]);
        assert_eq!(reported.borrow()[2]["matches"], 2 * BATCH_MATCHES + 50);
    }

    #[test]
    fn a_pending_match_is_reported_once_the_interval_has_passed_while_the_walk_goes_on() {
        let (mut progress, reported, now) = progress();
        progress.file("a.rs".into(), &lines(1));
        assert_eq!(sizes(&reported), [] as [usize; 0]);
        now.set(now.get() + BATCH_INTERVAL / 2);
        progress.tick();
        assert_eq!(sizes(&reported), [] as [usize; 0]);
        now.set(now.get() + BATCH_INTERVAL);
        progress.tick();
        assert_eq!(sizes(&reported), [1]);
    }

    #[test]
    fn nothing_pending_is_never_reported() {
        let (mut progress, reported, now) = progress();
        now.set(now.get() + 10 * BATCH_INTERVAL);
        progress.tick();
        progress.report();
        assert!(reported.borrow().is_empty());
    }
}
