//! The viewer shows the symbol links of a markdown document by itself
//! once the project has been indexed (code 2, `symbol-links-after-
//! indexing`): `sym.index` sent, nothing else, and the frame of the
//! turn that collects the second `doc.implicit_links` job shows the
//! mentions as links, with the top line, the cursor line and the
//! history where they were.
//!
//! Nothing is waited for by time: the loop is turned until
//! `doc.finished` or `sym.finished` is on the bus. A watchdog event
//! only ends a test whose job never comes, so that it fails instead of
//! blocking in the loop's `recv`.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use codeless_core::Session;
use codeless_core::command::Event as Published;
use codeless_layout::Glyphs;
use codeless_term::{Caps, ColorDepth, Overrides, UnderlineStyle, detect};
use codeless_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

const SIZE: Size = Size {
    width: 60,
    height: 12,
};

const COMMAND: &str = "doc.implicit_links";

/// Longer than the screen, the mentions on the third line.
fn notes() -> String {
    let mut text = String::from("# Notes\n\nSee `display` and `dispatch` here.\n\n");
    for n in 1..=30 {
        text.push_str(&format!("Paragraph {n}.\n\n"));
    }
    text
}

fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(ColorDepth::Rgb),
            italic: Some(true),
            underline: Some(UnderlineStyle::Single),
            osc8: Some(true),
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

struct Fixture {
    view: EventLoop,
    dir: PathBuf,
    finished: Receiver<Published>,
    indexed: Receiver<Published>,
}

