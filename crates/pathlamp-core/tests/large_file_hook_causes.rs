//! A hook does not run for what it caused, also when a job parses the large
//! file that its line reloaded or opened and the event comes with the end of
//! that job; and a reload that somebody else asked for too still runs it
//! (release 5, programs-wait-for-a-large-file).
#![cfg(unix)]

mod large_file_common;
mod large_file_programs_common;

use std::fs;
use std::time::Instant;

use large_file_common::*;
use large_file_programs_common::*;
use pathlamp_core::jobs::State;
use serde_json::json;

const RELOADED: &str = "hook:doc.reloaded";
const CLOSED: &str = "hook:doc.closed";
const OPENED: &str = "hook:doc.opened";

/// More runs than any of these tests has when a hook does not run itself.
const ENDLESS: usize = 8;

fn reload_line(path: &str) -> String {
    format!("doc.reload path='{path}'")
}

/// A small file and a large one: both are to give the same.
fn sizes() -> [String; 2] {
    ["# Small\n".to_owned(), markdown()]
}

impl Reader {
    /// How often the hook that runs as `hook` has run.
    fn runs(&mut self, hook: &str) -> usize {
        self.jobs(hook).len()
    }

    /// Turns the loop until no hook and no reading runs, or the hooks run
    /// without end.
    fn until_quiet(&mut self) {
        let give_up = Instant::now() + WATCHDOG;
        loop {
            self.session.collect_jobs();
            // One look at all of them: a command to ask for the jobs turns
            // the loop too, and a hook may start between two of those.
            let jobs = self.session.jobs_as_known();
            let hooks = [RELOADED, CLOSED, OPENED];
            let quiet = !jobs.iter().any(|(_, command, state)| {
                *state == State::Running && (command == READ || hooks.contains(&&**command))
            });
            let runs = |hook: &str| jobs.iter().filter(|(_, of, _)| of == hook).count();
            if quiet || hooks.iter().any(|hook| runs(hook) >= ENDLESS) {
                return;
            }
            assert!(Instant::now() < give_up, "never quiet");
            std::thread::yield_now();
        }
    }

    fn reload(&mut self, path: &str) {
        self.call("doc.reload", json!({ "path": path }));
    }
}

/// The file `big.md` with `text`, open and parsed, and a reader whose hooks
/// are `hooks`, given its path and that of `other.md`.
fn parsed(text: &str, hooks: impl Fn(&Programs, &str, &str) -> String) -> Parsed {
    let project = Project::new();
    let big = project.file("big.md", text);
    let programs = Programs::new();
    let config = hooks(&programs, &big, &project.path("other.md"));
    let mut reader = programs.reader(&config);
    reader.open(&big);
    reader.gate.release(1);
    reader.settle(READ);
    let runs = reader.runs(RELOADED);
    assert_eq!(runs, 0, "the exchange is no reload");
    Parsed {
        reader,
        big,
        project,
        programs,
    }
}

struct Parsed {
    reader: Reader,
    big: String,
    project: Project,
    programs: Programs,
}

#[test]
fn a_hook_on_reloads_that_reloads_the_file_runs_once() {
    for text in sizes() {
        let mut case = parsed(&text, |programs, big, _| {
            let program = programs.printing("again", &[&reload_line(big)]);
            hook("doc.reloaded", &program, COMMANDS)
        });
        case.reader.gate.open();
        case.reader.reload(&case.big);
        case.reader.until_quiet();
        assert_eq!(case.reader.runs(RELOADED), 1, "{} bytes", text.len());
    }
}

/// The hook on reloads closes a file, and that on closings reloads.
#[test]
fn a_reload_through_a_second_hook_is_the_first_one_s_too() {
    for text in sizes() {
        let mut case = parsed(&text, |programs, big, other| {
            let close = format!("doc.close path='{other}'");
            let first = programs.printing("first", &[&open_line(other), &close]);
            let second = programs.printing("second", &[&reload_line(big)]);
            hook("doc.reloaded", &first, COMMANDS) + &hook("doc.closed", &second, COMMANDS)
        });
        case.reader.gate.open();
        case.reader.reload(&case.big);
        case.reader.until_quiet();
        let runs = [RELOADED, CLOSED].map(|hook| case.reader.runs(hook));
        assert_eq!(runs, [1, 1], "{} bytes", text.len());
    }
}

