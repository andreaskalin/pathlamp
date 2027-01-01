//! `git.*`: commands on git's output, through `pathlamp-git`; and the
//! runner every one of them uses.
//!
//! [`start`] runs one [`GitCall`] as a job, [`start_calls`] as many as
//! a command needs, one after the other on the same worker. Git is
//! found on `PATH` only, as a user command's program is, and run as
//! `git --no-pager -c <setting>... -C <dir> <args>` ([`fixed_settings`],
//! [`VARIABLES`]), stdin closed, both streams captured up to
//! [`STREAM_LIMIT`], in a process group of its own that cancelling the
//! job ends, and the end of pathlamp too ([`spawn::run_listed`]). Its
//! stdout is turned into a document on the worker; a follow-up on the
//! main thread opens it with [`Open::jump_derived`] and keeps the
//! directory the call ran in beside the document's id, so that a git
//! command run from that document runs there too. How git failed
//! becomes an error of `docs/command-api.md` in [`failure`].
//!
//! **Git runs no program that the project names.** A project may be a
//! clone of somebody's, or a folder unpacked with its `.git`.
//! [`Runner::run`] is the one way to git, and before a call it asks git,
//! in calls that run nothing:
//!
//! 1. *Which repository?* Once for a job ([`Runner::find_repository`]):
//!    that of the nearest `.git` above the directory, its links followed.
//!    Git itself also takes a directory for a repository that has the
//!    files of a bare one, which any clone can bring. The question is put
//!    without naming the repository, so that git refuses one of another
//!    user; every later call names it (`GIT_DIR`, `GIT_WORK_TREE`). When
//!    the reader's environment has `GIT_DIR`, that is the repository.
//! 2. *What is configured there?* Before each call
//!    ([`Runner::settings_put`]): what the repository sets and
//!    `pathlamp_git::settings` does not know to be harmless is overridden
//!    in numbered variables, which take any name, after the reader's own.
//!
//! A setting that names a pipe or a device for git to read is overridden
//! too. That does not hold for a file named by `include`, which git reads
//! to answer the second question, nor for the files git looks for in the
//! work tree itself, such as `.gitattributes`, `.gitignore` and
//! `.mailmap`: a pipe there makes git wait for ever.
//!
//! **Git is not waited for without end.** A question may take
//! [`GitLimits::question`]. Every other call goes on for as long as git
//! gets time on the processor now and then, however slow it is, and is
//! ended when it has got none for [`GitLimits::idle`]; while a child of git
//! runs, which is a filter of the reader's, for [`GitLimits::helped`]
//! ([`git_patience`](super::git_patience)). Where the system does not tell
//! how far git has got, only the questions have a limit. The error is 1005,
//! `git.timeout`.
//!
//! What git started may keep its output open after its end. That is read for
//! [`OUTPUT_AFTER_END`] more and then taken as it is; what has it open
//! still is ended, unless it has left git's process group.
//!
//! When either cannot be answered, git is not run. What is configured
//! could change between the question and the call: whoever can do that in
//! those milliseconds already runs something here.
//!
//! The work tree of every call that succeeded joins [`AskedRoots`]: a
//! repository the reader has asked git about in this session, the only
//! ones whose files get change marks (`git_marks`, P90). It is kept in
//! memory only.

use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};
use std::ffi::{OsStr, OsString};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use pathlamp_command::{Context, Error, RegisterError, Registry};
use pathlamp_fs::project_root_of;
use pathlamp_git::call::{
    GitCall, parse_prefix, parse_repository, prefix_call, repository_call, settings_call,
};
use pathlamp_git::settings::{overrides, parse_settings};
use pathlamp_model::{Document, DocumentKind};
use pathlamp_platform::links::Why;
use pathlamp_platform::os::Os;
use pathlamp_platform::paths;
use pathlamp_platform::progress;
use pathlamp_platform::regular::{self, Refusal, Unread};
use pathlamp_platform::sight::Sight;
use pathlamp_platform::spawn::{self, Captured, Finished, Input, Output, RunSpec, StartError};
use pathlamp_text::sanitise;
use serde_json::{Map, Value};

