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

/// Turns the column cursor on: it moves neither the cursor's row nor the
/// screen. What it is on.
#[track_caller]
fn column_on(view: &mut pathlamp_tui::EventLoop) -> usize {
    let before = (index(view), top_row(view));
    ok(view, "view.column", json!({"enabled": true}));
    assert_eq!((index(view), top_row(view)), before);
    character(view)
}

/// Whether the match's row is of the same source line or not.
#[test]
fn the_column_cursor_leaves_a_match_on_another_row_of_the_record() {
    let several = "k,wide\na,\"rowanberry elm oak oak\nyew ashes\nelm\"\nz,last\n";
    let single = several
        .replacen("oak\n", "oak ", 1)
        .replacen("ashes\n", "ashes ", 1);
    let field = single.lines().nth(1).unwrap()[2..].trim_matches('"');
    let markdown = format!("| k | wide |\n|--|--|\n| a | {field} |\n| z | last |\n");
    for (name, text) in [("t.csv", several), ("t.csv", &single), ("t.md", &markdown)] {
        let (mut view, _dir) = wrapped(name, text);
        ok(&mut view, "search.start", json!({"pattern": "berry"}));
        down_to(&mut view, "yew");
        assert_eq!(column_on(&mut view), text.find("yew").unwrap(), "{text}");
    }
}

/// `name` and `text` of the two fields, `left00` to `left29` beside `right00`
/// to `right29`, in a CSV file and in a markdown table.
fn two_fields(count: usize) -> [(&'static str, String); 2] {
    let field = |word: &str| {
        let words: Vec<String> = (0..count).map(|i| format!("{word}{i:02}")).collect();
        words.join(" ")
    };
    let (left, right) = (field("left"), field("right"));
    let csv = format!("k,wide\n\"{left}\",\"{right}\"\nx,y\n");
    let markdown = format!("| k | wide |\n|--|--|\n| {left} | {right} |\n| x | y |\n");
    [("t.csv", csv), ("t.md", markdown)]
}

/// Of two long fields beside each other the text from the first row on the
/// screen to the last is also rows of the right one above it, and of the left
/// one below.
#[test]
fn the_column_cursor_leaves_a_match_above_or_below_the_screen() {
    for (name, text) in two_fields(30) {
        let (mut view, _dir) = selecting(&text, name, 24, HEIGHT);
        ok(&mut view, "view.wrap", json!({"enabled": true}));
        ok(&mut view, "search.start", json!({"pattern": "right02"}));
        for _ in 0..14 {
            key(&mut view, "j");
        }
        assert!(top_row(&mut view) > 5, "the match is above the screen");
        column_on(&mut view);
    }
    for (name, text) in two_fields(90) {
        let text = text
            .replace("left70", "oakoak")
            .replace("right05", "oakoak5");
        let (mut view, _dir) = selecting(&text, name, 24, HEIGHT);
        ok(&mut view, "view.wrap", json!({"enabled": true}));
        ok(&mut view, "search.start", json!({"pattern": "oakoak"}));
        ok(&mut view, "view.goto", json!({"target": "top"}));
        press(&mut view, "j j j");
        column_on(&mut view);
    }
}

/// The match of the search is one the reader has left.
#[test]
fn the_column_cursor_begins_on_the_first_match_of_the_row() {
    for (name, text) in [
        ("t.csv", text()),
        ("one-line.csv", one_line()),
        ("t.md", markdown()),
    ] {
        let (mut view, _dir) = wrapped(name, &text);
        ok(&mut view, "search.start", json!({"pattern": "aaaa"}));
        for _ in 0..8 {
            key(&mut view, "j");
            let words = cursor_words(&mut view);
            let start = text.replace('\n', " ").find(&words).unwrap();
            let wanted = start + words.find("aaaa").unwrap_or(0);
            assert_eq!(column_on(&mut view), wanted, "{name}: {words}");
            ok(&mut view, "view.column", json!({"enabled": false}));
        }
    }
    // In the right one of two fields, on the row of the left one's text.
    for (name, text) in two_fields(30) {
        let (mut view, _dir) = selecting(&text, name, 24, HEIGHT);
        ok(&mut view, "view.wrap", json!({"enabled": true}));
        ok(&mut view, "search.start", json!({"pattern": "right04"}));
        assert_eq!(column_on(&mut view), text.find("right04").unwrap());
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

/// A match may start with what draws nothing: markup, which is of the word it
/// opens, and the blanks where a line was wrapped, which are of the text before
/// them.
#[test]
fn the_column_cursor_begins_on_a_match_that_starts_with_nothing_drawn() {
    let words = "oak elm ash fir oak elm";
    let markdown = format!("| k | wide |\n|--|--|\n| a | {words} **yew** {words} |\n");
    let blanks = format!("k,wide\na,\"{words}   yew {words}\"\nz,last\n");
    let before_yew = blanks.find("   yew").unwrap() - 1;
    for (name, text, pattern, shown, on) in [
        (
            "t.md",
            &markdown,
            "**yew",
            "yew",
            markdown.find("yew").unwrap(),
        ),
        ("t.csv", &blanks, "  yew", "elm", before_yew),
    ] {
        let (mut view, _dir) = selecting(text, name, WIDTH, HEIGHT);
        ok(&mut view, "view.wrap", json!({"enabled": true}));
        ok(&mut view, "search.start", json!({"pattern": pattern}));
        let row = cursor_words(&mut view);
        assert!(row.contains(shown), "{name}: {row}");
        assert_eq!(row.contains("yew"), shown == "yew", "{name}: {row}");
        assert_eq!(column_on(&mut view), on, "{name}");
    }
}
