//! A jump to a place far down in a row of a table of many lines shows the
//! line that draws the place, as in a paragraph of many rows: a search, a
//! mark, a place in the history, a line and column.
//!
//! The viewer is 100 columns by 12 rows.

mod mouse_common;

use mouse_common::*;
use pathlamp_tui::{EventLoop, Size};
use serde_json::json;
use tempfile::TempDir;

/// Words `w00000` to `w03999`.
fn words() -> String {
    let words: Vec<String> = (0..4000).map(|i| format!("w{i:05}")).collect();
    words.join(" ")
}

/// A document with the words on one of its source lines, and whether they are in
/// a table that is made to wrap to the screen.
struct Text {
    name: &'static str,
    text: String,
    wrapped: bool,
}

fn texts() -> Vec<Text> {
    let rows = "| x | y |\n".repeat(1500);
    let markdown = format!(
        "| k | wide |\n|--|--|\n| a | first |\n| b | {} |\n{rows}",
        words()
    );
    let csv = format!("k,wide\na,first\nb,{}\n{}", words(), "x,y\n".repeat(1500));
    let two_lines = csv.replacen("b,", "\"b\nc\",", 1);
    let text = |name, text: &str, wrapped| Text {
        name,
        text: text.to_string(),
        wrapped,
    };
    vec![
        text(
            "paragraph.md",
            &format!("first\n\n{}\n\nlast\n", words()),
            false,
        ),
        text("capped.md", &markdown, false),
        text("wrapped.md", &markdown, true),
        text("capped.csv", &csv, false),
        text("wrapped.csv", &csv, true),
        text("two-lines.csv", &two_lines, false),
    ]
}

impl Text {
    fn view(&self) -> (EventLoop, TempDir) {
        let size = Size {
            width: 100,
            height: 12,
        };
        let (mut view, dir) = viewing_file(self.name, &self.text, size, true);
        if self.wrapped {
            ok(&mut view, "view.wrap", json!({"enabled": true}));
        }
        (view, dir)
    }

    /// Goes to the source line and column of `word`.
    fn go_to(&self, view: &mut EventLoop, word: &str) {
        let at = self.text.find(word).unwrap();
        let before = &self.text[..at];
        let start = before.rfind('\n').map_or(0, |at| at + 1);
        let line = before.matches('\n').count() + 1;
        go_to(view, line, at - start + 1);
    }
}

fn go_to(view: &mut EventLoop, line: usize, col: usize) {
    let path = ok(view, "doc.info", json!({}))["path"].clone();
    let place = json!({"path": path, "line": line, "col": col});
    ok(view, "nav.goto", place);
}

/// Whether `word` is on a row of the screen, seen by scrolling sideways.
fn on_rows(view: &mut EventLoop, word: &str) -> bool {
    let was = info(view)["hscroll"].clone();
    let end = ok(view, "view.hscroll", json!({"offset": 100_000}))["offset"].as_u64();
    let end = end.unwrap();
    let shown = (0..end).step_by(80).chain([end]).any(|offset| {
        ok(view, "view.hscroll", json!({ "offset": offset }));
        screen(view).iter().any(|row| row.contains(word))
    });
    ok(view, "view.hscroll", json!({ "offset": was }));
    shown
}

#[track_caller]
fn assert_shown(view: &mut EventLoop, word: &str, what: &str) {
    assert!(on_rows(view, word), "{what}: {word}, {:#?}", screen(view));
}

#[test]
fn a_search_shows_the_line_of_its_match() {
    for text in texts() {
        for column in [false, true] {
            let what = format!("{}, column {column}", text.name);
            let (mut view, _dir) = text.view();
            ok(&mut view, "view.column", json!({ "enabled": column }));
            ok(&mut view, "search.start", json!({"pattern": "500"}));
            assert_shown(&mut view, "w00500", &what);
            for word in ["w01500", "w02500"] {
                ok(&mut view, "search.next", json!({}));
                assert_shown(&mut view, word, &what);
            }
            ok(&mut view, "search.prev", json!({}));
            assert_shown(&mut view, "w01500", &what);
        }
    }
}

#[test]
fn a_line_and_column_are_shown_and_come_back_to() {
    for text in texts() {
        let what = text.name;
        let (mut view, _dir) = text.view();
        // A place in the same line as the last takes its entry.
        for (word, mark) in [("w02500", "a"), ("w00900", "b")] {
            text.go_to(&mut view, word);
            assert_shown(&mut view, word, what);
            ok(&mut view, "mark.set", json!({"name": mark}));
            go_to(&mut view, 1, 1);
        }
        ok(&mut view, "nav.back", json!({}));
        assert_shown(&mut view, "w00900", what);
        for _ in 0..2 {
            ok(&mut view, "nav.back", json!({}));
        }
        assert_shown(&mut view, "w02500", what);
        for _ in 0..2 {
            ok(&mut view, "nav.forward", json!({}));
        }
        assert_shown(&mut view, "w00900", what);
        ok(&mut view, "mark.jump", json!({"name": "a"}));
        assert_shown(&mut view, "w02500", what);
    }
}

/// The bar before the cell and the one at the end of the line are not drawn
/// from their source: the row's first line and its last are shown.
#[test]
fn a_place_that_is_not_drawn_shows_a_line_of_its_row() {
    for text in &texts()[1..3] {
        let (mut view, _dir) = text.view();
        go_to(&mut view, 4, "| b |".len());
        assert_shown(&mut view, "w00000", "the bar before");
        let line = text.text.lines().nth(3).unwrap();
        go_to(&mut view, 4, line.len());
        assert_shown(&mut view, "w03999", "the bar after");
    }
}
