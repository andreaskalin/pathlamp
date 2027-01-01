//! The `git.marks` job: the change marks of an open file against
//! `HEAD`, for the gutter of its normal view. It is no command; its
//! name makes it publish `git.finished`, with its result:
//!
//! ```json
//! {"path":"/w/f.txt","revision":2,
//!  "marks":[{"start":2,"end":2,"kind":"changed"}]}
//! ```
//!
//! `marks` are runs of lines of one kind (`added`, `changed`,
//! `removed`), lines from 1, `end` included, in line order
//! (`pathlamp_git::marks`).
//!
//! **Who starts it.** [`sync`], a step of every turn: for each open
//! file document (source, text, markdown or table) whose revision has no job
//! yet, but only when the option `git.marks` is on and the file's work
//! tree is one the reader asked git about in this session
//! ([`AskedRoots`], P90). It compares and starts jobs, nothing more:
//! git runs on the job's worker. A path's work tree is found once, the
//! first time the path is under an asked root, and kept. A job of an
//! older revision of the same path that still runs is cancelled, and
//! so is the job of a document no longer open.
//!
//! **A file that leads away by now** has no job, and its work tree is not
//! looked for: that would be to look behind the link. It is asked about once
//! for a revision, and again when a git command of the reader's has succeeded
//! there ([`wake`]), not at every turn.
//!
//! **The worker** runs the step `git.diff` runs (the status call, then
//! the diff; see [`file_change`]) and turns the hunks into marks. A file
//! that is all new is all `added`. A failure ends the job with its
//! error.
//!
//! **A work tree in which git got no further rests** (`git.timeout`): no
//! job is started for a file in it until a git command of the reader's has
//! succeeded there ([`wake`]). A job that was started before that command
//! and ends after it has the work tree rest again; the next one wakes it.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use pathlamp_command::{Error, RegisterError, Registry};
use pathlamp_fs::project_root_in;
use pathlamp_git::diff::parse;
use pathlamp_git::marks::{MarkKind, Run, marks, runs};
use pathlamp_model::DocumentKind;
use pathlamp_platform::sight::Sight;
use serde_json::{Value, json};

use super::doc::refuse_away;
use super::git::{self, AskedRoots, GitLimits, Runner};
use super::git_diff::{FileChange, file_change};
use super::open::Open;
use crate::config_files::ConfigLoad;
use crate::jobs::{Jobs, number};

/// The job's name, as `job.list` reports it.
const COMMAND: &str = "git.marks";

/// What the session asked for: by path, the revision a job was started
/// for and its number, or for which none was as the file led away; and the
/// work tree of each path looked at.
#[derive(Default)]
pub(super) struct Asked {
    jobs: HashMap<String, (u64, u64)>,
    away: HashMap<String, u64>,
    roots: HashMap<String, PathBuf>,
    given_up: GivenUp,
    hold: Option<Hold>,
}

/// The paths whose jobs git got no further in, with their work trees, which
/// rest: written by the workers. A path stays when its document is closed.
#[derive(Clone, Default)]
struct GivenUp(Arc<Mutex<HashMap<String, PathBuf>>>);

impl GivenUp {
    fn lock(&self) -> MutexGuard<'_, HashMap<String, PathBuf>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn rests(&self, root: &Path) -> bool {
        self.lock()
            .values()
            .any(|given| git::same_root(given, root))
    }
}

type Hold = Arc<dyn Fn() + Send + Sync>;

/// See [`crate::Session::hold_git_marks`].
pub(crate) fn hold(registry: &mut Registry, hook: impl Fn() + Send + Sync + 'static) {
    registry
        .state_mut::<Asked>()
        .expect("the change marks slot is inserted at registration")
        .hold = Some(Arc::new(hook));
}

pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.insert_state(Asked::default())
}

/// A git command of the reader's has succeeded in the work tree `root`: it
/// rests no longer, and the next [`sync`] asks for the marks that were
/// given up, and for those of the files that led away.
pub(super) fn wake(registry: &mut Registry, root: &Path) {
    let Some(asked) = registry.state_mut::<Asked>() else {
        return;
    };
    asked.away.retain(|path, _| !git::is_in(root, path));
    let jobs = &mut asked.jobs;
    asked.given_up.lock().retain(|path, given| {
        let rests_on = !git::same_root(given, root);
        if !rests_on {
            jobs.remove(path);
        }
        rests_on
    });
}

/// One open document that may want marks.
struct Wanted {
    path: String,
    revision: u64,
    lines: usize,
}

