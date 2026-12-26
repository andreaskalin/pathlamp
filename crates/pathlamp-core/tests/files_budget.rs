//! `search.files` within a frame: in a session with a loop whose list
//! holds 100 000 paths of about 50 characters (the cap), no call keeps
//! the main loop longer than 16 ms, for a pattern no path matches, one
//! a few match and one every path matches. Each dispatch is timed and
//! printed. A list that long is scored in a job: the answer is its
//! handle, and waiting gives the complete matches. The project is
//! generated once, in a throwaway directory.

#[path = "../../../test-support/in_turns.rs"]
mod in_turns;

use in_turns::in_turns;
use std::fs;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use pathlamp_core::Session;
use pathlamp_core::jobs::handle_job;
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(120);

/// How many files the project holds: `search.files`' cap.
const FILES: usize = 100_000;

/// A frame.
const FRAME: Duration = Duration::from_millis(16);

/// Words with none of `j`, `k`, `q`, `w`, `x`, `y` or `z`.
const WORDS: [&str; 28] = [
    "alpha", "bravo", "charlie", "delta", "echo", "golf", "hotel", "india", "lima", "mother",
    "oscar", "papa", "romeo", "sierra", "tango", "uniform", "victor", "bundle", "render", "parser",
    "layout", "theme", "model", "source", "option", "stream", "handle", "matter",
];

/// The patterns timed, with how many paths they match: none, every
/// thousandth (the only files with a `k`, a `w` and a `y`), all.
const PATTERNS: [(&str, usize); 3] = [("qz", 0), ("kwy", FILES / 1000), ("cratesrc", FILES)];

/// A throwaway project, removed on drop.
struct Project {
    root: PathBuf,
    _temp: tempfile::TempDir,
}

impl Project {
    /// `crates/<word>-<word>/src/<word>/<word>_<word>_<n>.rs`, every
    /// thousandth `.../kiwy_<n>.rs`.
    fn new() -> Project {
        let temp = tempfile::Builder::new()
            .prefix("pathlamp-files-budget-")
            .tempdir()
            .unwrap();
        let dir = temp.path().to_owned();
        fs::create_dir_all(dir.join(".git")).unwrap();
        let w = |n: usize| WORDS[n % WORDS.len()];
        for n in 0..FILES {
            let folder = dir.join(format!(
                "crates/{}-{}/src/{}",
                w(n % 7),
                w(7 + (n / 7) % 7),
                w(14 + (n / 49) % 14)
            ));
            if n < 7 * 7 * 14 {
                fs::create_dir_all(&folder).unwrap();
            }
            let name = if n % 1000 == 999 {
                format!("kiwy_{n:05}.rs")
            } else {
                format!("{}_{}_{n:05}.rs", w(n / 3), w(n / 5))
            };
            fs::write(folder.join(name), "").unwrap();
        }
        Project {
            root: fs::canonicalize(dir).unwrap(),
            _temp: temp,
        }
    }

    fn root(&self) -> String {
        self.root.to_string_lossy().into_owned()
    }
}

fn wait(session: &mut Session, answer: &Value) -> Value {
    let job = handle_job(answer)
        .unwrap_or_else(|| panic!("not a handle: {answer}"))
        .to_owned();
    session.wait_job(&job, Some(TIMEOUT)).unwrap()
}

#[test]
fn no_call_keeps_the_loop_longer_than_a_frame_with_the_list_at_its_cap() {
    let project = Project::new();
    let mut session = Session::new();
    let (woken, _wakes) = mpsc::channel();
    session.set_job_waker(move || {
        let _ = woken.send(());
    });
    let params =
        |pattern: &str| json!({"pattern": pattern, "path": project.root(), "limit": FILES});
    let started = session.dispatch("search.files", params("")).unwrap();
    let walked = wait(&mut session, &started);
    assert_eq!(walked["files"], FILES, "{}", walked["files"]);
    assert_eq!(walked["complete"], true);
    let build = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    // A busy machine can make any one call slow: the fastest of each
    // pattern's over some rounds counts. Wall time: a call that waited for
    // the scoring thread would keep the loop as long as one that scored.
    let round = || {
        PATTERNS.map(|(pattern, expected)| {
            let began = Instant::now();
            let answer = session.dispatch("search.files", params(pattern)).unwrap();
            let elapsed = began.elapsed();
            let done = if handle_job(&answer).is_some() {
                assert_eq!(answer["files"], FILES, "{answer}");
                wait(&mut session, &answer)
            } else {
                answer
            };
            let matches = done["matches"].as_array().unwrap().len();
            println!(
                "search.files: {:.1} ms in the loop for `{pattern}` over {FILES} paths, \
                 {matches} matches, {build}",
                elapsed.as_secs_f64() * 1000.0
            );
            assert_eq!(matches, expected, "`{pattern}`");
            assert_eq!(done["complete"], true);
            assert_eq!(done["files"], FILES);
            elapsed
        })
    };
    in_turns(1, round, |times| times.iter().all(|&took| took <= FRAME))
        .unwrap_or_else(|times| panic!("{PATTERNS:?} took {times:?}, over {FRAME:?}"));
    // A call cancels the scoring of an earlier call still running: the
    // slowest pattern, then another at once.
    let earlier = session
        .dispatch("search.files", params("cratesrc"))
        .unwrap();
    let later = session.dispatch("search.files", params("kwy")).unwrap();
    let job = handle_job(&earlier).unwrap();
    let status = session.dispatch("job.status", json!({"job": job})).unwrap();
    assert_eq!(status["state"], "cancelled", "{status}");
    assert_eq!(
        wait(&mut session, &later)["matches"]
            .as_array()
            .unwrap()
            .len(),
        FILES / 1000
    );
}