use super::doc::DocInfo;
use super::fs::home_dir;
use super::git_blame;
use super::git_diff;
use super::git_marks;
use super::git_patience::{Patience, Purpose};
use super::git_show;
use super::git_status;
use super::open::Open;
use crate::jobs::{Handle, Jobs, Worker, number};

/// The most bytes kept of each of git's streams; the rest is read and
/// dropped, and the result says `truncated`.
const STREAM_LIMIT: usize = 64 * 1024 * 1024;

/// The most bytes of git's stderr a `git.failed` error carries.
const STDERR_KEPT: usize = 4 * 1024;

/// How long the worker waits for git before it looks at the
/// cancellation flag again.
const SLICE: Duration = Duration::from_millis(50);

/// The same in the first [`SLICE`]: most calls take a few milliseconds,
/// and a job makes several, which a long wait would each round up.
const SHORT_SLICE: Duration = Duration::from_millis(1);

/// How long git has to end after it is asked to, before it is made to.
const KILL_GRACE: Duration = Duration::from_millis(500);

/// How long git's output is read after git has ended, when something that
/// git started has it open still.
const OUTPUT_AFTER_END: Duration = Duration::from_secs(2);

/// How long the calls of git may wait. A slot of the session, so that a
/// test need not wait for the limits of the product
/// ([`crate::Session::set_git_limits`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GitLimits {
    /// The longest that each question before a call may take: which
    /// repository, and what is configured there.
    pub question: Duration,
    /// The longest that git may go without time on the processor in every
    /// other call, while no child of it runs. The time a child ran does
    /// not count.
    pub idle: Duration,
    /// The same while a child of git runs, which is a filter of the
    /// reader's own. One that stays running is there also when git waits
    /// for something else.
    pub helped: Duration,
}

impl Default for GitLimits {
    fn default() -> Self {
        GitLimits {
            question: Duration::from_secs(10),
            idle: Duration::from_secs(30),
            helped: Duration::from_secs(600),
        }
    }
}

/// See [`crate::Session::set_git_limits`].
pub(crate) fn set_limits(registry: &mut Registry, limits: GitLimits) {
    *registry
        .state_mut::<GitLimits>()
        .expect("the slot of git's limits is inserted at registration") = limits;
}

/// Variables to set or remove in the environment of a call.
type Variables = Vec<(OsString, Option<OsString>)>;

/// The variables of every call. No call needs a program that a variable
/// names, and none fetches: what a partial clone lacks is missing
/// (`GIT_ALLOW_PROTOCOL` allows none; a git that knows the other one does
/// not try). `GIT_CONFIG` would have `git config` list another file than
/// those that hold.
const VARIABLES: [(&str, Option<&str>); 15] = [
    ("GIT_OPTIONAL_LOCKS", Some("0")),
    ("GIT_TERMINAL_PROMPT", Some("0")),
    ("LC_ALL", Some("C")),
    ("GIT_NO_LAZY_FETCH", Some("1")),
    ("GIT_ALLOW_PROTOCOL", Some("")),
    ("GIT_CONFIG", None),
    ("GIT_EXTERNAL_DIFF", None),
    ("GIT_PAGER", None),
    ("GIT_SSH_COMMAND", None),
    ("GIT_SSH", None),
    ("GIT_ASKPASS", None),
    ("SSH_ASKPASS", None),
    ("GIT_PROXY_COMMAND", None),
    ("GIT_EDITOR", None),
    ("GIT_SEQUENCE_EDITOR", None),
];

/// A setting that no git knows, given with the question what is
/// configured: a git that lists it takes numbered variables.
const HEARD: &str = "pathlamp.heard";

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
        self.0.iter().any(|asked| same_root(root, asked))
    }

    /// Whether `path` is in or under one of the roots.
    pub(super) fn covers(&self, path: &Path) -> bool {
        self.0.iter().any(|root| is_in(root, path))
    }
}

/// Whether `path` is the directory `root`, or in or under it.
pub(super) fn is_in(root: &Path, path: impl AsRef<Path>) -> bool {
    paths::below(path.as_ref(), root).is_some()
}

