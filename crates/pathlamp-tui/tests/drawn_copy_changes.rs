//! A selection that stands while the drawing under it comes, goes or is
//! made anew (markdown 6, mermaid-copy): at each moment what is painted,
//! what `sel.get` says and what is copied are those of what is shown, the
//! block while it is a drawing and the reader's own range while it is code.

mod draw_common;
mod drawn_copy_common;
mod mouse_select_common;

use std::ops::Range;

use draw_common::{mouse_common, *};
use drawn_copy_common::*;
use mouse_select_common::{doc_text, highlight, sel_range, set};
use serde_json::json;

fn text() -> String {
    format!("above one\n\n{}\nbelow\n", fenced(GANTT))
}

/// What happens to the drawing, and whether it is shown afterwards.
type Step = (&'static str, bool, fn(&mut Viewer));

/// From a viewer whose drawing is still under way.
const STEPS: [Step; 9] = [
    ("not drawn yet", false, |_| {}),
    ("it comes", true, |v| {
        v.gate.open();
        settle(&mut v.view);
    }),
    ("view.draw off", false, |v| {
        set_draw(&mut v.view, false);
    }),
    ("view.draw on", true, |v| {
        set_draw(&mut v.view, true);
        settle(&mut v.view);
    }),
    ("as it is written", false, |v| {
        ok(&mut v.view, "view.format", json!({}));
    }),
    ("rendered", true, |v| {
        ok(&mut v.view, "view.format", json!({}));
        settle(&mut v.view);
    }),
    ("another width", false, |v| {
        v.gate.shut();
        resize(&mut v.view, 50, 60);
    }),
    ("it comes at that width", true, |v| {
        v.gate.open();
        settle(&mut v.view);
    }),
    ("the width it had", true, |v| {
        resize(&mut v.view, 80, 60);
        settle(&mut v.view);
    }),
];

/// Makes a selection with `make` before the drawing has come, and calls
/// `check` after each step; then once more for each, to copy there.
fn at_each_step(text: &str, make: impl Fn(&mut Viewer), check: impl Fn(&mut Viewer, &str, bool)) {
    for last in 0..STEPS.len() {
        let setup = Setup {
            open: false,
            ..Setup::default()
        };
        let mut v = copying_with(text, setup);
        make(&mut v);
        for (what, drawn, step) in &STEPS[..=last] {
            step(&mut v);
            check(&mut v, what, *drawn);
        }
        assert_copies_it(&mut v, STEPS[last].0);
    }
}

/// Checks that the selection is `range`, and painted, with the source shown.
fn assert_in_source(v: &mut Viewer, text: &str, range: Range<usize>, what: &str) {
    let got = sel_range(&mut v.view);
    assert_eq!(got, Some((range.start, range.end)), "{what}");
    let shown = doc_text(&mut v.view, range.start, range.end);
    assert_eq!(shown, text[range.clone()], "{what}");
    // As many cells as it has characters: it is on one line.
    let cells = highlight(&v.view, 80, 60).len();
    assert_eq!(cells, range.len(), "{what}: the cells painted");
}

#[test]
fn a_range_in_the_code_is_the_block_while_it_is_drawn_and_itself_while_not() {
    let text = text();
    let at = text.find("Garden").unwrap();
    let whole = blocks(&text)[0].clone();
    at_each_step(
        &text,
        |v| set(&mut v.view, at, at + 6),
        |v, what, drawn| {
            if drawn {
                assert_selected(v, &text, whole.clone(), what);
            } else {
                assert_in_source(v, &text, at..at + 6, what);
            }
        },
    );
}

#[test]
fn a_range_from_the_text_above_takes_the_block_while_it_is_drawn() {
    let text = text();
    let at = text.find("Garden").unwrap();
    let whole = blocks(&text)[0].clone();
    at_each_step(
        &text,
        |v| set(&mut v.view, 6, at + 6),
        |v, what, drawn| {
            let end = if drawn { whole.end } else { at + 6 };
            assert_eq!(sel_range(&mut v.view), Some((6, end)), "{what}");
            if drawn {
                assert_agrees(v, &text, what);
            }
        },
    );
}

/// Made with the cursor, which a new layout puts on what is there of its
/// text: the ends may be others then, but what is said is what is shown.
#[test]
fn a_selection_made_with_the_cursor_agrees_with_what_is_shown() {
    let text = text();
    let whole = blocks(&text)[0].clone();
    for mode in ["char", "line"] {
        for (anchor, free) in [((5, 11), (5, 13)), ((1, 7), (5, 13)), ((5, 11), (12, 3))] {
            at_each_step(
                &text,
                |v| select(v, mode, anchor, free),
                |v, what, drawn| {
                    let what = format!("{mode}, {anchor:?} to {free:?}, {what}");
                    if drawn {
                        let range = assert_agrees(v, &text, &what);
                        let has_block = range.start <= whole.start && whole.end <= range.end;
                        assert!(has_block, "{what}: {range:?}");
                    } else {
                        let (start, end) = sel_range(&mut v.view).expect(&what);
                        let shown = doc_text(&mut v.view, start, end);
                        assert_eq!(shown, text[start..end], "{what}");
                    }
                },
            );
        }
    }
}
