//! What goes on as it is beside the further rows of a record of several
//! source lines: tables whose rows are a single line, joined paragraphs and
//! long source lines.

mod further_rows_common;
mod mouse_common;
mod mouse_select_common;

use further_rows_common::*;
use mouse_select_common::*;
use pathlamp_tui::EventLoop;
use serde_json::json;

/// The files with the long record on source line 3 alone.
fn tables() -> [(&'static str, String); 2] {
    [("one-line.csv", one_line()), ("t.md", markdown())]
}

fn go_to(view: &mut EventLoop, line: usize) {
    ok(view, "view.goto", json!({"target": "line", "value": line}));
}

#[test]
fn every_row_of_a_record_of_one_line_is_on_that_line() {
    for (name, text) in tables() {
        let (mut view, _dir) = wrapped(name, &text);
        let path = path(&mut view);
        down_to(&mut view, "line00");
        for _ in 0..12 {
            key(&mut view, "j");
            assert_eq!(status_line(&mut view), 3, "{name}");
            assert_eq!(session_place(&mut view).0, 3, "{name}");
        }
        press(&mut view, "Y g y");
        let line = text.lines().nth(2).unwrap().to_owned();
        assert_eq!(copied(), [line, format!("{path}:3")], "{name}");
        key(&mut view, "G");
        assert_eq!(cursor_words(&mut view), "last", "{name}");
        assert_eq!(status_line(&mut view), 5, "{name}");
    }
}

#[test]
fn going_to_the_line_of_a_record_of_one_line_shows_its_first_row() {
    for (name, text) in tables() {
        let (mut view, _dir) = wrapped(name, &text);
        down_to(&mut view, "line16");
        for line in [3, 5, 3] {
            go_to(&mut view, line);
            assert_eq!(status_line(&mut view), line, "{name}");
        }
        assert_eq!(cursor_words(&mut view), "line00 aaaa bbbb cccc", "{name}");
        down_to(&mut view, "line16");
        ok(&mut view, "view.cursor", json!({"line": 3}));
        assert_eq!(cursor_words(&mut view), "line00 aaaa bbbb cccc", "{name}");
    }
}

/// The match the session is at stays the place while the cursor is on rows
/// of its line.
#[test]
fn the_next_match_in_a_record_of_one_line_is_the_one_after_the_last() {
    for (name, text) in tables() {
        let (mut view, _dir) = wrapped(name, &text);
        ok(&mut view, "search.start", json!({"pattern": "bbbb"}));
        press(&mut view, "n j j j j n");
        let at = text.match_indices("bbbb").nth(2).unwrap().0;
        let place = ok(&mut view, "session.info", json!({}))["location"]["pos"].clone();
        assert_eq!(number(&place["offset"]), at, "{name}");
    }
}

#[test]
fn without_a_search_the_column_cursor_begins_on_the_rows_first_character() {
    for (name, text) in [("t.csv", text())].into_iter().chain(tables()) {
        let (mut view, _dir) = wrapped(name, &text);
        for word in ["line04", "w04", "cccc w05"] {
            down_to(&mut view, word);
            let on = ok(&mut view, "view.column", json!({"enabled": true}));
            let at = text.replace('\n', " ").find(&cursor_words(&mut view));
            assert_eq!(Some(number(&on["offset"])), at, "{name}: {word}");
            ok(&mut view, "view.column", json!({"enabled": false}));
        }
    }
}

/// The rows of a joined paragraph start where they are drawn, in the middle
/// of a source line too.
#[test]
fn a_joined_paragraph_goes_by_the_line_each_row_starts_on() {
    let line = |i| format!("line{i:02} aaaa bbbb w{i:02}\n");
    let paragraph: String = (0..30).map(line).collect();
    let text = format!("k\n\n{paragraph}\nlast\n");
    let (mut view, _dir) = wrapped("t.md", &text);
    down_to(&mut view, "line00");
    for _ in 0..12 {
        key(&mut view, "j");
        let words = cursor_words(&mut view);
        let line = line_drawn(&text, &words);
        assert_eq!(status_line(&mut view), line, "{words}");
        press(&mut view, "Y");
        let source = text.lines().nth(line - 1).unwrap();
        assert_eq!(copied().last().unwrap(), source, "{words}");
    }
    for i in [3, 8, 20] {
        go_to(&mut view, line_of(i));
        let words = cursor_words(&mut view);
        assert!(words.contains(&format!("line{i:02}")), "{i}: {words}");
    }
}

#[test]
fn a_long_source_line_is_one_line_on_every_row() {
    let words: String = (0..60).map(|i| format!("word{i:02} ")).collect();
    let text = format!("one\ntwo\n{words}\nfour\n");
    let (mut view, _dir) = wrapped("t.txt", &text);
    go_to(&mut view, 3);
    let first = index(&mut view);
    for _ in 1..10 {
        key(&mut view, "j");
        assert_eq!(status_line(&mut view), 3);
    }
    ok(&mut view, "search.start", json!({"pattern": "word33"}));
    let on = ok(&mut view, "view.column", json!({"enabled": true}));
    assert_eq!(number(&on["offset"]), text.find("word33").unwrap());
    ok(&mut view, "view.column", json!({"enabled": false}));
    go_to(&mut view, 3);
    assert_eq!(index(&mut view), first);
}

/// Records of a line each, not wrapped.
#[test]
fn a_file_of_short_records_goes_by_its_lines() {
    let records: String = (0..40).map(|i| format!("r{i:02},word\n")).collect();
    let (mut view, _dir) = selecting(&format!("k,wide\n{records}"), "t.csv", WIDTH, HEIGHT);
    for (line, below) in [(2, 5), (20, 6), (41, 5), (7, 6)] {
        go_to(&mut view, line);
        assert_eq!(status_line(&mut view), line);
        let row = screen(&mut view)[screen_row(&mut view) + 1].clone();
        assert!(row.contains(&format!("r{:02}", line - 2)), "{line}: {row}");
        // The rule under the header is a row, too: a record's row counted
        // from 0 is its line counted from 1.
        let on = top_row(&mut view) + below;
        click(&mut view, 9, u16::try_from(below + 2).unwrap());
        assert_eq!(status_line(&mut view), on);
    }
}
