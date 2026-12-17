//! The viewer asks for the definition (or the references) again by
//! itself when the `sym.index` job that the key started has finished,
//! unless the reader acted meanwhile.
//!
//! Ordering is made by the loop's channel: keys and commands sent
//! before the turn that runs `g d` are in the channel before the job
//! is spawned, so before its `JobFinished`. The tests that say
//! "meanwhile" send everything together and turn afterwards. They wait
//! for `sym.finished` on the bus (published by the loop when it
//! collects the job, in the turn that also makes the re-ask), never
//! for a time, and count the events received before the wait: a job
//! started by a dispatched command may be collected in that dispatch's
//! turns. The status line right after `g d` is not asserted: the job
//! may be collected in the same turn.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};

use pathlamp_core::Session;
use pathlamp_core::command::Event as Published;
use pathlamp_core::runtime::Mouse;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, ColorDepth, Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

const SIZE: Size = Size {
    width: 240,
    height: 14,
};

const MAIN_RS: &str = "\
fn helper() {}

fn main() {
    helper();
}
";

/// A second file that defines `helper` too.
const OTHER_DEFINES: &str = "fn helper() {}\n";
/// A second file that defines nothing of that name, and calls it.
const OTHER_CALLS: &str = "fn other() {\n    helper();\n}\n";

fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(ColorDepth::Rgb),
            synchronized_output: Some(false),
            mouse: Some(true),
            ..Overrides::default()
        },
    )
    .caps
}

struct Fixture {
    view: EventLoop,
    dir: PathBuf,
    finished: Receiver<Published>,
    _tmp: tempfile::TempDir,
}

/// A viewer on `main.rs` of a project of its own (a `.git` directory,
/// no cache directory), the column cursor on the call of `helper` on
/// line 4, and `other.rs` as given.
fn fixture(other: &str) -> Fixture {
    build(other, false)
}

/// A `fixture` in which the index job has ended, and nothing has
/// collected it, whenever a key has started it: before the key asks
/// the session about its jobs, the loop's thread waits until the
/// worker has ended. Everything sent to the loop before the key is
/// applied is in the channel before the job's `JobFinished`, and the
/// loop has not seen that yet.
fn job_ended_when_the_key_asks(other: &str) -> Fixture {
    build(other, true)
}

fn build(other: &str, wait_for_the_job: bool) -> Fixture {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-reask-")
        .tempdir()
        .unwrap();
    let dir = tmp.path();
    std::fs::create_dir_all(dir.join(".git")).unwrap();
    let dir = dir.canonicalize().unwrap();
    std::fs::write(dir.join("main.rs"), MAIN_RS).unwrap();
    std::fs::write(dir.join("other.rs"), other).unwrap();
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    if wait_for_the_job {
        // The worker saves the cache when it has done everything but
        // report, so the cache is the sign that it ends; the short wait
        // after it covers the report. Neither collects the job.
        let cache = dir.join("cache-outside-the-project");
        let saved = cache.join("index");
        session.set_cache_dir(Some(cache));
        pathlamp_tui::before_job_lookup(
            &mut session,
            Box::new(move || {
                let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
                while !std::fs::read_dir(&saved).is_ok_and(|mut found| found.next().is_some()) {
                    assert!(std::time::Instant::now() < deadline, "the job did not end");
                    std::thread::sleep(std::time::Duration::from_millis(2));
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }),
        );
    } else {
        session.set_cache_dir(None);
    }
    let finished = session
        .registry()
        .bus()
        .subscribe_in_process("sym.finished");
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), SIZE);
    view.open(dir.join("main.rs").to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    view.draw().unwrap();
    // The highlighting job of the file brings its symbols.
    loop {
        let jobs = ok(&mut view, "job.list", json!({}));
        let highlighting: Vec<&Value> = jobs["jobs"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|job| job["command"] == "doc.highlight")
            .collect();
        if !highlighting.is_empty() && highlighting.iter().all(|job| job["state"] != "running") {
            break;
        }
        std::thread::yield_now();
    }
    ok(&mut view, "view.column", json!({"enabled": true}));
    ok(&mut view, "view.cursor", json!({"line": 4, "col": 7}));
    Fixture {
        view,
        dir,
        finished,
        _tmp: tmp,
    }
}

