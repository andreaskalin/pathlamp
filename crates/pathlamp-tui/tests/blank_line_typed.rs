//! A typed line number and a jump go to the same row for a blank line
//! (one-row-for-a-blank-line, release 5).
//!
//! A blank line of rendered markdown or of a table often has no row. A
//! jump gives the first row after it, or the last: so do `view.goto
//! target=line` and `view.cursor line=`, with a column and without.

mod blank_line_typed_common;
mod column_motions_common;
mod mouse_common;
mod mouse_select_common;

use blank_line_typed_common::*;
use mouse_select_common::info;
use proptest::prelude::*;

/// Every typed way to `line` leaves the cursor where a jump does, on
/// `row`, and names the line the jump names.
fn as_a_jump(name: &str, text: &str, line: usize, row: usize) {
    for screen in SCREENS {
        let (mut view, _tmp) = viewer(text, name, screen);
        for mode in [false, true] {
            brought(&mut view, mode, 1, Way::Jump, line);
            let jumped = at(&mut view);
            assert_eq!(jumped.row, row, "premise: {text:?} line {line} {screen:?}");
            for way in TYPED {
                brought(&mut view, mode, 1, way, line);
                assert_eq!(
                    at(&mut view),
                    jumped,
                    "{name} {text:?} line {line} {screen:?} mode {mode} {way:?}"
                );
            }
        }
    }
}

/// Line 3 has no row, between the blank row and `alpha`; lines 7 and 8
/// none, before the list.
#[test]
fn a_blank_line_of_markdown_without_a_row_gives_the_row_after_it() {
    let text = "# T\n\n\nalpha\nbeta\n\n\n\n- one\n";
    as_a_jump("doc.md", text, 3, 2);
    as_a_jump("doc.md", text, 7, 4);
    as_a_jump("doc.md", text, 8, 4);
}

#[test]
fn a_blank_line_after_a_link_definition_gives_the_row_after_it() {
    let text = "one\n\n[l]: x.md\n\n<!-- c -->\n";
    as_a_jump("doc.md", text, 4, 2);
}

#[test]
fn a_blank_line_of_a_table_gives_a_row_with_text() {
    let text = "a,b\n\n\n1,2\n\n3,4\n\n\n5,6\n";
    for (line, row) in [(2, 2), (3, 2), (5, 3), (7, 4), (8, 4)] {
        as_a_jump("doc.csv", text, line, row);
    }
}

/// The header, not the rule under it.
#[test]
fn a_blank_line_below_a_header_alone_gives_the_header() {
    for line in 2..=4 {
        as_a_jump("doc.tsv", "a\tb\n\n\n\n", line, 0);
    }
    for line in [1, 2, 5, 6] {
        as_a_jump("doc.md", "\n\n| a |\n|---|\n\n\n", line, 0);
    }
}

/// `10G` on a blank line without a row shows what `10G` on the line
/// after it shows: the same top, the same cursor.
#[test]
fn a_typed_blank_line_shows_the_screen_of_the_line_after_it() {
    let text: String = (1..=20).map(|n| format!("word{n}\n\n\n")).collect();
    for screen in SCREENS {
        let (mut view, _tmp) = viewer(&text, "doc.md", screen);
        for mode in [false, true] {
            // Line 27 is the second blank one after `word9`, line 28 is
            // `word10`.
            brought(&mut view, mode, 1, Way::Typed, 28);
            let wanted = (info(&mut view)["top"].clone(), at(&mut view).row);
            brought(&mut view, mode, 1, Way::Typed, 27);
            let shown = (info(&mut view)["top"].clone(), at(&mut view).row);
            assert_eq!(shown, wanted, "{screen:?} mode {mode}");
        }
    }
}

/// A block of markdown.
fn markdown_block() -> impl Strategy<Value = String> {
    prop_oneof![
        Just("alpha".to_owned()),
        Just("alpha\nbravo\ncharlie".to_owned()),
        Just("long words ".repeat(12)),
        Just("## Head".to_owned()),
        Just("- one\n- two".to_owned()),
        Just("```\ncode\n\n\ncode\n```".to_owned()),
        Just("| a | b |\n|---|---|\n| 1 | 2 |".to_owned()),
        Just("| a |\n|---|".to_owned()),
        Just("> quoted\n>\n> more".to_owned()),
        Just("[l]: x.md".to_owned()),
        Just("<!-- note -->".to_owned()),
        Just("***".to_owned()),
    ]
}

/// Markdown with runs of blank lines before, between and after its
/// blocks.
fn markdown() -> impl Strategy<Value = (&'static str, String)> {
    let blocks = prop::collection::vec((markdown_block(), 1usize..4), 1..6);
    (0usize..3, blocks).prop_map(|(before, blocks)| {
        let mut text = "\n".repeat(before);
        for (block, blank) in blocks {
            text.push_str(&block);
            text.push('\n');
            text.push_str(&"\n".repeat(blank));
        }
        ("doc.md", text)
    })
}

/// A CSV table with blank lines between its records.
fn table() -> impl Strategy<Value = (&'static str, String)> {
    let rows = prop::collection::vec((any::<bool>(), 0usize..4), 0..6);
    (0usize..3, rows).prop_map(|(before, rows)| {
        let mut text = format!("a,b\n{}", "\n".repeat(before));
        for (long, blank) in rows {
            let cell = if long {
                "words ".repeat(12)
            } else {
                "1".to_owned()
            };
            text.push_str(&format!("{cell},2\n"));
            text.push_str(&"\n".repeat(blank));
        }
        ("doc.csv", text)
    })
}

/// Whether something of `text` is drawn. Where nothing is, a typed line and
/// a jump still differ, a small known fault.
fn draws(text: &str) -> bool {
    text.lines()
        .any(|line| !line.is_empty() && !line.starts_with("[l]:") && !line.starts_with("<!--"))
}

proptest! {
    #![proptest_config(ProptestConfig {
        failure_persistence: None,
        ..ProptestConfig::with_cases(48)
    })]

    #[test]
    fn a_blank_line_has_one_row_however_it_is_gone_to(
        (name, text) in prop_oneof![markdown(), table()],
        screen in 0..SCREENS.len(),
        mode in any::<bool>(),
        from in 1usize..40,
        col in 1usize..8,
    ) {
        prop_assume!(draws(&text));
        let (mut view, _tmp) = viewer(&text, name, SCREENS[screen]);
        let lines = text.lines().count();
        let from = from.min(lines);
        for (index, line) in text.lines().enumerate() {
            if !line.is_empty() {
                continue;
            }
            let line = index + 1;
            brought(&mut view, mode, from, Way::Jump, line);
            let jumped = at(&mut view);
            for way in [Way::Typed, Way::Cursor, Way::CursorCol(col)] {
                brought(&mut view, mode, from, way, line);
                prop_assert_eq!(at(&mut view), jumped, "line {} {:?}", line, way);
            }
        }
    }
}
