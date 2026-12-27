//! How far a motion that looks for text goes at once over the rows of a table
//! without any (`DocView::over_rows_without_text`), asked of the lines of a
//! table and compared with a look at each line of the whole layout.

use super::super::temp_file;
use super::{Size, Viewer};
use crate::front_end::Viewing;
use crate::view::DocView;

const SIZE: Size = Size {
    width: 60,
    height: 12,
};

/// Whether each row of a table of four columns has text, the header first: the
/// header, records on both sides of the seams between pieces of 128 rows and
/// far from them, and a run at the end if `ends_empty`.
fn rows(header: bool, ends_empty: bool) -> Vec<bool> {
    let with_text = [1, 2, 127, 128, 400, 511, 513, 1_000];
    let of = |row| match row {
        0 => header,
        _ => with_text.contains(&row) || (row == 1_299 && !ends_empty),
    };
    (0..1_300).map(of).collect()
}

/// The table in a CSV file, or in markdown between two paragraphs. Every
/// record with text has a cell that is wrapped over some lines.
fn table(rows: &[bool], csv: bool) -> String {
    let long = "words that are wrapped in a narrow column of the table ".repeat(2);
    let mut lines: Vec<String> = Vec::new();
    for (i, &text) in rows.iter().enumerate() {
        let cells = match (text, i) {
            (false, _) => ["", "", "", ""],
            (true, 0) => ["one", "two", "three", "four"],
            (true, _) => ["", long.trim(), "x", ""],
        };
        lines.push(match csv {
            true => cells.join(","),
            false => format!("| {} |", cells.join(" | ")),
        });
    }
    if !csv {
        lines.insert(1, "|---|---|---|---|".to_owned());
        lines.insert(0, "Above.\n".to_owned());
        lines.push("\nBelow.".to_owned());
    }
    lines.join("\n") + "\n"
}

/// The line that is found for `line` of `whole`, a view of the whole document,
/// by a look at one line after the other. The blank line above a table is of
/// its first row too, for one that comes from below.
fn looked_at(whole: &DocView, rows: &[bool], line: usize, forward: bool) -> usize {
    let without_text = |at: usize| {
        let row = whole.layout.lines.get(at).and_then(|line| line.row);
        row.is_some_and(|row| !rows[row])
    };
    if !without_text(line) {
        return line;
    }
    let block = &whole.layout.lines[line].block;
    let blank_above = |at: usize| {
        let above = whole.layout.lines.get(at);
        !forward && above.is_some_and(|above| above.row.is_none() && above.block == *block)
    };
    let mut at = line;
    loop {
        let next = if forward {
            at.checked_add(1)
        } else {
            at.checked_sub(1)
        };
        match next.filter(|&next| without_text(next) || blank_above(next)) {
            Some(next) => at = next,
            None => return at,
        }
    }
}

/// Checks the answer for lines of the tables, from a window that holds
/// the line.
fn assert_as_looked_at(forward: bool) {
    for (header, ends_empty, csv) in [
        (true, true, true),
        (false, false, true),
        (true, false, false),
        (false, true, false),
    ] {
        let rows = rows(header, ends_empty);
        let name = if csv { "rows.csv" } else { "rows.md" };
        let (_dir, path) = temp_file(name, &table(&rows, csv));
        let mut whole = Viewer::new(&path, SIZE, true);
        let mut windowed = Viewer::new(&path, SIZE, false);
        let whole = whole.view.view_mut().area();
        let area = windowed.view.view_mut().area_mut();
        assert!(area.windowed && area.pieces.len() > 8);
        let wrapped = whole.layout.lines.len() > rows.len() + 8;
        assert!(wrapped, "records are wrapped");
        let row = |line: usize| whole.layout.lines.get(line).and_then(|line| line.row);
        // Beside every row with text, the seams and the ends; and some more.
        let near = |line: usize| {
            let around = line.saturating_sub(3)..=line + 3;
            line.is_multiple_of(41)
                || around.into_iter().any(|at| {
                    row(at).is_none_or(|row| {
                        rows[row] || row.is_multiple_of(128) || row + 1 == rows.len()
                    })
                })
        };
        for line in (0..whole.layout.lines.len()).filter(|&line| near(line)) {
            area.reach(line).unwrap();
            let got = area.over_rows_without_text(line, forward);
            let want = looked_at(whole, &rows, line, forward);
            assert_eq!(
                got, want,
                "from {line}, header {header}, ends empty {ends_empty}, csv {csv}"
            );
            // The line after it is one the walk reaches as in the whole.
            let next = if forward {
                got.checked_add(1)
            } else {
                got.checked_sub(1)
            };
            let held = next.and_then(|next| area.reach(next));
            let held = held.map(|local| &area.layout.lines[local]);
            assert_eq!(held, next.and_then(|next| whole.layout.lines.get(next)));
        }
    }
}

#[test]
fn a_run_below_is_gone_over_to_its_last_line() {
    assert_as_looked_at(true);
}

#[test]
fn a_run_above_is_gone_over_to_its_first_line() {
    assert_as_looked_at(false);
}
