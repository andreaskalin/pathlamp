//! The column cursor over random documents: after any sequence of
//! `view.cursor` (with and without `col`), `view.column` and line
//! motions, the cursor's offset is the start of a unit drawn on the
//! cursor line (or the line's start when the line draws nothing), `col`
//! and `offset` agree with the document's text, and exactly the cells of
//! that unit are drawn reversed; with the column off nothing is.
//!
//! Every block of a generated document is one source line (paragraph,
//! heading, list item, table row, code line), so a source line is a
//! `line` in the sense of the commands and `col` is counted on it.

mod mouse_common;
mod mouse_select_common;

use codeless_tui::Viewing;
use codeless_tui::mouse::source_offset;
use mouse_select_common::*;
use proptest::prelude::*;
use serde_json::{Value, json};
use unicode_segmentation::UnicodeSegmentation;

fn word() -> impl Strategy<Value = &'static str> {
    prop::sample::select(vec![
        "alpha",
        "beta",
        "é",
        "日本",
        "e\u{301}x",
        "ab",
        "x",
        "gamma",
        "日",
        "z9",
        "**b**",
    ])
}

fn words() -> impl Strategy<Value = String> {
    prop::collection::vec(word(), 1..5).prop_map(|w| w.join(" "))
}

fn block() -> impl Strategy<Value = String> {
    prop_oneof![
        3 => words(),
        1 => words().prop_map(|w| format!("# {w}")),
        2 => prop::collection::vec(words(), 1..4)
            .prop_map(|items| items.iter().map(|i| format!("- {i}")).collect::<Vec<_>>().join("\n")),
        2 => prop::collection::vec((word(), word(), word()), 1..4).prop_map(|rows| {
            let mut table = String::from("| head a | head b | head c |\n|---|---|---|");
            for (a, b, c) in rows {
                table.push_str(&format!("\n| {a} | {b} | {c} |"));
            }
            table
        }),
        2 => prop::collection::vec((0usize..2, words()), 1..4).prop_map(|lines| {
            let code: Vec<String> = lines
                .iter()
                .map(|(indent, w)| format!("{}{w}", " ".repeat(*indent * 2)))
                .collect();
            format!("```text\n{}\n```", code.join("\n"))
        }),
    ]
}

fn document() -> impl Strategy<Value = String> {
    prop::collection::vec(block(), 1..6).prop_map(|blocks| blocks.join("\n\n") + "\n")
}

#[derive(Debug, Clone)]
enum Op {
    Place(usize, usize),
    Line(usize),
    Column(Option<bool>),
    Scroll(&'static str, i64),
    Goto(usize),
    Bottom,
    Top,
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        4 => (1usize..24, 1usize..50).prop_map(|(line, col)| Op::Place(line, col)),
        2 => (1usize..24).prop_map(Op::Line),
        2 => prop::option::of(any::<bool>()).prop_map(Op::Column),
        4 => (prop::sample::select(vec!["line", "line", "half_page", "page"]), prop::sample::select(vec![-3i64, -1, 1, 1, 2]))
            .prop_map(|(unit, count)| Op::Scroll(unit, count)),
        2 => (1usize..24).prop_map(Op::Goto),
        1 => Just(Op::Bottom),
        1 => Just(Op::Top),
    ]
}

fn field(got: &Value, key: &str) -> usize {
    let found = got[key].as_u64();
    usize::try_from(found.unwrap_or_else(|| panic!("`{key}` is missing from {got}"))).unwrap()
}

fn line_start(text: &str, line: usize) -> usize {
    text.split_inclusive('\n')
        .take(line - 1)
        .map(str::len)
        .sum()
}

