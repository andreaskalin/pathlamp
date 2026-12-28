//! What the review of undrawn-match-in-a-tall-row found: blanks before a word
//! that opens with markup, a column past the end of a source line in a field,
//! and the blank line above a table.

mod mouse_common;

use mouse_common::*;
use pathlamp_tui::{EventLoop, Size};
use serde_json::{Value, json};

fn cursor(view: &mut EventLoop) -> Value {
    ok(view, "view.cursor", json!({}))
}

/// What `nav.goto` to `offset` from the top makes current.
fn gone_to(view: &mut EventLoop, offset: usize) -> Value {
    ok(view, "view.goto", json!({"target": "top"}));
    let path = ok(view, "doc.info", json!({}))["path"].clone();
    ok(view, "nav.goto", json!({"path": path, "offset": offset}));
    cursor(view)["index"].clone()
}

#[test]
fn a_blank_before_a_word_that_opens_with_markup_shows_that_word() {
    for word in [
        "**gggg**",
        "*gggg*",
        "~~gggg~~",
        "`gggg`",
        "[gggg](u)",
        "<http://gggg>",
        "[**gggg** g](u)",
    ] {
        for before in ["ffff", "**ffff**", "[ffff](zurl)"] {
            let words = "aaaa bbbb cccc dddd eeee iiii";
            let text = format!("| k | wide |\n|--|--|\n| a | {words} {before} {word} hhhh |\n");
            let size = Size {
                width: 40,
                height: 14,
            };
            let (mut view, _dir) = viewing_file("doc.md", &text, size, true);
            let drawn = text.find("gggg").unwrap();
            let shown = gone_to(&mut view, drawn);
            let left = gone_to(&mut view, text.find("ffff").unwrap());
            assert_ne!(shown, left, "{word}: the row wraps before it");

            let blank = text.find(&format!(" {word}")).unwrap();
            assert_eq!(gone_to(&mut view, blank), shown, "{before} {word}");
            // What closes the word before stays with that.
            assert_eq!(gone_to(&mut view, blank - 1), left, "{before} {word}");

            ok(&mut view, "view.goto", json!({"target": "top"}));
            ok(
                &mut view,
                "search.start",
                json!({"pattern": &text[blank..drawn + 1], "mode": "plain"}),
            );
            let found = cursor(&mut view);
            assert_eq!(found["index"], shown, "{before} {word}: a search");
        }
    }
}

/// A CSV record with a field of several source lines.
fn field(between: &str) -> (EventLoop, tempfile::TempDir) {
    let text = format!("k,wide\na,\"longerword{between}longerword more\"\nc,d\n");
    let size = Size {
        width: 24,
        height: 14,
    };
    viewing_file("doc.csv", &text, size, true)
}

#[test]
fn a_column_past_the_end_of_a_line_in_a_field_is_the_last_of_that_line() {
    for between in ["\n", "\r\n", "\n\n\n", "  \n"] {
        for col in [14, 15, 99] {
            let (mut view, _dir) = field(between);
            let place = json!({"line": 2, "col": col});
            let place = ok(&mut view, "view.cursor", place);
            assert_eq!(place["line"], 2, "{between:?} {col}: {place}");
            assert_eq!(place["col"], 13, "{between:?} {col}: {place}");
            let on = ok(&mut view, "view.cursor", json!({"line": 2, "col": 13}));
            assert_eq!(place["index"], on["index"], "{between:?} {col}");
        }
    }
}

/// Also where the row has no text at that place: beside an empty field, whose
/// places show the row's first line, or where a line only ends a field.
#[test]
fn a_column_of_a_line_in_a_field_beside_an_empty_one_stays_on_that_line() {
    let size = Size {
        width: 30,
        height: 14,
    };
    let long = "longerword";
    for (record, cols) in [
        (format!("\"{long}\n{long} {long}\",\"\""), [24, 25, 99]),
        (format!("\"{long} {long}\n\",{long}"), [1, 2, 3]),
    ] {
        for col in cols {
            let text = format!("k,wide\n{record}\nc,d\n");
            let (mut view, _dir) = viewing_file("doc.csv", &text, size, true);
            let place = ok(&mut view, "view.cursor", json!({"line": 3, "col": col}));
            assert_eq!(place["line"], 3, "{record:?} {col}: {place}");
        }
    }
}

/// A line end that opens a field is drawn, as a blank, but is not of its line.
#[test]
fn a_column_past_a_line_whose_end_opens_a_field_stays_on_that_line() {
    let size = Size {
        width: 30,
        height: 14,
    };
    let long = "longerword";
    let text = format!("k,widercolumn\n\"{long}\n{long} x\",\"\nabc\"\nc,d\n");
    let (mut view, _dir) = viewing_file("doc.csv", &text, size, true);
    let place = ok(&mut view, "view.cursor", json!({"line": 3, "col": 99}));
    assert_eq!(place["line"], 3, "{place}");
}

#[test]
fn the_column_cursor_begins_on_the_line_a_match_at_its_end_is_on() {
    for between in ["\n", "\n\n\n"] {
        let (mut view, _dir) = field(between);
        let end = json!({"pattern": "\\n", "mode": "regex"});
        ok(&mut view, "search.start", end);
        ok(&mut view, "search.next", json!({}));
        assert_eq!(info(&mut view)["cursor"], 2, "the premise");
        ok(&mut view, "view.column", json!({"enabled": true}));
        let place = cursor(&mut view);
        assert_eq!((&place["line"], &place["col"]), (&json!(2), &json!(13)));
    }
}

#[test]
fn the_blank_line_above_a_table_is_not_of_its_header() {
    let text = "text\n\n| a | b |\n|--|--|\n| c | d |\n";
    let size = Size {
        width: 60,
        height: 6,
    };
    let (mut view, _dir) = viewing_file("doc.md", text, size, true);
    let blank = json!({"pattern": "^$", "mode": "regex"});
    ok(&mut view, "search.start", blank);
    ok(&mut view, "view.goto", json!({"target": "bottom"}));
    key(&mut view, "k");
    key(&mut view, "k");
    assert_eq!(cursor(&mut view)["line"], 3, "on the header");
    ok(&mut view, "view.column", json!({"enabled": true}));
    assert_eq!(cursor(&mut view)["line"], 3);
}
