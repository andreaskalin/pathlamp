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
    helped: Duration::from_secs(10),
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

/// Has every git in `place` read a configuration of the reader's own in
/// which the filter `own` has `setting`, and gives that filter to `f.txt`,
/// as the project can.
pub fn use_a_filter(place: &Place, setting: &str) {
    let config = place.repo.base().join("reader.gitconfig");
    std::fs::write(&config, format!("[filter \"own\"]\n\t{setting}\n")).unwrap();
    place.repo.write(".gitattributes", b"f.txt filter=own\n");
    // For every call, also the question what is configured.
    let reader = format!("export GIT_CONFIG_GLOBAL='{}'", config.display());
    place.gits.act("--no-pager", &reader);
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

/// What [`become_slow`] is to do, in the environment of the process.
const SLOW: &str = "PATHLAMP_TEST_SLOW_GIT";

/// How long [`become_slow`] gets on: longer than the limit, twice.
const GETS_ON: Duration = Duration::from_secs(7);

/// A script for [`show_with`]: a git without a child that is slow in the
/// way `how`, one of those of [`become_slow`].
pub fn slow(how: &str) -> String {
    let this = std::env::current_exe().unwrap();
    format!(
        "exec env {SLOW}={how} '{}' --exact git_waits_session::become_slow --ignored --quiet",
        this.display()
    )
}

/// Not a test: the program that a `git` of these tests becomes, by `exec`
/// of this binary. It starts no program, since a git whose child runs is
/// not cut off for that alone. For [`GETS_ON`] it
///
/// * `works`: some milliseconds of work now and then;
/// * `barely`: a second thread gets some microseconds now and then, while
///   the others wait for it;
/// * `stops`: works, and then sleeps for a minute.
#[test]
#[ignore = "a program that the tests of slow gits start"]
fn become_slow() {
    let Some(how) = std::env::var_os(SLOW) else {
        return;
    };
    let work = if how == "barely" { 0 } else { 10 };
    let get_on = move || {
        let started = Instant::now();
        while started.elapsed() < GETS_ON {
            let burst = Instant::now();
            while burst.elapsed() < Duration::from_millis(work) {
                std::hint::spin_loop();
            }
            std::thread::sleep(Duration::from_millis(300));
        }
    };
    std::thread::spawn(get_on).join().unwrap();
    if how == "stops" {
        std::thread::sleep(Duration::from_secs(60));
    }
}

/// Panics unless a git that is [`slow`] could get on for its time since
/// `started`, and then for `and`.
#[track_caller]
pub fn at_least_slow(started: Instant, and: Duration) {
    let took = started.elapsed();
    assert!(took >= GETS_ON + and, "ended too early, after {took:?}");
}
