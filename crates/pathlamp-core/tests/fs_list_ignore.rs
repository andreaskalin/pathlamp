//! `fs.list` with `ignore=true` is a job: what a project's ignore files
//! hold does not hold the main loop, and the job can be cancelled between
//! two entries. Without `ignore` it answers at once, as before. A hook that
//! the job calls at each entry holds it here, so no test measures time.
//! Story list-rules-beside-the-loop.

use std::fs;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use pathlamp_core::Session;
use pathlamp_core::jobs::handle_job;
use serde_json::{Value, json};

/// Far longer than anything here takes, so that a fault ends a test.
const LONG: Duration = Duration::from_secs(60);

/// A directory of four entries in name order, of which its `.gitignore`
/// leaves out `b.log`, and a directory below.
fn directory() -> (tempfile::TempDir, PathBuf) {
    let temp = tempfile::Builder::new()
        .prefix("pathlamp-fs-list-ignore-")
        .tempdir()
        .unwrap();
    let dir = pathlamp_platform::paths::canonicalize(temp.path()).unwrap();
    fs::write(dir.join(".gitignore"), "*.log\n").unwrap();
    for name in ["a.md", "b.log", "c.md"] {
        fs::write(dir.join(name), "text\n").unwrap();
    }
    fs::create_dir(dir.join("sub")).unwrap();
    (temp, dir)
}

/// The job at each of its entries: it says that it is there, and goes on
/// when it is let.
struct Gate {
    came: Receiver<()>,
    go_on: Sender<()>,
}

impl Gate {
    /// Before each entry of the lists of `session`.
    fn of(session: &mut Session) -> Gate {
        let ((said, came), (go_on, let_on)) = (mpsc::channel(), mpsc::channel());
        let ends = Arc::new(Mutex::new((said, let_on)));
        session.hold_list(move || {
            let ends = ends.lock().unwrap();
            // A test that is over holds nothing.
            let _ = ends.0.send(());
            let _ = ends.1.recv_timeout(LONG);
        });
        Gate { came, go_on }
    }

    #[track_caller]
    fn is_reached(&self) {
        self.came.recv_timeout(LONG).expect("a job at the gate");
    }
}

fn list(session: &mut Session, params: Value) -> Value {
    session.dispatch("fs.list", params).unwrap()
}

#[track_caller]
fn job_of(handle: &Value) -> String {
    let job = handle_job(handle).unwrap_or_else(|| panic!("no job: {handle}"));
    assert_eq!(*handle, json!({"job": job, "state": "running"}));
    job.to_owned()
}

fn names(result: &Value) -> Vec<&str> {
    let entries = result["entries"].as_array().unwrap().iter();
    entries
        .map(|entry| entry["name"].as_str().unwrap())
        .collect()
}

#[test]
fn the_loop_answers_while_a_list_waits_at_its_first_entry() {
    let (_temp, dir) = directory();
    let mut session = Session::new();
    let gate = Gate::of(&mut session);
    let handle = list(&mut session, json!({"path": dir, "ignore": true}));
    let job = job_of(&handle);
    gate.is_reached();
    let stat = session.dispatch("fs.stat", json!({"path": dir.join("a.md")}));
    assert_eq!(stat.unwrap()["name"], "a.md");
    let status = session.dispatch("job.status", json!({ "job": job }));
    assert_eq!(status.unwrap()["state"], "running");
    drop(gate);
    let result = session.wait_job(&job, Some(LONG)).unwrap();
    assert_eq!(names(&result), ["sub", "a.md", "c.md"]);
}

/// Each entry is the same as without the rules, in each order.
#[test]
fn a_job_lists_what_the_command_lists_but_for_what_the_rules_leave_out() {
    let (_temp, dir) = directory();
    let mut session = Session::new();
    for hidden in [false, true] {
        for sort in ["name", "size", "mtime", "kind"] {
            let mut params = json!({"path": dir, "hidden": hidden, "sort": sort});
            let mut expected = list(&mut session, params.clone());
            let entries = expected["entries"].as_array_mut().unwrap();
            entries.retain(|entry| entry["name"] != "b.log");
            params["ignore"] = json!(true);
            let job = job_of(&list(&mut session, params));
            let result = session.wait_job(&job, Some(LONG)).unwrap();
            assert_eq!(result, expected, "hidden={hidden} sort={sort}");
        }
    }
}

