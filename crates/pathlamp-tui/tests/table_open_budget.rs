//! What a large table costs in time (release 5, large-tables-open, criterion
//! 5): a line down in a table of 8 times the rows is as cheap.
//!
//! The bound is a ratio of two times of the same thread on the CPU, measured
//! in turns, so it holds on a slow or a loaded machine. A timing test, so its
//! file name ends in `_budget` and it runs alone in `cargo xtask ci`.

mod mouse_common;

#[path = "../../../test-support/in_turns.rs"]
mod in_turns;
#[path = "../../../test-support/thread_time.rs"]
mod thread_time;

use in_turns::in_turns;
use thread_time::thread_time;

use mouse_common::*;
use pathlamp_tui::Size;
use serde_json::json;

const SIZE: Size = Size {
    width: 100,
    height: 30,
};

/// The rows of the larger tables: a file of about a megabyte.
const ROWS: usize = 16_000;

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
