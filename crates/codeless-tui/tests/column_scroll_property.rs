//! The cursor mode over random documents (P48): after every motion of
//! the column cursor (the eight targets of `view.goto`, `view.cursor`
//! with a column, a click) the cursor's cell is inside the view, and
//! the view's top changes only on a step whose cursor would otherwise
//! have been outside it, and then by what brings the cursor's row to
//! the nearest edge.
//!
//! The lines of a generated document fit the narrowest width, so no
//! row is scrolled sideways: there the cursor's cell is the reversed
//! one, one cell on an empty line.

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;

use codeless_tui::EventLoop;
use column_motions_common::{is_no_column, num, report};
use mouse_select_common::*;
use proptest::prelude::*;
use serde_json::{Value, json};

const HEIGHT: u16 = 9;
const ROWS: usize = 7;

fn word() -> impl Strategy<Value = &'static str> {
    prop::sample::select(vec![
        "alpha", "beta", "é", "日本", "ab", "x", "gamma", "z9", "**b**", "a.b", "=>",
    ])
}

fn words(most: usize) -> impl Strategy<Value = String> {
    prop::collection::vec(word(), 1..most).prop_map(|w| w.join(" "))
}

fn block() -> impl Strategy<Value = String> {
    prop_oneof![
        // A paragraph of several source lines, drawn joined and wrapped.
        4 => prop::collection::vec(words(8), 1..5).prop_map(|lines| lines.join("\n")),
        1 => words(4).prop_map(|w| format!("# {w}")),
        2 => prop::collection::vec(words(6), 1..4)
            .prop_map(|items| items.iter().map(|i| format!("- {i}")).collect::<Vec<_>>().join("\n")),
        2 => prop::collection::vec((word(), word()), 1..4).prop_map(|rows| {
            let mut table = String::from("| a | b |\n|---|---|");
            for (a, b) in rows {
                table.push_str(&format!("\n| {a} | {b} |"));
            }
            table
        }),
        2 => prop::collection::vec(prop::option::of(words(4)), 1..5).prop_map(|lines| {
            let code: Vec<String> = lines.into_iter().map(Option::unwrap_or_default).collect();
            format!("```text\n{}\n```", code.join("\n"))
        }),
        1 => prop::collection::vec(prop::option::of(words(4)), 1..4).prop_map(|lines| {
            let quote: Vec<String> = lines
                .into_iter()
                .map(|line| line.map_or_else(|| ">".to_owned(), |w| format!("> {w}")))
                .collect();
            quote.join("\n")
        }),
        1 => Just("---".to_string()),
    ]
}

fn document() -> impl Strategy<Value = String> {
    prop::collection::vec(block(), 2..8).prop_map(|blocks| blocks.join("\n\n") + "\n")
}

#[derive(Debug, Clone)]
enum Op {
    Goto(&'static str, &'static str, i64),
    Edge(&'static str),
    Seek(&'static str, char, &'static str, i64),
    Place(usize, usize),
    Click(u16, u16),
}

fn dir() -> impl Strategy<Value = &'static str> {
    prop::sample::select(vec!["next", "prev"])
}

fn op() -> impl Strategy<Value = Op> {
    let count = prop::sample::select(vec![1i64, 1, 1, 1, 2, 3, 9]);
    let found = prop::sample::select(vec!['a', 'b', 'e', 'x', '日', ' ', 'z']);
    prop_oneof![
        8 => (dir(), count.clone()).prop_map(|(d, c)| Op::Goto("row", d, c)),
        3 => (dir(), count.clone()).prop_map(|(d, c)| Op::Goto("char", d, c)),
        3 => (dir(), count.clone()).prop_map(|(d, c)| Op::Goto("word", d, c)),
        3 => (dir(), count.clone()).prop_map(|(d, c)| Op::Goto("word_end", d, c)),
        2 => prop::sample::select(vec!["line_start", "line_end"]).prop_map(Op::Edge),
        2 => (prop::sample::select(vec!["find", "till"]), found, dir(), count)
            .prop_map(|(t, ch, d, c)| Op::Seek(t, ch, d, c)),
        1 => (1usize..40, 1usize..30).prop_map(|(line, col)| Op::Place(line, col)),
        2 => (1u16..50, 2u16..HEIGHT).prop_map(|(x, y)| Op::Click(x, y)),
    ]
}

