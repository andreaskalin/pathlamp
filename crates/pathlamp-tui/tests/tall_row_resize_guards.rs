//! A guard: after a resize that gives the columns of a table another cap, a
//! view some way down in a tall row is still in the same text, as in a
//! paragraph.
//!
//! The words are `w00000` and on; the screen is 12 rows.

mod mouse_common;

use mouse_common::*;
use pathlamp_tui::{Event, EventLoop, Size};
use serde_json::json;

const NARROW: u16 = 100;
const WIDE: u16 = 250;

/// The texts, with the source line that is tall: a table of so many short
/// rows that its columns are capped by the width of the screen, from markdown
/// and from a CSV file, and a paragraph.
fn texts() -> Vec<(&'static str, String, usize)> {
    let words: Vec<String> = (0..1000).map(|i| format!("w{i:05}")).collect();
    let words = words.join(" ");
    let markdown = format!(
        "| k | wide |\n|--|--|\n| a | first |\n| b | {words} |\n{}",
        "| x | y |\n".repeat(2500)
    );
    let csv = format!("k,wide\na,first\nb,{words}\n{}", "x,y\n".repeat(2500));
    vec![
        ("capped.md", markdown, 4),
        ("capped.csv", csv, 3),
        ("paragraph.md", format!("first\n\n{words}\n\nlast\n"), 3),
    ]
}

/// The number of the first word on the screen row `row` (from 0).
fn first_word(view: &mut EventLoop, row: usize) -> usize {
    let shown = screen(view)[row].clone();
    let word = shown
        .split_whitespace()
        .find(|word| word.len() == 6 && word.starts_with('w'));
    word.unwrap_or_else(|| panic!("no word on {shown:?}"))[1..]
        .parse()
        .unwrap()
}

/// The screen row of the cursor, its first word, and the first word of the
/// row after it: the words the cursor's row has, those chopped at the right
/// among them.
fn cursor_words(view: &mut EventLoop) -> (usize, usize, usize) {
    let place = ok(view, "view.cursor", json!({}));
    let row = 1 + usize::try_from(place["index"].as_u64().unwrap() - top(view)).unwrap();
    (row, first_word(view, row), first_word(view, row + 1))
}

fn resize(view: &mut EventLoop, width: u16) {
    let size = Size { width, height: 12 };
    view.sender().send(Event::Resize(size)).unwrap();
    view.turn().unwrap();
}

/// Resizes from `from` to `to` and back with the view some way down in the
/// tall line, the cursor on the top row or where scrolling left it.
fn the_view_stays_in_its_text(from: u16, to: u16) {
    for (name, text, line) in texts() {
        for column in [false, true] {
            for at_top in [false, true] {
                let what = format!("{name} {from} to {to}, column {column}, at top {at_top}");
                let size = Size {
                    width: from,
                    height: 12,
                };
                let (mut view, _dir) = viewing_file(name, &text, size, true);
                ok(&mut view, "view.column", json!({ "enabled": column }));
                ok(
                    &mut view,
                    "view.scroll",
                    json!({"unit": "line", "count": 14}),
                );
                if at_top {
                    let word = format!("w{:05}", first_word(&mut view, 1));
                    let source = text.lines().nth(line - 1).unwrap();
                    let col = source.find(&word).unwrap() + 1;
                    ok(&mut view, "view.cursor", json!({"line": line, "col": col}));
                    ok(&mut view, "view.column", json!({ "enabled": column }));
                }
                let before = screen(&mut view);
                let (row, word, next) = cursor_words(&mut view);
                assert_eq!(row == 1, at_top, "{what}");

                resize(&mut view, to);
                let (new_row, new_word, new_next) = cursor_words(&mut view);
                assert_eq!(new_row, row, "{what}: {:#?}", screen(&mut view));
                assert!(
                    (new_word..new_next).contains(&word),
                    "{what}: word {word} is not in {new_word}..{new_next}: {:#?}",
                    screen(&mut view)
                );
                // The premise: the lines of the row have another width.
                assert_ne!(new_next - new_word, next - word, "{what}");

                resize(&mut view, from);
                assert_eq!(screen(&mut view)[1..11], before[1..11], "{what}");
            }
        }
    }
}

#[test]
fn a_wider_screen_leaves_a_view_in_a_tall_row_in_its_text() {
    the_view_stays_in_its_text(NARROW, WIDE);
}

#[test]
fn a_narrower_screen_leaves_a_view_in_a_tall_row_in_its_text() {
    the_view_stays_in_its_text(WIDE, NARROW);
}
