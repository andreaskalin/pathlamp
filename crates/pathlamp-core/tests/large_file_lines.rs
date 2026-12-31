//! The lines that a program prints (`stdout = "commands"`) and a large file
//! that is parsed beside the loop: each waits until the document is parsed,
//! as the next request on a connection does, and the loop goes on (release
//! 5, programs-wait-for-a-large-file).
#![cfg(unix)]

mod large_file_common;
mod large_file_programs_common;

use std::sync::atomic::Ordering;
use std::sync::mpsc::{self, Receiver};

use large_file_common::*;
use large_file_programs_common::*;
use serde_json::{Value, json};

/// A large file, two small ones, and a reader with commands of its own.
struct Desk {
    project: Project,
    reader: Reader,
    big: String,
    other: String,
    /// A message for each worker that has ended.
    woken: Receiver<()>,
    _programs: Programs,
}

/// `user.<name>` prints the lines that `commands` gives it, of the paths of
/// the large file and of the other.
fn desk(commands: impl Fn(&str, &str) -> Vec<(&'static str, Vec<String>)>) -> Desk {
    let project = Project::new();
    project.file("small.md", "# Small\n");
    let big = project.file("big.md", &markdown());
    let other = project.path("other.md");
    let programs = Programs::new();
    let config: String = commands(&big, &other)
        .into_iter()
        .map(|(name, lines)| {
            let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
            command(name, &programs.printing(name, &lines), COMMANDS)
        })
        .collect();
    let mut reader = programs.reader(&config);
    let (wake, woken) = mpsc::channel();
    reader.session.set_job_waker(move || {
        let _ = wake.send(());
    });
    Desk {
        project,
        reader,
        big,
        other,
        woken,
        _programs: programs,
    }
}

impl Desk {
    /// Runs `user.<name>`; its job.
    fn start(&mut self, name: &str) -> String {
        let handle = self.reader.call(&format!("user.{name}"), json!({}));
        handle["job"].as_str().unwrap().to_owned()
    }

    /// Runs `user.<name>`, whose program is the only worker that can end, and
    /// takes in what it printed; its job.
    fn printed(&mut self, name: &str) -> String {
        let job = self.start(name);
        self.woken.recv_timeout(WATCHDOG).unwrap();
        self.reader.session.collect_jobs();
        job
    }

    fn is_open(&mut self, path: &str) -> bool {
        self.reader.ask("doc.info", json!({ "path": path })).is_ok()
    }

    fn status(&mut self, job: &str) -> Value {
        self.reader.call("job.status", json!({ "job": job }))
    }

    /// The job, which has ended, ran `ran` lines and none failed.
    #[track_caller]
    fn all_ran(&mut self, job: &str, ran: usize) {
        let status = self.status(job);
        assert_eq!(status["state"], "done", "{status}");
        let commands = &status["result"]["commands"];
        assert_eq!(*commands, json!({"ran": ran, "failed": []}));
        assert_eq!(status["result"]["exit"], 0, "{status}");
    }

    /// The files opened and exchanged or reloaded since the last call.
    fn told(&mut self) -> Vec<String> {
        let events = self.reader.every_event().into_iter();
        let events = events.filter(|e| ["doc.opened", "doc.reloaded"].contains(&&*e.name));
        events
            .map(|event| {
                let path = event.data["path"].as_str().unwrap();
                format!("{} {}", event.name, path.rsplit('/').next().unwrap())
            })
            .collect()
    }
}

/// `user.x`, which opens the large file by `opening` and then the other.
fn two_lines(opening: &'static str) -> Desk {
    desk(move |big, other| {
        let first = format!("{opening} path='{big}'");
        vec![("x", vec![first, open_line(other)])]
    })
}

#[test]
fn the_line_after_one_that_opens_a_large_file_waits_until_it_is_parsed() {
    for opening in ["doc.open", "nav.goto"] {
        let mut desk = two_lines(opening);
        let job = desk.printed("x");
        desk.reader.turn_often();
        assert_eq!(desk.told(), ["doc.opened big.md"], "{opening}");
        assert_eq!(desk.status(&job)["state"], "running", "{opening}");
        desk.reader.release();
        let after = ["doc.reloaded big.md", "doc.opened other.md"];
        assert_eq!(desk.told(), after, "{opening}");
        desk.all_ran(&job, 2);
    }
}

/// The reader opened it, and the program ends before it is parsed.
#[test]
fn the_first_line_waits_for_the_file_that_is_being_read() {
    let mut desk = desk(|_, other| vec![("x", vec![open_line(other)])]);
    let big = desk.big.clone();
    desk.reader.open(&big);
    let job = desk.printed("x");
    desk.reader.turn_often();
    assert_eq!(desk.told(), ["doc.opened big.md"]);
    desk.reader.release();
    let after = ["doc.reloaded big.md", "doc.opened other.md"];
    assert_eq!(desk.told(), after);
    desk.all_ran(&job, 1);
}

/// So whoever waits for the job finds the document parsed.
#[test]
fn the_job_ends_when_the_file_that_the_last_line_opened_is_parsed() {
    let mut desk = desk(|big, _| vec![("x", vec![open_line(big)])]);
    let job = desk.printed("x");
    assert_eq!(desk.status(&job)["state"], "running");
    desk.reader.release();
    desk.all_ran(&job, 1);
    let ended = desk.reader.session.wait_job(&job, Some(WATCHDOG));
    assert_eq!(ended.unwrap()["commands"]["ran"], 1);
}

/// Nothing it did needs the document, whatever the reader has open.
#[test]
fn a_program_that_prints_no_line_does_not_wait() {
    // Its output is one blank line.
    let mut desk = desk(|_, _| vec![("x", vec![])]);
    let big = desk.big.clone();
    desk.reader.open(&big);
    let job = desk.printed("x");
    assert_reading(&desk.reader.info(&big));
    desk.all_ran(&job, 0);
}

/// Commands and keys are answered meanwhile, and move the reader.
#[test]
fn the_loop_goes_on_while_lines_wait() {
    let mut desk = desk(|big, _| {
        let line = |line: usize| format!("nav.goto path='{big}' line={line}");
        vec![("x", vec![line(3), line(9)])]
    });
    desk.printed("x");
    let small = desk.project.path("small.md");
    desk.reader.open(&small);
    let info = desk.reader.call("doc.info", json!({}));
    assert_eq!(info["path"], json!(small));
    desk.reader.release();
    let info = desk.reader.call("session.info", json!({}));
    assert_eq!(info["location"]["pos"]["line"], 9, "{info}");
    assert_eq!(info["location"]["path"], json!(desk.big));
}

#[test]
fn a_file_that_is_closed_ends_the_wait() {
    let mut desk = two_lines("doc.open");
    let job = desk.printed("x");
    desk.reader.call("doc.close", json!({}));
    assert!(desk.is_open(&desk.other.clone()));
    desk.all_ran(&job, 2);
}

#[test]
fn a_parse_that_fails_ends_the_wait() {
    let mut desk = two_lines("doc.open");
    let job = desk.printed("x");
    desk.reader.broken.store(true, Ordering::SeqCst);
    desk.reader.release();
    assert!(desk.is_open(&desk.other.clone()));
    desk.all_ran(&job, 2);
}

#[test]
fn a_parse_that_is_cancelled_ends_the_wait() {
    let mut desk = two_lines("doc.open");
    let job = desk.printed("x");
    let read = desk.reader.jobs(READ)[0].0.clone();
    desk.reader.call("job.cancel", json!({ "job": read }));
    assert!(desk.is_open(&desk.other.clone()));
    desk.all_ran(&job, 2);
}

/// The lines that are left do not run.
#[test]
fn a_program_whose_job_is_cancelled_waits_no_more() {
    let mut desk = two_lines("doc.open");
    let job = desk.printed("x");
    desk.reader.call("job.cancel", json!({ "job": job }));
    desk.reader.release();
    desk.reader.turn_often();
    assert_eq!(desk.told(), ["doc.opened big.md", "doc.reloaded big.md"]);
    assert_eq!(desk.status(&job)["state"], "cancelled");
}

/// Two programs that wait for one file go on one after the other, each
/// with all its lines, in the order they began to wait.
#[test]
fn two_programs_that_wait_do_not_mix_their_lines() {
    let mut desk = desk(|big, other| {
        let mark = |name: &str| format!("mark.set name={name} path='{other}' line=1");
        let first = vec![open_line(big), open_line(other), mark("A")];
        let small = other.replace("other.md", "small.md");
        vec![("x", first), ("y", vec![open_line(&small)])]
    });
    let jobs = [desk.printed("x"), desk.printed("y")];
    desk.reader.turn_often();
    assert_eq!(desk.told(), ["doc.opened big.md"]);
    desk.reader.release();
    let after = [
        "doc.reloaded big.md",
        "doc.opened other.md",
        "doc.opened small.md",
    ];
    assert_eq!(desk.told(), after);
    desk.all_ran(&jobs[0], 3);
    desk.all_ran(&jobs[1], 1);
}

/// One whose document is ready does not wait for another program.
#[test]
fn a_program_that_waits_does_not_hold_another() {
    let mut desk = desk(|big, other| {
        let small = other.replace("other.md", "small.md");
        let first = vec![open_line(big), open_line(&small)];
        vec![("x", first), ("y", vec!["rpc.ping".to_owned()])]
    });
    let first = desk.printed("x");
    let other = desk.other.clone();
    desk.reader.open(&other);
    let second = desk.start("y");
    desk.reader.settle("user.y");
    desk.all_ran(&second, 1);
    assert_eq!(desk.status(&first)["state"], "running");
    desk.reader.release();
    desk.all_ran(&first, 2);
}

/// `doc.reload` is waited for as on a socket: a job that ran already may
/// have the text from before, so the next one counts.
#[test]
fn the_line_after_a_reload_of_a_large_file_waits_for_the_new_text() {
    let mut desk = desk(|_, other| vec![("x", vec!["doc.reload".to_owned(), open_line(other)])]);
    let big = desk.big.clone();
    // Whole, at its second revision, and read again by a job that is held.
    desk.reader.open(&big);
    desk.reader.gate.release(1);
    desk.reader.settle(READ);
    desk.told();
    while desk.woken.try_recv().is_ok() {}
    desk.reader.call("doc.reload", json!({}));
    let job = desk.printed("x");
    desk.reader.turn_often();
    assert_eq!(desk.told(), [""; 0]);
    desk.reader.gate.release(1);
    desk.reader.until("the first reload", |reader| {
        reader.info(&big)["revision"] == 3
    });
    assert_eq!(desk.told(), ["doc.reloaded big.md"]);
    desk.reader.release();
    let after = ["doc.reloaded big.md", "doc.opened other.md"];
    assert_eq!(desk.told(), after);
    desk.all_ran(&job, 2);
}

/// What the lines of a hook do after a wait is the hook's still.
#[test]
fn a_hook_whose_lines_waited_does_not_run_for_what_they_did() {
    let programs = Programs::new();
    let project = Project::new();
    let big = project.file("big.md", &markdown());
    let small = project.file("small.md", "# Small\n");
    let lines = [open_line(&big), open_line(&project.path("other.md"))];
    let program = programs.printing("open", &[&lines[0], &lines[1]]);
    let mut reader = programs.reader(&hook("doc.opened", &program, COMMANDS));
    reader.open(&small);
    reader.until("the first line", |reader| {
        reader.ask("doc.info", json!({ "path": big })).is_ok()
    });
    let other = json!({"path": project.path("other.md")});
    assert!(reader.ask("doc.info", other.clone()).is_err(), "it waits");
    reader.release();
    reader.settle("hook:doc.opened");
    reader.turn_often();
    reader.call("doc.info", other);
    assert_eq!(reader.states("hook:doc.opened").len(), 1);
}