/// `(top, index)`: the first layout line on screen and the cursor's.
fn stand(view: &mut EventLoop) -> (usize, usize) {
    (top(view) as usize, num(&report(view), "index"))
}

fn run(view: &mut EventLoop, op: &Op) -> Result<Value, Value> {
    match op {
        Op::Goto(target, d, c) => dispatch(
            view,
            "view.goto",
            json!({"target": target, "direction": d, "count": c}),
        ),
        Op::Edge(target) => dispatch(view, "view.goto", json!({ "target": target })),
        Op::Seek(target, ch, d, c) => dispatch(
            view,
            "view.goto",
            json!({"target": target, "value": ch.to_string(), "direction": d, "count": c}),
        ),
        Op::Place(line, col) => dispatch(view, "view.cursor", json!({"line": line, "col": col})),
        Op::Click(x, y) => {
            click(view, *x, *y);
            // A second click on a cell selects its word: only the
            // cursor is to be drawn reversed here.
            dispatch(view, "sel.clear", json!({}))
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(96))]

    #[test]
    fn the_cursor_s_cell_is_in_the_view_and_the_top_moves_only_to_keep_it_there(
        doc in document(),
        width in prop::sample::select(vec![30u16, 40, 64]),
        scrolled in 0i64..30,
        ops in prop::collection::vec(op(), 1..40),
    ) {
        let mut view = selecting(&doc, "doc.md", width, HEIGHT);
        // The pager scrolls somewhere first; then the mode is entered.
        ok(&mut view, "view.scroll", json!({"unit": "line", "count": scrolled}));
        let entered = top(&mut view);
        ok(&mut view, "view.column", json!({"enabled": true}));
        prop_assert_eq!(top(&mut view), entered, "entering the mode scrolled");

        for op in &ops {
            let (was, stood) = stand(&mut view);
            let ran = run(&mut view, op);
            prop_assert!(ran.is_ok(), "{:?} gave {:?}", op, ran);
            let (now, index) = stand(&mut view);

            prop_assert!(
                now <= index && index < now + ROWS,
                "after {:?} the cursor's row {} is outside the view from {}",
                op, index, now
            );
            if now != was {
                prop_assert!(
                    index < was || index >= was + ROWS,
                    "{:?} scrolled from {} to {} with the cursor's row {} in the view",
                    op, was, now, index
                );
                let edge = if index < was { now } else { now + ROWS - 1 };
                prop_assert_eq!(index, edge, "{:?} scrolled from {} further than to the edge", op, was);
            }

            // The cell: on the cursor's row, and nowhere else.
            let row = u16::try_from(index - now).unwrap() + 2;
            let lit = highlight(&view, width, HEIGHT);
            let text = screen(&mut view)[usize::from(row) - 1].clone();
            let rule = !text.is_empty() && text.chars().all(|c| c == '─');
            // A blank row that is no empty line of the source: the layout's own.
            let line = num(&report(&mut view), "line");
            let spacing = text.is_empty() && doc.lines().nth(line - 1).is_some_and(|l| !l.is_empty());
            let frame = text.starts_with('┌') || text.starts_with('└') || text.contains('┼');
            if frame || rule || spacing {
                // No row to stand on: only a click puts the cursor line
                // there, and a motion with nowhere to go leaves it there.
                let put = matches!(op, Op::Click(..) | Op::Place(..));
                prop_assert!(put || index == stood, "{:?} stands on {:?}", op, text);
                continue;
            }
            prop_assert!(!lit.is_empty(), "after {:?} no cell shows the cursor on {:?}", op, text);
            prop_assert!(
                lit.iter().all(|&(_, y)| y == row),
                "after {:?} the cursor is drawn on {:?}, its row is {}",
                op, lit, row
            );
        }

        // Left, the motions are errors and nothing scrolls.
        ok(&mut view, "view.column", json!({"enabled": false}));
        let was = top(&mut view);
        let error = dispatch(&mut view, "view.goto", json!({"target": "row", "direction": "next"}));
        prop_assert!(is_no_column(&error.expect_err("the column is off")));
        prop_assert_eq!(top(&mut view), was);
    }
}
