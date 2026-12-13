//! Blank rows over random documents (P53): after any sequence of `row`
//! motions the cursor's layout line has a place or no runs and is
//! never a frame row or a rule; and for a selection by rows, `sel.get`
//! is the source from the first selected row's contribution to the
//! last's, with every blank row between its rows showing exactly one
//! marked cell.
//!
//! The documents of the second property are paragraphs and headings of
//! one source line each, separated by one to three empty source lines,
//! so that every layout line is one source line, an empty one, or a
//! blank the layout put between two blocks.

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;

use column_motions_common::{num, report};
use mouse_select_common::*;
use pathlamp_tui::EventLoop;
use proptest::prelude::*;
use serde_json::json;

const WIDTH: u16 = 40;
const HEIGHT: u16 = 40;

fn word() -> impl Strategy<Value = &'static str> {
    prop::sample::select(vec!["alpha", "beta", "é", "日本", "ab", "x", "gamma", "z9"])
}

fn words(most: usize) -> impl Strategy<Value = String> {
    prop::collection::vec(word(), 1..most).prop_map(|w| w.join(" "))
}

fn rich_block() -> impl Strategy<Value = String> {
    prop_oneof![
        3 => prop::collection::vec(words(5), 1..4).prop_map(|lines| lines.join("\n")),
        1 => words(3).prop_map(|w| format!("# {w}")),
        2 => prop::collection::vec(words(4), 1..4)
            .prop_map(|items| items.iter().map(|i| format!("- {i}")).collect::<Vec<_>>().join("\n")),
        2 => prop::collection::vec(prop::option::of(words(3)), 1..4).prop_map(|lines| {
            let code: Vec<String> = lines.into_iter().map(Option::unwrap_or_default).collect();
            format!("```text\n{}\n```", code.join("\n"))
        }),
        1 => prop::collection::vec(prop::option::of(words(3)), 1..4).prop_map(|lines| {
            let quote: Vec<String> = lines
                .into_iter()
                .map(|line| line.map_or_else(|| ">".to_owned(), |w| format!("> {w}")))
                .collect();
            quote.join("\n")
        }),
        1 => Just("***".to_string()),
        1 => Just("| a | b |\n|---|---|\n| x | y |".to_string()),
    ]
}

fn rich_document() -> impl Strategy<Value = String> {
    prop::collection::vec(rich_block(), 2..6).prop_map(|blocks| blocks.join("\n\n") + "\n")
}

fn simple_block() -> impl Strategy<Value = String> {
    prop_oneof![
        3 => words(4),
        1 => words(3).prop_map(|w| format!("# {w}")),
    ]
}

fn simple_document() -> impl Strategy<Value = String> {
    let gap = prop::sample::select(vec!["\n\n", "\n\n", "\n\n\n", "\n\n\n\n"]);
    prop::collection::vec((simple_block(), gap), 2..6).prop_map(|blocks| {
        let mut text = String::new();
        for (block, gap) in blocks {
            text.push_str(&block);
            text.push_str(gap);
        }
        text.trim_end_matches('\n').to_owned() + "\n"
    })
}

fn go_row(view: &mut EventLoop, forward: bool, count: i64) {
    let direction = if forward { "next" } else { "prev" };
    ok(
        view,
        "view.goto",
        json!({"target": "row", "direction": direction, "count": count}),
    );
}