/// Whether `one` and `other` are the same work-tree root.
pub(super) fn same_root(one: &Path, other: &Path) -> bool {
    paths::below(one, other).is_some_and(|rest| rest.as_os_str().is_empty())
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
    registry.insert_state(GitLimits::default())?;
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
    let open = context.state_mut();
    let current = open.current().map(|document| {
        let is_file = open.has_file(document);
        (document.path.clone(), document.kind, is_file)
    });
    let git_dir = current.as_ref().and_then(|(path, ..)| {
        context
            .other_state::<GitDirs>()
            .and_then(|dirs| dirs.0.get(path).cloned())
    });
    let from_document = match current {
        Some(_) if git_dir.is_some() => git_dir,
        Some((path, DocumentKind::Directory, _)) => Some(PathBuf::from(path)),
        Some((path, _, true)) => Path::new(&path).parent().map(Path::to_path_buf),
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
    limits: GitLimits,
    /// By which it is told whether a `.git` leads away.
    sight: Sight,
    /// What [`Runner::find_repository`] found.
    repository: OnceCell<Repository>,
}

/// The repository that the calls of a job are about.
struct Repository {
    /// The variables that name it; none when the reader's do.
    variables: Variables,
    /// The top of its work tree, where it is known.
    work_tree: Option<PathBuf>,
}

impl<'a> Runner<'a> {
    fn new(
        command: &'a str,
        dir: &'a Path,
        worker: &'a Worker,
        limits: GitLimits,
        sight: Sight,
    ) -> Runner<'a> {
        Runner {
            command,
            dir,
            worker,
            limits,
            sight,
            repository: OnceCell::new(),
        }
    }

    /// Runs `call` until it ends, until the job is cancelled, or until
    /// git has been waited for long enough (see the module); git's
    /// stdout when it succeeded, else the error that ends the job. It
    /// runs no program that the project names (see the module).
    pub(super) fn run(&self, call: &GitCall) -> Result<Captured, Error> {
        let repository = self.repository()?;
        let mut variables = self.settings_put(repository)?;
        let mut call = call.clone();
        // Git reads every file of this list, also those before an empty
        // name; only the option takes them away.
        let emptied = |(_, value): &(OsString, Option<OsString>)| {
            value.as_deref() == Some(OsStr::new("blame.ignorerevsfile"))
        };
        if call.args.first().is_some_and(|name| name == "blame") && variables.iter().any(emptied) {
            call.args.insert(1, "--no-ignore-revs-file".to_owned());
        }
        variables.extend_from_slice(&repository.variables);
        self.succeed(&call, variables, Purpose::Answer)
    }

    /// The path of the directory from the top of the work tree, ending in
    /// `/`, as git's names are; empty at the top, `None` outside it. It
    /// runs no program that the project names.
    pub(super) fn prefix(&self) -> Result<Option<String>, Error> {
        let variables = self.repository()?.variables.clone();
        let said = self.succeed(&prefix_call(), variables, Purpose::Question)?;
        Ok(parse_prefix(&said.bytes).map(|prefix| String::from_utf8_lossy(prefix).into_owned()))
    }

    /// The repository, found at the first call.
    fn repository(&self) -> Result<&Repository, Error> {
        if let Some(repository) = self.repository.get() {
            return Ok(repository);
        }
        let found = self.find_repository()?;
        Ok(self.repository.get_or_init(|| found))
    }

    /// Runs `call` in the directory, with `variables`; an error when git
    /// ends without success.
    fn succeed(
        &self,
        call: &GitCall,
        variables: Variables,
        purpose: Purpose,
    ) -> Result<Captured, Error> {
        let finished = self.start(call, self.dir, variables, purpose)?;
        if finished.code != Some(0) {
            return Err(failure(&finished, self.dir));
        }
        Ok(finished.stdout)
    }

    fn start(
        &self,
        call: &GitCall,
        dir: &Path,
        variables: Variables,
        purpose: Purpose,
    ) -> Result<Finished, Error> {
        let patience = Patience::new(self.limits, purpose);
        run(call, dir, variables, patience, || {
            self.worker.is_cancelled()
        })
        .map_err(|stopped| stopped.into_error(self.command))
    }

    /// The repository that the reader's environment names, else that of
    /// the nearest `.git` at or above the directory that git takes for
    /// one and does not refuse. None, and git is not started, where the
    /// directory or a `.git` at or above it leads away ([`git_leads_away`]):
    /// git looks at each of them until it finds a repository.
    fn find_repository(&self) -> Result<Repository, Error> {
        let named = std::env::var_os("GIT_WORK_TREE").map(|named| self.dir.join(named));
        if std::env::var_os("GIT_DIR").is_some() {
            return Ok(Repository {
                variables: Vec::new(),
                work_tree: Some(named.unwrap_or_else(|| self.dir.to_path_buf())),
            });
        }
        let refused = |path: &Path, why: Why| {
            let message = format!("`{}` {why}, so git is not started", path.display());
            not_a_repository(sanitise(&message), self.dir)
        };
        if let Some(why) = self.sight.leads_by_now(self.dir).away() {
            return Err(refused(self.dir, why));
        }
        // Git goes up from the real directory.
        let real = paths::canonicalize(self.dir).unwrap_or_else(|_| self.dir.to_path_buf());
        for dir in real.ancestors() {
            if let Some(why) = git_leads_away(&self.sight, dir) {
                return Err(refused(&dir.join(".git"), why));
            }
        }
        let has_git = |dir: &&Path| {
            let git = dir.join(".git");
            self.sight.leads(&git, dir).away().is_none() && git.exists()
        };
        for root in real.ancestors().filter(has_git) {
            let unnamed = vec![("GIT_WORK_TREE".into(), None)];
            let finished = self.start(&repository_call(), root, unnamed, Purpose::Question)?;
            if finished.code != Some(0) {
                // Not so for a `.git` file that names no repository.
                if says(&finished, &["not a git repository (or any"]) {
                    continue;
                }
                return Err(failure(&finished, self.dir));
            }
            let Some((found, git_dir)) =
                parse_repository(&finished.stdout.bytes).and_then(|found| {
                    let git_dir = paths::os_string(found.git_dir.to_vec())?;
                    Some((found, PathBuf::from(git_dir)))
                })
            else {
                continue;
            };
            // With a `.git` that is no repository git goes on: to the
            // files of a bare one, if it is old, or to one further up.
            let further_up = found.below_top && !git_dir.starts_with(root);
            if further_up || root.starts_with(&git_dir) {
                continue;
            }
            let mut variables = vec![("GIT_DIR".into(), Some(git_dir.into()))];
            // Naming the repository makes the call's directory the top of
            // the work tree, unless that is named too. Where the
            // repository has none, or names another, git goes by that.
            let top = found.in_work_tree && !found.below_top;
            if named.is_none() && top {
                variables.push(("GIT_WORK_TREE".into(), Some(root.into())));
            }
            return Ok(Repository {
                variables,
                work_tree: named.or_else(|| top.then(|| root.to_path_buf())),
            });
        }
        // Without a git to start, that is the error.
        program().map_err(|stopped| stopped.into_error(self.command))?;
        Err(not_a_repository(
            "not a git repository (or any of the parent directories): .git",
            self.dir,
        ))
    }

    /// Asks git what is configured in `repository`: the variables that
    /// put the reader's values, or none, in the place of what the
    /// repository sets and could run a program, or read what is no file.
    fn settings_put(&self, repository: &Repository) -> Result<Variables, Error> {
        let failed = |message: &str| Error::internal("git.failed", message);
        let heard = (HEARD.into(), "true".into());
        let mut variables = numbered(vec![heard]).unwrap_or_default();
        variables.extend_from_slice(&repository.variables);
        let listed = self.succeed(&settings_call(), variables, Purpose::Question)?;
        let settings = parse_settings(&listed.bytes)
            .filter(|_| !listed.truncated)
            .ok_or_else(|| failed("not all that is configured here could be learnt from git"))?;
        let put = overrides(&settings, |value| {
            is_plain(&self.sight, value, repository.work_tree.as_deref())
        });
        if put.is_empty() {
            return Ok(Vec::new());
        }
        let put: Option<Vec<(OsString, OsString)>> = put
            .into_iter()
            .map(|(key, value)| Some((paths::os_string(key)?, paths::os_string(value)?)))
            .collect();
        let put = put.ok_or_else(|| failed("a setting of this repository is not text"))?;
        // Before the question of git's age: without a count to go on from,
        // git was not given the setting that tells it.
        let put = numbered(put).ok_or_else(|| {
            failed(
                "this repository's configuration could name a program, and pathlamp cannot \
                 switch that off: GIT_CONFIG_COUNT in the environment is not a plain number",
            )
        })?;
        let hears = |setting: &pathlamp_git::settings::Setting| {
            setting.readers && setting.key == HEARD.as_bytes()
        };
        if !settings.iter().any(hears) {
            return Err(failed(
                "this repository's configuration could name a program, which only git 2.31 \
                 or later can be told not to run",
            ));
        }
        Ok(put)
    }
}

