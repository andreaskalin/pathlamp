//! Review fixes of the record view's row step: the contexts it puts on
//! the key stack, and the places it steps rows or falls back.

mod mouse_common;

use codeless_tui::{EventLoop, Size};
use mouse_common::*;
use serde_json::{Value, json};

const TEXT: &str = "# Title\n\nsome text\n";

fn feed(view: &mut EventLoop, keys: &str) -> Value {
    ok(view, "keys.feed", json!({"keys": keys}))
}

fn dispatched(fed: &Value) -> Vec<String> {
    fed["dispatched"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["command"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn the_record_view_in_the_help_keeps_the_helps_own_keys() {
    let (mut view, _tmp) = viewing_file(
        "t.md",
        TEXT,
        Size {
            width: 100,
            height: 40,
        },
        false,
    );
    feed(&mut view, "g");
    feed(&mut view, "?");
    // A table row of the key sheet: go there, turn the record view on.
    let rows = screen(&mut view);
    let at = rows
        .iter()
        .position(|l| l.contains('│'))
        .expect("a table row in the help");
    let line = ok(&mut view, "view.cursor", json!({}))["line"]
        .as_u64()
        .unwrap();
    let top = top(&mut view) as usize;
    let _ = line;
    let row = at.saturating_sub(1) + top;
    ok(&mut view, "view.cursor", json!({"line": row + 1}));
    let on = feed(&mut view, "x");
    assert_eq!(dispatched(&on), ["view.record"], "{on}");
    feed(&mut view, "g");
    let back = feed(&mut view, "?");
    assert_eq!(dispatched(&back), ["nav.back"], "g ? of the help context");
}

fn step(view: &mut EventLoop, count: i64) -> Value {
    ok(view, "view.record_step", json!({"count": count}))
}

/// A page: a title, a table of `rows` one-line body rows (its header on
/// source line 3, the divider on 4, row `n` on line `n + 4`) and text
/// after it, with more paragraphs below.
fn big_table(rows: usize) -> String {
    let mut text = String::from("# Title\n\n| key | value |\n|---|---|\n");
    for n in 1..=rows {
        text.push_str(&format!("| k{n} | v{n} |\n"));
    }
    text.push_str("\nafter the table\n");
    for n in 1..=30 {
        text.push_str(&format!("\nfiller {n}\n"));
    }
    text
}

fn record_at_header(text: &str, width: u16) -> (EventLoop, tempfile::TempDir) {
    let (mut view, tmp) = viewing_file("t.md", text, Size { width, height: 12 }, false);
    ok(&mut view, "view.cursor", json!({"line": 3}));
    ok(&mut view, "view.record", json!({"enabled": true}));
    (view, tmp)
}

#[test]
fn a_count_past_the_end_of_a_big_table_leaves_it() {
    let (mut view, _tmp) = record_at_header(&big_table(1000), 60);
    assert_eq!(step(&mut view, 100)["row"], 100);
    let left = step(&mut view, 1500);
    assert_eq!(left.get("row"), None, "{left}");
    // The table's last line is source line 1004; `after the table`
    // follows it.
    assert!(left["line"].as_u64().unwrap() >= 1005, "{left}");
    assert!(screen(&mut view).join("\n").contains("after the table"));
}

#[test]
fn a_count_before_the_header_of_a_big_table_leaves_it_upwards() {
    let (mut view, _tmp) = record_at_header(&big_table(1000), 60);
    step(&mut view, 900);
    let left = step(&mut view, -2000);
    assert_eq!(left.get("row"), None, "{left}");
    assert!(left["line"].as_u64().unwrap() < 3, "{left}");
}

#[test]
fn one_step_down_from_a_last_row_taller_than_the_screen_leaves_the_table() {
    let mut text = big_table(1000);
    let tall = vec!["word"; 200].join(" ");
    text = text.replacen(
        "\nafter the table",
        &format!("| klast | {tall} |\n\nafter the table"),
        1,
    );
    let (mut view, _tmp) = record_at_header(&text, 40);
    assert_eq!(step(&mut view, 1001)["row"], 1001);
    let left = step(&mut view, 1);
    assert_eq!(left.get("row"), None, "{left}");
    assert!(screen(&mut view).join("\n").contains("after the table"));
}

#[test]
fn a_large_delimited_file_steps_in_bounded_time() {
    let mut csv = String::from("a,b\n");
    for n in 0..200_000 {
        csv.push_str(&format!("{n},x\n"));
    }
    let (mut view, _tmp) = viewing_file(
        "big.csv",
        &csv,
        Size {
            width: 40,
            height: 12,
        },
        false,
    );
    ok(&mut view, "view.record", json!({"enabled": true}));
    let started = std::time::Instant::now();
    for _ in 0..20 {
        step(&mut view, 1);
    }
    assert_eq!(step(&mut view, 1000)["row"], 1020);
    assert!(
        started.elapsed() < std::time::Duration::from_secs(5),
        "21 steps took {:?}",
        started.elapsed()
    );
}

#[test]
fn the_fallback_step_reports_the_table_row_it_lands_on() {
    let (mut view, _tmp) = viewing_file(
        "t.md",
        &big_table(5),
        Size {
            width: 60,
            height: 12,
        },
        false,
    );
    ok(&mut view, "view.cursor", json!({"line": 2}));
    // The record view is off: a layout line step, onto the header.
    let moved = step(&mut view, 1);
    assert_eq!(moved["row"], 0, "{moved}");
    assert_eq!(step(&mut view, 1)["row"], 0, "the divider shows the header");
    assert_eq!(step(&mut view, 1)["row"], 1);
}

#[test]
fn the_mouse_wheel_steps_rows_in_the_record_view() {
    let (mut view, _tmp) = viewing_file(
        "t.md",
        &big_table(30),
        Size {
            width: 60,
            height: 12,
        },
        true,
    );
    ok(&mut view, "view.cursor", json!({"line": 3}));
    ok(&mut view, "view.record", json!({"enabled": true}));
    wheel(&mut view, true, 5, 5);
    assert_eq!(
        ok(&mut view, "view.record", json!({"enabled": true}))["row"],
        1
    );
    wheel(&mut view, true, 5, 5);
    assert_eq!(
        ok(&mut view, "view.record", json!({"enabled": true}))["row"],
        2
    );
    wheel(&mut view, false, 5, 5);
    assert_eq!(
        ok(&mut view, "view.record", json!({"enabled": true}))["row"],
        1
    );
}

#[test]
fn the_record_context_is_on_the_key_stack_only_while_the_record_view_is_on() {
    let (mut view, _tmp) = record_at_header(&big_table(5), 60);
    // A key only the record context binds, to see whether it is in effect.
    ok(
        &mut view,
        "keys.bind",
        json!({"context": "record", "keys": "Q", "command": "view.record_step"}),
    );
    assert_eq!(dispatched(&feed(&mut view, "Q")), ["view.record_step"]);
    feed(&mut view, "x");
    assert!(
        dispatched(&feed(&mut view, "Q")).is_empty(),
        "off: no record context"
    );
    feed(&mut view, "x");
    assert_eq!(dispatched(&feed(&mut view, "Q")), ["view.record_step"]);
}
