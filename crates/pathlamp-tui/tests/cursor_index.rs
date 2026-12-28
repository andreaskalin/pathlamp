//! `view.cursor` with `index`: the layout line it names becomes the current
//! one, and nothing scrolls when that is on the screen. A click sends it, on
//! a link that stays on the document and in the directory pane as well.

mod mouse_common;

use mouse_common::*;
use pathlamp_tui::{EventLoop, Size};
use serde_json::{Value, json};
use tempfile::TempDir;

const SIZE: Size = Size {
    width: 80,
    height: 12,
};

/// The rows of the document on the screen.
const ROWS: u64 = 10;

fn short_lines() -> (EventLoop, TempDir) {
    let text: String = (1..=100).map(|n| format!("line {n}\n")).collect();
    viewing_file("short.txt", &text, SIZE, true)
}

/// Runs `view.cursor` with `params`: the layout line it says, and the top.
fn put(view: &mut EventLoop, params: Value) -> (u64, u64) {
    let index = ok(view, "view.cursor", params)["index"].as_u64().unwrap();
    (index, top(view))
}

#[test]
fn a_line_on_the_screen_becomes_current_and_nothing_scrolls() {
    let (mut view, _dir) = short_lines();
    ok(
        &mut view,
        "view.scroll",
        json!({"unit": "line", "count": 40}),
    );
    let first = top(&mut view);
    assert!(first > 0, "scrolled");
    for index in first..first + ROWS {
        assert_eq!(put(&mut view, json!({"index": index})), (index, first));
    }
}

#[test]
fn a_line_off_the_screen_scrolls_as_far_as_its_source_line_does() {
    for index in [0, 5, 20, 29, 40, 41, 60, 98, 99] {
        let at = |params| {
            let (mut view, _dir) = short_lines();
            ok(&mut view, "view.cursor", json!({"index": 35}));
            ok(
                &mut view,
                "view.goto",
                json!({"target": "line", "value": 31}),
            );
            assert_eq!(top(&mut view), 30);
            put(&mut view, params)
        };
        assert_eq!(
            at(json!({ "index": index })),
            at(json!({ "line": index + 1 })),
            "{index}"
        );
    }
}

#[test]
fn a_line_outside_the_document_is_the_nearest_one() {
    let (mut view, _dir) = short_lines();
    for past in [100, 5000, i64::MAX] {
        put(&mut view, json!({"index": 0}));
        assert_eq!(put(&mut view, json!({"index": past})), (99, 90), "{past}");
    }
    assert_eq!(put(&mut view, json!({"index": -3})), (0, 0));
}

#[test]
fn an_index_beside_a_line_or_a_column_is_refused_and_moves_nothing() {
    let (mut view, _dir) = short_lines();
    put(&mut view, json!({"index": 4}));
    for other in ["line", "col"] {
        let mut params = json!({"index": 7});
        params[other] = json!(2);
        let error = dispatch(&mut view, "view.cursor", params).unwrap_err();
        assert_eq!(error["code"], -32602, "{error}");
        assert_eq!(error["data"]["kind"], "view.cursor_params", "{error}");
        assert_eq!(put(&mut view, json!({})), (4, 0), "{other}");
    }
}

/// A paragraph of `count` words and then `ending`.
fn tall(count: usize, ending: &str) -> String {
    let words: Vec<String> = (0..count).map(|n| format!("w{n:05}")).collect();
    format!("first\n\n{} {ending}\n\nlast\n", words.join(" "))
}

/// The session is told of the row clicked as it is of a row stepped to.
#[test]
fn a_click_tells_the_session_what_a_step_to_the_row_does() {
    let text = tall(600, "end");
    let mut told = Vec::new();
    for clicked in [true, false] {
        let (mut view, _dir) = viewing_file("doc.md", &text, SIZE, true);
        ok(
            &mut view,
            "view.scroll",
            json!({"unit": "line", "count": 25}),
        );
        ok(
            &mut view,
            "view.scroll",
            json!({"unit": "line", "count": -2}),
        );
        if clicked {
            let from = ok(&mut view, "view.cursor", json!({}))["index"].clone();
            let row = from.as_u64().unwrap() - top(&mut view) + 2;
            click(&mut view, 10, u16::try_from(row + 1).unwrap());
        } else {
            ok(
                &mut view,
                "view.scroll",
                json!({"unit": "line", "count": 1}),
            );
        }
        told.push(ok(&mut view, "session.info", json!({}))["location"]["pos"].clone());
    }
    assert_eq!(told[0], told[1]);
    assert_eq!(told[0]["line"], 3);
}

/// A link that opens nothing here leaves the view where it was clicked, deep
/// in a line taller than the screen.
#[test]
fn a_click_on_a_link_that_stays_on_the_document_scrolls_nothing() {
    let text = tall(600, "[gone](missing.md) end");
    let (mut view, _dir) = viewing_file("doc.md", &text, SIZE, true);
    ok(&mut view, "view.goto", json!({"target": "bottom"}));
    let (col, row) = cell_of(&mut view, "gone", 1);
    let shown = top(&mut view);
    assert!(shown > 10, "the line is tall: {shown}");
    click(&mut view, col, row);
    let at = put(&mut view, json!({}));
    assert_eq!(at, (shown + u64::from(row) - 2, shown));
}

/// The directory pane on a directory of many files, scrolled some way down.
fn pane() -> (EventLoop, TempDir) {
    let dir = workdir();
    for n in 0..40 {
        std::fs::write(dir.path().join(format!("f{n:02}.md")), "# x\n").unwrap();
    }
    let mut view = viewing_path(&dir.path().join("f20.md"), SIZE, true);
    ok(&mut view, "pane.toggle", json!({"name": "dir"}));
    (view, dir)
}

/// The rows of the listing: under the breadcrumbs and the pane's title.
fn listing(view: &mut EventLoop) -> Vec<String> {
    let rows = screen(view);
    let names = rows[2..rows.len() - 1].iter();
    names
        .map(|row| row.chars().skip(1).take(30).collect())
        .collect()
}

#[test]
fn a_click_on_an_entry_of_the_directory_pane_does_not_scroll_it() {
    for focused in [true, false] {
        for row in [3, 4, SIZE.height - 2, SIZE.height - 1] {
            let (mut view, _dir) = pane();
            if !focused {
                ok(&mut view, "pane.focus", json!({"name": "document"}));
            }
            let before = listing(&mut view);
            let name = before[usize::from(row) - 3].trim().to_owned();
            click(&mut view, 6, row);
            assert_eq!(focus(&mut view), "dir");
            let what = format!("row {row} ({name}), focused {focused}");
            assert_eq!(listing(&mut view), before, "{what}");
            let rows = screen(&mut view);
            let marked = rows.iter().position(|row| row.starts_with('>'));
            assert_eq!(marked, Some(usize::from(row) - 1), "{what}: {rows:#?}");
        }
    }
}
