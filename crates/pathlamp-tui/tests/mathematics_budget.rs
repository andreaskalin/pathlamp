//! What two hundred formulas add to the first frame of a document (markdown
//! 6, mathematics), and five hundred within its lines (inline-formulas): next
//! to nothing, on a terminal that shows them as pictures too, since the frame
//! waits for none of them. Nor do those that are drawn make a turn longer.
//!
//! The bound is a ratio of two times of the same thread on the CPU, measured
//! in turns, so it holds on a slow or a loaded machine. A timing test, so its
//! file name ends in `_budget` and it runs alone in `cargo xtask ci`.

#![cfg(feature = "pictures")]

mod no_watch;

#[path = "../../../test-support/in_turns.rs"]
mod in_turns;
#[path = "../../../test-support/thread_time.rs"]
mod thread_time;

use std::path::Path;
use std::time::Duration;

use in_turns::in_turns;
use pathlamp_core::Session;
use pathlamp_core::jobs::State;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, CellSize, Images, Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};
use thread_time::thread_time;

const FORMULAS: usize = 200;

const IN_LINES: usize = 500;

/// The first frame on a terminal with pictures takes at most this many times
/// that on one without.
const BOUND: u32 = 3;

fn caps(pictures: bool) -> Caps {
    let plain = detect(&|_| None, &Overrides::default()).caps;
    if !pictures {
        return plain;
    }
    Caps {
        images: Images::Kitty,
        cell_size: Some(CellSize {
            width: 9,
            height: 17,
        }),
        ..plain
    }
}

fn viewer(pictures: bool) -> EventLoop {
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    session.set_cache_dir(None);
    no_watch::unwatched(&mut session);
    let size = Size {
        width: 100,
        height: 40,
    };
    EventLoop::new(session, Client::new_virtual(caps(pictures)), size)
}

/// The time to open the file at `path` and draw the first frame, which has
/// `source`, on a terminal with pictures or without.
fn first_frame(path: &Path, source: &str, pictures: bool) -> Duration {
    let mut view = viewer(pictures);
    let ((), took) = thread_time(|| {
        view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
        view.draw().unwrap();
    });
    let bytes = &view.front_end().redraws()[0].bytes;
    let text = String::from_utf8_lossy(bytes);
    assert!(text.contains(source), "the source is in the first frame");
    took
}

#[test]
fn the_first_frame_of_two_hundred_formulas_comes_as_soon_as_one_without() {
    let dir = tempfile::tempdir().unwrap();
    let one = |n: usize| format!("```math\n\\frac{{a_{{{n}}} + b}}{{c}}\n```\n\n");
    let text: String = (0..FORMULAS).map(one).collect();
    let path = dir.path().join("doc.md");
    std::fs::write(&path, text).unwrap();
    assert_as_soon(|pictures| first_frame(&path, "frac", pictures));
}

/// Checks that what `took` tells of a terminal with pictures is no more than
/// [`BOUND`] times that of one without.
#[track_caller]
fn assert_as_soon(took: impl Fn(bool) -> Duration) {
    let round = || {
        let times = [true, false].map(&took);
        println!("with pictures {:?}, without {:?}", times[0], times[1]);
        times
    };
    let holds = |&[with, without]: &[Duration; 2]| with <= BOUND * without;
    if let Err([with, without]) = in_turns(3, round, holds) {
        panic!("{with:?}, more than {BOUND} times {without:?}");
    }
}

/// Two to a paragraph, all different, and a table of them.
fn within_lines() -> String {
    let one = |n: usize| match n % 5 {
        0..4 => format!("so $x_{{{n}}}$ and $y^{{{n}}}$ is\n\n"),
        _ => format!("| a | $x_{{{n}}}$ |\n|---|---|\n| b | $y^{{{n}}}$ |\n\n"),
    };
    (0..IN_LINES / 2).map(one).collect()
}

#[test]
fn the_first_frame_of_five_hundred_formulas_in_lines_comes_as_soon_as_one_without() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("doc.md");
    std::fs::write(&path, within_lines()).unwrap();
    assert_as_soon(|pictures| first_frame(&path, "$x_", pictures));
}

#[track_caller]
fn run(view: &mut EventLoop, method: &str, params: Value) {
    let (reply, answer) = std::sync::mpsc::channel();
    let command = Event::Command {
        method: method.into(),
        params,
        reply: Some(reply),
    };
    view.sender().send(command).unwrap();
    while answer.try_recv().map(Result::unwrap).is_err() {
        view.turn().unwrap();
    }
}

/// All of them are drawn, on the terminal with pictures.
#[test]
fn a_turn_takes_as_long_with_five_hundred_pictures_in_lines_as_without() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("doc.md");
    std::fs::write(&path, within_lines()).unwrap();
    assert_as_soon(|pictures| {
        let mut view = viewer(pictures);
        view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
        view.draw().unwrap();
        let (mut quiet, mut before) = (0, Vec::new());
        while quiet < 2 {
            let jobs = view.session_mut().jobs_as_known();
            let was_busy = jobs.iter().any(|(.., state)| *state == State::Running);
            if was_busy {
                view.turn().unwrap();
            } else {
                run(&mut view, "view.info", json!({}));
            }
            // A job may begin and end within one turn, and what it draws is
            // taken later: a turn that brings a new job is not quiet.
            let jobs = view.session_mut().jobs_as_known().into_iter();
            let ids: Vec<String> = jobs.map(|(id, ..)| id).collect();
            let is_new = std::mem::replace(&mut before, ids) != before;
            quiet = if was_busy || is_new { 0 } else { quiet + 1 };
        }
        let steps = |view: &mut EventLoop| {
            for n in 0..40 {
                run(view, "view.cursor", json!({"line": n % 20 + 1}));
            }
        };
        thread_time(|| steps(&mut view)).1
    });
}
