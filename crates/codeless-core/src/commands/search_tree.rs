//! `search.tree`: searching a directory tree as a job
//! (`docs/command-api.md`, Jobs). The walk, read and match is
//! [`codeless_search::tree`]; this handler checks the parameters on the
//! main thread, cancels the search already running, makes the session's
//! one `results` document of a project search current, and leaves the
//! walk to a worker whose progress is collected on the main thread, so
//! that `search.progressed` is published there, in order, before
//! `search.finished`.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use codeless_command::{CommandSpec, Context, Error, Layer, RegisterError, Registry, Stability};
use codeless_fs::WalkOptions;
use codeless_search::{MatchedLine, Matcher, tree};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::fs::project_root;
use super::open::Open;
use super::search::{flat, results_document};
use super::sym::default_root;
use super::text::{CaseParam, ModeParam, invalid_pattern, query};
use crate::jobs::{Handle, Jobs, Worker, number};

/// The id of the `results` document of a project search: one per
/// session, replaced by the next search.
const DOCUMENT: &str = "results:search.tree";

/// The longest a found match waits before `search.progressed` reports
/// it, unless [`BATCH_MATCHES`] fill a batch sooner.
const BATCH_INTERVAL: Duration = Duration::from_millis(50);

/// The most matches one `search.progressed` reports.
const BATCH_MATCHES: usize = 200;

/// Which files are searched.
#[derive(Deserialize, JsonSchema, Clone, Copy, Default)]
#[serde(rename_all = "snake_case")]
enum ScopeParam {
    /// The text files under `path`, by the ignore rules.
    #[default]
    Subtree,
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
    /// `subtree` (the default): the files under `path`.
    #[serde(default)]
    scope: ScopeParam,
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
struct Running(Option<u64>);

/// The directory `path` names, canonical, or the default root; a path
/// that does not exist is 1001, one that is no directory 1003.
fn search_root(open: &Open, path: Option<&str>) -> Result<PathBuf, Error> {
    let Some(path) = path else {
        return Ok(default_root(open));
    };
    let root = std::fs::canonicalize(path).map_err(|e| {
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

/// What the paths of the results are relative to: the project root of
/// `root`, or `root` itself when it lies outside that.
fn base_of(root: &Path) -> PathBuf {
    let base = project_root(root);
    let base = std::fs::canonicalize(&base).unwrap_or(base);
    if root.starts_with(&base) {
        base
    } else {
        root.to_path_buf()
    }
}

/// `path` relative to `base`, with `/` between its components.
fn relative(base: &Path, path: &Path) -> String {
    let path = path.strip_prefix(base).unwrap_or(path);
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

/// Searches `root` with `matcher` on the worker.
fn walk(worker: &Worker, root: &Path, matcher: &Matcher) -> Searched {
    let base = base_of(root);
    let progress = RefCell::new(Progress::new(
        |progress| worker.progress(progress),
        Instant::now,
    ));
    let searched = tree::search(
        root,
        WalkOptions::default(),
        matcher,
        || {
            progress.borrow_mut().tick();
            !worker.is_cancelled()
        },
        |path, lines| progress.borrow_mut().file(relative(&base, path), &lines),
    );
    let mut progress = progress.into_inner();
    progress.report();
    Searched {
        document: DOCUMENT,
        files: progress.files,
        matches: progress.matches,
        searched: searched.files,
    }
}

/// Starts `search.tree`: checks `p`, cancels the search running, makes
/// the empty results document current as a jump, and spawns the walk.
fn start(context: &mut Context<'_, Open>, p: TreeParams) -> Result<Handle, Error> {
    let matcher =
        Matcher::new(&query(p.pattern, p.mode, p.case, p.word)).map_err(invalid_pattern)?;
    let ScopeParam::Subtree = p.scope;
    let root = search_root(context.state_mut(), p.path.as_deref())?;
    let before = running(context).0.take();
    if let Some(before) = before {
        jobs(context).cancel(before);
    }
    context
        .state_mut()
        .jump_derived(results_document(DOCUMENT.to_owned(), &[]));
    let handle = jobs(context).spawn_collecting(
        "search.tree",
        Box::new(move |worker: &Worker| {
            Ok(serde_json::to_value(walk(worker, &root, &matcher)).expect("a result serialises"))
        }),
    );
    running(context).0 = number(&handle.job);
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
    registry.register_with_context(
        CommandSpec::new(
            "search.tree",
            Layer::Session,
            Stability::Unstable,
            "Searches the text files under the directory `path` for \
             `pattern`, with `mode`, `case` and `word` as `text.search` \
             takes them, as a job: it returns the job's handle at once. \
             Without `path` the project root of the current document is \
             searched, else that of the working directory. `scope=subtree`, \
             the default, is every file under `path` that is not binary, by \
             the ignore rules (`.gitignore`, `.ignore`, hidden files left \
             out, `.git` never entered). A search already running is \
             cancelled. The `results` document `results:search.tree` \
             becomes the current document at once, a jump, so `nav.back` \
             returns to where the search started. As lines match, \
             `search.progressed` reports them, at most every 50 ms or 200 \
             matching lines: `files` and `matches` so far, and the `batch` \
             of lines since the last report, each its `path`, `line`, the \
             `col` of its first match and its `text`. The result is the \
             `document`'s id, the `files` with matching lines in walk \
             order, each its `path` and how many lines `matches`, the \
             number of matching lines `matches`, and how many files were \
             `searched`. Paths are relative to the project root of `path`. \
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

    use codeless_text::{Pos, Range};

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