/// The hook on openings opens a file and closes it, and that on closings
/// opens it again.
#[test]
fn an_opening_through_a_second_hook_is_the_first_one_s_too() {
    for text in sizes() {
        let project = Project::new();
        let big = project.file("big.md", &text);
        let programs = Programs::new();
        let close = format!("doc.close path='{big}'");
        let first = programs.printing("first", &[&open_line(&big), &close]);
        let second = programs.printing("second", &[&open_line(&big)]);
        let config = hook("doc.opened", &first, COMMANDS) + &hook("doc.closed", &second, COMMANDS);
        let mut reader = programs.reader(&config);
        reader.gate.open();
        reader.open(&project.path("other.md"));
        reader.until_quiet();
        let runs = [OPENED, CLOSED].map(|hook| reader.runs(hook));
        assert_eq!(runs, [1, 1], "{} bytes", text.len());
    }
}

/// A reload that a reader or the watcher asks for while the hook's own is
/// read is made after it, and runs the hook.
#[test]
fn a_change_while_the_hook_s_reload_is_read_runs_the_hook_once() {
    let mut case = parsed(&markdown(), |programs, big, _| {
        let program = programs.printing("again", &[&reload_line(big)]);
        hook("doc.reloaded", &program, COMMANDS)
    });
    let reader = &mut case.reader;
    reader.reload(&case.big);
    reader.gate.release(1);
    // The hook's line has its reload read, by the third job.
    reader.until("the hook's reload", |reader| reader.gate.arrived() == 3);
    case.project
        .file("big.md", &format!("# New\n\n{}", markdown()));
    reader.reload(&case.big);
    reader.gate.open();
    reader.until_quiet();
    assert_eq!(reader.runs(RELOADED), 2);
}

/// The hook on reloads, whose program waits for the file `go`, has started
/// for a first reload, and a second one is being read.
fn hook_waits_and_file_is_read() -> Parsed {
    let mut case = parsed(&markdown(), |programs, big, _| {
        let go = programs.path("go");
        let lines = format!("mark.set name=A path='{big}' line=1\n{}", reload_line(big));
        let body = format!("while [ ! -e '{go}' ]; do sleep 0.01; done\necho \"{lines}\"");
        let program = programs.program("again", &body);
        hook("doc.reloaded", &program, COMMANDS)
    });
    case.reader.reload(&case.big);
    case.reader.gate.release(1);
    case.reader
        .until("the hook", |reader| reader.runs(RELOADED) == 1);
    case.reader.reload(&case.big);
    case
}

impl Parsed {
    /// The hook's program goes on, and its last line has asked for a reload:
    /// it runs in one turn with the line before it, which sets a mark.
    fn hook_asks(&mut self) {
        fs::write(self.programs.path("go"), "").unwrap();
        self.reader.until("the hook's lines", |reader| {
            reader.ask("mark.get", json!({"name": "A"})).is_ok()
        });
    }

    fn runs_in_the_end(&mut self) -> usize {
        self.reader.gate.open();
        self.reader.until_quiet();
        self.reader.runs(RELOADED)
    }
}

/// The second reload runs the hook, and what the hook asked for meanwhile
/// does not.
#[test]
fn a_remembered_reload_that_only_the_hook_asked_for_does_not_run_it() {
    let mut case = hook_waits_and_file_is_read();
    case.hook_asks();
    assert_eq!(case.runs_in_the_end(), 2);
}

/// One reload is made for the two that asked.
#[test]
fn a_remembered_reload_that_another_asked_for_too_runs_the_hook_once_more() {
    for hook_first in [true, false] {
        let mut case = hook_waits_and_file_is_read();
        if hook_first {
            case.hook_asks();
        }
        case.reader.reload(&case.big);
        if !hook_first {
            case.hook_asks();
        }
        assert_eq!(case.runs_in_the_end(), 3, "hook first: {hook_first}");
    }
}

/// The new text is small, so the hook's line takes the place of the reload
/// that is being read, and is for whoever asked for that.
#[test]
fn a_hook_s_reload_that_ends_another_one_runs_the_hook_for_that_one() {
    let mut case = hook_waits_and_file_is_read();
    case.project.file("big.md", "# Small now\n");
    case.hook_asks();
    assert_eq!(case.runs_in_the_end(), 2);
}

/// A job that ends without a document has made no reload: the one that was
/// remembered is for those who asked for it too.
#[test]
fn a_hook_s_reload_after_one_that_failed_runs_the_hook_for_that_one() {
    let mut case = hook_waits_and_file_is_read();
    case.hook_asks();
    case.reader
        .broken
        .store(true, std::sync::atomic::Ordering::SeqCst);
    case.reader.gate.release(1);
    let states = |reader: &mut Reader| reader.states(READ);
    case.reader.until("the failure", |reader| {
        states(reader).iter().any(|state| state == "error")
    });
    // The one after it waits at the gate, or is about to come there.
    case.reader
        .broken
        .store(false, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(case.runs_in_the_end(), 2);
}
