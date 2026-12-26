//! In a quoted CSV field with line breaks and doubled quotes, a search
//! shows the line of its match, a jump and a click land on the character,
//! and a selection copies the source of what is selected.

mod mouse_common;
mod mouse_select_common;

use mouse_select_common::*;
use pathlamp_tui::{EventLoop, Size};
use serde_json::json;
use tempfile::TempDir;

/// Words `w00000` to `w03999`, every fortieth in doubled quotes if
/// `quotes`, with `end` after every fortieth if there is one.
fn words(end: Option<&str>, quotes: bool) -> String {
    let word = |i: usize| {
        let word = if quotes && i % 40 == 20 {
            format!("\"\"w{i:05}\"\"")
        } else {
            format!("w{i:05}")
        };
        match end {
            Some(end) if i % 40 == 39 => format!("{word} {end}"),
            _ => format!("{word} "),
        }
    };
    (0..4000).map(word).collect()
}

/// A table with the words in one quoted field, and whether it is made to
/// wrap to the screen.
struct Long {
    name: &'static str,
    text: String,
    wrapped: bool,
}

fn long(name: &'static str, end: Option<&str>, quotes: bool, wrapped: bool) -> Long {
    let text = format!(
        "k,wide\na,first\nb,\"{}\"\n{}",
        words(end, quotes),
        "x,y\n".repeat(1500)
    );
    Long {
        name,
        text,
        wrapped,
    }
}

/// The fields with line breaks.
fn broken() -> Vec<Long> {
    vec![
        long("breaks.csv", Some("\n"), false, false),
        long("breaks.csv", Some("\n"), false, true),
        long("breaks-and-quotes.csv", Some("\n"), true, false),
        long("breaks-and-quotes.csv", Some("\n"), true, true),
        long("crlf-and-quotes.csv", Some("\r\n"), true, false),
    ]
}

impl Long {
    fn what(&self) -> String {
        format!("{}, wrapped {}", self.name, self.wrapped)
    }

    fn view(&self) -> (EventLoop, TempDir) {
        let size = Size {
            width: 100,
            height: 12,
        };
        let (mut view, dir) = viewing_file(self.name, &self.text, size, true);
        if self.wrapped {
            ok(&mut view, "view.wrap", json!({"enabled": true}));
        }
        (view, dir)
    }
}

/// Whether `word` is on a row of the screen, seen by scrolling sideways.
fn on_rows(view: &mut EventLoop, word: &str) -> bool {
    let was = info(view)["hscroll"].clone();
    let end = ok(view, "view.hscroll", json!({"offset": 100_000}))["offset"].as_u64();
    let end = end.unwrap();
    let shown = (0..end).step_by(80).chain([end]).any(|offset| {
        ok(view, "view.hscroll", json!({ "offset": offset }));
        screen(view).iter().any(|row| row.contains(word))
    });
    ok(view, "view.hscroll", json!({ "offset": was }));
    shown
}

#[track_caller]
fn assert_shown(view: &mut EventLoop, word: &str, what: &str) {
    assert!(on_rows(view, word), "{what}: {word}, {:#?}", screen(view));
}

fn cursor_offset(view: &mut EventLoop) -> usize {
    let at = ok(view, "view.cursor", json!({}));
    usize::try_from(at["offset"].as_u64().unwrap()).unwrap()
}

fn assert_search_shows_its_match(text: &Long) {
    let what = text.what();
    let (mut view, _dir) = text.view();
    ok(&mut view, "search.start", json!({"pattern": "500"}));
    assert_shown(&mut view, "w00500", &what);
    for word in ["w01500", "w02500"] {
        ok(&mut view, "search.next", json!({}));
        assert_shown(&mut view, word, &what);
    }
    ok(&mut view, "search.prev", json!({}));
    assert_shown(&mut view, "w01500", &what);
}

#[test]
fn a_search_after_breaks_and_quotes_shows_the_line_of_its_match() {
    for text in broken() {
        assert_search_shows_its_match(&text);
    }
}

/// Whether the row of the column cursor has `word`, seen by scrolling
/// sideways.
fn on_cursor_row(view: &mut EventLoop, word: &str) -> bool {
    let lit = highlight(view, 100, 12);
    let &[(_, row)] = lit.as_slice() else {
        panic!("one cursor cell, not {lit:?}: {:#?}", screen(view));
    };
    let end = ok(view, "view.hscroll", json!({"offset": 100_000}))["offset"].as_u64();
    let end = end.unwrap();
    (0..end).step_by(80).chain([end]).any(|offset| {
        ok(view, "view.hscroll", json!({ "offset": offset }));
        screen(view)[usize::from(row - 1)].contains(word)
    })
}

