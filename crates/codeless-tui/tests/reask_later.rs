//! The viewer asks for the definition again by itself when the job of
//! a provider whose answer comes later has finished: the list is
//! replaced and the status line names the provider and the count. A
//! single candidate that was jumped to is not jumped from. The
//! provider is a test double that the test holds; no external program
//! is started.
//!
//! The project is indexed before the key, so the job the key starts
//! is the provider's alone. The tests wait for `sym.finished` on the
//! bus, never for a time.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Condvar, Mutex};

use codeless_core::Session;
use codeless_core::command::Event as Published;
use codeless_index::{Answer, Hint, Provider, Query, Tier};
use codeless_layout::Glyphs;
use codeless_model::{SymbolKind, SymbolRole};
use codeless_term::{Caps, ColorDepth, Overrides, detect};
use codeless_tui::{Client, Event, EventLoop, Size, Viewing};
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
/// The file the double's two definitions are in.
const NOTES: &str = "helper, the first\nhelper, the second\n";

/// A tier 2 double that answers `Later` and, when run, finds `helper`
/// on both lines of `notes.txt` once the test releases it.
#[derive(Default)]
struct Double {
    /// Whether the run fails, once released.
    fails: bool,
    open: Mutex<bool>,
    opened: Condvar,
}

impl Double {
    fn release(&self) {
        *self.open.lock().unwrap() = true;
        self.opened.notify_all();
    }
}

impl Provider for Double {
    fn name(&self) -> &'static str {
        "double"
    }

    fn tier(&self) -> Tier {
        Tier::External
    }

    fn answer(&self, _query: &Query) -> Answer {
        Answer::Later
    }

    fn later(&self, _query: &Query) -> Result<Vec<Hint>, String> {
        let mut open = self.open.lock().unwrap();
        while !*open {
            open = self.opened.wait(open).unwrap();
        }
        if self.fails {
            return Err("exited with 2".to_owned());
        }
        Ok([1, 2]
            .into_iter()
            .map(|line| Hint {
                path: "notes.txt".to_owned(),
                line,
                col: None,
                name: "helper".to_owned(),
                kind: SymbolKind::Function,
                role: SymbolRole::Definition,
                indexed_at: None,
            })
            .collect())
    }
}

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
    double: Arc<Double>,
    finished: Receiver<Published>,
}

/// A viewer on `main.rs` of an indexed project of its own, with the
/// double, the column cursor on the call of `helper` on line 4, and
/// `other.rs` as given.
fn fixture(other: &str) -> Fixture {
    fixture_of(other, true)
}

/// As [`fixture`], and the project is indexed before the key only when
/// `indexed`.
fn fixture_of(other: &str, indexed: bool) -> Fixture {
    fixture_with(other, indexed, Double::default())
}

