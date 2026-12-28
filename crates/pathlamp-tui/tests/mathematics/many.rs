//! Thousands of formulas do not have the loop go through all of them at each
//! job that ends and each key (markdown 6, many-formulas-stop-nothing): a turn
//! makes the drawings of the document twice at the most, whatever comes in it,
//! and one in which nothing about them changes makes none.
//!
//! What is counted is how often the core made them (`Session::drawings_made`),
//! and not time.

use pathlamp_layout::{Drawings, Glyphs};
use pathlamp_text::WidthOptions;
use pathlamp_tui::{Event, Viewing};
use serde_json::{Value, json};

use crate::viewer::{Setup, Viewer};

/// So many that each piece of the colours of their TeX, which is of a hundred,
/// would be a making too much, were it one.
const FORMULAS: usize = 2_000;

/// How many jobs end in a turn, beside those that draw and colour.
const JOBS: usize = 40;

/// The most a turn makes them: what the view takes when it has another text,
/// and what has come since.
const MOST: usize = 2;

/// Few different ones, so that the workers are soon done.
const TEX: [&str; 5] = ["x", "a+b", "y^2", "\\sqrt{x}", "\\nosuch"];

/// How the formulas stand in the text.
const KINDS: [&str; 4] = ["blocks", "a paragraph", "short paragraphs", "a table"];

fn text_of(kind: &str) -> String {
    let one = |n: usize| {
        let tex = TEX[n % TEX.len()];
        match kind {
            "blocks" => format!("$$\n{tex}\n$$\n\n"),
            "a paragraph" => format!("so ${tex}$ is\n"),
            "short paragraphs" => format!("so ${tex}$ is\n\n"),
            "a table" if n == 0 => format!("| ${tex}$ |\n|---|\n"),
            "a table" => format!("| ${tex}$ |\n"),
            _ => unreachable!("one of the kinds"),
        }
    };
    (0..FORMULAS).map(one).collect()
}

fn made(viewer: &mut Viewer) -> usize {
    viewer.view.session_mut().drawings_made()
}

/// Has a turn take `events` together, and says how often it made the drawings.
fn turn(viewer: &mut Viewer, events: impl IntoIterator<Item = Event>) -> usize {
    let before = made(viewer);
    for event in events {
        viewer.view.sender().send(event).unwrap();
    }
    viewer.turn();
    made(viewer) - before
}

/// The ends of many jobs.
fn ends() -> impl Iterator<Item = Event> {
    (0..JOBS).map(|_| Event::JobFinished)
}

fn command(method: &str, params: Value) -> Event {
    Event::Command {
        method: method.into(),
        params,
        reply: None,
    }
}

/// Turns, many jobs ending in each, until all is drawn; `first` comes before
/// them in the first turn. None makes the drawings too often.
#[track_caller]
fn assert_few(viewer: &mut Viewer, first: Option<Event>, what: &str) {
    let mut events: Vec<Event> = first.into_iter().chain(ends()).collect();
    let mut quiet = 0;
    for n in 0.. {
        let made = turn(viewer, events);
        assert!(made <= MOST, "{what}, turn {n}: made {made} times");
        quiet = if viewer.is_busy() { 0 } else { quiet + 1 };
        if quiet == 3 {
            return;
        }
        events = ends().collect();
    }
}

/// The drawings of the document shown, which has the columns of the screen.
fn known(viewer: &mut Viewer) -> Drawings {
    let width = viewer.view.view_mut().size().unwrap().width.into();
    let session = viewer.view.session_mut();
    let document = session.current_plain().unwrap().clone();
    session.known_drawings(&document, width, WidthOptions::default(), Glyphs::Unicode)
}

/// How many formulas of the document have a picture.
fn pictures() -> usize {
    let is_drawn = |n: &usize| TEX[n % TEX.len()] != "\\nosuch";
    (0..FORMULAS).filter(is_drawn).count()
}

#[test]
fn a_turn_in_which_many_jobs_end_makes_the_drawings_twice_at_the_most() {
    for kind in KINDS {
        // The workers wait, and are let go after the first turn.
        let text = text_of(kind);
        let mut viewer = Viewer::new(
            &text,
            Setup {
                open: false,
                ..Setup::default()
            },
        );
        let opened = made(&mut viewer);
        assert!(opened <= MOST, "{kind}, opened: made {opened} times");
        let first = turn(&mut viewer, ends());
        assert!(first <= MOST, "{kind}, the first turn: made {first} times");
        viewer.gate.open();
        assert_few(&mut viewer, None, kind);
        assert_eq!(known(&mut viewer).len(), pictures(), "{kind}: the premise");

        let bottom = command("view.goto", json!({"target": "bottom"}));
        assert_few(&mut viewer, Some(bottom), &format!("{kind}, to the end"));

        viewer.write("doc.md", &format!("one more $z$\n\n{text}"));
        let reload = command("doc.reload", json!({}));
        assert_few(&mut viewer, Some(reload), &format!("{kind}, reloaded"));
        let drawn = known(&mut viewer).len();
        assert_eq!(drawn, pictures() + 1, "{kind}: the premise");
    }
}
