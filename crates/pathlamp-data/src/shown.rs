//! The rows of a plan as text: what a reader copies when they want what
//! the view shows rather than what the file holds.

use std::ops::Range;

use crate::Plan;
use crate::plan::line_ranges;

/// The deepest nesting that still indents further, as the layout has it.
const MAX_INDENT_DEPTH: usize = 64;

/// The rows of `text` as the view shows them at an unlimited width, cut
/// to `range`, one per line: each row is its indent (two spaces a
/// level), its pieces, and one space after a key's colon. The white
/// space of the source is not shown, and a JSON Lines line that is not
/// one value is as written, with no marker.
///
/// A row whose first piece starts in the range has its indent; a row the
/// range starts inside has none. A piece is cut to the range, and the
/// space before a piece is there when the piece before it is too. A row
/// the range does not touch is left out, and an empty source line in the
/// range is an empty row. `range` should lie on character boundaries; a
/// piece cut elsewhere is left out.
pub fn shown(text: &str, plan: &Plan, range: Range<usize>) -> String {
    let mut out: Vec<String> = Vec::new();
    for (i, line) in line_ranges(text).enumerate() {
        if line.start >= range.end {
            break;
        }
        if line.end < range.start {
            continue;
        }
        for row in plan.rows(text, i + 1, line.clone()) {
            let Some(first) = row.pieces.first() else {
                if range.contains(&line.start) {
                    out.push(String::new());
                }
                continue;
            };
            let mut shown = String::new();
            if range.contains(&first.range.start) && !row.broken {
                shown.push_str(&" ".repeat(2 * row.depth.min(MAX_INDENT_DEPTH)));
            }
            let mut previous_in = false;
            let mut any = false;
            for piece in &row.pieces {
                let (start, end) = (
                    piece.range.start.max(range.start),
                    piece.range.end.min(range.end),
                );
                let cut = if start < end {
                    text.get(start..end)
                } else {
                    None
                };
                let Some(cut) = cut else {
                    previous_in = false;
                    continue;
                };
                if piece.space_before && previous_in {
                    shown.push(' ');
                }
                shown.push_str(cut);
                previous_in = true;
                any = true;
            }
            if any {
                out.push(shown);
            }
        }
    }
    out.join("\n")
}
