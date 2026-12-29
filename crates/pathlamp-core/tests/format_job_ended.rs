//! A formatting job that was cancelled or failed leaves no plan, and a
//! new text, a new opening and another `format.max_line` get a job of
//! their own.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};

use pathlamp_core::{Format, Looked, Session};
use serde_json::json;

/// A gate a held worker waits at until the test opens it.
#[derive(Clone, Default)]
struct Gate(Arc<(Mutex<bool>, Condvar)>);

impl Gate {
    fn wait(&self) {
        let (open, changed) = &*self.0;
        let mut open = open.lock().unwrap();
        while !*open {
            open = changed.wait(open).unwrap();
        }
    }

    fn open(&self) {
        let (open, changed) = &*self.0;
        *open.lock().unwrap() = true;
        changed.notify_all();
    }
}

/// More than `INLINE_BYTES` (256 KiB) on one line.
fn large_one_line() -> String {
    let items: Vec<String> = (0..12_000)
        .map(|n| format!("{{\"id\":{n},\"label\":\"item {n}\"}}"))
        .collect();
    format!("[{}]\n", items.join(","))
}

fn max_line(session: &mut Session, value: u64) {
    session
        .dispatch(
            "config.set",
            json!({"name": "format.max_line", "value": value}),
        )
        .unwrap();
}

fn pending(format: Format) -> String {
    match format {
        Format::Pending { job, .. } => job,
        other => panic!("not pending: {other:?}"),
    }
}

#[derive(Clone, Copy, Debug)]
enum End {
    Cancel,
    Fail,
}

struct Ended {
    session: Session,
    job: String,
    path: String,
    _dir: tempfile::TempDir,
}

/// A large document whose first job ended as `end` says; a job after it
/// succeeds.
fn ended(end: End) -> Ended {
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-format-ended-")
        .tempdir()
        .unwrap();
    let path = dir.path().join("big.json");
    std::fs::write(&path, large_one_line()).unwrap();
    let path = std::fs::canonicalize(path)
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let mut session = Session::new();
    let gate = Gate::default();
    let at = gate.clone();
    let fails = AtomicBool::new(matches!(end, End::Fail));
    session.hold_formatting(move || {
        at.wait();
        assert!(
            !fails.swap(false, Ordering::SeqCst),
            "the test fails this job"
        );
    });
    max_line(&mut session, 1_048_576);
    session.dispatch("doc.open", json!({"path": path})).unwrap();
    let job = pending(session.format());
    match end {
        End::Cancel => {
            session.dispatch("job.cancel", json!({"job": job})).unwrap();
            gate.open();
        }
        End::Fail => {
            gate.open();
            // Its error is the job's.
            assert!(session.wait_job(&job, None).is_err());
        }
    }
    Ended {
        session,
        job,
        path,
        _dir: dir,
    }
}

/// The next answer is a job other than the first, and its plan comes.
fn a_new_job_makes_the_plan(ended: &mut Ended, end: End) {
    let job = pending(ended.session.format());
    assert_ne!(job, ended.job, "{end:?}");
    ended.session.wait_job(&job, None).unwrap();
    assert!(
        matches!(ended.session.format(), Format::Ready(_)),
        "{end:?}"
    );
}

#[test]
fn a_job_that_was_cancelled_or_failed_leaves_no_plan() {
    for end in [End::Cancel, End::Fail] {
        let mut ended = ended(end);
        ended.session.collect_jobs();
        assert!(
            !matches!(ended.session.format(), Format::Ready(_)),
            "{end:?}"
        );
    }
}

#[test]
fn a_new_text_gets_a_job_of_its_own() {
    for end in [End::Cancel, End::Fail] {
        let mut ended = ended(end);
        std::fs::write(&ended.path, format!("{}\n", large_one_line())).unwrap();
        ended.session.dispatch("doc.reload", json!({})).unwrap();
        a_new_job_makes_the_plan(&mut ended, end);
    }
}

#[test]
fn a_new_opening_gets_a_job_of_its_own() {
    for end in [End::Cancel, End::Fail] {
        let mut ended = ended(end);
        ended.session.dispatch("doc.close", json!({})).unwrap();
        let params = json!({"path": ended.path});
        ended.session.dispatch("doc.open", params).unwrap();
        a_new_job_makes_the_plan(&mut ended, end);
    }
}

#[test]
fn another_max_line_gets_a_job_of_its_own() {
    for end in [End::Cancel, End::Fail] {
        let mut ended = ended(end);
        max_line(&mut ended.session, 2_097_152);
        a_new_job_makes_the_plan(&mut ended, end);
    }
}

fn formatting_jobs(session: &mut Session) -> usize {
    let list = session.dispatch("job.list", json!({})).unwrap();
    let jobs = list["jobs"].as_array().unwrap().iter();
    jobs.filter(|job| job["command"] == "doc.format").count()
}

#[test]
fn a_look_says_that_the_job_ended_and_starts_none() {
    for end in [End::Cancel, End::Fail] {
        let mut ended = ended(end);
        for _ in 0..2 {
            let looked = ended.session.look_at_format();
            assert!(matches!(looked, Looked::Ended), "{end:?}: {looked:?}");
        }
        assert_eq!(formatting_jobs(&mut ended.session), 1, "{end:?}");
        max_line(&mut ended.session, 2_097_152);
        let looked = ended.session.look_at_format();
        assert!(matches!(looked, Looked::Unknown), "{end:?}: {looked:?}");
        assert_eq!(formatting_jobs(&mut ended.session), 1, "{end:?}");
    }
}
