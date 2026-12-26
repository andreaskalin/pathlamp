//! A place on a further row of a wrapped table row is kept on its text: over
//! another width, a jump and the way back, a reload and a search given up.

mod further_rows_common;
mod mouse_common;
mod mouse_select_common;

use further_rows_common::*;
use mouse_select_common::*;
use pathlamp_tui::Size;
use serde_json::json;

#[test]
fn another_width_keeps_the_cursor_on_its_text() {
    for (name, text) in [
        ("t.csv", text()),
        ("one-line.csv", one_line()),
        ("t.md", markdown()),
    ] {
        let (mut view, _dir) = wrapped(name, &text);
        down_to(&mut view, "line16");
        let before = shown(&mut view);
        let line = status_line(&mut view);
        for width in [26, 45, 22] {
            resize(&mut view, width);
            let what = format!("{name} at {width}: {:#?}", screen(&mut view));
            assert!(cursor_words(&mut view).contains("line16"), "{what}");
            assert_eq!(screen_row(&mut view), before.0, "{what}");
        }
        resize(&mut view, WIDTH);
        assert_eq!(shown(&mut view), before, "{name}");
        assert_eq!(status_line(&mut view), line, "{name}");
    }
}

/// A line that starts at the end of the record's first row is on the next one
/// where the screen is narrower.
#[test]
fn another_width_keeps_a_line_that_moves_off_the_first_row() {
    for column in [false, true] {
        let (mut view, _dir) = viewer();
        resize(&mut view, 45);
        ok(&mut view, "search.start", json!({"pattern": "line01"}));
        ok(&mut view, "view.column", json!({ "enabled": column }));
        let words = cursor_words(&mut view);
        assert!(words.starts_with("line00"), "{words}");
        resize(&mut view, WIDTH);
        let words = cursor_words(&mut view);
        assert_eq!(words, "w00 line01 aaaa bbbb", "column cursor {column}");
        assert_eq!(session_place(&mut view), (line_of(1), 1));
    }
}

#[test]
fn the_way_back_at_another_width_shows_the_text_that_was_left() {
    let (mut view, _dir) = viewer();
    down_to(&mut view, "line12");
    jump_away(&mut view);
    resize(&mut view, 26);
    ok(&mut view, "nav.back", json!({}));
    let words = cursor_words(&mut view);
    assert!(words.contains("line12"), "{words}");
}

#[test]
fn a_reload_with_rows_added_above_keeps_the_text_and_the_screen_row() {
    let (mut view, _dir) = viewer();
    down_to(&mut view, "line12");
    let row = screen_row(&mut view);
    let more = text().replacen("a,first\n", "a,first\nq,new\nq,newer\nq,newest\n", 1);
    reload(&mut view, &more);
    assert_eq!(cursor_words(&mut view), "line12 aaaa bbbb cccc");
    assert_eq!(screen_row(&mut view), row);
    assert_eq!(status_line(&mut view), line_of(12) + 3);
}

#[test]
fn a_reload_while_a_search_is_typed_shows_the_match_and_then_the_row() {
    let (mut view, _dir) = viewer();
    down_to(&mut view, "line12");
    press(&mut view, "/ l i n e 1 5");
    let more = text().replacen("a,first\n", "a,first\nq,new\nq,newer\n", 1);
    reload(&mut view, &more);
    let words = cursor_words(&mut view);
    assert!(words.contains("line15"), "{words}");
    press(&mut view, "esc");
    assert_eq!(cursor_words(&mut view), "line12 aaaa bbbb cccc");
    assert_eq!(status_line(&mut view), line_of(12) + 2);
}

#[test]
fn a_search_given_up_shows_the_row_it_began_on() {
    let (mut view, _dir) = viewer();
    down_to(&mut view, "line12");
    let before = shown(&mut view);
    press(&mut view, "/ l i n e 2 5 esc");
    assert_eq!(shown(&mut view), before);
    assert_eq!(status_line(&mut view), line_of(12));
}

#[test]
fn not_wrapping_and_wrapping_again_comes_back_to_the_row() {
    let (mut view, _dir) = viewer();
    down_to(&mut view, "line12");
    let before = shown(&mut view);
    ok(&mut view, "view.wrap", json!({"enabled": false}));
    assert_eq!(status_line(&mut view), line_of(12));
    ok(&mut view, "view.wrap", json!({"enabled": true}));
    assert_eq!(shown(&mut view), before);
    assert_eq!(status_line(&mut view), line_of(12));
}

#[test]
fn the_record_view_and_the_way_out_of_it_keep_the_row() {
    let (mut view, _dir) = viewer();
    down_to(&mut view, "line12");
    let before = shown(&mut view);
    ok(&mut view, "view.record", json!({"enabled": true}));
    ok(&mut view, "view.record", json!({"enabled": false}));
    assert_eq!(shown(&mut view), before);
    assert_eq!(status_line(&mut view), line_of(12));
}

/// A field too long to be padded is wrapped without `view.wrap` too, at
/// more than the screen's width.
#[test]
fn scrolling_sideways_and_back_keeps_the_row() {
    let line = |i: usize| {
        let word = |j| format!("w{i:02}{j:02} ");
        (0..40).map(word).collect::<String>() + "\n"
    };
    let field: String = (0..60).map(line).collect();
    let text = format!("k,wide\nb,\"{field}\"\n{}", "x,y\n".repeat(300));
    let size = Size {
        width: 100,
        height: 12,
    };
    let (mut view, _dir) = viewing_file("t.csv", &text, size, true);
    press(&mut view, "j j j j j j");
    let before = shown(&mut view);
    let line = line_drawn(&text, &cursor_words(&mut view));
    assert_eq!(status_line(&mut view), line);
    for hscroll in [80, 0, 80, 0] {
        ok(&mut view, "view.hscroll", json!({ "offset": hscroll }));
        assert_eq!(status_line(&mut view), line, "at {hscroll}");
        assert_eq!(screen_row(&mut view), before.0, "at {hscroll}");
    }
    assert_eq!(shown(&mut view), before);
}
