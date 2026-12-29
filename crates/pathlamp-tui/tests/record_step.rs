//! `view.record_step`: with the record view on, one line step moves to
//! the next table row, however many layout lines the row and the
//! header's divider take; with it off, or outside a table, it is a line
//! step.
//!
//! The viewer is 12 rows high: the breadcrumbs bar, 10 rows of document
//! and the status line.

mod mouse_common;

use mouse_common::*;
use pathlamp_tui::{EventLoop, Size};
use serde_json::{Value, json};

const TEXT: &str = "\
# Title

| name-aaaaaaaa | col-bbbbbbbbbb | col-cccccccccc | col-dddddddddd | col-eeeeeeeeee |
|---|---|---|---|---|
| row1-aaaaaaa | b1-bbbbbbbbbbb | c1-ccccccccccc | d1-ddddddddddd | e1-eeeeeeeeeee |
| row2-aaaaaaa | b2-bbbbbbbbbbb | c2-ccccccccccc | d2-ddddddddddd | e2-eeeeeeeeeee |
| row3-aaaaaaa | b3-bbbbbbbbbbb | c3-ccccccccccc | d3-ddddddddddd | e3-eeeeeeeeeee |
| row4-aaaaaaa | b4-bbbbbbbbbbb | c4-ccccccccccc | d4-ddddddddddd | e4-eeeeeeeeeee |

after the table
";

/// The document with more below it than the screen shows, so that a
/// line step has room to scroll.
fn long() -> String {
    let filler: String = (1..=20).map(|n| format!("\nfiller {n}\n")).collect();
    format!("{TEXT}{filler}")
}

/// The source line of the table's header, and the lines of its rows.
const HEADER: u64 = 3;

fn record_view(text: &str, width: u16) -> (EventLoop, tempfile::TempDir) {
    let (mut view, tmp) = viewing_file("t.md", text, Size { width, height: 12 }, false);
    ok(&mut view, "view.cursor", json!({"line": HEADER}));
    ok(&mut view, "view.record", json!({"enabled": true}));
    (view, tmp)
}

fn shown(view: &mut EventLoop) -> String {
    screen(view).join("\n")
}

fn step(view: &mut EventLoop, count: i64) -> Value {
    ok(view, "view.record_step", json!({"count": count}))
}

/// Which body row's record is on screen: the `n` of `rown-`, or `None`
/// for the header's or for no record.
fn row_shown(view: &mut EventLoop) -> Option<usize> {
    let text = shown(view);
    (1..=4).find(|n| text.contains(&format!("row{n}-")))
}

#[test]
fn one_step_from_the_header_shows_the_first_row_and_one_more_the_second() {
    let (mut view, _tmp) = record_view(TEXT, 100);
    assert_eq!(row_shown(&mut view), None, "the header's record");
    assert_eq!(step(&mut view, 1)["row"], 1);
    assert_eq!(row_shown(&mut view), Some(1));
    assert_eq!(step(&mut view, 1)["row"], 2);
    assert_eq!(row_shown(&mut view), Some(2));
}

#[test]
fn up_steps_back_one_row_each() {
    let (mut view, _tmp) = record_view(TEXT, 100);
    step(&mut view, 3);
    assert_eq!(row_shown(&mut view), Some(3));
    step(&mut view, -1);
    assert_eq!(row_shown(&mut view), Some(2));
    step(&mut view, -1);
    assert_eq!(row_shown(&mut view), Some(1));
    step(&mut view, -1);
    assert_eq!(row_shown(&mut view), None, "the header again");
}

#[test]
fn a_table_that_wrapped_steps_one_row_per_step_down_and_up() {
    let (mut view, _tmp) = record_view(TEXT, 40);
    let mut tall = false;
    let mut at = cursor(&mut view);
    for row in 1..=4 {
        step(&mut view, 1);
        assert_eq!(row_shown(&mut view), Some(row));
        let now = cursor(&mut view);
        tall |= now - at > 1;
        at = now;
    }
    assert!(tall, "a row takes more than one layout line at 40 columns");
    for row in (1..4).rev() {
        step(&mut view, -1);
        assert_eq!(row_shown(&mut view), Some(row));
    }
}

#[test]
fn a_count_steps_that_many_rows() {
    let (mut view, _tmp) = record_view(TEXT, 100);
    assert_eq!(step(&mut view, 3)["row"], 3);
    assert_eq!(row_shown(&mut view), Some(3));
}

