//! With the column cursor on, a click on a row that has no place for it: the
//! rule under a table's header, a blank row. The nearest place is taken where
//! it is on the screen; else the row clicked is current, and nothing scrolls.

mod mouse_common;

use mouse_common::*;
use pathlamp_tui::{EventLoop, Size};
use serde_json::json;

const SIZE: Size = Size {
    width: 40,
    height: 8,
};

/// Scrolls so that layout line `down` is the top row, with the column cursor
/// on.
fn place(view: &mut EventLoop, down: u64) {
    ok(view, "view.column", json!({"enabled": false}));
    ok(view, "view.goto", json!({"target": "top"}));
    for _ in 0..4 {
        let count = down - top(view);
        if count == 0 {
            break;
        }
        ok(view, "view.scroll", json!({"unit": "line", "count": count}));
    }
    ok(view, "view.column", json!({"enabled": true}));
    assert_eq!(top(view), down, "the premise");
}

/// Clicks, each time from [`place`] at `down`, on every row that draws no
/// letter or digit. Returns how many clicks those are.
fn click_rows_without_text(view: &mut EventLoop, down: u64) -> usize {
    let mut clicked = 0;
    place(view, down);
    let shown = screen(view);
    let blank = |row: &u16| !shown[usize::from(row - 1)].contains(char::is_alphanumeric);
    for row in (2..SIZE.height).filter(blank) {
        for col in [1, 4, 30] {
            clicked += 1;
            place(view, down);
            let hscroll = info(view)["hscroll"].clone();
            click(view, col, row);
            let place = ok(view, "view.cursor", json!({}));
            let what = format!("top {down}, col {col}, row {row}: {place}\n{shown:#?}");
            assert_eq!(top(view), down, "{what}");
            assert_eq!(info(view)["hscroll"], hscroll, "{what}");
            let index = place["index"].as_u64().unwrap();
            assert!((down..down + 6).contains(&index), "{what}");
        }
    }
    clicked
}

#[test]
fn a_click_on_the_rule_at_the_top_scrolls_nothing() {
    let rows = "a,b\n".repeat(30);
    let (mut view, _dir) = viewing_file("doc.csv", &format!("k,wide\n{rows}"), SIZE, true);
    assert_eq!(click_rows_without_text(&mut view, 1), 3);
    click(&mut view, 4, 2);
    let place = ok(&mut view, "view.cursor", json!({}));
    assert_eq!(place["index"], 1, "the rule itself: {place}");
}

#[test]
fn a_click_on_the_rule_with_the_header_on_the_screen_is_on_the_header() {
    let rows = "a,b\n".repeat(30);
    let (mut view, _dir) = viewing_file("doc.csv", &format!("k,wide\n{rows}"), SIZE, true);
    ok(&mut view, "view.column", json!({"enabled": true}));
    click(&mut view, 4, 5);
    click(&mut view, 4, 3);
    let place = ok(&mut view, "view.cursor", json!({}));
    assert_eq!((&place["index"], &place["line"]), (&json!(0), &json!(1)));
}

#[test]
fn a_click_on_a_blank_row_scrolls_nothing() {
    let records =
        "{\"a\": 1, \"b\": {\"long\": \"some words of a text\", \"c\": [1, 2]}}\n".repeat(3);
    let blanks = "one\n\n\n\n\n\n\n\ntwo\n\n\n\n".repeat(2);
    let code = format!("x\n\n```text\n{}```\n\nend\n", "code\n\n\n".repeat(5));
    for (name, text) in [
        ("doc.jsonl", &records),
        ("doc.txt", &blanks),
        ("doc.md", &blanks),
        ("code.md", &code),
    ] {
        let (mut view, _dir) = viewing_file(name, text, SIZE, true);
        if name == "doc.jsonl" {
            ok(&mut view, "view.format", json!({"enabled": true}));
        }
        ok(&mut view, "view.goto", json!({"target": "bottom"}));
        let end = top(&mut view);
        let clicked: usize = (0..end)
            .map(|down| click_rows_without_text(&mut view, down))
            .sum();
        assert!(clicked > 0, "{name}");
    }
}