/// A viewer on `notes.md` of a project of its own, after the first
/// frame and nothing else.
fn fixture() -> Fixture {
    static RUNS: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "codeless-tui-symlinks-{}-{}",
        std::process::id(),
        RUNS.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(dir.join(".git")).unwrap();
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::create_dir_all(dir.join("tools")).unwrap();
    let dir = dir.canonicalize().unwrap();
    std::fs::write(
        dir.join("src/main.rs"),
        "fn display() {}\nfn dispatch() {}\n",
    )
    .unwrap();
    std::fs::write(dir.join("tools/other.rs"), "fn dispatch() {}\n").unwrap();
    std::fs::write(dir.join("notes.md"), notes()).unwrap();
    let mut session = Session::with_extensions(&[codeless_tui::register]);
    session.set_cache_dir(None);
    let finished = session
        .registry()
        .bus()
        .subscribe_in_process("doc.finished");
    let indexed = session
        .registry()
        .bus()
        .subscribe_in_process("sym.finished");
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), SIZE);
    view.open(dir.join("notes.md").to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    view.draw().unwrap();
    Fixture {
        view,
        dir,
        finished,
        indexed,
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

impl Fixture {
    /// Sends keys, without turning.
    fn keys(&mut self, notations: &[&str]) {
        for notation in notations {
            self.view
                .sender()
                .send(Event::Key(codeless_keymap::parse(notation).unwrap()))
                .unwrap();
        }
    }

    /// Sends `sym.index` (of the project of the current document, or
    /// of `path`), without turning.
    fn index(&mut self, params: Value) {
        self.view
            .sender()
            .send(Event::Command {
                method: "sym.index".into(),
                params,
                reply: None,
            })
            .unwrap();
    }

    /// Turns the loop until the next job of the command has been
    /// collected, and returns its `doc.finished` data. One received
    /// already counts: the job may be collected in the turns of a
    /// dispatch before the wait. Nothing is sent but a watchdog that
    /// fails the test after ten seconds.
    fn until_job_collected(&mut self) -> Value {
        let watchdog = self.view.sender();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(10));
            let _ = watchdog.send(Event::Command {
                method: "doc.info".into(),
                params: json!({}),
                reply: None,
            });
        });
        let started = std::time::Instant::now();
        loop {
            while let Ok(event) = self.finished.try_recv() {
                if event.data["command"] == COMMAND {
                    return event.data;
                }
            }
            assert!(
                started.elapsed() < Duration::from_secs(9),
                "no further {COMMAND} job was collected: the viewer never asked for the links again"
            );
            self.view.turn().unwrap();
        }
    }

    /// The first detection job, then `sym.index`, then the second
    /// detection job; nothing else is sent.
    fn index_and_wait(&mut self) {
        self.until_job_collected();
        self.index(json!({}));
        self.until_job_collected();
    }

    /// The number of links the hints label: a symbol link has no
    /// hyperlink cell (no URI goes to the terminal), so the frame's
    /// link cells cannot count it. The hints are cancelled again.
    fn links(&mut self) -> usize {
        match dispatch(&mut self.view, "hints.show", json!({})) {
            Ok(shown) => {
                let labels = shown["labels"].as_array().map_or(0, Vec::len);
                ok(&mut self.view, "hints.cancel", json!({}));
                labels
            }
            Err(_) => 0,
        }
    }

    fn jobs(&mut self) -> usize {
        ok(&mut self.view, "job.list", json!({}))["jobs"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|job| job["command"] == COMMAND)
            .count()
    }

    fn info(&mut self) -> Value {
        ok(&mut self.view, "view.info", json!({}))
    }

    fn current(&mut self) -> String {
        ok(&mut self.view, "doc.info", json!({}))["path"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    fn history(&mut self) -> Value {
        ok(&mut self.view, "nav.history", json!({}))
    }

    fn next_link(&mut self) {
        ok(
            &mut self.view,
            "view.goto",
            json!({"target": "link", "direction": "next"}),
        );
    }
}

#[test]
fn a_mention_is_plain_text_until_the_index_is_there_and_then_a_link() {
    let mut f = fixture();
    f.until_job_collected();
    assert_eq!(f.links(), 0, "no index, no symbol link");
    assert_eq!(f.jobs(), 1);
    f.index(json!({}));
    f.until_job_collected();
    assert_eq!(f.jobs(), 2, "two detection jobs for notes.md");
    assert_eq!(
        f.links(),
        2,
        "both mentions are links after the turn that collected the job"
    );
    let shown = ok(&mut f.view, "hints.show", json!({}));
    assert_eq!(shown["labels"].as_array().unwrap().len(), 2);
}

#[test]
fn the_top_line_the_cursor_line_and_the_history_are_where_they_were_after_the_index() {
    let mut f = fixture();
    f.until_job_collected();
    let info = f.info();
    let history = f.history();
    f.index(json!({}));
    f.until_job_collected();
    assert_eq!(f.links(), 2, "the links are there");
    assert_eq!(f.info(), info);
    assert_eq!(f.history(), history, "no new history entry");
}

#[test]
fn the_first_link_is_display_and_following_it_opens_the_definition() {
    let mut f = fixture();
    f.index_and_wait();
    f.next_link();
    ok(&mut f.view, "view.follow", json!({}));
    assert_eq!(f.current(), f.dir.join("src/main.rs").to_str().unwrap());
    let location = &ok(&mut f.view, "session.info", json!({}))["location"];
    assert_eq!(location["pos"]["line"], 1);
}

#[test]
fn back_shows_the_links_in_the_first_frame_with_no_third_job() {
    let mut f = fixture();
    f.index_and_wait();
    let notes = f.current();
    f.next_link();
    ok(&mut f.view, "view.follow", json!({}));
    ok(&mut f.view, "nav.back", json!({}));
    assert_eq!(f.current(), notes);
    assert_eq!(f.links(), 2, "the links are there after back");
    assert_eq!(f.jobs(), 2, "no third job for notes.md");
}

#[test]
fn following_the_dispatch_link_makes_the_list_of_both_definitions_current() {
    let mut f = fixture();
    f.index_and_wait();
    f.next_link();
    f.next_link();
    ok(&mut f.view, "view.follow", json!({}));
    assert_eq!(f.current(), "results:sym.definition:dispatch");
}

#[test]
fn a_key_sent_with_the_open_is_kept_and_the_links_are_there_after_the_index() {
    let mut f = fixture();
    let before = f.info();
    f.keys(&["j"]);
    f.until_job_collected();
    f.index(json!({}));
    f.until_job_collected();
    let after = f.info();
    assert_eq!(
        after["cursor"].as_u64().unwrap(),
        before["cursor"].as_u64().unwrap() + 1,
        "one line down"
    );
    assert_eq!(f.links(), 2, "the links are there");
    assert_eq!(f.jobs(), 2);
}

#[test]
fn a_cancelled_index_asks_nothing_and_the_one_that_finishes_asks_once() {
    let mut f = fixture();
    f.until_job_collected();
    let elsewhere = f.dir.join("elsewhere");
    std::fs::create_dir_all(elsewhere.join(".git")).unwrap();
    std::fs::write(elsewhere.join("x.rs"), "fn x() {}\n").unwrap();
    // The index of another project is cancelled by the one of the
    // document's own project, which finishes: only that one can give
    // `notes.md` its symbol links.
    f.index(json!({"path": elsewhere.to_str().unwrap()}));
    f.index(json!({}));
    let mut states = Vec::new();
    while states.len() < 2 {
        f.view.turn().unwrap();
        // `job.list` turns the loop as well, and an index may finish in
        // those turns, before the list is made: its `sym.finished` is
        // published before the ask it causes, so the events are read
        // after the list, and the list is checked against them.
        let jobs = f.jobs();
        while let Ok(event) = f.indexed.try_recv() {
            states.push(event.data["state"].as_str().unwrap().to_owned());
        }
        if !states.iter().any(|state| state == "done") {
            assert_eq!(jobs, 1, "nothing is asked before an index is done");
        }
    }
    states.sort();
    assert_eq!(states, ["cancelled", "done"]);
    assert_eq!(f.jobs(), 2, "the index that finished asks, once");
}