/// `settings` as numbered variables, after those of the reader's
/// environment. `None` when the reader's count is not a number to go on
/// from; git takes some of those, such as one after a space.
fn numbered(settings: Vec<(OsString, OsString)>) -> Option<Variables> {
    let count = std::env::var_os("GIT_CONFIG_COUNT").unwrap_or_default();
    let first = match count.to_str()? {
        "" => 0,
        text => text.parse::<usize>().ok()?,
    };
    let all = first.saturating_add(settings.len()).to_string();
    let mut variables = vec![("GIT_CONFIG_COUNT".into(), Some(all.into()))];
    for (number, (key, value)) in (first..).zip(settings) {
        variables.push((format!("GIT_CONFIG_KEY_{number}").into(), Some(key)));
        variables.push((format!("GIT_CONFIG_VALUE_{number}").into(), Some(value)));
    }
    Some(variables)
}

/// Whether git, which takes the name `value` from a setting as one in
/// `work_tree`, finds a file there or nothing: not a pipe, a device or a
/// directory, nor on Windows what is on another server or behind a link to
/// one. Not when that cannot be told.
fn is_plain(sight: &Sight, value: &[u8], work_tree: Option<&Path>) -> bool {
    // The other forms that git gives a meaning of its own.
    let named = if let Some(rest) = value.strip_prefix(b"~/") {
        let rest = paths::os_string(rest.to_vec());
        home_dir()
            .zip(rest)
            .map(|(home, rest)| home.join(rest).into_os_string())
    } else if [b"~".as_slice(), b"%(", b":("]
        .iter()
        .any(|form| value.starts_with(form))
    {
        None
    } else {
        paths::os_string(value.to_vec())
    };
    let Some(named) = named.map(PathBuf::from) else {
        return false;
    };
    let base = match work_tree {
        Some(top) => top,
        None if named.is_absolute() => Path::new(""),
        None => return named.as_os_str().is_empty(),
    };
    if named.as_os_str().is_empty() {
        return true;
    }
    if paths::other_server_on(sight.os(), &named, base) {
        return false;
    }
    let file = base.join(named);
    sight.leads(&file, base).away().is_none()
        && std::fs::metadata(file).map_or(true, |found| found.is_file())
}