/// `nav.goto` leaves the cursor on the row that draws the offset, and a
/// column there, as a line and a column of the source, is on its
/// character.
fn assert_goto_lands(text: &Long) {
    let what = text.what();
    for (word, skip) in [("w02500", 0), ("w00900", 3), ("w03999", 5)] {
        let (mut view, _dir) = text.view();
        let path = ok(&mut view, "doc.info", json!({}))["path"].clone();
        let at = text.text.find(word).unwrap() + skip;
        ok(&mut view, "nav.goto", json!({"path": path, "offset": at}));
        assert_shown(&mut view, word, &what);
        ok(&mut view, "view.column", json!({"enabled": true}));
        assert!(
            on_cursor_row(&mut view, word),
            "{what}: the cursor's row for {word}, {:#?}",
            screen(&mut view)
        );
        let before = &text.text[..at];
        let start = before.rfind('\n').map_or(0, |at| at + 1);
        let line = before.matches('\n').count() + 1;
        ok(
            &mut view,
            "view.cursor",
            json!({"line": line, "col": at - start + 1}),
        );
        assert_eq!(cursor_offset(&mut view), at, "{what}: {word}");
    }
}

#[test]
fn a_goto_to_an_offset_after_breaks_and_quotes_lands_on_the_character() {
    for text in broken() {
        assert_goto_lands(&text);
    }
}

/// A short field, its breaks written as `end`.
fn short(end: &str) -> String {
    format!("k,wide\nb,\"oak \"\"elm\"\"{end}fir \"\"yew\"\" ash{end}ivy rowan\"\nx,y\n")
}

/// Wide enough for the field on one line, and narrow enough to wrap it.
const WIDTHS: [u16; 2] = [60, 22];

/// A click on each word of the short field puts the column cursor on the
/// offset the word's character is written at.
fn assert_clicks(text: &str, width: u16) {
    let (mut view, _dir) = selecting(text, "t.csv", width, 14);
    ok(&mut view, "view.column", json!({"enabled": true}));
    for word in ["oak", "elm", "fir", "yew", "ash", "ivy", "rowan"] {
        for skip in [0, 2] {
            let (col, row) = cell_of(&mut view, word, skip);
            click(&mut view, col, row);
            assert_eq!(
                cursor_offset(&mut view),
                text.find(word).unwrap() + skip,
                "{text:?} at width {width}: {word} + {skip}, {:#?}",
                screen(&mut view)
            );
        }
    }
}

#[test]
fn a_click_on_a_character_after_breaks_and_quotes_gives_its_offset() {
    for end in ["\n", "\r\n"] {
        for width in WIDTHS {
            assert_clicks(&short(end), width);
        }
    }
}

/// A drag from the first character of `from` to the last of `to`, then a
/// yank: the selection is the source from the one to the other.
fn assert_copies(text: &str, width: u16, from: &str, to: &str) {
    let (mut view, _dir) = selecting(text, "t.csv", width, 14);
    copy_on_select(&mut view, false);
    let start = text.find(from).unwrap();
    let end = text.find(to).unwrap() + to.len();
    let first = cell_of(&mut view, from, 0);
    let last = cell_of(&mut view, to, to.len() - 1);
    drag(&mut view, first, last);
    let what = format!("{text:?} at width {width}, {from} to {to}");
    assert_eq!(sel_range(&mut view), Some((start, end)), "{what}");
    let got = selected(&mut view).unwrap();
    assert_eq!(got, doc_text(&mut view, start, end), "{what}");
    if !text.contains('\r') {
        assert_eq!(got, &text[start..end], "{what}");
    }
    ok(&mut view, "sel.yank", json!({"target": "selection"}));
    assert_eq!(copied(), [got], "{what}");
}

#[test]
fn a_selection_after_breaks_and_quotes_copies_its_source() {
    for end in ["\n", "\r\n"] {
        for width in WIDTHS {
            // Within a line of the field, and over its breaks and quotes.
            for (from, to) in [("yew", "ash"), ("elm", "rowan"), ("ivy", "rowan")] {
                assert_copies(&short(end), width, from, to);
            }
        }
    }
}

#[test]
fn without_a_break_quotes_that_stand_apart_change_nothing() {
    for wrapped in [false, true] {
        let text = long("quotes.csv", None, true, wrapped);
        assert_search_shows_its_match(&text);
        assert_goto_lands(&text);
    }
    for width in WIDTHS {
        let text = short(" ");
        assert_clicks(&text, width);
        for (from, to) in [("yew", "ash"), ("elm", "rowan")] {
            assert_copies(&text, width, from, to);
        }
    }
}
