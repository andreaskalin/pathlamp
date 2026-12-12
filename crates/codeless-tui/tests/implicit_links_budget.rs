//! The links of a large markdown document within the budget (release 2,
//! implicit-links-first-cost): the viewer asks `doc.links` once the
//! document is shown, which starts the detection job, and the turn that
//! collects the job lays the document out again with what it found. On
//! a document of 50 000 lines (about 3.5 MiB) that turn took 3.9 s in a
//! debug build and 580 ms in a release build, and each `doc.links`
//! parsed the whole document again.
//!
//! The bound is the build's, as in `search_keystroke_budget.rs`: three
//! frames in a release build, loose enough for a loaded machine, and a
//! debug build's multiple of that. Nothing is waited for by time: the
//! loop is turned until `doc.finished` of the job is on the bus; a
//! watchdog event only ends a test whose job never comes.

use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use codeless_core::Session;
use codeless_core::command::Event as Published;
use codeless_layout::Glyphs;
use codeless_term::{Caps, ColorDepth, Overrides, detect};
use codeless_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

/// The bound on one turn, with all the view does in it.
const BUDGET: Duration = if cfg!(debug_assertions) {
    Duration::from_millis(400)
} else {
    Duration::from_millis(50)
};

/// The lines of the document.
const LINES: usize = 50_000;

const SIZE: Size = Size {
    width: 60,
    height: 12,
};

const COMMAND: &str = "doc.implicit_links";

const BUILD: &str = if cfg!(debug_assertions) {
    "debug"
} else {
    "release"
};

fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(ColorDepth::Rgb),
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

fn ok(view: &mut EventLoop, method: &str, params: Value) -> Value {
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
            return result.unwrap_or_else(|e| panic!("{method}: {e:?}"));
        }
    }
}

/// A markdown document of [`LINES`] lines (about 3.5 MiB): a heading
/// every 500 lines, and the lines between it a paragraph.
fn big_document(dir: &std::path::Path) -> std::path::PathBuf {
    let mut text = String::new();
    for i in 0..LINES {
        if i % 500 == 0 {
            text.push_str(&format!("## Section {i}\n\n"));
        }
        text.push_str(&format!(
            "line {i} of the large document with some words in it, alpha beta gamma\n"
        ));
    }
    let path = dir.join("big.md");
    std::fs::write(&path, text).unwrap();
    path
}

/// Turns the loop until the detection job has been collected, and
/// returns the slowest turn. Nothing is sent but a watchdog that fails
/// the test after a minute.
fn until_job_collected(view: &mut EventLoop, finished: &Receiver<Published>) -> Duration {
    let watchdog = view.sender();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(60));
        let _ = watchdog.send(Event::Command {
            method: "doc.info".into(),
            params: json!({}),
            reply: None,
        });
    });
    let started = Instant::now();
    let mut slowest = Duration::ZERO;
    loop {
        if finished
            .try_iter()
            .any(|event| event.data["command"] == COMMAND)
        {
            return slowest;
        }
        assert!(
            started.elapsed() < Duration::from_secs(55),
            "no {COMMAND} job was collected: the viewer never asked for the links"
        );
        let turn = Instant::now();
        view.turn().unwrap();
        let elapsed = turn.elapsed();
        println!(
            "a turn: {} ms on {LINES} lines, {BUILD}",
            elapsed.as_millis()
        );
        slowest = slowest.max(elapsed);
    }
}

/// A viewer on the large document once its detection job has been
/// collected, the directory it is in, and the slowest turn until then.
fn collected() -> (EventLoop, tempfile::TempDir, Duration) {
    let tmp = tempfile::Builder::new()
        .prefix("codeless-tui-implicit-links-budget-")
        .tempdir()
        .unwrap();
    let path = big_document(tmp.path());
    let mut session = Session::with_extensions(&[codeless_tui::register]);
    session.set_cache_dir(None);
    let finished = session
        .registry()
        .bus()
        .subscribe_in_process("doc.finished");
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), SIZE);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    let slowest = until_job_collected(&mut view, &finished);
    (view, tmp, slowest)
}

#[test]
fn the_turn_that_shows_the_links_of_a_large_document_stays_within_the_budget() {
    let (_view, _tmp, slowest) = collected();
    assert!(
        slowest < BUDGET,
        "{slowest:?} for the turn that collects the links, {BUILD}"
    );
}

#[test]
fn asking_for_the_links_of_a_large_document_stays_within_the_budget() {
    let (mut view, _tmp, _) = collected();
    let asked = Instant::now();
    let links = ok(&mut view, "doc.links", json!({}));
    let elapsed = asked.elapsed();
    println!(
        "doc.links: {} ms on {LINES} lines, {BUILD}",
        elapsed.as_millis()
    );
    assert_eq!(links["complete"], true);
    assert_eq!(links["links"], json!([]), "the document has no links");
    assert!(elapsed < BUDGET, "{elapsed:?} for doc.links, {BUILD}");
}