fn line_end(text: &str, line: usize) -> usize {
    let start = line_start(text, line);
    text[start..].find('\n').map_or(text.len(), |i| start + i)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn the_cursor_is_always_on_a_unit_drawn_on_the_cursor_line(
        doc in document(),
        width in prop::sample::select(vec![40u16, 60, 80]),
        numbers in any::<bool>(),
        ops in prop::collection::vec(op(), 1..12),
    ) {
        let height = 16;
        let (mut view, _tmp) = selecting(&doc, "doc.md", width, height);
        if numbers {
            toggle(&mut view, "view.code_line_numbers");
        }
        let mut on = false;
        for op in &ops {
            match op {
                Op::Place(line, col) => {
                    ok(&mut view, "view.cursor", json!({"line": line, "col": col}));
                    on = true;
                }
                Op::Line(line) => {
                    ok(&mut view, "view.cursor", json!({"line": line}));
                }
                Op::Column(enabled) => {
                    let got = match enabled {
                        Some(e) => ok(&mut view, "view.column", json!({"enabled": e})),
                        None => ok(&mut view, "view.column", json!({})),
                    };
                    on = enabled.unwrap_or(!on);
                    prop_assert_eq!(&got["enabled"], &json!(on));
                }
                Op::Scroll(unit, count) => {
                    ok(&mut view, "view.scroll", json!({"unit": unit, "count": count}));
                }
                Op::Goto(line) => {
                    ok(&mut view, "view.goto", json!({"target": "line", "value": line}));
                }
                Op::Bottom => {
                    ok(&mut view, "view.goto", json!({"target": "bottom"}));
                }
                Op::Top => {
                    ok(&mut view, "view.goto", json!({"target": "top"}));
                }
            }
            let got = ok(&mut view, "view.cursor", json!({}));
            let lit = highlight(&view, width, height);
            if !on {
                prop_assert!(got.get("col").is_none_or(Value::is_null), "{} after {:?}", got, op);
                prop_assert!(got.get("offset").is_none_or(Value::is_null));
                prop_assert_eq!(lit, vec![], "nothing is drawn with the column off after {:?}", op);
                continue;
            }
            let line = field(&got, "line");
            let col = field(&got, "col");
            let offset = field(&got, "offset");
            prop_assert!(doc.is_char_boundary(offset));
            let (start, end) = (line_start(&doc, line), line_end(&doc, line));
            prop_assert!(start <= offset && offset <= end, "offset {} outside line {} {}..{}", offset, line, start, end);
            prop_assert!(offset == start || offset < end, "past the end of the text: {:?}", got);
            prop_assert_eq!(col, doc[start..offset].chars().count() + 1, "{:?} in {:?}", got, doc);
            let on_a_boundary = doc[start..end]
                .grapheme_indices(true)
                .any(|(i, _)| start + i == offset)
                || offset == start;
            prop_assert!(on_a_boundary, "offset {} splits a character in {:?}", offset, doc);

            // Painting, on the row of the cursor's layout line.
            let index = field(&got, "index");
            let top = top(&mut view) as usize;
            prop_assert!(index >= top, "the cursor {} is above the top {}", index, top);
            let row = index - top + 2;
            if row >= usize::from(height) {
                continue;
            }
            let row = row as u16;
            let text = &screen(&mut view)[usize::from(row) - 1];
            if text.chars().count() + 2 >= usize::from(width) {
                continue; // scrolled sideways: part of the row is not on screen
            }
            let shown: Vec<(u16, u16)> = (1..=width)
                .filter(|&x| source_offset(view.view_mut(), x, row) == Some(offset))
                .map(|x| (x, row))
                .collect();
            if text.starts_with('┌') || text.starts_with('└') {
                prop_assert_eq!(lit, vec![], "a frame row has no column: {:?}", text);
            } else if text.is_empty() {
                // A blank row, an empty line or a spacer: one cell is the cursor (P48, P53).
                prop_assert_eq!(lit, vec![(1, row)], "an empty line, {:?}", got);
            } else {
                prop_assert_eq!(&lit, &shown, "row {:?}, {:?}", text, got);
                prop_assert!(!lit.is_empty() || offset == start, "drawn text, but no reversed cell: {:?} {:?}", text, got);
            }
        }
    }
}
