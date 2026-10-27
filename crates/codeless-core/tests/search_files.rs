//! `search.files` through the dispatcher, in a session with a loop (a
//! job waker is set) over a throwaway project: `docs/architecture.md`,
//! `docs/command-api.md`, `src/main.rs`, and an ignored file and a
//! dotfile whose names would match. No test sleeps: a test waits on
//! the job, or on the waker the worker calls when it reports.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use codeless_command::{Event, code};
use codeless_core::Session;
use codeless_core::jobs::handle_job;
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);

/// A throwaway project, removed on drop.
struct Project(PathBuf);

impl Project {
    fn new() -> Project {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "cl-search-files-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join(".git")).unwrap();
        let project = Project(fs::canonicalize(dir).unwrap());
        project.write(".gitignore", "archive-ignored.md\n");
        project.write("archive-ignored.md", "ignored\n");
        project.write(".archive.md", "hidden\n");
        project.write("docs/architecture.md", "# Architecture\n");
        project.write("docs/command-api.md", "# Command API\n");
        project.write("src/main.rs", "fn main() {}\n");
        project
    }

    fn write(&self, file: &str, content: &str) {
        let path = self.0.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    /// `count` more files `bulk/f<n>.md`.
    fn fill(&self, count: usize) {
        let dir = self.0.join("bulk");
        fs::create_dir_all(&dir).unwrap();
        for n in 0..count {
            fs::write(dir.join(format!("f{n}.md")), "x\n").unwrap();
        }
    }

    fn path(&self, file: &str) -> String {
        self.0.join(file).to_string_lossy().into_owned()
    }

    fn root(&self) -> String {
        self.0.to_string_lossy().into_owned()
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A session with a loop: its waker reports each call.
fn looping() -> (Session, Receiver<()>) {
    let mut session = Session::new();
    let (woken, wakes) = mpsc::channel();
    session.set_job_waker(move || {
        let _ = woken.send(());
    });
    (session, wakes)
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

/// The final answer of the walk the answer `started` is the handle of.
fn waited(session: &mut Session, started: &Value) -> Value {
    let job = handle_job(started)
        .unwrap_or_else(|| panic!("not a handle: {started}"))
        .to_owned();
    session.wait_job(&job, Some(TIMEOUT)).unwrap()
}

fn paths(answer: &Value) -> Vec<&str> {
    answer["matches"]
        .as_array()
        .unwrap_or_else(|| panic!("no matches: {answer}"))
        .iter()
        .map(|m| m["path"].as_str().unwrap())
        .collect()
}

fn jobs_listed(session: &mut Session) -> usize {
    call(session, "job.list", json!({}))["jobs"]
        .as_array()
        .unwrap()
        .len()
}

#[test]
fn the_first_call_starts_the_walk_and_waiting_gives_the_complete_list() {
    let project = Project::new();
    let (mut session, _wakes) = looping();
    let started = call(
        &mut session,
        "search.files",
        json!({"pattern": "arch", "path": project.root()}),
    );
    assert_eq!(started["complete"], false, "{started}");
    assert_eq!(started["state"], "running", "{started}");
    assert!(started["job"].is_string(), "{started}");
    let done = waited(&mut session, &started);
    assert_eq!(paths(&done), ["docs/architecture.md"], "{done}");
    assert_eq!(done["complete"], true);
    assert_eq!(done["files"], 3);
    assert_eq!(done["capped"], false);
    assert_eq!(done["root"], project.root());
}

#[test]
fn the_ignored_file_and_the_dotfile_are_not_listed() {
    let project = Project::new();
    let (mut session, _wakes) = looping();
    let started = call(
        &mut session,
        "search.files",
        json!({"pattern": "", "path": project.root()}),
    );
    let done = waited(&mut session, &started);
    assert_eq!(
        paths(&done),
        ["docs/architecture.md", "docs/command-api.md", "src/main.rs"]
    );
}

#[test]
fn a_call_after_the_walk_answers_from_the_cache_with_no_new_job() {
    let project = Project::new();
    let (mut session, _wakes) = looping();
    let started = call(
        &mut session,
        "search.files",
        json!({"pattern": "arch", "path": project.root()}),
    );
    waited(&mut session, &started);
    let jobs = jobs_listed(&mut session);
    let again = call(
        &mut session,
        "search.files",
        json!({"pattern": "main", "path": project.root()}),
    );
    assert_eq!(jobs_listed(&mut session), jobs);
    assert_eq!(again["complete"], true, "{again}");
    assert!(again.get("job").is_none(), "{again}");
    assert!(again.get("state").is_none(), "{again}");
    assert_eq!(paths(&again), ["src/main.rs"]);
    assert_eq!(again["files"], 3);
}

#[test]
fn refresh_starts_a_new_walk() {
    let project = Project::new();
    let (mut session, _wakes) = looping();
    let started = call(
        &mut session,
        "search.files",
        json!({"pattern": "arch", "path": project.root()}),
    );
    waited(&mut session, &started);
    project.write("docs/archive.md", "new\n");
    let jobs = jobs_listed(&mut session);
    let refreshed = call(
        &mut session,
        "search.files",
        json!({"pattern": "arch", "path": project.root(), "refresh": true}),
    );
    assert_eq!(jobs_listed(&mut session), jobs + 1);
    assert_eq!(refreshed["state"], "running", "{refreshed}");
    let done = waited(&mut session, &refreshed);
    assert_eq!(done["files"], 4);
    assert!(paths(&done).contains(&"docs/archive.md"), "{done}");
}

#[test]
fn another_path_starts_a_new_walk_and_drops_the_old_list() {
    let project = Project::new();
    let (mut session, _wakes) = looping();
    let started = call(
        &mut session,
        "search.files",
        json!({"pattern": "", "path": project.root()}),
    );
    waited(&mut session, &started);
    let jobs = jobs_listed(&mut session);
    let other = call(
        &mut session,
        "search.files",
        json!({"pattern": "", "path": project.path("docs")}),
    );
    assert_eq!(jobs_listed(&mut session), jobs + 1);
    assert_eq!(other["state"], "running", "{other}");
    assert!(
        paths(&other).iter().all(|p| p.starts_with("docs/")),
        "{other}"
    );
    let done = waited(&mut session, &other);
    assert_eq!(done["files"], 2);
    let again = call(
        &mut session,
        "search.files",
        json!({"pattern": "", "path": project.path("docs")}),
    );
    assert_eq!(again["files"], 2);
    assert_eq!(again["complete"], true);
}

#[test]
fn each_matchs_positions_spell_out_the_pattern_in_its_path() {
    let project = Project::new();
    let (mut session, _wakes) = looping();
    for pattern in ["arch", "dcmd", "mrs", "doc"] {
        let started = call(
            &mut session,
            "search.files",
            json!({"pattern": pattern, "path": project.root(), "refresh": true}),
        );
        let done = waited(&mut session, &started);
        let matches = done["matches"].as_array().unwrap();
        assert!(!matches.is_empty(), "{pattern}: {done}");
        for found in matches {
            let path: Vec<char> = found["path"].as_str().unwrap().chars().collect();
            let spelled: String = found["positions"]
                .as_array()
                .unwrap()
                .iter()
                .map(|at| path[at.as_u64().unwrap() as usize])
                .collect();
            assert_eq!(spelled.to_lowercase(), pattern, "{found}");
            assert!(found["score"].is_i64(), "{found}");
        }
    }
}

#[test]
fn the_empty_pattern_lists_the_files_in_walk_order_with_no_positions() {
    let project = Project::new();
    let (mut session, _wakes) = looping();
    let started = call(
        &mut session,
        "search.files",
        json!({"pattern": "", "path": project.root()}),
    );
    let done = waited(&mut session, &started);
    assert_eq!(
        paths(&done),
        ["docs/architecture.md", "docs/command-api.md", "src/main.rs"]
    );
    for found in done["matches"].as_array().unwrap() {
        assert_eq!(found["positions"], json!([]), "{found}");
    }
}

#[test]
fn limit_caps_the_matches_and_zero_is_invalid() {
    let project = Project::new();
    let (mut session, _wakes) = looping();
    let started = call(
        &mut session,
        "search.files",
        json!({"pattern": "", "path": project.root(), "limit": 1}),
    );
    let done = waited(&mut session, &started);
    assert_eq!(paths(&done), ["docs/architecture.md"]);
    assert_eq!(done["files"], 3);
    let error = session
        .dispatch(
            "search.files",
            json!({"pattern": "", "path": project.root(), "limit": 0}),
        )
        .unwrap_err();
    assert_eq!(error.code(), code::INVALID_PARAMS);
}

#[test]
fn a_path_lists_only_the_files_under_it_relative_to_the_project_root() {
    let project = Project::new();
    let (mut session, _wakes) = looping();
    let started = call(
        &mut session,
        "search.files",
        json!({"pattern": "a", "path": project.path("docs")}),
    );
    let done = waited(&mut session, &started);
    let mut found = paths(&done);
    found.sort_unstable();
    assert_eq!(found, ["docs/architecture.md", "docs/command-api.md"]);
    assert_eq!(done["root"], project.root());
}

#[test]
fn a_path_that_does_not_exist_is_1001_and_a_file_is_1003() {
    let project = Project::new();
    let (mut session, _wakes) = looping();
    let error = session
        .dispatch(
            "search.files",
            json!({"pattern": "a", "path": project.path("nowhere")}),
        )
        .unwrap_err();
    assert_eq!(error.code(), code::NOT_FOUND);
    assert_eq!(error.kind(), "search.root_not_found");
    let error = session
        .dispatch(
            "search.files",
            json!({"pattern": "a", "path": project.path("src/main.rs")}),
        )
        .unwrap_err();
    assert_eq!(error.code(), code::NOT_PERMITTED);
    assert_eq!(error.kind(), "search.not_a_directory");
}

#[test]
fn a_session_with_no_loop_walks_at_once_and_answers_complete_with_no_job() {
    let project = Project::new();
    let mut session = Session::new();
    let jobs = jobs_listed(&mut session);
    let answer = call(
        &mut session,
        "search.files",
        json!({"pattern": "arch", "path": project.root()}),
    );
    assert_eq!(jobs_listed(&mut session), jobs);
    assert_eq!(answer["complete"], true, "{answer}");
    assert!(answer.get("job").is_none(), "{answer}");
    assert_eq!(paths(&answer), ["docs/architecture.md"]);
    assert_eq!(answer["files"], 3);
}

/// The events of `search.*` until `search.finished`, collecting each
/// time the worker wakes the loop.
fn until_finished(
    session: &mut Session,
    wakes: &Receiver<()>,
    events: &Receiver<Event>,
) -> Vec<Event> {
    let mut seen = Vec::new();
    loop {
        wakes
            .recv_timeout(TIMEOUT)
            .expect("the worker wakes the loop");
        session.collect_jobs();
        for event in events.try_iter() {
            let last = event.name == "search.finished";
            seen.push(event);
            if last {
                return seen;
            }
        }
    }
}

#[test]
fn the_walk_reports_batches_of_paths_before_search_finished() {
    let project = Project::new();
    let (mut session, wakes) = looping();
    let events = session.registry().bus().subscribe("search.*");
    let started = call(
        &mut session,
        "search.files",
        json!({"pattern": "", "path": project.root()}),
    );
    let job = handle_job(&started).unwrap().to_owned();
    let seen = until_finished(&mut session, &wakes, &events);
    let (finished, progressed) = seen.split_last().unwrap();
    assert_eq!(finished.data["job"], job.as_str());
    assert_eq!(finished.data["state"], "done");
    assert!(!progressed.is_empty());
    let mut batch = Vec::new();
    for event in progressed {
        assert_eq!(event.name, "search.progressed");
        assert_eq!(event.data["job"], job.as_str());
        let paths = event.data["progress"]["batch"].as_array().unwrap();
        assert!(!paths.is_empty(), "{}", event.data);
        batch.extend(paths.iter().cloned());
    }
    assert_eq!(
        batch,
        [
            json!("docs/architecture.md"),
            json!("docs/command-api.md"),
            json!("src/main.rs")
        ]
    );
    assert_eq!(progressed.last().unwrap().data["progress"]["files"], 3);
}

/// The `search.progressed` events of a walk of `project`, and the
/// paths they report.
fn progress_of(project: &Project) -> Vec<Vec<String>> {
    let (mut session, wakes) = looping();
    let events = session.registry().bus().subscribe("search.*");
    call(
        &mut session,
        "search.files",
        json!({"pattern": "", "path": project.root()}),
    );
    let seen = until_finished(&mut session, &wakes, &events);
    seen.iter()
        .filter(|event| event.name == "search.progressed")
        .map(|event| {
            event.data["progress"]["batch"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| p.as_str().unwrap().to_owned())
                .collect()
        })
        .collect()
}

#[test]
fn a_walk_of_two_thousand_files_reports_a_few_batches_of_at_most_500_paths() {
    let project = Project::new();
    project.fill(1_997);
    let batches = progress_of(&project);
    assert_eq!(batches.iter().map(Vec::len).sum::<usize>(), 2_000);
    assert!(
        batches.iter().all(|batch| batch.len() <= 500),
        "{batches:?}"
    );
    // 500 paths fill a batch: four of them at least, and not one event
    // for each path or for each step of the walk.
    assert!(batches.iter().any(|batch| batch.len() == 500));
    assert!(batches.len() <= 12, "{} batches", batches.len());
}

#[test]
fn a_slow_walk_reports_what_it_has_listed_without_waiting_for_500_paths() {
    // Many directories take the walk longer than 50 ms; the files among
    // them are fewer than 500 and are reported while it runs.
    let project = Project::new();
    for n in 0..60_000 {
        let dir = project.0.join(format!("dirs/d{n:05}"));
        fs::create_dir_all(&dir).unwrap();
        if n % 600 == 0 {
            fs::write(dir.join("note.md"), "x\n").unwrap();
        }
    }
    let batches = progress_of(&project);
    assert_eq!(batches.iter().map(Vec::len).sum::<usize>(), 103);
    assert!(batches.len() >= 2, "{batches:?}");
}

/// The answer to a second call, from the list a first call walked.
fn second_answer(project: &Project) -> Value {
    let (mut session, _wakes) = looping();
    let started = call(
        &mut session,
        "search.files",
        json!({"pattern": "", "path": project.root()}),
    );
    waited(&mut session, &started);
    call(
        &mut session,
        "search.files",
        json!({"pattern": "f1", "path": project.root()}),
    )
}

#[test]
fn a_list_of_exactly_2000_files_is_scored_in_the_call() {
    let project = Project::new();
    project.fill(1_997);
    let answer = second_answer(&project);
    assert_eq!(answer["files"], 2_000);
    assert!(answer["job"].is_null(), "{answer}");
    assert_eq!(answer["complete"], true);
    assert!(!paths(&answer).is_empty());
}

#[test]
fn a_list_of_2001_files_is_scored_by_a_job_of_its_own() {
    let project = Project::new();
    project.fill(1_998);
    let answer = second_answer(&project);
    assert_eq!(answer["files"], 2_001);
    assert!(answer["job"].is_string(), "{answer}");
    assert_eq!(answer["matches"], json!([]));
}