/// The largest file that git reads as a `.git`, in bytes.
const LARGEST_GIT_FILE: u64 = 1 << 20;

/// Why the `.git` in the canonical directory `dir`, if there is one, leads
/// away, or a file there names a directory that does; nothing behind it is
/// looked at.
fn git_leads_away(sight: &Sight, dir: &Path) -> Option<Why> {
    let git = dir.join(".git");
    match sight.leads(&git, dir).away() {
        // As if there were none.
        Some(Why::Unseen) => return None,
        Some(why) => return Some(why),
        None => {}
    }
    if sight.os() != Os::Windows || !git.is_file() {
        return None;
    }
    let text = match regular::read_within(&git, LARGEST_GIT_FILE, &regular::Patience::default()) {
        Ok(text) => text,
        // Git does not read it either.
        Err(Unread::Refused(Refusal::LargerThan(_))) => return None,
        Err(_) => return Some(Why::Untold),
    };
    // As git reads it: up to a NUL, without the ends of lines after it.
    let named = text.strip_prefix(b"gitdir: ")?;
    let named = named.split(|byte| *byte == 0).next().unwrap_or_default();
    let Ok(named) = std::str::from_utf8(named) else {
        return Some(Why::Untold);
    };
    let named = Path::new(named.trim_end_matches(['\n', '\r']));
    if paths::other_server_on(sight.os(), named, dir) {
        return Some(Why::Elsewhere);
    }
    sight.leads(&dir.join(named), dir).away()
}