fn index(view: &mut EventLoop) -> usize {
    num(&report(view), "index")
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(96))]

    #[test]
    fn the_cursor_only_lands_on_rows_with_a_place_or_no_runs(
        doc in rich_document(),
        ops in prop::collection::vec((any::<bool>(), 1i64..4), 1..30),
    ) {
        let (mut view, _tmp) = selecting(&doc, "doc.md", WIDTH, HEIGHT);
        ok(&mut view, "view.column", json!({"enabled": true}));
        // Walked from the top, the cursor stops on every blank row.
        let shown = screen(&mut view);
        let mut stops = vec![index(&mut view)];
        for _ in 0..60 {
            go_row(&mut view, true, 1);
            let now = index(&mut view);
            if stops.last() == Some(&now) { break; }
            stops.push(now);
        }
        let last = *stops.last().unwrap();
        for i in 1..last {
            if shown[i + 1].is_empty() {
                prop_assert!(stops.contains(&i), "no stop on the blank row {} of {:?}", i, doc);
            }
        }
        ok(&mut view, "view.goto", json!({"target": "row", "direction": "prev", "count": 99}));
        for (forward, count) in ops {
            let before = index(&mut view);
            go_row(&mut view, forward, count);
            let now = index(&mut view);
            let shown = screen(&mut view);
            let text = shown[now + 1].clone();
            let rule = !text.is_empty() && text.chars().all(|c| c == '─');
            let frame = text.starts_with('┌') || text.starts_with('└') || text.contains('┼');
            prop_assert!(
                !rule && !frame || now == before,
                "the cursor landed on {:?} (row {}) from {}", text, now, before
            );
            let lit = highlight(&view, WIDTH, HEIGHT);
            let y = u16::try_from(now).unwrap() + 2;
            if now != before || text.is_empty() {
                prop_assert!(!lit.is_empty(), "no cell shows the cursor on {:?}", text);
                prop_assert!(lit.iter().all(|&(_, row)| row == y), "{:?} not on row {}", lit, y);
            }
        }
    }

    #[test]
    fn a_row_selection_is_the_source_from_the_first_row_s_contribution_to_the_last_and_marks_the_blanks(
        doc in simple_document(),
        from in 0usize..20,
        moves in prop::collection::vec((any::<bool>(), 1i64..3), 0..8),
    ) {
        let (mut view, _tmp) = selecting(&doc, "doc.md", WIDTH, HEIGHT);
        // What each layout line is: its source line, whether it is a
        // blank row of the screen, and the offset the cursor reports.
        ok(&mut view, "view.column", json!({"enabled": true}));
        let lines: Vec<&str> = doc.lines().collect();
        let starts: Vec<usize> = lines
            .iter()
            .scan(0, |at, line| { let start = *at; *at += line.len() + 1; Some(start) })
            .collect();
        let shown = screen(&mut view);
        let mut rows = vec![];
        let mut guard = 0;
        loop {
            let at = report(&mut view);
            rows.push((num(&at, "line"), num(&at, "offset")));
            let was = num(&at, "index");
            go_row(&mut view, true, 1);
            guard += 1;
            if index(&mut view) == was || guard > 80 { break; }
        }
        let count = rows.len();
        let blank = |i: usize| shown[i + 1].is_empty();
        // The contribution of layout line `i`: a range of the source.
        let contribution = |i: usize| {
            let (line, offset) = rows[i];
            let start = starts[line - 1];
            if blank(i) && !lines[line - 1].is_empty() {
                offset..offset
            } else {
                start..start + lines[line - 1].len() + 1
            }
        };

        ok(&mut view, "view.goto", json!({"target": "row", "direction": "prev", "count": 99}));
        let anchor = from % count;
        go_row(&mut view, true, anchor as i64);
        prop_assert_eq!(index(&mut view), anchor);
        ok(&mut view, "sel.start", json!({"mode": "line"}));
        for (forward, steps) in moves {
            go_row(&mut view, forward, steps);
            let at = index(&mut view);
            let (low, high) = (anchor.min(at), anchor.max(at));
            let last = (low..=high).map(|i| contribution(i).end).max().unwrap();
            let start = (low..=high).map(|i| contribution(i).start).min().unwrap();
            let got = selected(&mut view);
            if start == last {
                prop_assert_eq!(got, None, "rows {}..={} are all blanks", low, high);
            } else {
                prop_assert_eq!(
                    got.as_deref(),
                    Some(&doc[start..last]),
                    "rows {}..={} of {:?}", low, high, doc
                );
            }
            let marked = highlight(&view, WIDTH, HEIGHT);
            for i in (low..=high).filter(|&i| blank(i)) {
                let y = u16::try_from(i).unwrap() + 2;
                let cells = marked.iter().filter(|&&(_, row)| row == y).count();
                prop_assert_eq!(cells, 1, "blank row {} of {:?} in rows {}..={}", i, doc, low, high);
            }
        }
    }
}
