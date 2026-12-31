//! Selecting in the record view, over random tables: for any table, row
//! (the header's included), width and any selection made in its record,
//! by the keys or by a drag, the selection's range lies inside the
//! source of the row shown (the header row's for its record), only value
//! cells are painted, and the copied text is what the selected value
//! cells show, per field in order, one per line, never a `|`.
//!
//! The record view draws one record line per field from the first
//! document row, `label │ value`, a wrapped value's further lines with a
//! blank label. The header cells here are short and never empty, so a
//! record line with a label starts a field.

mod mouse_common;
mod mouse_select_common;

use mouse_select_common::*;
use pathlamp_tui::EventLoop;
use proptest::prelude::*;
use serde_json::json;

const H: u16 = 12;

/// A table: its header cells and its body rows' cells, as written.
#[derive(Debug, Clone)]
struct Table {
    header: Vec<String>,
    rows: Vec<Vec<String>>,
}

/// The fixture's text, `intro`, a blank line, the table, a blank line
/// and `tail`; the table's header on source line 3, its rows from 5.
const HEADER_LINE: usize = 3;
const FIRST_ROW_LINE: usize = 5;

fn line_of(cells: &[String]) -> String {
    let mut line = String::from("|");
    for cell in cells {
        line.push(' ');
        line.push_str(cell);
        line.push_str(" |");
    }
    line
}

fn text_of(table: &Table) -> String {
    let mut text = String::from("intro\n\n");
    text.push_str(&line_of(&table.header));
    text.push('\n');
    text.push_str(&"|---".repeat(table.header.len()));
    text.push_str("|\n");
    for row in &table.rows {
        text.push_str(&line_of(row));
        text.push('\n');
    }
    text.push_str("\ntail\n");
    text
}

/// Where source line `line` (from 1) of `text` starts, and where it ends
/// before its line end.
fn line_span(text: &str, line: usize) -> (usize, usize) {
    let start: usize = text
        .split_inclusive('\n')
        .take(line - 1)
        .map(str::len)
        .sum();
    let end = start + text[start..].find('\n').unwrap();
    (start, end)
}

/// The source spans of the cells of a table line written by [`line_of`]
/// that starts at `start`.
fn cell_spans(cells: &[String], start: usize) -> Vec<(usize, usize)> {
    // `at` is the `|` before the cell, which starts after a blank.
    let mut at = start;
    cells
        .iter()
        .map(|cell| {
            let from = at + 2;
            at = from + cell.len() + 1;
            (from, from + cell.len())
        })
        .collect()
}

/// What the selection `range` of the line `line` yields per field, as
/// the contract has it: the selected part of each value, from the first
/// value with a selected character to the last, an empty value between
/// them an empty piece.
fn pieces(source: &str, spans: &[(usize, usize)], (start, end): (usize, usize)) -> Vec<String> {
    let touched: Vec<usize> = spans
        .iter()
        .enumerate()
        .filter(|(_, (from, to))| from.max(&start) < to.min(&end))
        .map(|(i, _)| i)
        .collect();
    let (Some(&first), Some(&last)) = (touched.first(), touched.last()) else {
        return Vec::new();
    };
    spans[first..=last]
        .iter()
        .map(|&(from, to)| {
            let (from, to) = (from.max(start), to.min(end));
            if from < to {
                source[from..to].to_owned()
            } else {
                String::new()
            }
        })
        .collect()
}

fn width_of(c: char) -> u16 {
    if c == '日' || c == '本' { 2 } else { 1 }
}

/// The characters of a screen row with the 1-based cell each starts at.
fn cells_of(row: &str) -> Vec<(u16, char)> {
    let mut x = 1;
    row.chars()
        .map(|c| {
            let at = x;
            x += width_of(c);
            (at, c)
        })
        .collect()
}

