//! A record whose cells are all empty: the cursor on its row is at its line,
//! going to that line goes to the row, and the row is what is copied.

mod further_rows_common;
mod mouse_common;
mod mouse_select_common;

use further_rows_common::*;
use mouse_select_common::*;
use pathlamp_tui::EventLoop;
use serde_json::json;

/// A file, and each of its rows: the source line and the line as written.
type Case = (&'static str, &'static str, &'static [(usize, &'static str)]);

/// Empty rows first, in the middle, last and two in a row, the header too.
const CASES: &[Case] = &[
    (
        "t.csv",
        ",\n,\na,b\n,\n,\nc,d\n,\n",
        &[
            (1, ","),
            (2, ","),
            (3, "a,b"),
            (4, ","),
            (5, ","),
            (6, "c,d"),
            (7, ","),
        ],
    ),
    // No newline ends the file.
    ("t.csv", "h,i\n,\na,b\n,", &[(2, ","), (3, "a,b"), (4, ",")]),
    // Line ends of two characters, quoted empty fields, empty lines.
    (
        "t.csv",
        "h,i\r\n\"\",\"\"\r\n\r\n\r\n,\r\na,b\r\n\r\n,\r\n\r\n",
        &[(2, "\"\",\"\""), (5, ","), (6, "a,b"), (8, ",")],
    ),
    (
        "t.tsv",
        "h\ti\n\t\nc\td\n\t\n",
        &[(2, "\t"), (3, "c\td"), (4, "\t")],
    ),
    // With one column an empty record is written so.
    (
        "t.csv",
        "h\n\"\"\n\n\"\"\nb\n\"\"\n",
        &[(2, "\"\""), (4, "\"\""), (5, "b"), (6, "\"\"")],
    ),
    (
        "t.md",
        "|   |   |\n|---|---|\n|   |   |\n| a | b |\n|   |   |\n|   |   |\n",
        &[
            (1, "|   |   |"),
            (3, "|   |   |"),
            (4, "| a | b |"),
            (5, "|   |   |"),
            (6, "|   |   |"),
        ],
    ),
    (
        "t.md",
        "> | h |\n> |---|\n> |   |\n> | a |\n> |   |\n",
        &[(3, "> |   |"), (4, "> | a |"), (5, "> |   |")],
    ),
];

fn go(view: &mut EventLoop, method: &str, line: usize) {
    let params = match method {
        "view.goto" => json!({"target": "line", "value": line}),
        _ => json!({ "line": line }),
    };
    ok(view, method, params);
}

/// The line copied by `V` and `y`, without its end.
fn row_copied(view: &mut EventLoop) -> String {
    press(view, "V y");
    let copy = copied().pop().unwrap();
    copy.trim_end_matches(['\r', '\n']).to_owned()
}

#[test]
fn the_cursor_and_a_copy_on_a_row_are_those_of_its_line() {
    for &(name, text, rows) in CASES {
        for wrap in [false, true] {
            let (mut view, _dir) = selecting(text, name, 40, 16);
            ok(&mut view, "view.wrap", json!({ "enabled": wrap }));
            // Down the rows, and up again.
            for &(line, written) in rows.iter().chain(rows.iter().rev()) {
                for method in ["view.goto", "view.cursor"] {
                    go(&mut view, method, line);
                    let context = format!("{method} {line} of {text:?}, wrap {wrap}");
                    assert_eq!(status_line(&mut view), line, "{context}");
                    assert_eq!(session_place(&mut view).0, line, "{context}");
                }
                assert_eq!(row_copied(&mut view), written, "{line} of {text:?}");
            }
        }
    }
}

#[test]
fn an_empty_row_keeps_its_place_over_a_resize_and_a_reload() {
    let text = "h,i\na,b\n,\n,\nc,d\n";
    let (mut view, _dir) = selecting(text, "t.csv", 40, 16);
    go(&mut view, "view.goto", 4);
    for width in [20, 60, 40] {
        ok(
            &mut view,
            "view.resize",
            json!({"width": width, "height": 16}),
        );
        assert_eq!(status_line(&mut view), 4, "{width}");
    }
    reload(&mut view, "h,i\nnew,row\na,b\n,\n,\nc,d\n");
    assert_eq!(status_line(&mut view), 5);
    assert_eq!(row_copied(&mut view), ",");
}

#[test]
fn a_search_finds_the_delimiters_of_an_empty_row_on_it() {
    let (mut view, _dir) = selecting("h;i\nab\n,\ncd\n", "t.csv", 40, 16);
    ok(&mut view, "search.start", json!({"pattern": ","}));
    press(&mut view, "n");
    assert_eq!(status_line(&mut view), 3);
}

/// A table of many rows is laid out in pieces.
#[test]
fn an_empty_row_far_down_a_long_table_is_on_its_line() {
    let rows: String = (0..2_000)
        .map(|i| if i % 4 < 2 { "a,b\n" } else { ",\n" })
        .collect();
    let (mut view, _dir) = selecting(&format!("h,i\n{rows}"), "t.csv", 40, 16);
    // Around the ends of the first pieces, and far off.
    for line in [255, 256, 257, 258, 259, 513, 514, 515, 1900, 4] {
        go(&mut view, "view.goto", line);
        assert_eq!(status_line(&mut view), line);
    }
}