/// Starts a job of `command` whose `work` runs on the worker and makes
/// the document from as many git calls in `dir` as it needs, each
/// through the [`Runner`] it is given, in order. The job's follow-up
/// opens the document as [`start`] says, adds the work tree of `dir` to
/// [`AskedRoots`] and has its change marks asked for again
/// ([`git_marks::wake`]). An error from `work`, or from a call it makes,
/// ends the job with that error, opens nothing and adds nothing.
pub(super) fn start_calls(
    context: &mut Context<'_, Open>,
    command: &str,
    dir: PathBuf,
    work: impl FnOnce(&Runner<'_>) -> Result<Built, Error> + Send + 'static,
) -> Result<Handle, Error> {
    let built: Arc<Mutex<Option<(Built, PathBuf)>>> = Arc::default();
    let sight = context.state_mut().sight().clone();
    let left = Arc::clone(&built);
    let name = command.to_owned();
    let worker_dir = dir.clone();
    let limits = context
        .other_state::<GitLimits>()
        .copied()
        .unwrap_or_default();
    let jobs = context
        .other_state::<Jobs>()
        .ok_or_else(|| Error::internal("rpc.missing_state", "the jobs slot is missing"))?;
    let handle = jobs.spawn(
        command,
        Box::new(move |worker| {
            let done = work(&Runner::new(&name, &worker_dir, worker, limits, sight))?;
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
                    git_marks::wake(registry, &root);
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
/// worker, through the [`Runner`] it is given with `limits`, and whose
/// result is what `work` returns. It opens no document and has no follow-up.
pub(super) fn spawn_calls(
    jobs: &mut Jobs,
    command: &str,
    dir: PathBuf,
    limits: GitLimits,
    sight: Sight,
    work: impl FnOnce(&Runner<'_>) -> Result<Value, Error> + Send + 'static,
) -> Handle {
    let name = command.to_owned();
    jobs.spawn(
        command,
        Box::new(move |worker| work(&Runner::new(&name, &dir, worker, limits, sight))),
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
    NotStarted(StartError),
    Cancelled,
    /// Git was waited for as long as this limit, and ended.
    TimedOut(Duration),
    Failed(io::Error),
}

/// The kind of the error for [`Stopped::TimedOut`].
pub(super) const TIMEOUT: &str = "git.timeout";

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
            Stopped::TimedOut(limit) => Error::cancelled(
                TIMEOUT,
                format!(
                    "waited {} s for git, which got no further, and ended it; a file of the \
                     project may be a named pipe that nobody writes to",
                    limit.as_secs()
                ),
            ),
            Stopped::Failed(error) => {
                Error::internal("git.failed", format!("waiting for git: {error}"))
            }
        }
    }
}

/// Git, looked up on `PATH`.
fn program() -> Result<PathBuf, Stopped> {
    let path = std::env::var_os("PATH");
    spawn::resolve("git", home_dir().as_deref(), path.as_deref()).ok_or(Stopped::Missing)
}

/// The settings that every call of the git `program` gets on its command
/// line, where they go before any other.
fn fixed_settings(program: &Path) -> [OsString; 6] {
    // Below a file there is nothing, on every system: no hook is found.
    let no_hooks = std::path::absolute(program)
        .unwrap_or_else(|_| program.to_path_buf())
        .join("none");
    let mut hooks_path = OsString::from("core.hooksPath=");
    hooks_path.push(no_hooks);
    [
        "core.quotePath=false".into(),
        "core.fsmonitor=false".into(),
        hooks_path,
        // Git from 2.38 on takes no directory for a bare repository that
        // nobody named.
        "safe.bareRepository=explicit".into(),
        // Another value has git start itself in the submodule.
        "diff.submodule=short".into(),
        // git's names are those from the top of the work tree, and no
        // file above the directory asked in is left out.
        "diff.relative=false".into(),
    ]
}

/// Runs `call` in `dir`, with `variables` beside [`VARIABLES`], until it
/// ends, or until `cancelled` says so or `patience` runs out, when git and
/// all it started are ended. Its output is read to the end, but not for
/// longer than [`OUTPUT_AFTER_END`] once git has ended.
fn run(
    call: &GitCall,
    dir: &Path,
    variables: Variables,
    mut patience: Patience,
    cancelled: impl Fn() -> bool,
) -> Result<Finished, Stopped> {
    let program = program()?;
    let mut args: Vec<OsString> = vec!["--no-pager".into()];
    for setting in fixed_settings(&program) {
        args.extend(["-c".into(), setting]);
    }
    args.extend(["-C".into(), dir.into()]);
    args.extend(call.args.iter().map(OsString::from));
    let env = VARIABLES
        .iter()
        .map(|(name, value)| (name.into(), value.map(OsString::from)))
        .chain(variables)
        .collect();
    let started = spawn::run_listed(RunSpec {
        program,
        args,
        env,
        stdin: Input::Closed,
        stdout: Output::Capture,
        stderr: Output::Capture,
        limit: STREAM_LIMIT,
        own_group: true,
    });
    let mut running = match started {
        Ok(running) => running,
        Err(StartError::Ending) => {
            // As a git that is ended with pathlamp: it counts as running,
            // and nobody is told of an error that is only that end.
            while !cancelled() {
                std::thread::sleep(SLICE);
            }
            return Err(Stopped::Cancelled);
        }
        Err(error) => return Err(Stopped::NotStarted(error)),
    };
    let started = Instant::now();
    let mut asked = started;
    loop {
        // After the wait: a git that has answered is not ended, also when
        // pathlamp was stopped meanwhile.
        let now = Instant::now();
        let passed = now.duration_since(std::mem::replace(&mut asked, now));
        let stopped = if cancelled() {
            Some(Stopped::Cancelled)
        } else {
            patience
                .has_run_out(passed, || progress::look(running.pid()))
                .map(Stopped::TimedOut)
        };
        if let Some(stopped) = stopped {
            running.kill_group(KILL_GRACE).map_err(Stopped::Failed)?;
            return Err(stopped);
        }
        let slice = if started.elapsed() < SLICE {
            SHORT_SLICE
        } else {
            SLICE
        };
        if running.wait_timeout(slice).map_err(Stopped::Failed)? {
            break;
        }
    }
    // In slices, so that the time in which pathlamp was stopped does not
    // count.
    let mut left = OUTPUT_AFTER_END;
    while !running.output_closed(SLICE) {
        left = left.saturating_sub(SLICE);
        let cancelled = cancelled();
        if cancelled || left.is_zero() {
            running.end_left(KILL_GRACE);
        }
        if cancelled {
            running.finish().map_err(Stopped::Failed)?;
            return Err(Stopped::Cancelled);
        }
        if left.is_zero() {
            break;
        }
    }
    running.finish().map_err(Stopped::Failed)
}

/// Whether git said one of `phrases` on stderr.
fn says(finished: &Finished, phrases: &[&str]) -> bool {
    let stderr = String::from_utf8_lossy(&finished.stderr.bytes);
    phrases.iter().any(|phrase| stderr.contains(phrase))
}

fn not_a_repository(message: impl Into<String>, dir: &Path) -> Error {
    Error::unavailable("git.unavailable", message)
        .with_data("reason", "not_a_repository".into())
        .with_data("path", dir.display().to_string().into())
}

/// The error for a git in `dir` that ended without success, from what it
/// said on stderr, in the C locale.
fn failure(finished: &Finished, dir: &Path) -> Error {
    let stderr = String::from_utf8_lossy(&finished.stderr.bytes);
    let first = stderr.lines().next().unwrap_or_default();
    let message = sanitise(first.trim()).into_owned();
    if says(finished, &["not a git repository"]) {
        not_a_repository(message, dir)
    } else if says(
        finished,
        &[
            "no such path",
            "does not exist in",
            "exists on disk, but not in",
        ],
    ) {
        Error::not_found("git.not_tracked", message)
    } else if says(
        finished,
        &["bad object", "unknown revision", "ambiguous argument"],
    ) {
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
