//! What the tests of git-waits-on-a-pipe in one session share.
//!
//! The sessions run in this process and find git on its `PATH`, which
//! [`session_with`] sets once, before any of them starts one: to a `git`
//! that writes itself down (`git_waits_support`). They have short limits
//! ([`LIMITS`]), in whole seconds and not the same, so that the error
//! shows which of them it was.

#![allow(dead_code)]

use std::path::Path;
use std::sync::Once;
use std::time::{Duration, Instant};

use pathlamp_core::command::Error;
use pathlamp_core::{GitLimits, Session};
use serde_json::{Value, json};

use crate::git_support::Repo;
use crate::git_waits_support::{Gits, put_git_in};

/// The limits of the tests.
pub const LIMITS: GitLimits = GitLimits {
    question: Duration::from_secs(1),
    idle: Duration::from_secs(3),
};

/// When a job counts as one that does not end.
pub const FOR_EVER: Duration = Duration::from_secs(20);

pub const COMMITTED: &str = "one\ntwo\nthree\n";
pub const CHANGED: &str = "one\nTWO\nthree\n";

/// A repository with `f.txt` changed in the work tree and `keep.txt` as
/// committed, and the gits that run in it.
pub struct Place {
    // Dropped first: it ends what still runs in the repository.
    pub gits: Gits,
    pub repo: Repo,
}

impl Place {
    pub fn new(name: &str) -> Place {
        let mut repo = Repo::new(name);
        repo.write("f.txt", COMMITTED.as_bytes());
        repo.write("keep.txt", b"keep\n");
        repo.commit("Add f");
        repo.write("f.txt", CHANGED.as_bytes());
        let gits = Gits::new(repo.base());
        Place { gits, repo }
    }

    pub fn file(&self) -> String {
        self.repo.path("f.txt")
    }
}

/// A session with `limits` that finds the `git` that writes itself down.
pub fn session_with(limits: GitLimits) -> Session {
    static PATH: Once = Once::new();
    PATH.call_once(|| {
        let bin = Path::new(env!("CARGO_TARGET_TMPDIR")).join("git-waits");
        std::fs::create_dir_all(&bin).unwrap();
        put_git_in(&bin);
        let mut dirs = vec![bin];
        dirs.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap()));
        let path = std::env::join_paths(dirs).unwrap();
        // SAFETY: every test of this binary makes a session before it does
        // anything else and so waits here; no other thread reads the
        // environment meanwhile.
        unsafe { std::env::set_var("PATH", path) };
    });
    let mut session = Session::new();
    session.set_git_limits(limits);
    session
}

/// A session with [`LIMITS`] and no change marks.
pub fn session() -> Session {
    let mut session = session_with(LIMITS);
    let off = json!({"name": "git.marks", "value": false});
    call(&mut session, "config.set", off);
    session
}

pub fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

pub fn open(session: &mut Session, path: &str) {
    call(session, "doc.open", json!({ "path": path }));
}

/// Starts a job, by its command; its id.
pub fn start(session: &mut Session, method: &str, params: Value) -> String {
    let handle = call(session, method, params);
    handle["job"].as_str().expect("a job").to_owned()
}

/// Waits for `job`; `Err(None)` when it does not end.
pub fn end_of(session: &mut Session, job: &str) -> Result<Value, Option<Error>> {
    session.wait_job(job, Some(FOR_EVER)).map_err(|error| {
        let ended = error.kind() != "job.timeout";
        ended.then_some(error)
    })
}

/// Runs a git command to its end, which must come.
#[track_caller]
pub fn git(session: &mut Session, method: &str, params: Value) -> Result<Value, Error> {
    let job = start(session, method, params);
    end_of(session, &job)
        .map_err(|error| error.unwrap_or_else(|| panic!("{method}: not ended after {FOR_EVER:?}")))
}

/// The number of seconds that `message` speaks of: `10 s`, `10 seconds`,
/// `10s`.
pub fn seconds_in(message: &str) -> Option<f64> {
    let words: Vec<&str> = message.split_whitespace().collect();
    words.iter().enumerate().find_map(|(at, word)| {
        let word = word.trim_end_matches([',', '.', ';', ':', ')']);
        let next = words.get(at + 1).copied().unwrap_or_default();
        let number = match word.strip_suffix('s') {
            Some(number) => number,
            None if next.starts_with('s') => word,
            None => return None,
        };
        number.trim_start_matches('(').parse().ok()
    })
}

/// What is wrong with `error` as that of a git waited for as long as
/// `limit`; `None` when nothing is.
pub fn not_a_timeout(error: &Error, limit: Duration) -> Option<String> {
    let message = error.message();
    let limit = limit.as_secs_f64();
    let told = seconds_in(message).is_some_and(|told| (limit..limit + 1.9).contains(&told));
    let right = error.code() == 1005
        && error.kind() == "git.timeout"
        && message.contains("git")
        && message.contains("pipe")
        && told;
    (!right).then(|| format!("not a time-out that tells of {limit} s and a pipe: {error:?}"))
}

#[track_caller]
pub fn assert_timed_out(error: &Error, limit: Duration) {
    assert_eq!(not_a_timeout(error, limit), None);
}

pub const ASKS: [&str; 4] = ["git.status", "git.show", "git.diff", "git.blame"];

/// Asks all four commands at the same time about `f.txt` of a repository
/// in which `put` has put a pipe. Those of `waiting` must end with the
/// error of `limit`, the others must answer.
#[track_caller]
pub fn assert_ends(name: &str, put: impl Fn(&Path), waiting: &[&str], limit: Duration) {
    let mut session = session();
    let place = Place::new(name);
    put(&place.repo.root());
    open(&mut session, &place.file());
    let started = Instant::now();
    let jobs = ASKS.map(|method| {
        let params = match method {
            "git.status" => json!({}),
            "git.show" => json!({"id": "HEAD"}),
            _ => json!({"path": place.file()}),
        };
        start(&mut session, method, params)
    });
    let mut problems = Vec::new();
    for (method, job) in ASKS.iter().zip(jobs) {
        let left = FOR_EVER.saturating_sub(started.elapsed());
        let wrong = match session.wait_job(&job, Some(left)) {
            Err(error) if error.kind() == "job.timeout" => {
                Some(format!("not ended after {FOR_EVER:?}"))
            }
            Err(error) if waiting.contains(method) => not_a_timeout(&error, limit),
            Ok(_) if !waiting.contains(method) => None,
            other => Some(format!("{other:?}")),
        };
        problems.extend(wrong.map(|wrong| format!("{method}: {wrong}")));
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
    place.gits.assert_none_left("after the jobs");
}

/// Asks `git.show` with a git that does `script` for that call.
pub fn show_with(script: &str) -> (Place, Result<Value, Error>) {
    let mut session = session();
    let place = Place::new("act");
    place.gits.act("show", script);
    open(&mut session, &place.file());
    let shown = git(&mut session, "git.show", json!({"id": "HEAD"}));
    (place, shown)
}

/// Work of about 10 ms, in `sh`.
pub const WORK: &str = "n=0; while [ $n -lt 10000 ]; do n=$((n+1)); done";