#[test]
fn at_the_last_row_a_step_down_leaves_the_table() {
    let (mut view, _tmp) = record_view(TEXT, 100);
    step(&mut view, 4);
    assert_eq!(row_shown(&mut view), Some(4));
    let left = step(&mut view, 1);
    assert_eq!(left.get("row"), None, "{left}");
    let screen = shown(&mut view);
    assert!(screen.contains("after the table"), "{screen}");
    assert!(
        screen
            .lines()
            .any(|l| l.contains("name-aaaaaaaa") && l.contains("col-bbbbbbbbbb")),
        "the table's header on one line: the document, not a record: {screen}"
    );
    let line = ok(&mut view, "view.cursor", json!({}))["line"]
        .as_u64()
        .unwrap();
    assert_eq!(line, left["line"].as_u64().unwrap());
    // The table's last row is source line 8; the blank line follows.
    assert_eq!(line, 9, "after the table");
}

#[test]
fn at_the_header_a_step_up_moves_to_the_line_before_the_table() {
    let (mut view, _tmp) = record_view(TEXT, 100);
    let left = step(&mut view, -1);
    assert_eq!(left.get("row"), None, "{left}");
    // The title: the blank line below it belongs to the table.
    assert_eq!(left["line"], 1, "{left}");
    let rows = screen(&mut view);
    assert_eq!(rows[1].trim_end(), "# Title", "{rows:#?}");
    assert!(
        rows[3].contains("name-aaaaaaaa") && rows[3].contains("col-bbbbbbbbbb"),
        "the table's header on one line, as the document draws it: {rows:#?}"
    );
}

#[test]
fn a_delimited_file_steps_to_the_next_record() {
    let csv = "name,age\nann,31\nbob,47\ncy,52\n";
    let (mut view, _tmp) = viewing_file(
        "d.csv",
        csv,
        Size {
            width: 60,
            height: 12,
        },
        false,
    );
    ok(&mut view, "view.record", json!({"enabled": true}));
    assert_eq!(step(&mut view, 1)["row"], 1);
    assert!(shown(&mut view).contains("ann"));
    assert_eq!(step(&mut view, 1)["row"], 2);
    let text = shown(&mut view);
    assert!(text.contains("bob") && !text.contains("ann"), "{text}");
}

/// What a view shows of where it is: enough to tell two scrolls apart.
fn place(view: &mut EventLoop) -> (Value, Value, Value) {
    let info = info(view);
    (
        info["top"].clone(),
        info["cursor"].clone(),
        info["line"].clone(),
    )
}

#[test]
fn with_the_record_view_off_it_steps_as_view_scroll_does() {
    for count in [1, 3, -1] {
        let (mut stepped, _a) = record_view(&long(), 100);
        let (mut scrolled, _b) = record_view(&long(), 100);
        ok(&mut stepped, "view.record", json!({"enabled": false}));
        ok(&mut scrolled, "view.record", json!({"enabled": false}));
        step(&mut stepped, count);
        ok(
            &mut scrolled,
            "view.scroll",
            json!({"unit": "line", "count": count}),
        );
        assert_eq!(place(&mut stepped), place(&mut scrolled), "count {count}");
    }
}

#[test]
fn outside_a_table_it_steps_as_view_scroll_does() {
    let size = Size {
        width: 100,
        height: 12,
    };
    let (mut stepped, _a) = viewing_file("t.md", &long(), size, false);
    let (mut scrolled, _b) = viewing_file("t.md", &long(), size, false);
    let moved = step(&mut stepped, 2);
    ok(
        &mut scrolled,
        "view.scroll",
        json!({"unit": "line", "count": 2}),
    );
    assert_eq!(place(&mut stepped), place(&mut scrolled));
    // Two layout lines down is the table's header: a row, as the fallback reports it.
    assert_eq!(moved["row"], 0, "{moved}");
}

#[test]
fn view_scroll_reports_the_top_layout_line_and_its_source_line() {
    let text: String = (1..=40).map(|n| format!("line {n}\n")).collect();
    let (mut view, _tmp) = viewing_file(
        "t.txt",
        &text,
        Size {
            width: 60,
            height: 12,
        },
        false,
    );
    let moved = ok(&mut view, "view.scroll", json!({"unit": "page"}));
    let top = moved["top"].as_u64().unwrap();
    assert!(top > 0);
    assert_eq!(moved["top"], info(&mut view)["top"]);
    // A text document has a layout line to a source line.
    assert_eq!(moved["line"].as_u64().unwrap(), top + 1);
    assert_ne!(
        moved["line"],
        info(&mut view)["line"],
        "the cursor is not on the top line, whose `line` is not the cursor's"
    );
}

#[test]
fn view_scroll_in_the_record_view_still_reports_the_table_layouts_top_line() {
    let (mut view, _tmp) = record_view(TEXT, 100);
    let moved = ok(&mut view, "view.scroll", json!({"unit": "line"}));
    assert_eq!(moved["top"], info(&mut view)["top"]);
    assert!(moved["line"].as_u64().unwrap() >= 1);
}

fn feed(view: &mut EventLoop, keys: &str) {
    ok(view, "keys.feed", json!({"keys": keys}));
}