/// The painted characters of the record's fields as drawn, per field in
/// order, and every painted cell left of a value: a label's, the
/// separator's, the padding's, or a row with no record line.
fn painted_fields(view: &mut EventLoop, width: u16) -> (Vec<String>, Vec<Cell>) {
    let rows = screen(view);
    let lit = highlight(view, width, H);
    let mut fields: Vec<String> = Vec::new();
    let mut outside = Vec::new();
    for y in 2..H {
        let row = &rows[usize::from(y - 1)];
        let cells = cells_of(row);
        let Some(&(border, _)) = cells.iter().find(|(_, c)| *c == '│') else {
            outside.extend(lit.iter().filter(|cell| cell.1 == y));
            continue;
        };
        let label: String = cells
            .iter()
            .filter(|(x, _)| *x < border)
            .map(|(_, c)| c)
            .collect();
        if !label.trim().is_empty() || fields.is_empty() {
            fields.push(String::new());
        }
        outside.extend(lit.iter().filter(|cell| cell.1 == y && cell.0 < border + 2));
        let field = fields.last_mut().unwrap();
        for &(x, c) in &cells {
            if x >= border + 2 && lit.contains(&(x, y)) {
                field.push(c);
            }
        }
    }
    (fields, outside)
}

fn squeeze(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

#[derive(Debug, Clone)]
enum Way {
    /// `v` (the column cursor on), motions, `v` or `V`, motions.
    Keys {
        before: Vec<&'static str>,
        mode: &'static str,
        after: Vec<&'static str>,
    },
    /// A drag from a cell of the document rows to any cell.
    Drag { from: Cell, to: Cell },
}

fn header_cell() -> impl Strategy<Value = String> {
    prop::sample::select(vec!["k", "name", "é", "日", "ab", "x日"]).prop_map(str::to_owned)
}

fn word() -> impl Strategy<Value = &'static str> {
    prop::sample::select(vec!["a", "bc", "word", "é", "日", "日本", "éé", "x1"])
}

fn body_cell() -> impl Strategy<Value = String> {
    prop_oneof![
        1 => Just(String::new()),
        3 => prop::collection::vec(word(), 1..3).prop_map(|w| w.join(" ")),
        2 => prop::collection::vec(word(), 6..14).prop_map(|w| w.join(" ")),
    ]
}

fn table() -> impl Strategy<Value = Table> {
    (1usize..=5, 1usize..=4).prop_flat_map(|(columns, rows)| {
        (
            prop::collection::vec(header_cell(), columns),
            prop::collection::vec(prop::collection::vec(body_cell(), columns), rows),
        )
            .prop_map(|(header, rows)| Table { header, rows })
    })
}

fn motion_key() -> impl Strategy<Value = &'static str> {
    prop::sample::select(vec!["l", "h", "w", "b", "e", "j", "k", "$", "0"])
}

fn way(width: u16) -> impl Strategy<Value = Way> {
    prop_oneof![
        (
            prop::collection::vec(motion_key(), 0..4),
            prop::sample::select(vec!["v", "V"]),
            prop::collection::vec(motion_key(), 0..6),
        )
            .prop_map(|(before, mode, after)| Way::Keys {
                before,
                mode,
                after
            }),
        ((1..=width, 2..H), (0..=width + 1, 0..=H + 1))
            .prop_map(|(from, to)| Way::Drag { from, to }),
    ]
}

