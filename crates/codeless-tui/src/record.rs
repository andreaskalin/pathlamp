//! `view.record`: one table row as field and value lines.
//!
//! Like `psql`'s `\x`: while the record view is on and the cursor is
//! in a table, the document area shows the row under the cursor, one
//! field per line with its column's header as the label
//! (`codeless_layout::layout_record`), in place of the document. The
//! cursor keeps moving in the table's own layout, so moving it to
//! another row shows that row's record; out of the table the document
//! shows again, and the record view with it on the next table. Turning
//! it off returns to the table as it was, whichever stage it was laid
//! out in.

use codeless_core::command::{CommandSpec, Error, Layer, RegisterError, Registry, Stability};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::view::ViewState;

#[derive(Deserialize, JsonSchema)]
struct RecordParams {
    /// Whether the record view is on. Omitted: flips it.
    enabled: Option<bool>,
}

#[derive(Serialize, JsonSchema)]
struct RecordResult {
    /// Whether the record view is on.
    enabled: bool,
    /// The table row the cursor is in, the header row being 0; null when
    /// the cursor is not in a table.
    row: Option<usize>,
}

/// Where a step of `count` table rows from the layout line `cursor`
/// lands: the layout line and the table row it shows (`None` for a
/// line outside a table).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Stepped {
    pub(crate) line: usize,
    pub(crate) row: Option<usize>,
}

/// The step of the record view: `lines` is what the layout says of
/// each line, its block id and the table row it shows (`None` for a
/// line that is no table row). From the cursor's line the step goes to
/// the first line of the row `count` rows on (negative: before), skipping
/// the other lines of the row shown. Past the table's last row it goes
/// to the line after the table, before its header to the line before it;
/// where there is none it stays at the first line of the nearest row.
/// `None` when the cursor is not on a table row.
pub(crate) fn row_step(
    lines: &[(&str, Option<usize>)],
    cursor: usize,
    count: i64,
) -> Option<Stepped> {
    let (block, row) = *lines.get(cursor)?;
    let row = row?;
    let first = lines[..cursor]
        .iter()
        .rposition(|line| line.0 != block)
        .map_or(0, |at| at + 1);
    let end = lines[cursor..]
        .iter()
        .position(|line| line.0 != block)
        .map_or(lines.len(), |at| cursor + at);
    // The first line of each row of the table, in order.
    let mut starts: Vec<(usize, usize)> = Vec::new();
    for (at, line) in lines.iter().enumerate().take(end).skip(first) {
        if let Some(shown) = line.1
            && starts.last().is_none_or(|last| last.1 != shown)
        {
            starts.push((at, shown));
        }
    }
    let here = starts.iter().position(|start| start.1 == row)?;
    let wanted = i128::try_from(here).ok()? + i128::from(count);
    let at = |line: usize| Stepped {
        line,
        row: lines[line].1,
    };
    Some(match usize::try_from(wanted) {
        Ok(wanted) if wanted < starts.len() => at(starts[wanted].0),
        Ok(_) if end < lines.len() => at(end),
        Ok(_) => at(starts[starts.len() - 1].0),
        Err(_) if first > 0 => at(first - 1),
        Err(_) => at(starts[0].0),
    })
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    const T: &str = "table";

    /// A page: a paragraph line, a table of the given row heights (the
    /// header's divider is one more line of row 0), a paragraph line.
    fn page(heights: &[usize], divider: bool) -> Vec<(&'static str, Option<usize>)> {
        let mut lines = vec![("p", None)];
        for (row, height) in heights.iter().enumerate() {
            for _ in 0..*height {
                lines.push((T, Some(row)));
            }
            if row == 0 && divider {
                lines.push((T, Some(0)));
            }
        }
        lines.push(("q", None));
        lines
    }

    fn at(line: usize, row: usize) -> Option<Stepped> {
        Some(Stepped {
            line,
            row: Some(row),
        })
    }

    #[test]
    fn from_the_header_one_step_skips_the_divider() {
        let lines = page(&[1, 1, 1], true);
        // p, header, divider, row 1, row 2, q
        assert_eq!(row_step(&lines, 1, 1), at(3, 1));
        assert_eq!(row_step(&lines, 2, 1), at(3, 1));
        assert_eq!(row_step(&lines, 3, 1), at(4, 2));
    }

    #[test]
    fn a_tall_row_takes_one_step_down_and_one_up() {
        let lines = page(&[3, 3, 3], true);
        // p, header 1-3, divider 4, row 1 5-7, row 2 8-10, q 11
        assert_eq!(row_step(&lines, 1, 1), at(5, 1));
        assert_eq!(row_step(&lines, 6, 1), at(8, 2));
        assert_eq!(row_step(&lines, 7, 1), at(8, 2));
        assert_eq!(row_step(&lines, 9, -1), at(5, 1));
        assert_eq!(row_step(&lines, 5, -1), at(1, 0));
    }

    #[test]
    fn a_count_steps_that_many_rows() {
        let lines = page(&[1, 1, 1, 1, 1], true);
        assert_eq!(row_step(&lines, 1, 3), at(5, 3));
        assert_eq!(row_step(&lines, 6, -3), at(3, 1));
        assert_eq!(row_step(&lines, 6, -4), at(1, 0));
    }

    #[test]
    fn past_the_last_row_goes_to_the_line_after_the_table() {
        let lines = page(&[1, 2, 2], true);
        let after = lines.len() - 1;
        let last = Stepped {
            line: after,
            row: None,
        };
        assert_eq!(row_step(&lines, 5, 1), Some(last));
        assert_eq!(row_step(&lines, 4, 5), Some(last));
    }

    #[test]
    fn before_the_header_goes_to_the_line_before_the_table() {
        let lines = page(&[1, 1], true);
        let before = Some(Stepped { line: 0, row: None });
        assert_eq!(row_step(&lines, 1, -1), before);
        assert_eq!(row_step(&lines, 2, -1), before);
        assert_eq!(row_step(&lines, 3, -4), before);
    }

    #[test]
    fn a_delimited_file_has_no_divider_and_stays_on_its_last_row() {
        // The table is the whole document: nothing after it.
        let lines = vec![(T, Some(0)), (T, Some(1)), (T, Some(1)), (T, Some(2))];
        assert_eq!(row_step(&lines, 0, 1), at(1, 1));
        assert_eq!(row_step(&lines, 1, 1), at(3, 2));
        assert_eq!(row_step(&lines, 3, 1), at(3, 2));
        assert_eq!(row_step(&lines, 0, -1), at(0, 0));
    }

    #[test]
    fn outside_a_table_there_is_no_step() {
        let lines = page(&[1, 1], true);
        assert_eq!(row_step(&lines, 0, 1), None);
        assert_eq!(row_step(&lines, lines.len() - 1, -1), None);
        assert_eq!(row_step(&lines, 99, 1), None);
    }

    #[test]
    fn a_neighbouring_table_is_not_this_table() {
        let lines = vec![
            ("a", Some(0)),
            ("a", Some(1)),
            ("b", Some(0)),
            ("b", Some(1)),
        ];
        assert_eq!(
            row_step(&lines, 1, 1),
            Some(Stepped {
                line: 2,
                row: Some(0)
            })
        );
    }

    proptest! {
        #[test]
        fn n_steps_down_then_n_up_return_and_every_step_changes_the_row(
            heights in prop::collection::vec(1usize..5, 2..9),
            divider in any::<bool>(),
            start in any::<prop::sample::Index>(),
            offset in any::<prop::sample::Index>(),
        ) {
            let lines = page(&heights, divider);
            let start_row = start.index(heights.len());
            let first = lines.iter().position(|l| l.1 == Some(start_row)).unwrap();
            let span = lines.iter().filter(|l| l.1 == Some(start_row)).count();
            let mut cursor = first + offset.index(span);
            let room = heights.len() - 1 - start_row;
            for _ in 0..room {
                let before = lines[cursor].1;
                let step = row_step(&lines, cursor, 1).unwrap();
                prop_assert_ne!(step.row, before);
                cursor = step.line;
            }
            for _ in 0..room {
                let before = lines[cursor].1;
                let step = row_step(&lines, cursor, -1).unwrap();
                prop_assert_ne!(step.row, before);
                cursor = step.line;
            }
            prop_assert_eq!(lines[cursor].1, Some(start_row));
        }
    }
}