/// The line-step keys of each shipped profile, down and up. The Ctrl
/// chords are aliases of the unmodified keys; the arrows come from the
/// base layer.
const PROFILES: [(&str, &[&str], &[&str]); 3] = [
    ("vi", &["j", "down"], &["k", "up"]),
    (
        "less",
        &["j", "e", "enter", "ctrl-e", "down"],
        &["k", "y", "ctrl-y", "up"],
    ),
    ("emacs", &["j", "ctrl-n", "down"], &["k", "ctrl-p", "up"]),
];

fn with_profile(name: &str) -> (EventLoop, tempfile::TempDir) {
    let (mut view, tmp) = record_view(&long(), 100);
    ok(&mut view, "keys.profile", json!({"name": name}));
    (view, tmp)
}

#[test]
fn each_profiles_line_step_keys_step_rows_in_the_record_view() {
    for (profile, down, up) in PROFILES {
        for key in down {
            let (mut view, _tmp) = with_profile(profile);
            feed(&mut view, key);
            assert_eq!(row_shown(&mut view), Some(1), "{profile} {key}");
            feed(&mut view, key);
            assert_eq!(row_shown(&mut view), Some(2), "{profile} {key}");
        }
        for key in up {
            let (mut view, _tmp) = with_profile(profile);
            step(&mut view, 2);
            feed(&mut view, key);
            assert_eq!(row_shown(&mut view), Some(1), "{profile} {key}");
        }
    }
}

#[test]
fn each_profiles_line_step_keys_scroll_one_layout_line_with_the_record_view_off() {
    for (profile, down, up) in PROFILES {
        for (key, count) in down
            .iter()
            .map(|k| (k, 1))
            .chain(up.iter().map(|k| (k, -1)))
        {
            let (mut keyed, _a) = with_profile(profile);
            let (mut scrolled, _b) = with_profile(profile);
            for view in [&mut keyed, &mut scrolled] {
                ok(view, "view.cursor", json!({"line": 5}));
                ok(view, "view.record", json!({"enabled": false}));
            }
            feed(&mut keyed, key);
            ok(
                &mut scrolled,
                "view.scroll",
                json!({"unit": "line", "count": count}),
            );
            assert_eq!(place(&mut keyed), place(&mut scrolled), "{profile} {key}");
        }
    }
}

#[test]
fn a_typed_count_steps_that_many_rows() {
    let (mut view, _tmp) = record_view(TEXT, 100);
    feed(&mut view, "3");
    feed(&mut view, "j");
    assert_eq!(row_shown(&mut view), Some(3));
}

#[test]
fn the_record_context_binds_the_row_step_and_falls_through_to_document() {
    let (mut view, _tmp) = record_view(TEXT, 100);
    let effective = ok(&mut view, "keys.effective", json!({"context": "record"}));
    let bindings = effective["bindings"].as_array().unwrap();
    let command = |keys: &str| {
        bindings
            .iter()
            .find(|b| b["keys"] == keys)
            .map(|b| b["command"].as_str().unwrap().to_owned())
    };
    assert_eq!(command("j").as_deref(), Some("view.record_step"));
    assert_eq!(command("k").as_deref(), Some("view.record_step count=-1"));
    assert!(
        command("x").is_some(),
        "x of document falls through: {bindings:?}"
    );
}

#[test]
fn the_keys_leave_the_record_context_with_the_record_view() {
    let (mut view, _tmp) = record_view(&long(), 100);
    feed(&mut view, "x");
    let text = shown(&mut view);
    assert!(
        text.lines()
            .any(|l| l.contains("name-aaaaaaaa") && l.contains("col-bbbbbbbbbb")),
        "the record view is off: {text}"
    );
    let before = place(&mut view);
    feed(&mut view, "j");
    assert_ne!(place(&mut view), before, "a layout line scrolls");
    feed(&mut view, "x");
    feed(&mut view, "j");
    assert!(row_shown(&mut view).is_some(), "stepping rows again");
}

#[test]
fn a_step_of_no_rows_leaves_the_cursor_and_the_screen() {
    let text: String = (1..=2000).map(|n| format!("r{n},x\n")).collect();
    for record in [true, false] {
        for line in [1, 1000, 2000] {
            let (mut view, _tmp) = viewing_file(
                "t.csv",
                &text,
                Size {
                    width: 40,
                    height: 12,
                },
                false,
            );
            ok(
                &mut view,
                "view.goto",
                json!({"target": "line", "value": line}),
            );
            ok(&mut view, "view.record", json!({"enabled": record}));
            let before = (place(&mut view), screen(&mut view));
            step(&mut view, 0);
            assert_eq!(
                (place(&mut view), screen(&mut view)),
                before,
                "{record} {line}"
            );
        }
    }
}
