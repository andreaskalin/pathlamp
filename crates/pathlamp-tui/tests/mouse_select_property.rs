//! Selecting with the mouse over random documents: for any drag between
//! two cells that both map to a source position, the selection is
//! exactly the source from the cluster under the lower mapped offset to
//! the end of the cluster under the higher one, and so a substring of the document's source; the
//! release leaves the selection standing and, with `tui.copy_on_select`
//! on, copies that text.
//!
//! Documents are made of paragraphs, headings, lists, tables and code
//! blocks with wide characters, accents and combining marks in them,
//! shown at several widths with the line number columns on or off.

mod mouse_common;
mod mouse_select_common;

use mouse_select_common::*;
use pathlamp_tui::Viewing;
use pathlamp_tui::mouse::source_offset;
use proptest::prelude::*;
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
    ])
}

fn words() -> impl Strategy<Value = String> {
    prop::collection::vec(word(), 1..8).prop_map(|w| w.join(" "))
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
        2 => prop::collection::vec((0usize..3, words()), 1..5).prop_map(|lines| {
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

fn floor(bounds: &[usize], at: usize) -> usize {
    *bounds.iter().rev().find(|&&b| b <= at).unwrap()
}

/// The end of the cluster that starts at or contains `at`.
fn after(bounds: &[usize], at: usize) -> usize {
    *bounds.iter().find(|&&b| b > at).unwrap()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn a_drag_between_two_mapped_cells_selects_the_source_between_their_offsets(
        doc in document(),
        width in prop::sample::select(vec![24u16, 33, 40, 60]),
        numbers in any::<bool>(),
        first in 0usize..10_000,
        second in 0usize..10_000,
    ) {
        let height = 16;
        let (mut view, _tmp) = selecting(&doc, "doc.md", width, height);
        focus_lost(&mut view);
        copy_on_select(&mut view, true);
        if numbers {
            toggle(&mut view, "view.code_line_numbers");
            toggle(&mut view, "view.line_numbers");
        }
        let mut mapped = Vec::new();
        for row in 2..height {
            for col in 1..=width {
                if let Some(offset) = source_offset(view.view_mut(), col, row) {
                    mapped.push(((col, row), offset));
                }
            }
        }
        prop_assume!(!mapped.is_empty());
        let (from, a) = mapped[first % mapped.len()];
        let (to, b) = mapped[second % mapped.len()];
        let (lo, hi) = (a.min(b), a.max(b));

        motion(&mut view, from, to);

        let (start, end) = sel_range(&mut view).expect("a selection");
        let bounds: Vec<usize> = doc
            .grapheme_indices(true)
            .map(|(i, _)| i)
            .chain([doc.len()])
            .collect();
        prop_assert_eq!((start, end), (floor(&bounds, lo), after(&bounds, hi)),
            "offsets {}..{} from {:?} to {:?} in {:?}", lo, hi, from, to, doc);
        let text = selected(&mut view).unwrap();
        prop_assert_eq!(&text, &doc[start..end]);
        prop_assert!(doc.contains(&text));

        release(&mut view, from, to);
        if from == to {
            prop_assert!(copied().is_empty());
        } else {
            prop_assert_eq!(copied(), vec![text.clone()]);
        }
        if from == to {
            prop_assert_eq!(selected(&mut view), None);
        } else {
            prop_assert_eq!(selected(&mut view), Some(text));
        }
    }
}
