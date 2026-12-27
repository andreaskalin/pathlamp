//! The cursor on a further row of a wrapped record of several source lines
//! is on the source line the row starts with: so the status line says, and
//! so go the search, the copies, the marks and the session.

mod further_rows_common;
mod mouse_common;
mod mouse_select_common;

use further_rows_common::*;
use mouse_select_common::*;
use serde_json::json;

#[test]
fn every_row_says_the_line_of_its_first_character() {
    let text = text();
    let (mut view, _dir) = viewer();
    down_to(&mut view, "line00");
    assert_eq!(status_line(&mut view), 3);
    loop {
        key(&mut view, "j");
        let words = cursor_words(&mut view);
        if words == "y" {
            break;
        }
        let line = line_drawn(&text, &words);
        assert_eq!(status_line(&mut view), line, "{words}");
        assert_eq!(cursor(&mut view), line as u64, "{words}");
        let told = ok(&mut view, "view.cursor", json!({}));
        assert_eq!(number(&told["line"]), line, "{words}");
        let percent = 100 * (line - 1) / (LINES - 1);
        let told = number(&info(&mut view)["percent"]);
        assert!((percent..=percent + 1).contains(&told), "{words}: {told}%");
    }
}

/// What an editor is opened at, too.
#[test]
fn the_session_is_on_the_line_the_row_starts_with() {
    let (mut view, _dir) = viewer();
    for i in [4, 8, 20] {
        down_to(&mut view, &format!("line{i:02}"));
        assert_eq!(session_place(&mut view), (line_of(i), 1));
    }
}

#[test]
fn the_next_and_the_previous_match_are_those_after_and_before_the_row() {
    let on_the_row = |keys: &str| {
        let (mut view, _dir) = viewer();
        ok(&mut view, "search.start", json!({"pattern": "aaaa"}));
        down_to(&mut view, "line08");
        press(&mut view, keys);
        (cursor_words(&mut view), session_place(&mut view))
    };
    let row = |words: &str, i| (words.to_owned(), (line_of(i), 8));
    assert_eq!(on_the_row("n"), row("line08 aaaa bbbb cccc", 8));
    assert_eq!(on_the_row("n n"), row("w08 line09 aaaa bbbb", 9));
    assert_eq!(on_the_row("N"), row("aaaa bbbb cccc w07", 7));
}

#[test]
fn a_search_typed_on_a_row_starts_there() {
    let (mut view, _dir) = viewer();
    down_to(&mut view, "line08");
    press(&mut view, "/ a a a a enter");
    assert_eq!(session_place(&mut view), (line_of(8), 8));
    assert_eq!(cursor_words(&mut view), "line08 aaaa bbbb cccc");
}

#[test]
fn a_line_and_a_location_copied_are_those_the_row_starts_with() {
    let text = text();
    let (mut view, _dir) = viewer();
    let path = path(&mut view);
    down_to(&mut view, "line00");
    for _ in 0..20 {
        key(&mut view, "j");
        let words = cursor_words(&mut view);
        let line = line_drawn(&text, &words);
        press(&mut view, "Y g y");
        let copied = copied();
        let [.., source, location] = copied.as_slice() else {
            panic!("two copies, not {copied:?}");
        };
        assert_eq!(source, text.lines().nth(line - 1).unwrap(), "{words}");
        assert_eq!(*location, format!("{path}:{line}"), "{words}");
    }
}

#[test]
fn a_mark_set_on_a_row_comes_back_to_it() {
    let (mut view, _dir) = viewer();
    down_to(&mut view, "line04");
    press(&mut view, "m a");
    down_to(&mut view, "line12");
    press(&mut view, "m b g g ' a");
    assert_eq!(cursor_words(&mut view), "line04 aaaa bbbb cccc");
    assert_eq!(status_line(&mut view), line_of(4));
    press(&mut view, "' b");
    assert_eq!(cursor_words(&mut view), "line12 aaaa bbbb cccc");
    assert_eq!(status_line(&mut view), line_of(12));
}