/// The entries that the rules leave out are counted as well.
#[test]
fn a_cancelled_list_comes_to_no_further_entry() {
    let (_temp, dir) = directory();
    fs::write(dir.join(".gitignore"), "*\n").unwrap();
    let mut session = Session::new();
    let gate = Gate::of(&mut session);
    let job = job_of(&list(&mut session, json!({"path": dir, "ignore": true})));
    // The directory itself, and then two of what is in it.
    for _ in 0..2 {
        gate.is_reached();
        gate.go_on.send(()).unwrap();
    }
    gate.is_reached();
    let cancelled = session.dispatch("job.cancel", json!({ "job": job }));
    assert_eq!(cancelled.unwrap()["state"], "cancelled");
    // The job has the only sender that is left, until it has ended.
    session.hold_list(|| {});
    gate.go_on.send(()).unwrap();
    let further = gate.came.recv_timeout(LONG);
    assert_eq!(further, Err(mpsc::RecvTimeoutError::Disconnected));
    let error = session.wait_job(&job, Some(LONG)).unwrap_err();
    assert_eq!((error.code(), error.kind()), (1005, "job.cancelled"));
}

#[test]
fn guard_an_error_of_the_path_is_the_commands_own_and_starts_no_job() {
    let (_temp, dir) = directory();
    let mut session = Session::new();
    for (path, code) in [("nothing", 1001), ("a.md", 1003)] {
        for ignore in [false, true] {
            let params = json!({"path": dir.join(path), "ignore": ignore});
            let error = session.dispatch("fs.list", params).unwrap_err();
            assert_eq!(error.code(), code, "{path} ignore={ignore}");
        }
    }
    let jobs = session.dispatch("job.list", json!({})).unwrap();
    assert_eq!(jobs["jobs"], json!([]), "{jobs}");
}

#[test]
fn guard_a_list_without_the_rules_is_no_job() {
    let (_temp, dir) = directory();
    let mut session = Session::new();
    for params in [json!({"path": dir}), json!({"path": dir, "ignore": false})] {
        let result = list(&mut session, params);
        assert_eq!(handle_job(&result), None);
        assert_eq!(names(&result), ["sub", "a.md", "b.log", "c.md"]);
    }
}

static TOLD: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// The lines told since the last call that say only how many files there
/// are more.
fn sums() -> Vec<String> {
    let mut told = std::mem::take(&mut *TOLD.lock().unwrap());
    told.retain(|line| line.ends_with(" left out") && line.contains(" more file"));
    told
}

/// Ten files left out are named in a session, and the others counted when
/// no job reads more of them: not while a list still does.
#[test]
fn how_many_more_files_are_left_out_is_said_when_the_list_has_ended() {
    let temp = tempfile::Builder::new()
        .prefix("pathlamp-fs-list-more-")
        .tempdir()
        .unwrap();
    let root = pathlamp_platform::paths::canonicalize(temp.path()).unwrap();
    fs::create_dir(root.join(".git")).unwrap();
    let mut dir = root;
    for _ in 0..13 {
        dir.push("d");
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join(".gitignore"), vec![b'#'; (1 << 20) + 1]).unwrap();
    }
    let mut session = Session::new();
    session.set_left_out_teller(|line| TOLD.lock().unwrap().push(line.to_owned()));
    let gate = Gate::of(&mut session);
    let job = job_of(&list(&mut session, json!({"path": dir, "ignore": true})));
    // At the second entry the files of all the directories have been read.
    gate.is_reached();
    gate.go_on.send(()).unwrap();
    gate.is_reached();
    session
        .dispatch("fs.stat", json!({ "path": dir }))
        .unwrap();
    assert_eq!(sums(), [""; 0], "while the list goes on");
    drop(gate);
    session.wait_job(&job, Some(LONG)).unwrap();
    session
        .dispatch("fs.stat", json!({ "path": dir }))
        .unwrap();
    assert_eq!(sums(), ["3 more files are left out"]);
}
