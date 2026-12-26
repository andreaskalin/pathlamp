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
        let row = screen_row(&mut view);
        reload(&mut view, &text.replacen("a,b\n", "a,b\nc,d\n", 1));
        let words = cursor_words(&mut view);
        assert!(words.starts_with("yew"), "column cursor {column}: {words}");
        assert_eq!(screen_row(&mut view), row, "column cursor {column}");
    }
}