fn dispatch(view: &mut EventLoop, method: &str, params: Value) -> Result<Value, Value> {
    let (reply, answer) = mpsc::channel();
    view.sender()
        .send(Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
    loop {
        view.turn().unwrap();
        if let Ok(result) = answer.try_recv() {
            return result.map_err(|error| serde_json::to_value(error).unwrap());
        }
    }
}

fn ok(view: &mut EventLoop, method: &str, params: Value) -> Value {
    dispatch(view, method, params).unwrap_or_else(|e| panic!("{method}: {e}"))
}

fn key(view: &mut EventLoop, notation: &str) {
    view.sender()
        .send(Event::Key(pathlamp_keymap::parse(notation).unwrap()))
        .unwrap();
}

impl Fixture {
    /// Sends keys, without turning.
    fn keys(&mut self, notations: &[&str]) {
        for notation in notations {
            key(&mut self.view, notation);
        }
    }

    /// Turns the loop until `count` more `sym.finished` have been
    /// collected, and returns their states. Those received already
    /// count: a job may be collected in a turn made before the wait,
    /// and the loop then has nothing more to wake it.
    fn until_finished(&mut self, count: usize) -> Vec<String> {
        let mut states = Vec::new();
        loop {
            while let Ok(event) = self.finished.try_recv() {
                states.push(event.data["state"].as_str().unwrap().to_owned());
            }
            if states.len() >= count {
                return states;
            }
            self.view.turn().unwrap();
        }
    }

    /// `g d`, with `meanwhile` sent in the same batch, then the loop
    /// turned until the job has been collected.
    fn ask_and_wait(&mut self, keys: &[&str], meanwhile: impl FnOnce(&mut EventLoop)) {
        self.keys(keys);
        meanwhile(&mut self.view);
        self.until_finished(1);
    }

    fn current(&mut self) -> String {
        ok(&mut self.view, "doc.info", json!({}))["path"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    /// The session's location: the file's name and the line.
    fn here(&mut self) -> (String, u64) {
        let location = &ok(&mut self.view, "session.info", json!({}))["location"];
        let path = location["path"].as_str().unwrap();
        (
            path.rsplit('/').next().unwrap().to_owned(),
            location["pos"]["line"].as_u64().unwrap(),
        )
    }

    fn results_open(&mut self) -> Vec<String> {
        ok(&mut self.view, "doc.list", json!({}))["documents"]
            .as_array()
            .unwrap()
            .iter()
            .map(|doc| doc["path"].as_str().unwrap().to_owned())
            .filter(|path| path.starts_with("results:"))
            .collect()
    }

    fn history(&mut self) -> Value {
        let mut history = ok(&mut self.view, "nav.history", json!({}));
        for entry in history["entries"].as_array_mut().unwrap() {
            let path = entry["location"]["path"].as_str().unwrap();
            entry["location"]["path"] = json!(path.rsplit('/').next().unwrap());
        }
        history
    }

    /// The status line of the screen.
    fn status(&mut self) -> String {
        let rendered = ok(&mut self.view, "view.render", json!({}));
        rendered["lines"]
            .as_array()
            .unwrap()
            .last()
            .unwrap()
            .as_str()
            .unwrap()
            .to_owned()
    }

    /// The lines of the current document with something on them.
    fn lines(&mut self) -> Vec<String> {
        ok(&mut self.view, "doc.text", json!({}))["text"]
            .as_str()
            .unwrap()
            .split('\n')
            .filter(|line| !line.trim().is_empty())
            .map(str::to_owned)
            .collect()
    }
}

const LIST: &str = "results:sym.definition:helper";

#[test]
fn after_the_index_is_there_the_list_of_both_definitions_is_current() {
    let mut f = fixture(OTHER_DEFINES);
    f.ask_and_wait(&["g", "d"], |_| {});
    assert_eq!(f.current(), LIST);
    let lines = f.lines();
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(
        lines.iter().any(|l| l.starts_with("main.rs:1:")),
        "{lines:?}"
    );
    assert!(
        lines.iter().any(|l| l.starts_with("other.rs:1:")),
        "{lines:?}"
    );
    assert!(
        f.status().contains("indexed: 2 definitions"),
        "{}",
        f.status()
    );
}

#[test]
fn the_history_after_the_re_ask_is_the_start_the_definition_and_the_list() {
    let mut f = fixture(OTHER_DEFINES);
    f.ask_and_wait(&["g", "d"], |_| {});
    let history = f.history();
    let places: Vec<(String, u64)> = history["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            (
                e["location"]["path"].as_str().unwrap().to_owned(),
                e["location"]["pos"]["line"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(history["index"], 2, "{history}");
    assert_eq!(
        places,
        vec![
            ("main.rs".to_owned(), 4),
            ("main.rs".to_owned(), 1),
            (LIST.to_owned(), 1)
        ],
        "{history}"
    );
    ok(&mut f.view, "nav.back", json!({}));
    assert_eq!(f.here(), ("main.rs".to_owned(), 1));
    ok(&mut f.view, "nav.back", json!({}));
    assert_eq!(f.here(), ("main.rs".to_owned(), 4));
}

#[test]
fn a_name_defined_only_here_stays_where_it_is_and_says_no_other_definition() {
    let mut f = fixture(OTHER_CALLS);
    // Right after the key; the re-ask must add nothing to it.
    f.keys(&["g", "d"]);
    let before = loop {
        f.view.turn().unwrap();
        if f.here().1 == 1 {
            break f.history();
        }
    };
    f.until_finished(1);
    assert_eq!(f.here(), ("main.rs".to_owned(), 1));
    assert_eq!(f.history(), before);
    assert!(f.results_open().is_empty());
    assert!(
        f.status().contains("indexed: no other definition"),
        "{}",
        f.status()
    );
}

#[test]
fn a_key_pressed_meanwhile_leaves_the_reader_where_the_definition_put_them() {
    let mut f = fixture(OTHER_DEFINES);
    f.ask_and_wait(&["g", "d", "j"], |_| {});
    assert!(f.current().ends_with("main.rs"), "{}", f.current());
    assert!(f.results_open().is_empty());
    assert!(!f.status().contains("indexed"), "{}", f.status());
}

#[test]
fn a_mouse_wheel_tick_meanwhile_leaves_the_reader_where_they_are() {
    let mut f = fixture(OTHER_DEFINES);
    f.ask_and_wait(&["g", "d"], |view| {
        view.sender()
            .send(Event::Mouse(Mouse::Wheel {
                down: true,
                col: 5,
                row: 3,
            }))
            .unwrap();
    });
    assert!(f.current().ends_with("main.rs"), "{}", f.current());
    assert!(f.results_open().is_empty());
    assert!(!f.status().contains("indexed: "), "{}", f.status());
}

#[test]
fn a_pending_key_meanwhile_is_the_reader_acting_too() {
    let mut f = fixture(OTHER_DEFINES);
    f.ask_and_wait(&["g", "d", "g"], |_| {});
    assert!(f.current().ends_with("main.rs"), "{}", f.current());
    assert!(f.results_open().is_empty());
    assert!(!f.status().contains("indexed: "), "{}", f.status());
}

#[test]
fn a_resize_meanwhile_is_not_the_reader_acting() {
    let mut f = fixture(OTHER_DEFINES);
    f.ask_and_wait(&["g", "d"], |view| {
        view.sender()
            .send(Event::Resize(Size {
                width: 200,
                height: 12,
            }))
            .unwrap();
    });
    assert_eq!(f.current(), LIST);
}

#[test]
fn indexing_another_root_meanwhile_cancels_the_job_and_nothing_is_asked_again() {
    let mut f = fixture(OTHER_DEFINES);
    let elsewhere = f.dir.join("elsewhere");
    std::fs::create_dir_all(elsewhere.join(".git")).unwrap();
    std::fs::write(elsewhere.join("x.rs"), "fn x() {}\n").unwrap();
    f.keys(&["g", "d"]);
    let (reply, _answer) = mpsc::channel();
    f.view
        .sender()
        .send(Event::Command {
            method: "sym.index".into(),
            params: json!({"path": elsewhere.to_str().unwrap()}),
            reply: Some(reply),
        })
        .unwrap();
    f.until_finished(2);
    assert!(f.results_open().is_empty());
    assert_eq!(f.here(), ("main.rs".to_owned(), 1));
    assert!(
        f.status()
            .contains("not indexed yet: there may be more definitions"),
        "{}",
        f.status()
    );
}

#[test]
fn a_script_moving_the_session_meanwhile_is_not_asked_again() {
    let mut f = fixture(OTHER_DEFINES);
    let main = f.dir.join("main.rs");
    f.ask_and_wait(&["g", "d"], |view| {
        let (reply, _answer) = mpsc::channel();
        view.sender()
            .send(Event::Command {
                method: "nav.goto".into(),
                params: json!({"path": main.to_str().unwrap(), "line": 3}),
                reply: Some(reply),
            })
            .unwrap();
    });
    assert!(f.results_open().is_empty());
    assert_eq!(f.here(), ("main.rs".to_owned(), 3));
    assert!(!f.status().contains("indexed: "), "{}", f.status());
}

#[test]
fn a_later_index_job_makes_no_second_re_ask() {
    let mut f = fixture(OTHER_DEFINES);
    f.ask_and_wait(&["g", "d"], |_| {});
    assert_eq!(f.current(), LIST);
    let history = f.history();
    let root = f.dir.to_str().unwrap().to_owned();
    let started = ok(
        &mut f.view,
        "sym.index",
        json!({"path": root, "rebuild": true}),
    );
    assert!(started.is_object(), "{started}");
    f.until_finished(1);
    assert_eq!(f.current(), LIST);
    assert_eq!(f.history(), history);
}

/// The job of a command dispatched with [`ok`] may be collected in a
/// turn of that dispatch, before the wait starts: the wait counts the
/// `sym.finished` already received and turns no more, since no other
/// event may ever come. A command queued before the wait is the
/// witness: the wait must leave it unanswered.
#[test]
fn a_job_collected_before_the_wait_is_counted_without_turning_again() {
    let mut f = fixture(OTHER_DEFINES);
    let root = f.dir.to_str().unwrap().to_owned();
    let started = ok(&mut f.view, "sym.index", json!({"path": root}));
    let job = started["job"].as_str().unwrap().to_owned();
    while ok(&mut f.view, "job.status", json!({"job": job}))["state"] == "running" {
        std::thread::yield_now();
    }
    let (reply, witness) = mpsc::channel();
    f.view
        .sender()
        .send(Event::Command {
            method: "job.list".into(),
            params: json!({}),
            reply: Some(reply),
        })
        .unwrap();
    assert_eq!(f.until_finished(1), ["done"]);
    assert!(
        witness.try_recv().is_err(),
        "the wait turned the loop again"
    );
}

#[test]
fn a_definition_a_script_asked_for_is_not_asked_again() {
    let mut f = fixture(OTHER_DEFINES);
    let (reply, answer) = mpsc::channel();
    f.view
        .sender()
        .send(Event::Command {
            method: "sym.definition".into(),
            params: json!({"name": "helper"}),
            reply: Some(reply),
        })
        .unwrap();
    f.until_finished(1);
    let result = answer.try_recv().unwrap().unwrap();
    assert_eq!(result["complete"], false, "{result}");
    assert!(f.results_open().is_empty());
    assert_eq!(f.here(), ("main.rs".to_owned(), 1));
    assert!(!f.status().contains("indexed: "), "{}", f.status());
}

#[test]
fn references_asked_before_the_index_is_there_are_rebuilt_without_the_notice() {
    let mut f = fixture(OTHER_CALLS);
    let before = f.history()["entries"].as_array().unwrap().len();
    f.ask_and_wait(&["g", "r"], |_| {});
    assert_eq!(f.current(), "results:sym.references:helper");
    let lines = f.lines();
    assert!(lines.iter().all(|l| !l.contains("indexing")), "{lines:?}");
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(
        f.status().contains("indexed: 2 references"),
        "{}",
        f.status()
    );
    assert_eq!(f.history()["entries"].as_array().unwrap().len(), before + 1);
    ok(&mut f.view, "nav.back", json!({}));
    assert_eq!(f.here(), ("main.rs".to_owned(), 4));
}

/// The order the other "meanwhile" tests only hope for: the index job
/// has ended when the key that started it looks for the job to wait
/// for, and the event meanwhile is in the channel before the job's
/// `JobFinished`. Whatever the key does to learn about the job must
/// not make the loop see its end before that event.
#[test]
fn a_mouse_wheel_tick_wins_over_a_job_that_ended_before_the_key_looked() {
    let mut f = job_ended_when_the_key_asks(OTHER_DEFINES);
    f.ask_and_wait(&["g", "d"], |view| {
        view.sender()
            .send(Event::Mouse(Mouse::Wheel {
                down: true,
                col: 5,
                row: 3,
            }))
            .unwrap();
    });
    assert!(f.current().ends_with("main.rs"), "{}", f.current());
    assert!(f.results_open().is_empty());
    assert!(!f.status().contains("indexed: "), "{}", f.status());
}

/// As the test above, with a script's `nav.goto` as the event meanwhile.
#[test]
fn a_script_moving_the_session_wins_over_a_job_that_ended_before_the_key_looked() {
    let mut f = job_ended_when_the_key_asks(OTHER_DEFINES);
    let main = f.dir.join("main.rs");
    f.ask_and_wait(&["g", "d"], |view| {
        let (reply, _answer) = mpsc::channel();
        view.sender()
            .send(Event::Command {
                method: "nav.goto".into(),
                params: json!({"path": main.to_str().unwrap(), "line": 3}),
                reply: Some(reply),
            })
            .unwrap();
    });
    assert!(f.results_open().is_empty());
    assert_eq!(f.here(), ("main.rs".to_owned(), 3));
    assert!(!f.status().contains("indexed: "), "{}", f.status());
}
