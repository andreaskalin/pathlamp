//! The column cursor turned on after a search stands on the match also in a
//! further row of a wrapped table row: of a record of several source lines,
//! of one of a single line and of a markdown table.

mod further_rows_common;
mod mouse_common;
mod mouse_select_common;

use further_rows_common::*;
use mouse_select_common::*;
use serde_json::json;

fn documents() -> [(&'static str, String); 3] {
    [
        ("t.csv", text()),
        ("one-line.csv", one_line()),
        ("t.md", markdown()),
    ]
}

#[test]
fn the_column_cursor_begins_on_the_match() {
    for (name, text) in documents() {
        for word in ["line02", "w02", "w11", "line28"] {
            let (mut view, _dir) = wrapped(name, &text);
            ok(&mut view, "search.start", json!({ "pattern": word }));
            let row = index(&mut view);
            let on = ok(&mut view, "view.column", json!({"enabled": true}));
            assert_eq!(
                number(&on["offset"]),
                text.find(word).unwrap(),
                "{name}: {word}"
            );
            assert_eq!(index(&mut view), row, "{name}: {word}");
        }
    }
}

#[test]
fn the_column_cursor_begins_on_the_match_the_session_is_at() {
    for (name, text) in documents() {
        let (mut view, _dir) = wrapped(name, &text);
        ok(&mut view, "search.start", json!({"pattern": "bbbb"}));
        press(&mut view, "n n n n n v");
        let at = text.match_indices("bbbb").nth(5).unwrap().0;
        let on = ok(&mut view, "view.cursor", json!({}));
        assert_eq!(number(&on["offset"]), at, "{name}");
    }
}

#[test]
fn a_selection_of_lines_after_it_keeps_the_match_and_takes_the_row() {
    for (name, text) in documents() {
        let (mut view, _dir) = wrapped(name, &text);
        ok(&mut view, "search.start", json!({"pattern": "line02"}));
        press(&mut view, "v V");
        let at = text.find("line02").unwrap();
        let on = ok(&mut view, "view.cursor", json!({}));
        assert_eq!(number(&on["offset"]), at, "{name}");
        let got = selected(&mut view).unwrap().replace('\n', " ");
        assert_eq!(got, "cccc w01 line02 aaaa", "{name}");
    }
}
