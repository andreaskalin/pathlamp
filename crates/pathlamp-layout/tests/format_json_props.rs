//! Property tests of a JSON document laid out with its plan (code 6,
//! format-json-layout):
//!
//! * **Every row maps to the part of the file it shows** (criterion 2):
//!   each cell with a source shows the character at that offset; the
//!   cells of the indent and of the space after a colon map to nothing;
//!   every byte of every piece is shown exactly once, in source order
//!   over the whole layout; `to_cell(to_source(c))` is `c` or a cell to
//!   its left on the same line.
//! * **Formatting changes no value** (criterion 3): the text of the
//!   layout's lines at a very large width parses to the value the source
//!   parses to.
//!
//! The generator (`format_common::json_text`) writes JSON with white
//! space, tabs and line endings between its tokens, or minified, and
//! strings with escapes, wide and multi-byte characters and (for the map)
//! characters the sanitiser replaces.

mod format_common;

use format_common::*;
use pathlamp_data::Kind;
use pathlamp_layout::{Cell, Glyphs, Layout, layout};
use pathlamp_text::{graphemes, sanitise};
use proptest::prelude::*;

/// The byte ranges of every piece of every row, in order, and the rows.
fn pieces(
    text: &str,
) -> (
    Vec<std::ops::Range<usize>>,
    Vec<(usize, pathlamp_data::Row)>,
) {
    let p = plan_of(text, Kind::Json);
    let rows = rows_by_block(&p, &text_doc(text));
    let ranges = rows
        .iter()
        .flat_map(|(_, row)| row.pieces.iter().map(|piece| piece.range.clone()))
        .collect();
    (ranges, rows)
}

/// What the source grapheme at `offset`, cut at `end`, is drawn as.
fn drawn(text: &str, offset: usize, end: usize) -> (usize, String) {
    let g = graphemes(&text[offset..end]).next().unwrap();
    (offset + g.len(), sanitise(g).into_owned())
}

/// Checks the map of `l`, the layout of `text` at `at_width`.
fn check_map(text: &str, l: &Layout, at_width: usize, wrap: bool) -> Result<(), TestCaseError> {
    let (ranges, rows) = pieces(text);
    let piece_of = |o: usize| ranges.iter().find(|r| r.contains(&o)).cloned();
    // Every unit, in layout order, shows the grapheme its offset starts,
    // inside a piece; together they tile the pieces in source order.
    let mut shown_bytes: Vec<usize> = Vec::new();
    for (i, line) in l.lines.iter().enumerate() {
        for unit in l.map.units(i) {
            let piece = piece_of(unit.offset);
            prop_assert!(
                piece.is_some(),
                "line {i} col {} shows offset {} outside every piece: {:?}",
                unit.col,
                unit.offset,
                line_text(line)
            );
            let piece = piece.unwrap();
            let (end, expected) = drawn(text, unit.offset, piece.end);
            let cells = shown(line, unit.col..unit.col + unit.width);
            if unit.width > 0 {
                prop_assert_eq!(&cells, &expected, "line {} col {}", i, unit.col);
            }
            shown_bytes.extend(unit.offset..end);
        }
    }
    let all_bytes: Vec<usize> = ranges.iter().flat_map(Clone::clone).collect();
    prop_assert_eq!(&shown_bytes, &all_bytes, "every piece byte once, in order");

    // Every cell with a source maps back to the first cell of its unit.
    for (i, line) in l.lines.iter().enumerate() {
        for col in 0..width(line) {
            let c = Cell { line: i, col };
            if let Some(o) = l.map.to_source(c) {
                let back = l.map.to_cell(o);
                prop_assert!(
                    back.is_some_and(|b| b.line == i && b.col <= col),
                    "{c:?} -> {o} -> {back:?}"
                );
            }
        }
    }

    // Chopped, each row is one line: its unmapped cells are exactly its
    // indent and the space before each piece that has one.
    if !wrap {
        prop_assert_eq!(l.lines.len(), rows.len(), "one line per row");
        for (i, (_, row)) in rows.iter().enumerate() {
            let mut expected: Vec<usize> = (0..indent(row)).collect();
            for (k, piece) in row.pieces.iter().enumerate() {
                if k > 0 && piece.space_before {
                    let at = l.map.to_cell(piece.range.start).unwrap();
                    prop_assert_eq!(at.line, i);
                    expected.push(at.col - 1);
                }
            }
            prop_assert_eq!(unmapped(l, i), expected, "line {} at width {}", i, at_width);
            for col in unmapped(l, i) {
                prop_assert_eq!(shown(&l.lines[i], col..col + 1), " ");
            }
        }
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn every_row_maps_to_the_part_of_the_file_it_shows(
        text in json_text(true),
        width in prop_oneof![1usize..40, Just(80usize), Just(10_000usize)],
        wrap in any::<bool>(),
        tokens in any::<bool>(),
    ) {
        let p = plan_of(&text, Kind::Json);
        let l = layout(&doc(&text, tokens), width, &formatted(&p, wrap), Glyphs::Unicode);
        check_map(&text, &l, width, wrap)?;
    }

    #[test]
    fn formatting_changes_no_value(
        text in json_text(false),
        wrap in any::<bool>(),
        tokens in any::<bool>(),
    ) {
        let p = plan_of(&text, Kind::Json);
        let l = layout(&doc(&text, tokens), 1_000_000, &formatted(&p, wrap), Glyphs::Unicode);
        let (_, rows) = pieces(&text);
        prop_assert_eq!(l.lines.len(), rows.len(), "the layout is the plan's rows");
        let shown = texts(&l).join("\n");
        let before: serde_json::Value = serde_json::from_str(&text).unwrap();
        let after: serde_json::Value = serde_json::from_str(&shown)
            .map_err(|e| TestCaseError::fail(format!("{e}: {shown:?}")))?;
        prop_assert_eq!(after, before);
    }
}
