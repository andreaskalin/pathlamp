//! `git.*`: commands on git's output, through `pathlamp-git`; and the
//! runner every one of them uses.
//!
//! [`start`] runs one [`GitCall`] as a job, [`start_calls`] as many as
//! a command needs, one after the other on the same worker. Git is
//! found on `PATH` only, as a user command's program is, and run as
//! `git --no-pager -c core.quotePath=false -c core.fsmonitor=false -C
//! <dir> <args>` with `GIT_OPTIONAL_LOCKS=0`, `GIT_TERMINAL_PROMPT=0`
//! and `LC_ALL=C`, stdin closed, both streams captured up to
//! [`STREAM_LIMIT`], in a process group of its own that cancelling the
//! job ends. Its stdout is turned into a document on the worker; a follow-up on the main thread opens
//! it with [`Open::jump_derived`] and keeps the directory the call ran
//! in beside the document's id, so that a git command run from that
//! document runs there too. How git failed becomes an error of
//! `docs/command-api.md` in [`failure`].
//!
//! The work tree of every call that succeeded joins [`AskedRoots`]: a
//! repository the reader has asked git about in this session, the only
//! ones whose files get change marks (`git_marks`, P90). It is kept in
//! memory only.

use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use pathlamp_command::{Context, Error, RegisterError, Registry};
use pathlamp_fs::project_root_of;
use pathlamp_git::call::GitCall;
use pathlamp_model::{Document, DocumentKind};
use pathlamp_platform::paths;
use pathlamp_platform::spawn::{self, Captured, Finished, Input, Output, RunSpec};
use pathlamp_text::sanitise;
use serde_json::{Map, Value};

use super::doc::DocInfo;
use super::fs::home_dir;
use super::git_blame;
use super::git_diff;
use super::git_marks;
use super::git_show;
use super::git_status;
use super::open::Open;
use crate::jobs::{Handle, Jobs, Worker, number};
use crate::watch::has_file;

/// The most bytes kept of each of git's streams; the rest is read and
/// dropped, and the result says `truncated`.
const STREAM_LIMIT: usize = 64 * 1024 * 1024;

/// The most bytes of git's stderr a `git.failed` error carries.
const STDERR_KEPT: usize = 4 * 1024;

/// How long the worker waits for git before it looks at the
/// cancellation flag again.
const SLICE: Duration = Duration::from_millis(50);

/// How long git has to end after it is asked to, before it is made to.
const KILL_GRACE: Duration = Duration::from_millis(500);

/// The directory the call of each open git document ran in, by the
/// document's id.
#[derive(Default)]
pub(super) struct GitDirs(HashMap<String, PathBuf>);

/// The work-tree roots of the git commands that succeeded in this
/// session; nothing of it is stored on disk.
#[derive(Default)]
pub(super) struct AskedRoots(HashSet<PathBuf>);

impl AskedRoots {
    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(super) fn contains(&self, root: &Path) -> bool {
        self.0
            .iter()
            .any(|asked| paths::below(root, asked).is_some_and(|rest| rest.as_os_str().is_empty()))
    }

    /// Whether `path` is in or under one of the roots.
    pub(super) fn covers(&self, path: &Path) -> bool {
        self.0.iter().any(|root| paths::below(path, root).is_some())
    }
}

/// What a call's output became: the document, and the fields the
/// job's result has beside the document's info.
pub(super) struct Built {
    pub(super) document: Document,
    pub(super) extra: Map<String, Value>,
}

/// Turns git's stdout into a [`Built`], on the worker.
pub(super) type Build = Box<dyn FnOnce(&[u8]) -> Built + Send>;

pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.insert_state(GitDirs::default())?;
    registry.insert_state(AskedRoots::default())?;
    git_marks::register(registry)?;
    git_show::register(registry)?;
    git_blame::register(registry)?;
    git_diff::register(registry)?;
    git_status::register(registry)
}

/// The directory a git call made from the session's state runs in: for
/// a current document a git command opened, whatever its path starts
/// with, the directory its call ran in; for a file, the file's
/// directory; for a directory, itself; else the working directory.
pub(super) fn directory(context: &mut Context<'_, Open>) -> PathBuf {
    let current = context
        .state_mut()
        .current()
        .map(|document| (document.path.clone(), document.kind));
    let git_dir = current.as_ref().and_then(|(path, _)| {
        context
            .other_state::<GitDirs>()
            .and_then(|dirs| dirs.0.get(path).cloned())
    });
    let from_document = match current {
        Some(_) if git_dir.is_some() => git_dir,
        Some((path, DocumentKind::Directory)) => Some(PathBuf::from(path)),
        Some((path, kind)) if has_file(&path, kind) => {
            Path::new(&path).parent().map(Path::to_path_buf)
        }
        _ => None,
    };
    from_document
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_default()
}