#[derive(Deserialize, JsonSchema)]
struct StepParams {
    /// How many rows, negative for up. Default 1.
    count: Option<i64>,
}

#[derive(Serialize, JsonSchema)]
struct StepResult {
    /// The table row the cursor is on now, the header row being 0;
    /// absent when it is not on a table row.
    #[serde(skip_serializing_if = "Option::is_none")]
    row: Option<usize>,
    /// The cursor's source line, from 1: the `line` of `view.info`.
    line: usize,
}

/// Registers `view.record` and `view.record_step`.
pub(crate) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register_with_state(
        CommandSpec::new(
            "view.record",
            Layer::View,
            Stability::Unstable,
            "Turns the record view on or off with `enabled`, or flips it \
             without: the table row under the cursor is shown as one field \
             per line, the column header as its label, instead of the \
             document. Moving the cursor to another row shows that row. \
             Off returns to the table as it was. Returns `enabled` and the \
             table `row` (the header is 0). Error 1002 (view.no_table) when \
             turned on with the cursor outside a table, error 1006 \
             (view.no_client) when no client is attached.",
        ),
        |view: &mut ViewState, p: RecordParams| {
            view.client_size()?;
            let shown = view.active_mut();
            let row = shown.set_record(p.enabled)?;
            Ok::<_, Error>(RecordResult {
                enabled: shown.record,
                row,
            })
        },
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "view.record_step",
            Layer::View,
            Stability::Unstable,
            "Moves the cursor `count` rows on (default 1, negative for up) \
             while the record view is on and the cursor is on a table row: \
             to the first layout line of that row, so that the record view \
             shows it, whatever number of layout lines the row and the \
             header's divider take. Past the last row it moves to the first \
             line after the table, before the header to the line before it, \
             and the document is shown. Without the record view, or outside \
             a table, it scrolls `count` layout lines as `view.scroll \
             unit=line` does. Returns the table `row` the cursor is on (the \
             header is 0; absent outside a table) and its source `line`. \
             Error 1006 (view.no_client) when no client is attached.",
        ),
        |view: &mut ViewState, p: StepParams| {
            let rows = view.active_rows()?;
            let margin = view.effective_margin(rows);
            let count = p.count.unwrap_or(1);
            let shown = view.active_mut();
            let stepped = shown
                .record
                .then(|| shown.step_record_row(count, rows, margin))
                .flatten();
            if stepped.is_none() {
                crate::motion::scroll_lines(view, count)?;
            }
            let shown = view.active();
            Ok::<_, Error>(StepResult {
                row: stepped.and_then(|stepped| stepped.row),
                line: shown.cursor_source_line().unwrap_or(1),
            })
        },
    )
}
