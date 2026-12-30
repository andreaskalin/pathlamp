//! `sel.set` and `sel.extend` whose lower end is inside the several
//! characters written for one (`""` in a quoted field, `&amp;` in
//! markdown) take it whole, as at the higher end.

mod mouse_common;
mod mouse_select_common;

use mouse_select_common::*;
use pathlamp_tui::EventLoop;
use serde_json::json;

/// `""` is at 8..10.
const CSV: &str = "k,v\nx,\"a\"\"b\"\nz,w\n";

/// `&amp;` is at 2..7, `z` at 11.
const PARAGRAPH: &str = "x &amp; y\n\nz\n";

/// `&amp;` is at 16..21 of a cell.
const CELL: &str = "| k |\n|---|\n| x &amp; y |\n\nz\n";

/// A file, the offsets inside its character, where that starts and ends, and
/// the line of a `z` below it.
struct Written {
    name: &'static str,
    text: &'static str,
    inside: &'static [usize],
    start: usize,
    end: usize,
    below: usize,
}

const fn written(
    (name, text): (&'static str, &'static str),
    inside: &'static [usize],
    (start, end): (usize, usize),
    below: usize,
) -> Written {
    Written {
        name,
        text,
        inside,
        start,
        end,
        below,
    }
}

const FILES: [Written; 3] = [
    written(("t.csv", CSV), &[9], (8, 10), 3),
    written(("t.md", PARAGRAPH), &[3, 4, 5, 6], (2, 7), 3),
    written(("t.md", CELL), &[17, 18, 19, 20], (16, 21), 5),
];

fn view(name: &str, text: &str) -> (EventLoop, tempfile::TempDir) {
    selecting(text, name, 60, 14)
}

#[test]
fn a_set_that_begins_inside_a_written_character_takes_it_whole() {
    for Written {
        name,
        text,
        inside,
        start,
        end,
        ..
    } in FILES
    {
        let (mut view, _dir) = view(name, text);
        for &at in inside {
            // Ending inside it, after it, and given the other way round.
            for (a, b, to) in [
                (at, at + 1, end),
                (at, end + 1, end + 1),
                (end + 1, at, end + 1),
            ] {
                set(&mut view, a, b);
                assert_eq!(sel_range(&mut view), Some((start, to)), "{text:?} {a}..{b}");
                assert_eq!(selected(&mut view), Some(text[start..to].to_owned()));
            }
        }
    }
}

#[test]
fn an_extension_to_inside_a_written_character_takes_it_whole() {
    for Written {
        name,
        text,
        inside,
        start,
        below,
        ..
    } in FILES
    {
        let (mut view, _dir) = view(name, text);
        for &at in inside {
            ok(
                &mut view,
                "view.goto",
                json!({"target": "line", "value": below}),
            );
            ok(&mut view, "sel.start", json!({"mode": "char"}));
            ok(&mut view, "sel.extend", json!({"to": {"offset": at}}));
            let from = sel_range(&mut view).map(|(from, _)| from);
            assert_eq!(from, Some(start), "{text:?} to {at}");
            ok(&mut view, "sel.clear", json!({}));
        }
    }
}

/// The character is on a line that the window does not hold.
#[test]
fn a_set_that_begins_inside_a_character_far_off_the_screen_takes_it_whole() {
    let above = "line\n\n".repeat(2_000);
    let text = format!("{above}x &amp; y\n");
    let (mut view, _dir) = view("t.md", &text);
    let start = above.len() + 2;
    set(&mut view, start + 2, start + 7);
    assert_eq!(sel_range(&mut view), Some((start, start + 7)));
}

#[test]
fn a_set_that_begins_inside_a_quote_in_the_record_view_takes_it_whole() {
    let (mut view, _dir) = view("t.csv", CSV);
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": 2}),
    );
    ok(&mut view, "view.record", json!({}));
    set(&mut view, 9, 11);
    assert_eq!(sel_range(&mut view), Some((8, 11)));
    assert_eq!(selected(&mut view), Some(CSV[8..11].to_owned()));
}

/// Guards: an end at the edge of a written character, or in markup that is
/// written for none, is where it was put.
#[test]
fn a_set_that_begins_at_or_after_a_written_character_begins_there() {
    for Written {
        name,
        text,
        start,
        end,
        ..
    } in FILES
    {
        let (mut view, _dir) = view(name, text);
        for from in [start, end] {
            set(&mut view, from, end + 1);
            assert_eq!(sel_range(&mut view), Some((from, end + 1)), "{text:?}");
        }
    }
    let (mut view, _dir) = view("t.md", "a **bc** d\n");
    set(&mut view, 3, 6);
    assert_eq!(sel_range(&mut view), Some((3, 6)));
}
