//! Going to a source line of a record of several goes to the row that shows
//! it, not to the record's first.

mod further_rows_common;
mod mouse_common;
mod mouse_select_common;

use further_rows_common::*;
use mouse_select_common::*;
use pathlamp_tui::EventLoop;
use serde_json::{Value, json};

/// Each line of the field is on the row that has its first word.
fn assert_goes(go: impl Fn(&mut EventLoop, usize)) {
    let (mut view, _dir) = viewer();
    let there = |view: &mut EventLoop, i: usize| {
        go(view, line_of(i));
        let words = cursor_words(view);
        assert!(words.contains(&format!("line{i:02}")), "{i}: {words}");
        if i.is_multiple_of(4) {
            assert_eq!(status_line(view), line_of(i));
            assert_eq!(session_place(view), (line_of(i), 1));
        }
    };
    // Down and up, over a few lines and over many.
    for i in (0..30).chain((0..30).rev()).chain([20, 4, 17, 28, 1]) {
        there(&mut view, i);
    }
    go(&mut view, 33);
    assert_eq!(cursor_words(&mut view), "cccc w29 end");
    go(&mut view, 34);
    assert_eq!(cursor_words(&mut view), "y");
}

fn at_line(line: usize) -> Value {
    json!({"target": "line", "value": line})
}

#[test]
fn a_goto_to_a_line_shows_its_row() {
    assert_goes(|view, line| {
        ok(view, "view.goto", at_line(line));
    });
}

#[test]
fn a_typed_count_and_the_key_show_the_row_of_the_line() {
    assert_goes(|view, line| {
        let digits: Vec<String> = line.to_string().chars().map(String::from).collect();
        press(view, &format!("{} G", digits.join(" ")));
    });
}

#[test]
fn the_row_gone_to_is_at_the_top_of_the_screen() {
    let (mut view, _dir) = viewer();
    for i in [12, 5, 20] {
        ok(&mut view, "view.goto", at_line(line_of(i)));
        assert_eq!(screen_row(&mut view), 0, "line{i:02}");
        let words = cursor_words(&mut view);
        assert!(words.contains(&format!("line{i:02}")), "{words}");
    }
}

#[test]
fn a_cursor_set_on_a_line_is_on_its_row() {
    assert_goes(|view, line| {
        ok(view, "view.cursor", json!({ "line": line }));
    });
}

#[test]
fn a_cursor_set_on_a_line_that_is_shown_does_not_scroll() {
    let (mut view, _dir) = viewer();
    down_to(&mut view, "line00");
    let top = top_row(&mut view);
    ok(&mut view, "view.cursor", json!({"line": line_of(4)}));
    assert_eq!(top_row(&mut view), top);
    assert_eq!(cursor_words(&mut view), "line04 aaaa bbbb cccc");
}

#[test]
fn a_percent_shows_the_row_of_its_line() {
    let (mut view, _dir) = viewer();
    // 1 + 34 * 50 / 100 is line 18.
    ok(
        &mut view,
        "view.goto",
        json!({"target": "percent", "value": 50}),
    );
    let words = cursor_words(&mut view);
    assert!(words.contains("line15"), "{words}");
}

/// Far down in a file that is laid out in part only.
#[test]
fn a_line_of_a_record_in_a_long_file_is_shown() {
    let rows = "x,y\n".repeat(2000);
    let text = text().replacen("a,first\n", &rows, 1) + &rows;
    let (mut view, _dir) = wrapped("t.csv", &text);
    // The field's first line is on the 2002nd.
    for i in [16, 4, 28] {
        ok(&mut view, "view.goto", at_line(2002 + i));
        assert_eq!(
            cursor_words(&mut view),
            format!("line{i:02} aaaa bbbb cccc")
        );
        assert_eq!(status_line(&mut view), 2002 + i);
        ok(&mut view, "view.goto", at_line(1));
    }
}