/// A table, the row whose record is shown (0 the header's, else the
/// body row from 1), a width and a way to select. A row whose values are
/// all empty is among them: its record has nothing to select.
fn case() -> impl Strategy<Value = (Table, usize, u16, Way)> {
    (table(), 20u16..=60).prop_flat_map(|(table, width)| {
        let rows = table.rows.len();
        (Just(table), 0..=rows, Just(width), way(width))
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn a_selection_in_a_record_covers_its_rows_values_only_and_copies_what_they_show(
        (table, row, width, way) in case(),
    ) {
        let text = text_of(&table);
        let line = if row == 0 { HEADER_LINE } else { FIRST_ROW_LINE + row - 1 };
        let cells = if row == 0 { &table.header } else { &table.rows[row - 1] };
        let (line_start, line_end) = line_span(&text, line);
        let spans = cell_spans(cells, line_start);

        let (mut view, _tmp) = selecting(&text, "doc.md", width, H);
        ok(&mut view, "keys.profile", json!({"name": "vi"}));
        ok(&mut view, "view.cursor", json!({"line": line}));
        ok(&mut view, "view.record", json!({"enabled": true}));
        let empty = row > 0 && table.rows[row - 1].iter().all(String::is_empty);
        match &way {
            Way::Keys { before, mode, after } => {
                let fed = ok(&mut view, "keys.feed", json!({"keys": "v"}));
                if empty {
                    // No value character: the column cursor stays off.
                    prop_assert_eq!(&fed["dispatched"][0]["error"]["code"], 1002, "{}", fed);
                    prop_assert!(sel_range(&mut view).is_none());
                    prop_assert_eq!(highlight(&view, width, H), Vec::<Cell>::new());
                    return Ok(());
                }
                for key in before.iter().chain([mode]).chain(after) {
                    ok(&mut view, "keys.feed", json!({"keys": key}));
                }
            }
            Way::Drag { from, to } => {
                motion(&mut view, *from, *to);
                release(&mut view, *from, *to);
            }
        }
        let rows = screen(&mut view);
        let (painted, outside) = painted_fields(&mut view, width);
        prop_assert!(outside.is_empty(), "painted off the values: {outside:?} {rows:#?}");

        let Some((start, end)) = sel_range(&mut view) else {
            prop_assert!(
                matches!(way, Way::Drag { .. }),
                "the keys start a selection: {rows:#?}"
            );
            prop_assert!(
                painted.iter().all(String::is_empty),
                "nothing selected, nothing painted: {painted:?} {rows:#?}"
            );
            return Ok(());
        };
        prop_assert!(
            line_start <= start && end <= line_end,
            "{start}..{end} outside the row's {line_start}..{line_end}: {rows:#?}"
        );

        let got = selected(&mut view).unwrap();
        prop_assert!(!got.contains('|'), "{got:?}");
        let wanted = pieces(&text, &spans, (start, end));
        let got_pieces: Vec<&str> = got.split('\n').map(|p| p.trim_matches(' ')).collect();
        let wanted_pieces: Vec<&str> = wanted.iter().map(|p| p.trim_matches(' ')).collect();
        prop_assert_eq!(&got_pieces, &wanted_pieces, "{:?} {:#?}", got, rows);

        for (field, piece) in painted.iter().enumerate() {
            let wanted = wanted_fields(&spans, &wanted, (start, end), field);
            prop_assert_eq!(
                squeeze(piece),
                squeeze(&wanted),
                "field {} painted {:?}: {:#?}",
                field,
                piece,
                rows
            );
        }

        // By lines a value marked in part is taken whole.
        let selected = ok(&mut view, "sel.get", json!({}));
        let taken = selected["taken"]["text"].as_str();
        if let Some(taken) = taken {
            let marked: Vec<&str> = got.split('\n').collect();
            let whole: Vec<&str> = taken.split('\n').collect();
            prop_assert_eq!(marked.len(), whole.len(), "{:?} of {:?}", got, taken);
            for (part, value) in marked.iter().zip(&whole) {
                prop_assert!(value.contains(part), "{got:?} of {taken:?}");
                let cell = cells.iter().any(|cell| cell == value);
                prop_assert!(cell, "{value:?} is no whole value: {cells:?}");
            }
        }
        let expected = taken.map_or_else(|| got.clone(), str::to_owned);
        // By lines what is taken is whole values, so `taken` is there
        // whenever a marked one is not all of its value.
        if matches!(way, Way::Keys { mode: "V", .. }) {
            for value in expected.split('\n') {
                let cell = cells.iter().any(|cell| cell == value);
                prop_assert!(cell, "{value:?} is no whole value: {cells:?}, {got:?} marked");
            }
        } else {
            prop_assert!(taken.is_none(), "by characters: {selected}");
        }
        ok(&mut view, "sel.yank", json!({"target": "selection"}));
        prop_assert_eq!(copied().last().cloned(), Some(expected));
    }
}

/// The piece of field `field` (from 0) the selection yields, or nothing
/// for a field outside it.
fn wanted_fields(
    spans: &[(usize, usize)],
    pieces: &[String],
    (start, end): (usize, usize),
    field: usize,
) -> String {
    let first = spans
        .iter()
        .position(|(from, to)| *from.max(&start) < *to.min(&end));
    match first {
        Some(first) if field >= first => pieces.get(field - first).cloned().unwrap_or_default(),
        _ => String::new(),
    }
}
