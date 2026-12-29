//! What a table of very many columns costs in time (release 5,
//! plain-cell-costs-little, criterion 4): to draw a window of one of 250
//! columns takes at most [`TIMES`] times what it takes for one of 8 columns
//! whose rows are as long.
//!
//! The bound is for a debug build, which is what `ci` runs: there each byte of a
//! cell costs enough to be most of the time in the table of few columns.
//!
//! The bound is a ratio of two times of the same thread on the CPU, measured
//! in turns, so it holds on a slow or a loaded machine. A timing test, so its
//! file name ends in `_budget` and it runs alone in `cargo xtask ci`.

mod mouse_common;

#[path = "../../../test-support/in_turns.rs"]
mod in_turns;
#[path = "../../../test-support/thread_time.rs"]
mod thread_time;
#[path = "../../../test-support/whole_file.rs"]
mod whole_file;

use in_turns::in_turns;
use std::time::Duration;
use thread_time::thread_time;

use mouse_common::*;
use pathlamp_tui::{EventLoop, Size};
use serde_json::{Value, json};
use tempfile::TempDir;
use whole_file::read_whole;

const SIZE: Size = Size {
    width: 100,
    height: 40,
};

/// The most times longer that the many columns take.
const TIMES: u32 = 4;

const ROWS: usize = 900;

/// The bytes of a row in both tables: 250 cells of 9 with a comma each, or 8.
const ROW: usize = 2_500;

const FEW: usize = 8;
const MANY: usize = 250;

/// Rows of [`ROW`] bytes with `columns` cells, each of words with a space
/// after every fourth letter.
fn table(columns: usize) -> String {
    let mut text = String::new();
    for row in 0..=ROWS {
        let mut line = String::new();
        for column in 0..columns {
            let end = ROW * (column + 1) / columns - 1;
            let mut at = 0;
            while line.len() < end {
                let letter = b"abcdefghijklmnopqrstuvwxyz"[(row + column + at) % 26];
                line.push(if at % 5 == 4 { ' ' } else { char::from(letter) });
                at += 1;
            }
            // No space at the end of a cell.
            line.pop();
            line.push('x');
            line.push(',');
        }
        line.pop();
        line.push('\n');
        assert_eq!(line.len(), ROW);
        text.push_str(&line);
    }
    text
}

/// A viewer on the table of `columns` columns, drawn once.
fn viewer(columns: usize) -> (EventLoop, TempDir) {
    let (mut view, dir) = viewing_file("table.csv", &table(columns), SIZE, false);
    read_whole(&mut view);
    // Wider than the screen, one line to a row.
    let most = ok(&mut view, "view.hscroll", json!({"offset": 1_000_000}));
    assert!(most["offset"].as_u64().unwrap() > 2_000, "{most}");
    ok(&mut view, "view.hscroll", json!({"offset": 0}));
    let far = json!({"target": "line", "value": ROWS / 2});
    ok(&mut view, "view.goto", far);
    assert_eq!(top(&mut view), (ROWS / 2) as u64, "a line to a row");
    (view, dir)
}

/// Checks that `steps`, each drawn, take at most [`TIMES`] times longer in the
/// table of many columns. The first is not timed: it leaves the place that the
/// others end at.
#[track_caller]
fn assert_in_proportion(what: &str, away: Value, steps: &[(&str, Value)]) {
    let mut views = [FEW, MANY].map(viewer);
    let round = || {
        views.each_mut().map(|(view, _)| {
            ok(view, "view.goto", away.clone());
            view.draw().unwrap();
            let (_, took) = thread_time(|| {
                for (method, params) in steps {
                    ok(view, method, params.clone());
                    view.draw().unwrap();
                }
            });
            took
        })
    };
    let within = |&[few, many]: &[Duration; 2]| many <= TIMES * few;
    let done = in_turns(3, round, within);
    let (Ok([few, many]) | Err([few, many])) = done;
    let ratio = many.as_secs_f64() / few.as_secs_f64();
    println!("{what}: {few:?} with {FEW} columns, {many:?} with {MANY}, {ratio:.1} times");
    assert!(
        done.is_ok(),
        "{what}: {many:?} with {MANY} columns, over {TIMES} times {few:?} with {FEW}"
    );
}

fn line(value: usize) -> Value {
    json!({"target": "line", "value": value})
}

#[test]
fn a_window_far_away_takes_in_proportion_to_its_bytes_with_250_columns() {
    let far = [("view.goto", line(ROWS / 2))];
    assert_in_proportion("to a line", json!({"target": "top"}), &far);
}

#[test]
fn pages_down_take_in_proportion_to_their_bytes_with_250_columns() {
    let page = || ("view.scroll", json!({"unit": "page", "count": 1}));
    assert_in_proportion("pages down", line(200), &[page(), page(), page(), page()]);
}
