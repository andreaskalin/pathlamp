//! The links of a large markdown document within the budget (release 2,
//! implicit-links-first-cost): the viewer asks `doc.links` once the
//! document is shown, which starts the detection job, and the turn that
//! collects the job lays the document out again with what it found. On
//! a document of 50 000 lines (about 3.5 MiB) that turn took 3.9 s in a
//! debug build and 580 ms in a release build, and each `doc.links`
//! parsed the whole document again.
//!
//! When the job finds links (release 2, implicit-links-relayout-cost),
//! that turn laid the window out again from nothing: the height pass
//! measured at least 64 top-level blocks, here 32 paragraphs of 500
//! lines, where the screen needs two, and measured every block above the
//! window again when the reader was far down. With one link in the first
//! paragraph the turn took 1.0-1.3 s in a debug build and 205-239 ms in
//! a release build; with the reader at 80 % 2.4 s and 385 ms.
//!
//! The bound is the build's, as in `search_keystroke_budget.rs`: three
//! frames in a release build, loose enough for a loaded machine, and a
//! debug build's multiple of that. Nothing is waited for by time: the
//! loop is turned, by commands, until `doc.finished` of the job is on
//! the bus.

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
    Duration::from_millis(400)
} else {
    Duration::from_millis(50)
};

/// The bound on the turn that lays the links out: the window of the
/// document is laid out again (release 2, implicit-links-budget-on-runners).
/// That turn copies the document to weave the links in, measures and
/// lays out the 500-line block that holds the link (twice), and drops
/// the document it replaces: 61-95 ms in a debug build here and 18-27 ms
/// in a release build, and 405 ms on GitHub's linux-glibc runner, 6
/// times the development machine against 2-4 times for the other
/// tests. Twice the runner's time, so that a runner's slow turn is not a
/// red job; the turn before the relayout work was cut took 1.0-1.3 s in
/// a debug build here (205-239 ms in a release build) and still fails.
const LAYOUT_BUDGET: Duration = if cfg!(debug_assertions) {
    Duration::from_millis(800)
} else {
    Duration::from_millis(100)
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
/// every 500 lines, and the lines between it a paragraph. With `linked`
/// its first paragraph names `other.md`, which exists beside it: one
/// implicit link.
fn big_document(dir: &std::path::Path, linked: bool) -> std::path::PathBuf {
    if linked {
        std::fs::write(dir.join("other.md"), "# Other\n").unwrap();
    }
    let mut text = String::new();
    for i in 0..LINES {
        if i % 500 == 0 {
            text.push_str(&format!("## Section {i}\n\n"));
        }
        if linked && i == 1 {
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

/// One turn, a `job.list`, and how long it took of the loop's time on
/// the CPU.
fn timed_turn(view: &mut EventLoop) -> Duration {
    let (_, elapsed) = thread_time(|| ok(view, "job.list", json!({})));
    if elapsed > Duration::from_millis(5) {
        println!(
            "a turn: {} ms on {LINES} lines, {BUILD}",
            elapsed.as_millis()
        );
    }
    elapsed
}

/// Turns the loop until the detection job has been collected, and one
/// turn more, and returns the slowest turn. Each turn is a `job.list`,
/// a command and so an event of its own, and the job's end is applied
/// in the turn of the first one after it: no turn waits for the job,
/// so a turn's time is the loop's work.
fn until_job_collected(view: &mut EventLoop, finished: &Receiver<Published>) -> Duration {
    let started = Instant::now();
    let mut slowest = Duration::ZERO;
    loop {
        if finished
            .try_iter()
            .any(|event| event.data["command"] == COMMAND)
        {
            let slowest = slowest.max(timed_turn(view));
            println!(
                "slowest turn: {} ms on {LINES} lines, {BUILD}",
                slowest.as_millis()
            );
            return slowest;
        }
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "no {COMMAND} job was collected: the viewer never asked for the links"
        );
        slowest = slowest.max(timed_turn(view));
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// A viewer on the large document, with one implicit link when
/// `linked` and the option `nav.implicit_links` set to
/// `implicit_links`, after its first frame, and the session's
/// `doc.finished` events.
fn viewer(
    linked: bool,
    implicit_links: bool,
) -> (EventLoop, tempfile::TempDir, Receiver<Published>) {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-implicit-links-budget-")
        .tempdir()
        .unwrap();
    let path = big_document(tmp.path(), linked);
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    session.set_cache_dir(None);
    if !implicit_links {
        session
            .dispatch(
                "config.set",
                json!({"name": "nav.implicit_links", "value": false}),
            )
            .unwrap();
    }
    let finished = session
        .registry()
        .bus()
        .subscribe_in_process("doc.finished");
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), SIZE);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    (view, tmp, finished)
}

/// A viewer on the large document, with one implicit link when
/// `linked`, once its detection job has been collected, the directory
/// it is in, and the slowest turn until then.
fn collected(linked: bool) -> (EventLoop, tempfile::TempDir, Duration) {
    let (mut view, tmp, finished) = viewer(linked, true);
    let slowest = until_job_collected(&mut view, &finished);
    (view, tmp, slowest)
}

/// Makes `round`, which returns a viewer and the slowest turn until its
/// job was collected, again while that turn takes `bound` or more, since a
/// busy machine can make any one turn slow. The viewer of the last round,
/// and the fastest of the slowest turns.
fn under<T>(bound: Duration, mut round: impl FnMut() -> (T, Duration)) -> (T, Duration) {
    let mut last = None;
    let once = || {
        // The viewer before is dropped first: one document at a time.
        last = None;
        let (viewer, slowest) = round();
        last = Some(viewer);
        [slowest]
    };
    let (Ok([took]) | Err([took])) = in_turns(1, once, |&[took]| took < bound);
    (last.expect("one round at least"), took)
}

/// As [`collected`], again while its slowest turn takes `bound` or more.
fn collected_under(bound: Duration, linked: bool) -> (EventLoop, tempfile::TempDir, Duration) {
    let ((view, tmp), slowest) = under(bound, || {
        let (view, tmp, slowest) = collected(linked);
        ((view, tmp), slowest)
    });
    (view, tmp, slowest)
}

/// Asserts that the viewer shows the one implicit link of the document.
fn assert_one_link(view: &mut EventLoop) {
    let links = ok(view, "doc.links", json!({}));
    assert_eq!(links["complete"], true);
    assert_eq!(
        links["links"].as_array().map(Vec::len),
        Some(1),
        "the document has one link: {links}"
    );
}

#[test]
fn the_turn_that_shows_the_links_of_a_large_document_stays_within_the_budget() {
    let (_view, _tmp, slowest) = collected_under(BUDGET, false);
    assert!(
        slowest < BUDGET,
        "{slowest:?} for the turn that collects the links, {BUILD}"
    );
}

#[test]
fn the_turn_that_shows_the_implicit_links_of_a_large_document_stays_within_the_budget() {
    let (mut view, _tmp, slowest) = collected_under(LAYOUT_BUDGET, true);
    assert_one_link(&mut view);
    assert!(
        slowest < LAYOUT_BUDGET,
        "{slowest:?} for the turn that lays the links out, {BUILD}"
    );
}

/// The turn that collects the link-detection job and weaves the links in
/// (release 2, weave-links-within-a-frame) must take at most one frame in
/// a release build (CLAUDE.md: no command blocks the main loop longer
/// than a frame). Wall-clock frames hold only on a release build of a
/// quiet machine, so, as `fuzzy_budget` does, the frame is asserted when
/// `PATHLAMP_BENCH_WEAVE_MS` is set (`cargo xtask bench` sets 16 on its
/// release build); otherwise the turn is held to [`LAYOUT_BUDGET`], loose
/// enough for a debug build on a CI runner, and its time is printed.
#[test]
fn the_turn_that_weaves_the_implicit_links_into_a_large_document_stays_within_a_frame() {
    let frame = std::env::var("PATHLAMP_BENCH_WEAVE_MS")
        .ok()
        .map(|ms| Duration::from_millis(ms.parse().expect("a number of ms")));
    let bound = frame.unwrap_or(LAYOUT_BUDGET);
    let (mut view, _tmp, slowest) = collected_under(bound, true);
    assert_one_link(&mut view);
    println!(
        "view.weave: {} ms for the turn that weaves the links into {LINES} lines, {BUILD}",
        slowest.as_millis()
    );
    assert!(
        slowest < bound,
        "{slowest:?} for the turn that weaves the links in, over {bound:?}, {BUILD}"
    );
}

/// The reader is at 80 % when the links come: the document is opened
/// with the option `nav.implicit_links` off, so that the jump is not one
/// of the turns timed, and the option is turned on there. The viewer
/// asked for the links when it showed the document, and does not ask
/// again when the option changes, so the test asks (`doc.links`), which
/// starts the detection job.
#[test]
fn the_turn_that_shows_the_implicit_links_far_down_a_large_document_stays_within_the_budget() {
    let round = || {
        let (mut view, tmp, finished) = viewer(true, false);
        // The jump is far down in the parsed document.
        read_whole(&mut view);
        ok(
            &mut view,
            "view.goto",
            json!({"target": "percent", "value": 80}),
        );
        ok(&mut view, "job.list", json!({}));
        let before = ok(&mut view, "view.info", json!({}));
        ok(
            &mut view,
            "config.set",
            json!({"name": "nav.implicit_links", "value": true}),
        );
        let asked = ok(&mut view, "doc.links", json!({}));
        assert_eq!(asked["complete"], false, "a detection job runs: {asked}");
        let slowest = until_job_collected(&mut view, &finished);
        ((view, tmp, before), slowest)
    };
    let ((mut view, _tmp, before), slowest) = under(LAYOUT_BUDGET, round);
    assert_one_link(&mut view);
    let after = ok(&mut view, "view.info", json!({}));
    assert_eq!(after["top"], before["top"], "the top line stays");
    assert!(
        slowest < LAYOUT_BUDGET,
        "{slowest:?} for the turn that lays the links out at 80 %, {BUILD}"
    );
}

#[test]
fn asking_for_the_links_of_a_large_document_stays_within_the_budget() {
    let (mut view, _tmp, _) = collected(false);
    let round = || {
        let (links, elapsed) = thread_time(|| ok(&mut view, "doc.links", json!({})));
        println!(
            "doc.links: {} ms on {LINES} lines, {BUILD}",
            elapsed.as_millis()
        );
        assert_eq!(links["complete"], true);
        assert_eq!(links["links"], json!([]), "the document has no links");
        [elapsed]
    };
    in_turns(1, round, |&[elapsed]| elapsed < BUDGET)
        .unwrap_or_else(|[elapsed]| panic!("{elapsed:?} for doc.links, {BUILD}"));
}