/// Starts a `git.marks` job for each open file document whose revision
/// has none, in a work tree the reader asked git about, while the
/// option `git.marks` is on and the work tree does not rest; cancels the
/// jobs of older revisions and of documents no longer open. A step of
/// every turn.
pub(crate) fn sync(registry: &mut Registry) {
    let on = registry
        .state::<ConfigLoad>()
        .is_none_or(ConfigLoad::git_marks);
    let asked_any = registry
        .state::<AskedRoots>()
        .is_some_and(|roots| !roots.is_empty());
    let Some(open) = registry.state::<Open>() else {
        return;
    };
    let wanted: Vec<Wanted> = open
        .documents()
        .iter()
        .filter(|d| marked_kind(d.kind) && open.has_file(d))
        .map(|d| Wanted {
            path: d.path.clone(),
            revision: d.revision,
            lines: if d.text.text().is_empty() {
                0
            } else {
                d.text.line_count()
            },
        })
        .collect();
    let stale = forget_closed(registry, &wanted);
    if !on || !asked_any {
        cancel(registry, stale);
        return;
    }
    let mut start = Vec::new();
    let mut cancelled = stale;
    if let (Some(asked), Some(roots)) = (registry.state::<Asked>(), registry.state::<AskedRoots>())
    {
        for want in wanted {
            let held = asked.jobs.get(&want.path).copied();
            if held.is_some_and(|(revision, _)| revision == want.revision)
                || asked.away.get(&want.path) == Some(&want.revision)
            {
                continue;
            }
            if !roots.covers(Path::new(&want.path)) {
                continue;
            }
            cancelled.extend(held.map(|(_, job)| job));
            start.push(want);
        }
    }
    cancel(registry, cancelled);
    let Some((given_up, hold)) = registry
        .state::<Asked>()
        .map(|asked| (asked.given_up.clone(), asked.hold.clone()))
    else {
        return;
    };
    let limits = registry.state::<GitLimits>().copied().unwrap_or_default();
    let sight = registry.state::<Open>().map(|open| open.sight().clone());
    let sight = sight.unwrap_or_default();
    let is_asked = |registry: &Registry, root: &Path| {
        let roots = registry.state::<AskedRoots>();
        roots.is_some_and(|roots| roots.contains(root)) && !given_up.rests(root)
    };
    for want in start {
        let known = known_root(registry, &want.path);
        if known.as_ref().is_some_and(|root| !is_asked(registry, root)) {
            continue;
        }
        if refuse_away(&sight, &want.path).is_err() {
            if let Some(asked) = registry.state_mut::<Asked>() {
                asked.away.insert(want.path, want.revision);
            }
            continue;
        }
        let root = known.unwrap_or_else(|| find_root(registry, &sight, &want.path));
        if !is_asked(registry, &root) {
            continue;
        }
        let Some(jobs) = registry.state_mut::<Jobs>() else {
            return;
        };
        let (path, revision) = (want.path.clone(), want.revision);
        let handle = spawn(
            jobs,
            want,
            root,
            limits,
            given_up.clone(),
            sight.clone(),
            hold.clone(),
        );
        if let (Some(job), Some(asked)) = (number(&handle.job), registry.state_mut::<Asked>()) {
            asked.jobs.insert(path, (revision, job));
        }
    }
}

/// The kinds of document a file's marks are drawn on.
pub(crate) fn marked_kind(kind: DocumentKind) -> bool {
    matches!(
        kind,
        DocumentKind::Source | DocumentKind::Text | DocumentKind::Markdown | DocumentKind::Table
    )
}

/// Forgets the paths no longer open; the jobs to cancel of them.
fn forget_closed(registry: &mut Registry, wanted: &[Wanted]) -> Vec<u64> {
    let Some(asked) = registry.state_mut::<Asked>() else {
        return Vec::new();
    };
    let is_open = |path: &String| wanted.iter().any(|w| &w.path == path);
    let mut stale = Vec::new();
    asked.jobs.retain(|path, (_, job)| {
        let keep = is_open(path);
        if !keep {
            stale.push(*job);
        }
        keep
    });
    asked.away.retain(|path, _| is_open(path));
    asked.roots.retain(|path, _| is_open(path));
    stale
}

/// Cancels the jobs `numbers` that still run.
fn cancel(registry: &mut Registry, numbers: Vec<u64>) {
    if let Some(jobs) = registry.state_mut::<Jobs>() {
        for job in numbers {
            jobs.cancel(job);
        }
    }
}

/// The work tree that was found of the file `path`.
fn known_root(registry: &Registry, path: &str) -> Option<PathBuf> {
    registry.state::<Asked>()?.roots.get(path).cloned()
}

/// Finds the work tree of the file `path`, which leads nowhere else in
/// `sight`, and keeps it.
fn find_root(registry: &mut Registry, sight: &Sight, path: &str) -> PathBuf {
    let dir = directory(path);
    let root = project_root_in(sight, &dir, &dir);
    if let Some(asked) = registry.state_mut::<Asked>() {
        asked.roots.insert(path.to_owned(), root.clone());
    }
    root
}

fn directory(path: &str) -> PathBuf {
    Path::new(path)
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_default()
}

/// Starts the job for `want`, a file in the work tree `root`.
fn spawn(
    jobs: &mut Jobs,
    want: Wanted,
    root: PathBuf,
    limits: GitLimits,
    given_up: GivenUp,
    sight: Sight,
    hold: Option<Hold>,
) -> crate::jobs::Handle {
    let dir = directory(&want.path);
    git::spawn_calls(jobs, COMMAND, dir, limits, sight, move |git| {
        let result = work(git, &want);
        if result
            .as_ref()
            .is_err_and(|error| error.kind() == git::TIMEOUT)
        {
            given_up.lock().insert(want.path, root);
        }
        if let Some(hold) = hold {
            hold();
        }
        result
    })
}

/// The job's result for `want`.
fn work(git: &Runner<'_>, want: &Wanted) -> Result<Value, Error> {
    let found = match file_change(git, &want.path)? {
        FileChange::New if want.lines > 0 => vec![Run {
            start: 1,
            end: want.lines,
            kind: MarkKind::Added,
        }],
        FileChange::New => Vec::new(),
        FileChange::Diff { stdout, .. } => {
            let diff = String::from_utf8_lossy(&stdout.bytes);
            runs(&marks(&parse(&diff), want.lines))
        }
    };
    let marks: Vec<Value> = found
        .iter()
        .map(|run| json!({"start": run.start, "end": run.end, "kind": kind_name(run.kind)}))
        .collect();
    Ok(json!({"path": want.path, "revision": want.revision, "marks": marks}))
}

fn kind_name(kind: MarkKind) -> &'static str {
    match kind {
        MarkKind::Added => "added",
        MarkKind::Changed => "changed",
        MarkKind::Removed => "removed",
    }
}