/// As [`fixture_of`], with `double` as the provider.
fn fixture_with(other: &str, indexed: bool, double: Double) -> Fixture {
    static RUNS: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "codeless-tui-reask-later-{}-{}",
        std::process::id(),
        RUNS.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join(".git")).unwrap();
    let dir: PathBuf = dir.canonicalize().unwrap();
    std::fs::write(dir.join("main.rs"), MAIN_RS).unwrap();
    std::fs::write(dir.join("other.rs"), other).unwrap();
    std::fs::write(dir.join("notes.txt"), NOTES).unwrap();
    let double = Arc::new(double);
    let mut session = Session::with_extensions(&[codeless_tui::register]);
    session.set_cache_dir(None);
    session.add_symbol_provider(double.clone());
    let finished = session
        .registry()
        .bus()
        .subscribe_in_process("sym.finished");
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), SIZE);
    view.open(dir.join("main.rs").to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    view.draw().unwrap();
    let mut f = Fixture {
        view,
        double,
        finished,
    };
    if indexed {
        ok(
            &mut f.view,
            "sym.index",
            json!({"path": dir.to_str().unwrap()}),
        );
        f.until_finished(1);
    }
    // The highlighting job of the file brings its symbols.
    loop {
        let jobs = ok(&mut f.view, "job.list", json!({}));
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
    ok(&mut f.view, "view.column", json!({"enabled": true}));
    ok(&mut f.view, "view.cursor", json!({"line": 4, "col": 7}));
    f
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
        .send(Event::Key(codeless_keymap::parse(notation).unwrap()))
        .unwrap();
}

impl Fixture {
    /// Turns the loop until `count` more `sym.finished` have been
    /// collected.
    fn until_finished(&mut self, count: usize) {
        let mut seen = 0;
        loop {
            seen += self.finished.try_iter().count();
            if seen >= count {
                return;
            }
            self.view.turn().unwrap();
        }
    }

    /// `g d`, the loop turned until the session has answered it.
    fn ask(&mut self) {
        key(&mut self.view, "g");
        key(&mut self.view, "d");
        ok(&mut self.view, "session.info", json!({}));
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
fn the_list_of_tier_one_is_replaced_by_the_double_s_and_the_status_names_it() {
    let mut f = fixture(OTHER_DEFINES);
    f.ask();
    assert_eq!(f.current(), LIST);
    let lines = f.lines();
    assert!(
        lines.iter().any(|l| l.starts_with("main.rs:1:")),
        "{lines:?}"
    );
    assert!(
        lines.iter().any(|l| l.starts_with("other.rs:1:")),
        "{lines:?}"
    );

    f.double.release();
    f.until_finished(1);
    ok(&mut f.view, "session.info", json!({}));
    assert_eq!(f.current(), LIST);
    let lines = f.lines();
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(lines[0].starts_with("notes.txt:1:"), "{lines:?}");
    assert!(lines[1].starts_with("notes.txt:2:"), "{lines:?}");
    assert!(
        f.status().contains("double: 2 definitions"),
        "{}",
        f.status()
    );
}

#[test]
fn a_single_candidate_jumped_to_is_not_jumped_from() {
    let mut f = fixture(OTHER_CALLS);
    f.ask();
    assert_eq!(f.here(), ("main.rs".to_owned(), 1));

    f.double.release();
    f.until_finished(1);
    ok(&mut f.view, "session.info", json!({}));
    assert_eq!(f.here(), ("main.rs".to_owned(), 1));
    assert!(
        f.status().contains("double: 2 definitions"),
        "{}",
        f.status()
    );
}

#[test]
fn a_definition_followed_with_the_index_complete_names_the_provider_still_looking() {
    let mut f = fixture(OTHER_CALLS);
    f.ask();
    assert_eq!(f.here(), ("main.rs".to_owned(), 1));
    let status = f.status();
    assert!(
        status.contains("double still looking: there may be more definitions"),
        "{status}"
    );
    assert!(!status.contains("not indexed yet"), "{status}");
    f.double.release();
    f.until_finished(1);
}

#[test]
fn a_definition_followed_with_the_index_running_says_it_is_not_indexed_yet() {
    let mut f = fixture_of(OTHER_CALLS, false);
    f.ask();
    assert_eq!(f.here(), ("main.rs".to_owned(), 1));
    let status = f.status();
    assert!(
        status.contains("not indexed yet: there may be more definitions"),
        "{status}"
    );
    f.double.release();
    f.until_finished(2);
}

#[test]
fn the_index_ending_first_keeps_the_jump_so_the_later_answer_is_told_not_listed() {
    let mut f = fixture_of(OTHER_CALLS, false);
    f.ask();
    let jumped = f.current();
    assert_eq!(f.here(), ("main.rs".to_owned(), 1));
    // The index ends first, and the answer is asked again, still
    // followed to the one candidate.
    f.until_finished(1);
    ok(&mut f.view, "session.info", json!({}));
    assert_eq!(f.here(), ("main.rs".to_owned(), 1));

    f.double.release();
    f.until_finished(1);
    ok(&mut f.view, "session.info", json!({}));
    assert_eq!(f.current(), jumped, "the list did not replace the file");
    assert_eq!(f.here(), ("main.rs".to_owned(), 1));
    assert!(
        f.status().contains("double: 2 definitions"),
        "{}",
        f.status()
    );
}

#[test]
fn a_later_job_that_failed_asks_nothing_again_and_the_answer_stands() {
    let mut f = fixture_with(
        OTHER_DEFINES,
        true,
        Double {
            fails: true,
            ..Double::default()
        },
    );
    f.ask();
    assert_eq!(f.current(), LIST);
    let before = f.lines();
    let asked = |f: &mut Fixture| {
        let jobs = ok(&mut f.view, "job.list", json!({}));
        jobs["jobs"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|job| job["command"] == "sym.definition")
            .count()
    };
    assert_eq!(asked(&mut f), 1);

    f.double.release();
    f.until_finished(1);
    ok(&mut f.view, "session.info", json!({}));
    assert_eq!(asked(&mut f), 1, "no job to ask again");
    assert_eq!(f.current(), LIST);
    assert_eq!(f.lines(), before);
    assert!(
        !f.status().contains("definitions"),
        "nothing is told: {}",
        f.status()
    );
}