/// Starts `call` in `dir` as a job of `command`. When git succeeds,
/// `build` makes the document from its stdout on the worker, and the
/// job's follow-up opens it on the main thread, as the current document;
/// the job's result is the document's info, `build`'s extra fields and,
/// when git's output was cut, `truncated: true`. A cancelled or failed
/// job opens nothing.
pub(super) fn start(
    context: &mut Context<'_, Open>,
    command: &str,
    call: GitCall,
    dir: PathBuf,
    build: Build,
) -> Result<Handle, Error> {
    start_with(
        context,
        command,
        call,
        dir,
        || Ok(()),
        move |(), stdout| Ok(build(stdout)),
    )
}

/// Like [`start`], for a call whose document needs more than git's
/// output: `before` runs first on the worker, just before git, and
/// gives what `build` takes beside the output. An error from either
/// ends the job with that error and opens nothing.
pub(super) fn start_with<P: Send + 'static>(
    context: &mut Context<'_, Open>,
    command: &str,
    call: GitCall,
    dir: PathBuf,
    before: impl FnOnce() -> Result<P, Error> + Send + 'static,
    build: impl FnOnce(P, &[u8]) -> Result<Built, Error> + Send + 'static,
) -> Result<Handle, Error> {
    start_calls(context, command, dir, move |git| {
        let prepared = before()?;
        let stdout = git.run(&call)?;
        let mut done = build(prepared, &stdout.bytes)?;
        if stdout.truncated {
            done.extra.insert("truncated".to_owned(), Value::Bool(true));
        }
        Ok(done)
    })
}

/// Runs git calls in one directory on a job's worker, for
/// [`start_calls`].
pub(super) struct Runner<'a> {
    command: &'a str,
    dir: &'a Path,
    worker: &'a Worker,
}

impl Runner<'_> {
    /// Runs `call` until it ends, or until the job is cancelled; git's
    /// stdout when it succeeded, else the error that ends the job.
    pub(super) fn run(&self, call: &GitCall) -> Result<Captured, Error> {
        let finished = run(call, self.dir, || self.worker.is_cancelled())
            .map_err(|stopped| stopped.into_error(self.command))?;
        if finished.code != Some(0) {
            return Err(failure(&finished, self.dir));
        }
        Ok(finished.stdout)
    }
}

