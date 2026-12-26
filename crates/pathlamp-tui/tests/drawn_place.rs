//! A drawing that comes does not move what the reader looks at (markdown
//! 6, mermaid-diagrams): the cursor stays on its text and on its row of
//! the screen, wherever the diagrams are, and so does every row between
//! the cursor and the nearest diagram, or the edge of the screen when no
//! diagram is on it. That is the rule of every new layout
//! (`docs/configuration.md`, Paragraph lines): a taller diagram between
//! the top and the cursor pushes the top up, not the cursor down.

mod draw_common;

use draw_common::*;
use pathlamp_tui::{EventLoop, Size};
use proptest::prelude::*;
use serde_json::json;

const SIZE: Size = Size {
    width: 60,
    height: 20,
};

/// Two diagrams with paragraphs of one row before, between and after, a
/// screen of them at least at either end.
fn text() -> String {
    let paragraphs = |from: usize, to: usize| -> String {
        (from..to).map(|n| format!("paragraph {n}\n\n")).collect()
    };
    format!(
        "{}{}\n{}{}\n{}",
        paragraphs(0, 20),
        fenced(AB),
        paragraphs(20, 32),
        fenced(CD),
        paragraphs(32, 60)
    )
}

/// The lines of [`text`]: 40 of paragraphs, 4 and a blank one of a
/// diagram, 24, 5 and 56.
const LINES: i64 = 129;

/// The first code line of each diagram, the second of its four lines.
const DIAGRAMS: [i64; 2] = [42, 71];

/// The diagram source line `line` is of.
fn diagram_at(line: u64) -> Option<usize> {
    let line = i64::try_from(line).unwrap();
    DIAGRAMS.iter().position(|d| (d - 1..d + 3).contains(&line))
}

struct Place {
    line: u64,
    /// The cursor's row on the screen, from 0 under the breadcrumbs.
    row: usize,
    body: Vec<String>,
}

fn place(view: &mut EventLoop) -> Place {
    let index = ok(view, "view.cursor", json!({}))["index"]
        .as_u64()
        .unwrap();
    Place {
        line: cursor(view),
        row: usize::try_from(index - top(view)).unwrap(),
        body: body(view),
    }
}

/// The rows round the cursor's, itself included, that are not of a
/// diagram: none when it is on one.
fn round_the_cursor(place: &Place) -> std::ops::Range<usize> {
    let of_diagram = |row: &String| row.starts_with(['┌', '│', '└']);
    let (above, below) = place.body.split_at(place.row);
    let up = above.iter().rev().take_while(|r| !of_diagram(r)).count();
    let down = below.iter().take_while(|r| !of_diagram(r)).count();
    if down == 0 {
        return place.row..place.row;
    }
    place.row - up..place.row + down
}

fn check(line: i64, scroll: i64) -> Result<(), TestCaseError> {
    let mut v = viewer(
        &text(),
        Setup {
            size: SIZE,
            open: false,
            ..Setup::default()
        },
    );
    let view = &mut v.view;
    ok(view, "view.cursor", json!({"line": line}));
    ok(
        view,
        "view.scroll",
        json!({"unit": "line", "count": scroll}),
    );
    let before = place(view);
    v.gate.open();
    settle(view);
    let after = place(view);
    // On a diagram the cursor stays on it: every row of the drawing shows
    // all of its lines, so which of them it is on is not said.
    match diagram_at(before.line) {
        Some(diagram) => prop_assert_eq!(diagram_at(after.line), Some(diagram)),
        None => prop_assert_eq!(after.line, before.line, "the cursor's line"),
    }
    prop_assert_eq!(
        after.row,
        before.row,
        "the cursor's row\n{:#?}\n{:#?}",
        before.body,
        after.body
    );
    let same = round_the_cursor(&before);
    prop_assert_eq!(&after.body[same.clone()], &before.body[same]);
    // And the drawings did come.
    for (line, name) in DIAGRAMS.into_iter().zip(["Alpha", "Gamma"]) {
        ok(view, "view.cursor", json!({"line": line}));
        settle(view);
        let shown = body(view);
        let node = format!("│ {name} │");
        prop_assert!(shown.iter().any(|r| r.contains(&node)), "{:#?}", shown);
    }
    Ok(())
}

#[test]
fn a_diagram_above_at_and_below_the_screen_does_not_move_it() {
    // The cursor below both diagrams, on the first, under it, above it,
    // and above both with neither on the screen.
    for (line, scroll) in [(110, 0), (42, 0), (47, 0), (37, 3), (3, 0)] {
        if let Err(error) = check(line, scroll) {
            panic!("line {line}, scrolled {scroll}: {error}");
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn a_drawing_never_moves_the_place(line in 1..=LINES, scroll in -12i64..=12) {
        check(line, scroll)?;
    }
}

/// The reader moves on while the diagrams are drawn, and stays where the
/// last key left them.
#[test]
fn keys_typed_while_a_drawing_is_made_count() {
    let mut v = viewer(
        &text(),
        Setup {
            size: SIZE,
            open: false,
            ..Setup::default()
        },
    );
    ok(&mut v.view, "view.cursor", json!({"line": 42}));
    presses(&mut v.view, "j", 12);
    let before = place(&mut v.view);
    v.gate.open();
    settle(&mut v.view);
    let after = place(&mut v.view);
    assert_eq!((after.line, after.row), (before.line, before.row));
    assert_eq!(after.body[after.row], before.body[before.row]);
    ok(&mut v.view, "view.cursor", json!({"line": 42}));
    settle(&mut v.view);
    assert!(
        body(&mut v.view).iter().any(|r| r.contains("│ Alpha │")),
        "never drawn"
    );
}
