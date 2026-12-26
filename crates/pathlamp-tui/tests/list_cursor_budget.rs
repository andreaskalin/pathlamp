//! What stepping a list by entry (P105, `list_cursor.rs`) costs: a large
//! count, and a press in a very long entry. A timing test, so its file
//! name ends in `_budget` and it runs alone in `cargo xtask ci`.

mod mouse_common;

#[path = "../../../test-support/in_turns.rs"]
mod in_turns;

use in_turns::in_turns;
use std::time::{Duration, Instant};

use mouse_common::*;
use pathlamp_tui::{EventLoop, Size};
use serde_json::json;
use tempfile::TempDir;

/// The results document of the lines that hold `pattern` in a file of
/// `lines`.
fn results(lines: &[String], pattern: &str, width: u16, height: u16) -> (EventLoop, TempDir) {
    let (mut view, dir) = viewing_file(
        "lines.txt",
        &(lines.join("\n") + "\n"),
        Size { width, height },
        true,
    );
    ok(
        &mut view,
        "search.filter_lines",
        json!({ "pattern": pattern }),
    );
    view.draw().unwrap();
    (view, dir)
}

fn step(view: &mut EventLoop, count: i64) {
    ok(view, "view.scroll", json!({"unit": "line", "count": count}));
}

fn row(view: &mut EventLoop) -> u64 {
    ok(view, "view.cursor", json!({}))["index"]
        .as_u64()
        .unwrap()
}

/// Prints and returns what `count` costs in `view`.
fn took(view: &mut EventLoop, count: i64, what: &str) -> Duration {
    let started = Instant::now();
    step(view, count);
    let took = started.elapsed();
    println!("{what}: {took:?}");
    took
}

/// Many entries of two rows, a count of all of them. The heights of the
/// entries are measured once, as `G` measures them, and stepping adds
/// little to that.
#[test]
fn a_count_over_all_of_many_entries_costs_about_what_the_bottom_does() {
    const ENTRIES: usize = 25_000;
    let lines: Vec<String> = (0..ENTRIES)
        .map(|i| format!("src/some/long/path/of/a/file/number_{i}.rs with more words"))
        .collect();
    // A busy machine can make any one step slow: the fastest of each
    // over some runs, each from new viewers, counts.
    let run = || {
        let (mut bottom, _bottom_dir) = results(&lines, "words", 40, 30);
        let started = Instant::now();
        ok(&mut bottom, "view.goto", json!({"target": "bottom"}));
        let measured = started.elapsed();
        println!("bottom: {measured:?}");
        let (mut view, _dir) = results(&lines, "words", 40, 30);
        let down = took(&mut view, 25_000, "count of all, unmeasured");
        assert_eq!(cursor(&mut view), ENTRIES as u64);
        let up = took(&mut view, -25_000, "count back, measured");
        assert_eq!(cursor(&mut view), 1);
        let again = took(&mut view, 25_000, "count of all, measured");
        took(&mut view, -1, "one press");
        [measured, down, up, again]
    };
    let room = Duration::from_millis(if cfg!(debug_assertions) { 1000 } else { 100 });
    in_turns(1, run, |&[measured, down, up, again]| {
        down < 2 * measured + room && up < room && again < room
    })
    .unwrap_or_else(|[measured, down, up, again]| {
        panic!("{down:?}, {up:?}, {again:?}, bottom {measured:?}")
    });
}

/// A press in an entry of a megabyte costs no layout of it.
#[test]
fn a_press_in_an_entry_of_a_megabyte_is_cheap() {
    let long = "words of a very long line ".repeat(40_000);
    let lines = ["first words".to_owned(), long, "last words".to_owned()];
    // As above, the fastest over some runs of the slowest press.
    let run = || {
        let (mut view, _dir) = results(&lines, "words", 40, 30);
        took(&mut view, 1, "onto the long entry");
        let mut worst = Duration::ZERO;
        for _ in 0..5 {
            worst = worst.max(took(&mut view, 1, "in the long entry"));
        }
        assert_eq!((cursor(&mut view), top(&mut view)), (2, 6), "a row a press");
        took(&mut view, 1_000_000, "to the end");
        assert_eq!(cursor(&mut view), 3);
        assert!(row(&mut view) > 20_000, "the entry is of many rows");
        took(&mut view, -1, "back onto it");
        [worst]
    };
    let room = Duration::from_millis(if cfg!(debug_assertions) { 500 } else { 50 });
    in_turns(1, run, |&[worst]| worst < room).unwrap_or_else(|[worst]| panic!("{worst:?}"));
}