/// Starts a job of `command` whose `work` runs on the worker and makes
/// the document from as many git calls in `dir` as it needs, each
/// through the [`Runner`] it is given, in order. The job's follow-up
/// opens the document as [`start`] says, and adds the work tree of `dir`
/// to [`AskedRoots`]. An error from `work`, or from a call it makes,
/// ends the job with that error, opens nothing and adds nothing.
pub(super) fn start_calls(
    context: &mut Context<'_, Open>,
    command: &str,
    dir: PathBuf,
    work: impl FnOnce(&Runner<'_>) -> Result<Built, Error> + Send + 'static,
) -> Result<Handle, Error> {
    let built: Arc<Mutex<Option<(Built, PathBuf)>>> = Arc::default();
    let left = Arc::clone(&built);
    let name = command.to_owned();
    let worker_dir = dir.clone();
    let jobs = context
        .other_state::<Jobs>()
        .ok_or_else(|| Error::internal("rpc.missing_state", "the jobs slot is missing"))?;
    let handle = jobs.spawn(
        command,
        Box::new(move |worker| {
            let git = Runner {
                command: &name,
                dir: &worker_dir,
                worker,
            };
            let done = work(&git)?;
            let root = project_root_of(&worker_dir, &worker_dir);
            *left.lock().unwrap_or_else(|e| e.into_inner()) = Some((done, root));
            Ok(Value::Null)
        }),
    );
    if let Some(started) = number(&handle.job) {
        jobs.after(
            started,
            Box::new(move |registry, _| {
                let taken = built.lock().unwrap_or_else(|e| e.into_inner()).take();
                taken.map_or(Value::Null, |(done, root)| {
                    if let Some(roots) = registry.state_mut::<AskedRoots>() {
                        roots.0.insert(root);
                    }
                    open(registry, done, dir)
                })
            }),
        );
    }
    Ok(handle)
}

/// Starts a job of `command` whose `work` runs git calls in `dir` on the
/// worker, through the [`Runner`] it is given, and whose result is what
/// `work` returns. It opens no document and has no follow-up.
pub(super) fn spawn_calls(
    jobs: &mut Jobs,
    command: &str,
    dir: PathBuf,
    work: impl FnOnce(&Runner<'_>) -> Result<Value, Error> + Send + 'static,
) -> Handle {
    let name = command.to_owned();
    jobs.spawn(
        command,
        Box::new(move |worker| {
            work(&Runner {
                command: &name,
                dir: &dir,
                worker,
            })
        }),
    )
}

/// Makes `built`'s document the current one, keeps `dir` beside its id,
/// and returns the job's result.
fn open(registry: &mut Registry, built: Built, dir: PathBuf) -> Value {
    let Built { document, extra } = built;
    let mut result = match serde_json::to_value(DocInfo::of(&document)) {
        Ok(Value::Object(info)) => info,
        _ => Map::new(),
    };
    result.extend(extra);
    let path = document.path.clone();
    let open_paths: Vec<String> = registry
        .state_mut::<Open>()
        .map(|open| {
            open.jump_derived_for(document, &dir);
            open.documents().iter().map(|d| d.path.clone()).collect()
        })
        .unwrap_or_default();
    if let Some(dirs) = registry.state_mut::<GitDirs>() {
        dirs.0.retain(|id, _| open_paths.contains(id));
        dirs.0.insert(path, dir);
    }
    Value::Object(result)
}

/// Why [`run`] has no finished git.
enum Stopped {
    /// No `git` on `PATH`.
    Missing,
    NotStarted(spawn::StartError),
    Cancelled,
    Failed(io::Error),
}

impl Stopped {
    fn into_error(self, command: &str) -> Error {
        match self {
            Stopped::Missing => Error::unavailable(
                "git.unavailable",
                "no program `git` (it is looked up on PATH)",
            )
            .with_data("reason", "missing".into()),
            Stopped::NotStarted(error) => {
                Error::unavailable("git.unavailable", format!("git: {error}"))
                    .with_data("reason", "missing".into())
            }
            Stopped::Cancelled => {
                Error::cancelled("job.cancelled", format!("`{command}` was cancelled"))
            }
            Stopped::Failed(error) => {
                Error::internal("git.failed", format!("waiting for git: {error}"))
            }
        }
    }
}

/// Finds git and runs `call` in `dir` until it ends, or until
/// `cancelled` says so, when git and all it started are ended.
fn run(call: &GitCall, dir: &Path, cancelled: impl Fn() -> bool) -> Result<Finished, Stopped> {
    let path = std::env::var_os("PATH");
    let program =
        spawn::resolve("git", home_dir().as_deref(), path.as_deref()).ok_or(Stopped::Missing)?;
    let mut args: Vec<String> = [
        "--no-pager",
        "-c",
        "core.quotePath=false",
        "-c",
        "core.fsmonitor=false",
        "-C",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    args.push(dir.display().to_string());
    args.extend(call.args.iter().cloned());
    let env = [
        ("GIT_OPTIONAL_LOCKS", "0"),
        ("GIT_TERMINAL_PROMPT", "0"),
        ("LC_ALL", "C"),
    ]
    .into_iter()
    .map(|(name, value)| (OsString::from(name), Some(OsString::from(value))))
    .collect();
    let mut running = spawn::run(RunSpec {
        program,
        args,
        env,
        stdin: Input::Closed,
        stdout: Output::Capture,
        stderr: Output::Capture,
        limit: STREAM_LIMIT,
        own_group: true,
    })
    .map_err(Stopped::NotStarted)?;
    loop {
        if cancelled() {
            running.kill_group(KILL_GRACE).map_err(Stopped::Failed)?;
            return Err(Stopped::Cancelled);
        }
        if running.wait_timeout(SLICE).map_err(Stopped::Failed)? {
            break;
        }
    }
    running.wait().map_err(Stopped::Failed)
}

/// The error for a git in `dir` that ended without success, from what it
/// said on stderr, in the C locale.
fn failure(finished: &Finished, dir: &Path) -> Error {
    let stderr = String::from_utf8_lossy(&finished.stderr.bytes);
    let says = |phrases: &[&str]| phrases.iter().any(|phrase| stderr.contains(phrase));
    let first = stderr.lines().next().unwrap_or_default();
    let message = sanitise(first.trim()).into_owned();
    if says(&["not a git repository"]) {
        Error::unavailable("git.unavailable", message)
            .with_data("reason", "not_a_repository".into())
            .with_data("path", dir.display().to_string().into())
    } else if says(&[
        "no such path",
        "does not exist in",
        "exists on disk, but not in",
    ]) {
        Error::not_found("git.not_tracked", message)
    } else if says(&["bad object", "unknown revision", "ambiguous argument"]) {
        Error::not_found("git.unknown_commit", message)
    } else {
        let kept = &finished.stderr.bytes[..finished.stderr.bytes.len().min(STDERR_KEPT)];
        let kept = sanitise(&String::from_utf8_lossy(kept)).into_owned();
        let status = match (finished.code, finished.signal) {
            (Some(code), _) => format!("exit status {code}"),
            (None, Some(signal)) => format!("signal {signal}"),
            (None, None) => "an unknown status".to_owned(),
        };
        Error::internal("git.failed", format!("git ended with {status}: {message}"))
            .with_data("stderr", kept.into())
    }
}
