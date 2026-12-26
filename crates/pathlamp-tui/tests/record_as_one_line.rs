//! A record of several source lines is one thing to read, as one of a single
//! line is: what the random steps of `further_rows_property.rs` found, and
//! corners they do not reach.

mod further_rows_common;
mod mouse_common;
mod mouse_select_common;

use further_rows_common::*;
use mouse_select_common::*;
use serde_json::json;

fn character(view: &mut pathlamp_tui::EventLoop) -> usize {
    number(&ok(view, "view.cursor", json!({}))["offset"])
}

/// As in a record of a single line, where the row is of the match's line.
#[test]
fn the_column_cursor_begins_on_a_match_in_another_line_of_the_record() {
    let several = "k,wide\na,\"rowanberry elm oak oak\nyew ashes\nelm\"\nz,last\n";
    let single = several
        .replacen("oak\n", "oak ", 1)
        .replacen("ashes\n", "ashes ", 1);
    for text in [several, &single] {
        let (mut view, _dir) = wrapped("t.csv", text);
        ok(&mut view, "search.start", json!({"pattern": "berry"}));
        down_to(&mut view, "yew");
        ok(&mut view, "view.column", json!({"enabled": true}));
        assert_eq!(character(&mut view), text.find("berry").unwrap(), "{text}");
    }
}

/// The right one of two long fields starts on a row above the one where its
/// source line starts in the left.
#[test]
fn another_width_keeps_the_character_of_the_right_field() {
    let text = "k,wide\n\"rowanberry\noak\",\"yew\nashes ashes\"\nz,last\n";
    for column in [false, true] {
        let (mut view, _dir) = wrapped("t.csv", text);
        ok(&mut view, "search.start", json!({"pattern": "yew"}));
        ok(&mut view, "view.column", json!({ "enabled": column }));
        assert!(cursor_words(&mut view).starts_with("yew"));
        for width in [34, 29, 40, 25] {
            resize(&mut view, width);
            let words = cursor_words(&mut view);
            assert!(words.starts_with("yew"), "{width}: {words}");
            if column {
                assert_eq!(character(&mut view), text.find("yew").unwrap());
            }
        }
    }
}

#[test]
fn a_reload_keeps_the_character_of_the_right_field() {
    let text = "k,wide\na,b\n\"rowanberry\noak\",\"yew\nashes ashes\"\nz,last\n";
    for column in [false, true] {
        let (mut view, _dir) = wrapped("t.csv", text);
        ok(&mut view, "search.start", json!({"pattern": "yew"}));
        ok(&mut view, "view.column", json!({ "enabled": column }));
        reload(&mut view, &text.replacen("a,b\n", "a,b\nc,d\n", 1));
        let words = cursor_words(&mut view);
        assert!(words.starts_with("yew"), "column cursor {column}: {words}");
    }
}

/// The source line of each row that `view.cursor line=` goes to and that the
/// status line says there.
#[track_caller]
fn assert_rows(name: &str, text: &str, rows: &[(usize, usize)]) {
    let (mut view, _dir) = wrapped(name, text);
    for &(row, line) in rows {
        while index(&mut view) < row {
            key(&mut view, "j");
        }
        assert_eq!(status_line(&mut view), line, "row {row} of {text}");
    }
    for &(row, line) in rows {
        ok(&mut view, "view.cursor", json!({ "line": line }));
        assert_eq!(index(&mut view), row, "line {line} of {text}");
        assert_eq!(status_line(&mut view), line, "line {line} of {text}");
    }
}

/// A blank line is no record, and neither is a table's delimiter line.
#[test]
fn a_record_of_empty_cells_is_on_its_line_beside_lines_that_are_no_record() {
    let blank = "k,wide\n,\n\n\n,\na,b\n\n,\n,\n\n,\n\n";
    let rows = [(2, 2), (3, 5), (4, 6), (5, 8), (6, 9), (7, 11)];
    assert_rows("t.csv", blank, &rows);
    assert_rows("t.csv", &blank.replace('\n', "\r\n"), &rows);
    let markdown = "| k | wide |\n|--|--|\n|  |  |\n|  |  |\n| a | b |\n|  |  |\n";
    assert_rows("t.md", markdown, &[(2, 3), (3, 4), (4, 5), (5, 6)]);
    let no_header = "first\n\n|  |  |\n|--|--|\n|  |  |\n| a | b |\n";
    assert_rows("t.md", no_header, &[(2, 3), (4, 5), (5, 6)]);
}

/// The quote that ends a field may be on a line of its own.
#[test]
fn the_line_of_the_last_quote_is_on_the_last_row_of_its_record() {
    let text = text().replacen("end\"", "end\n\"", 1);
    let (mut view, _dir) = wrapped("t.csv", &text);
    ok(&mut view, "view.cursor", json!({"line": 34}));
    assert_eq!(cursor_words(&mut view), "cccc w29 end");
    assert_eq!(status_line(&mut view), 34);
    ok(&mut view, "view.cursor", json!({"line": 35}));
    assert_eq!(cursor_words(&mut view), "y");
}

/// The rule under the header is not a row of it, also where bars or blanks
/// stand before the table.
#[test]
fn the_rule_of_a_table_in_a_quote_is_no_row() {
    let header = "words ".repeat(12);
    let table = format!("| k | {header} |\n|--|--|\n| a | b |\n");
    let quoted: String = table.lines().map(|line| format!("> {line}\n")).collect();
    let listed = format!("- {}", table.replacen("\n|", "\n  |", 2));
    for text in [table, quoted, listed] {
        let (mut view, _dir) = wrapped("t.md", &text);
        let rows = screen(&mut view);
        let rule = rows.iter().position(|row| row.contains('┼')).unwrap() - 1;
        assert!(rule > 1, "the header wraps: {rows:#?}");
        while index(&mut view) < rule {
            assert_eq!(status_line(&mut view), 1);
            key(&mut view, "j");
        }
        let on = ok(&mut view, "view.column", json!({"enabled": true}));
        assert_eq!(on["line"], 2, "{text}");
        ok(&mut view, "view.column", json!({"enabled": false}));
        key(&mut view, "j");
        assert_eq!(status_line(&mut view), 3, "{text}");
    }
}
