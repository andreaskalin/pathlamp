//! The turns on a large markdown document with links within the budget
//! (release 2, current-document-cost): once the implicit links of a
//! document are found, an idle turn and a one-line scroll cost no more
//! than on one without. Each turn asked the session for its current
//! document several times, and each time the session copied the whole
//! document and wove its links in: on a document of 50 000 lines (about
//! 3.5 MiB) with one link, a turn took 82-98 ms in a debug build and
//! 35-65 ms in a release build, against 0.5 ms and 0.05 ms without the
//! link.
//!
//! The document here is twice that, 100 000 lines (about 7 MiB): on 50
//! 000 a release build's turns were 34-47 ms, under its bound, though
//! they grow with the document, which a turn that copies nothing does
//! not.
//!
//! The bound is the build's, as in `implicit_links_budget.rs`, but
//! 100 ms in a debug build, not 400: a turn that copies nothing takes
//! about 1 ms in either build, and the copying turns took 160-196 ms in
//! debug here, so the bound tells the two apart in the build `cargo
//! xtask red` runs as well. Nothing
//! is waited for by time: the loop is turned, by commands, until
//! `doc.finished` of the detection job is on the bus.

#[path = "../../../test-support/in_turns.rs"]
mod in_turns;
#[path = "../../../test-support/thread_time.rs"]
mod thread_time;

#[path = "../../../test-support/whole_file.rs"]
mod whole_file;

use in_turns::in_turns;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};
use thread_time::thread_time;

use pathlamp_core::Session;
use pathlamp_core::command::Event as Published;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, ColorDepth, Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};
use whole_file::read_whole;

/// The bound on one turn, with all the view does in it.
const BUDGET: Duration = if cfg!(debug_assertions) {
    Duration::from_millis(100)
} else {
    Duration::from_millis(50)
};

/// The lines of the document; see the module documentation.
const LINES: usize = 100_000;

/// How many turns of each kind are timed; the slowest counts.
const TURNS: usize = 5;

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

/// A markdown document of [`LINES`] lines (about 7 MiB): a heading
/// every 500 lines, and the lines between it a paragraph. Its first
/// paragraph names `other.md`, which exists beside it: one implicit
/// link.
fn big_document(dir: &std::path::Path) -> std::path::PathBuf {
    std::fs::write(dir.join("other.md"), "# Other\n").unwrap();
    let mut text = String::new();
    for i in 0..LINES {
        if i % 500 == 0 {
            text.push_str(&format!("## Section {i}\n\n"));
        }
        if i == 1 {
            text.push_str("see other.md for the rest\n");
        }
        text.push_str(&format!(
            "line {i} of the large document with some words in it, alpha beta gamma\n"
        ));
    }
    let path = dir.join("big.md");
    std::fs::write(&path, text).unwrap();
    path
}

/// Turns the loop by `job.list` until the detection job has been
/// collected.
fn until_job_collected(view: &mut EventLoop, finished: &Receiver<Published>) {
    let started = Instant::now();
    while !finished
        .try_iter()
        .any(|event| event.data["command"] == COMMAND)
    {
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "no {COMMAND} job was collected: the viewer never asked for the links"
        );
        ok(view, "job.list", json!({}));
        std::thread::sleep(Duration::from_millis(1));
    }
    // The turn after the one that collected the job.
    ok(view, "job.list", json!({}));
}

/// A viewer on the large document once its link has been found and
/// laid out, and the directory it is in.
fn linked() -> (EventLoop, tempfile::TempDir) {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-linked-document-budget-")
        .tempdir()
        .unwrap();
    let path = big_document(tmp.path());
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    session.set_cache_dir(None);
    let finished = session
        .registry()
        .bus()
        .subscribe_in_process("doc.finished");
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), SIZE);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    read_whole(&mut view);
    view.draw().unwrap();
    until_job_collected(&mut view, &finished);
    let links = ok(&mut view, "doc.links", json!({}));
    assert_eq!(links["complete"], true);
    assert_eq!(
        links["links"].as_array().map(Vec::len),
        Some(1),
        "the document has one link: {links}"
    );
    (view, tmp)
}

/// Fails unless the slowest of [`TURNS`] turns that each run `method`,
/// in the loop's time on the CPU, is within the budget: the turns are made
/// again while it is not, since a busy machine can make any one slow.
fn assert_within_the_budget(view: &mut EventLoop, method: &str, params: &Value, what: &str) {
    let round = || {
        let slowest = (0..TURNS)
            .map(|_| {
                let (_, elapsed) = thread_time(|| ok(view, method, params.clone()));
                println!(
                    "{method}: {} µs on {LINES} lines with a link, {BUILD}",
                    elapsed.as_micros()
                );
                elapsed
            })
            .max()
            .unwrap();
        [slowest]
    };
    in_turns(1, round, |&[slowest]| slowest < BUDGET)
        .unwrap_or_else(|[slowest]| panic!("{slowest:?} for {what}, {BUILD}"));
}

#[test]
fn an_idle_turn_on_a_large_document_with_a_link_stays_within_the_budget() {
    let (mut view, _tmp) = linked();
    assert_within_the_budget(&mut view, "job.list", &json!({}), "an idle turn");
}

#[test]
fn a_line_scroll_on_a_large_document_with_a_link_stays_within_the_budget() {
    let (mut view, _tmp) = linked();
    let params = json!({"unit": "line", "count": 1});
    assert_within_the_budget(&mut view, "view.scroll", &params, "a line scroll");
}
