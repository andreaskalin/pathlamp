//! What a large table costs in time (release 5, large-tables-open, criteria
//! 3 and 5): its first drawing beside the reading of the file, a line down in
//! a table of 8 times the rows, and the first sideways scroll beside laying
//! the whole table out. Until then the first drawing took 9 times the reading
//! and the sideways scroll as long again, on the main loop.
//!
//! Each bound is a ratio of two times of the same thread on the CPU, measured
//! in turns, so it holds on a slow or a loaded machine. A timing test, so its
//! file name ends in `_budget` and it runs alone in `cargo xtask ci`.

mod mouse_common;

#[path = "../../../test-support/in_turns.rs"]
mod in_turns;
#[path = "../../../test-support/thread_time.rs"]
mod thread_time;

use in_turns::in_turns;
use std::path::Path;
use std::time::Duration;
use thread_time::thread_time;

use mouse_common::*;
use pathlamp_core::Session;
use pathlamp_layout::{Glyphs, LayoutOptions, layout};
use pathlamp_tui::view::follow;
use pathlamp_tui::{Client, EventLoop, Size};
use serde_json::json;

const SIZE: Size = Size {
    width: 100,
    height: 30,
};

/// The rows of the larger tables: a file of about a megabyte.
const ROWS: usize = 16_000;

/// The rows of the table that is opened, so many that the window, which costs
/// the same in any file, is a small part.
const OPENED: usize = 40_000;

/// The first drawing takes at most the time of the reading divided by this. A
/// debug build copies the document and measures the table some two times slower
/// beside the reading than a release build does, whose bound is the story's.
const PART_OF_READING: u32 = if cfg!(debug_assertions) { 1 } else { 2 };

const FILES: [&str; 2] = ["table.csv", "table.md"];

/// Eight columns and some 60 bytes a row, wider than the screen together.
fn table(name: &str, rows: usize) -> String {
    let csv = name.ends_with(".csv");
    let line = |cells: [String; 8]| match csv {
        true => cells.join(",") + "\n",
        false => format!("| {} |\n", cells.join(" | ")),
    };
    let mut text = line(std::array::from_fn(|c| format!("column_number_{c}")));
    if !csv {
        text.push_str(&format!("|{}\n", "---|".repeat(8)));
    }
    for i in 0..rows {
        text.push_str(&line([
            format!("{i}"),
            "2026-12-27".to_owned(),
            format!("name {}", i % 977),
            "alpha beta".to_owned(),
            format!("{}.50", i % 1_013),
            "yes".to_owned(),
            format!("{}", i * 7 % 10_007),
            "gamma".to_owned(),
        ]));
    }
    text
}

fn session() -> Session {
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    no_watch::unwatched(&mut session);
    session
}

/// The time that `doc.open` of the file at `path` takes, and that of showing
/// the document and drawing the first frame after it.
fn opened(path: &Path) -> [Duration; 2] {
    let mut session = session();
    let open = json!({"path": path.to_str().unwrap()});
    let (done, reading) = thread_time(|| session.dispatch("doc.open", open));
    done.unwrap();
    let mut view = EventLoop::new(session, Client::new_virtual(caps(false)), SIZE);
    let (_, drawing) = thread_time(|| {
        follow(view.session_mut());
        view.draw().unwrap();
    });
    let shown = screen(&mut view);
    assert!(shown[1].contains("column_number_0"), "{shown:#?}");
    [reading, drawing]
}

#[test]
fn the_first_drawing_takes_at_most_half_the_time_of_the_reading() {
    let mut over = Vec::new();
    for name in FILES {
        let (_dir, path) = file(name, &table(name, OPENED));
        let round = || {
            let [reading, drawing] = opened(&path);
            println!("{name}: read in {reading:?}, drawn in {drawing:?}");
            [reading, drawing]
        };
        let within = |&[reading, drawing]: &[Duration; 2]| PART_OF_READING * drawing <= reading;
        if let Err([reading, drawing]) = in_turns(2, round, within) {
            over.push(format!(
                "{name}: read in {reading:?}, drawn in {drawing:?}, over the former / {PART_OF_READING}"
            ));
        }
    }
    assert!(over.is_empty(), "{over:#?}");
}

/// Some lines down from the middle, each drawn.
#[test]
fn a_line_down_costs_the_same_in_a_table_of_8_times_the_rows() {
    const PRESSES: usize = 40;
    for name in FILES {
        let mut views = [ROWS / 8, ROWS].map(|rows| {
            let (dir, path) = file(name, &table(name, rows));
            let mut view = viewing_path(&path, SIZE, false);
            let middle = json!({"target": "line", "value": rows / 2});
            ok(&mut view, "view.goto", middle);
            view.draw().unwrap();
            (view, dir)
        });
        let round = || {
            views.each_mut().map(|(view, _)| {
                let (_, took) = thread_time(|| {
                    for _ in 0..PRESSES {
                        ok(view, "view.scroll", json!({"unit": "line", "count": 1}));
                        view.draw().unwrap();
                    }
                });
                took
            })
        };
        let done = in_turns(3, round, |&[few, many]| 2 * many <= 3 * few);
        println!("{name}: {PRESSES} lines down, few and many rows: {done:?}");
        done.unwrap_or_else(|[few, many]| {
            panic!("{name}: {many:?} in {ROWS} rows, over 1.5 times {few:?} in an eighth")
        });
    }
}

#[test]
fn the_first_sideways_scroll_takes_a_tenth_of_laying_the_table_out() {
    for name in FILES {
        let (_dir, path) = file(name, &table(name, ROWS));
        let mut session = session();
        session
            .dispatch("doc.open", json!({ "path": path }))
            .unwrap();
        let document = session.current_document().unwrap().into_owned();
        let (width, options) = (usize::from(SIZE.width), LayoutOptions::default());
        let round = || {
            let (whole, laying) =
                thread_time(|| layout(&document, width, &options, Glyphs::Unicode));
            drop(whole);
            let mut view = viewing_path(&path, SIZE, false);
            let (_, scrolling) = thread_time(|| {
                ok(&mut view, "view.hscroll", json!({"count": 8}));
                view.draw().unwrap();
            });
            assert_eq!(info(&mut view)["hscroll"], json!(8));
            println!("{name}: laid out in {laying:?}, scrolled in {scrolling:?}");
            [laying, scrolling]
        };
        in_turns(2, round, |&[laying, scrolling]| 10 * scrolling <= laying).unwrap_or_else(
            |[laying, scrolling]| {
                panic!("{name}: scrolled in {scrolling:?}, over a tenth of {laying:?}")
            },
        );
    }
}
