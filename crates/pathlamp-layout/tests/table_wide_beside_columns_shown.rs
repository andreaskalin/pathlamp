//! What is seen of a table with one wide cell beside many columns (release 5,
//! wide-cell-beside-many-columns, criterion 2): every word, each where the
//! rules of a table put it, and the bars of every column on every line.
//!
//! What is expected is put together here from the text of the cells and the
//! widths of the columns, which are read off the divider. So nothing is said
//! of where the columns are capped, nor of how a line is cut into runs: empty
//! cells may be drawn one by one or many at once.
//!
//! That tables which are not capped are laid out as before, run by run, is
//! pinned by `table_layouts_pinned.rs` and `table_cells_pinned.rs`.

mod common;
mod table_measured_common;

use common::{doc, text, texts};
use pathlamp_layout::{Glyphs, Layout, LayoutOptions, LineUnit, TableStage, layout};
use pathlamp_model::{Alignment, BlockKind, Document};
use pathlamp_text::{AmbiguousWidth, width_of};
use proptest::prelude::*;
use table_measured_common::{delimited_file, sparse_delimited_file};

#[derive(Debug, Clone, Copy, PartialEq)]
enum File {
    Markdown,
    Delimited,
    /// A delimited file whose records are not filled up.
    Sparse,
}

#[derive(Debug, Clone)]
struct Table {
    file: File,
    columns: usize,
    /// The column of the wide cell, which is in the header.
    wide: usize,
    /// The words of the wide cell.
    words: usize,
    records: usize,
    glyphs: Glyphs,
    ambiguous: AmbiguousWidth,
}

impl Table {
    /// The header: names, every third one empty, and the wide cell.
    fn header(&self) -> Vec<String> {
        let words: Vec<String> = (0..self.words).map(|i| format!("word{i}")).collect();
        let mut header: Vec<String> = (0..self.columns)
            .map(|c| match c % 3 {
                2 => String::new(),
                _ => format!("n{c}"),
            })
            .collect();
        header[self.wide] = words.join(" ");
        header
    }

    /// The document, with a record of one field `rN` for each row.
    fn document(&self) -> Document {
        let mut rows = vec![self.header()];
        rows.extend((0..self.records).map(|r| vec![format!("r{r}")]));
        match self.file {
            File::Delimited => delimited_file(&rows),
            File::Sparse => sparse_delimited_file(&rows),
            File::Markdown => {
                let marks = ["---|", ":---|", "---:|", ":---:|"];
                let marks = marks.iter().cycle().take(self.columns);
                let mut md = format!("|{}|\n", rows[0].join("|"));
                md += &format!("|{}\n", marks.copied().collect::<String>());
                md.extend(rows[1..].iter().map(|row| format!("|{}|\n", row[0])));
                doc(&md)
            }
        }
    }

    fn options(&self) -> LayoutOptions {
        let mut options = LayoutOptions::default();
        options.width.ambiguous = self.ambiguous;
        options
    }
}

/// A line as it is seen, and what it shows of the source.
#[derive(Debug, Default, PartialEq)]
struct Seen {
    text: String,
    units: Vec<LineUnit>,
}

/// The words of `cell` in lines of at most `width` cells, each with the place of its first
/// byte in the cell.
fn wrapped(cell: &str, width: usize) -> Vec<(usize, String)> {
    let mut lines: Vec<(usize, String)> = Vec::new();
    let mut at = 0;
    for word in cell.split(' ') {
        match lines.last_mut() {
            Some((_, line)) if line.len() + 1 + word.len() <= width => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push((at, word.to_owned())),
        }
        at += word.len() + 1;
    }
    lines
}

/// The lines of the table `document` with columns of `widths`, by the rules in
/// the documentation of `table.rs`. All text is ASCII.
fn expected(document: &Document, divider: &str, widths: &[usize], bar: (&str, usize)) -> Vec<Seen> {
    let table = &document.blocks[0];
    let BlockKind::Table { alignments, .. } = &table.kind else {
        panic!("no table");
    };
    let mut lines = Vec::new();
    for (r, row) in table.rows.iter().enumerate() {
        let cells: Vec<(usize, Vec<(usize, String)>)> = row
            .iter()
            .zip(widths)
            .map(|(spans, &width)| match spans.first() {
                Some(span) => (span.source.start.offset, wrapped(&span.text, width)),
                None => (0, Vec::new()),
            })
            .collect();
        let height = cells.iter().map(|(_, lines)| lines.len()).max();
        for k in 0..height.unwrap_or(1) {
            let (mut seen, mut col) = (Seen::default(), 0);
            for (c, (start, lines)) in cells.iter().enumerate() {
                if c > 0 {
                    seen.text += bar.0;
                    col += bar.1;
                }
                let (at, text) = lines.get(k).map_or((0, ""), |(at, line)| (*at, line));
                let room = widths[c] - text.len();
                let left = match alignments[c] {
                    Alignment::Right => room,
                    Alignment::Center => room / 2,
                    _ => 0,
                };
                let (before, after) = (1 + left, 1 + room - left);
                seen.text += &format!("{:before$}{text}{:after$}", "", "");
                seen.units.extend((0..text.len()).map(|i| LineUnit {
                    col: col + before + i,
                    width: 1,
                    offset: start + at + i,
                }));
                col += widths[c] + 2;
            }
            lines.push(seen);
        }
        if r == 0 {
            let text = divider.to_owned();
            lines.push(Seen {
                text,
                units: Vec::new(),
            });
        }
    }
    lines
}

/// Checks the table, and gives its layout.
fn check(table: &Table) -> Result<Layout, TestCaseError> {
    let (document, options) = (table.document(), table.options());
    prop_assert_eq!(document.blocks.len(), 1);
    prop_assert_eq!(document.blocks[0].rows.len(), 1 + table.records);
    let laid = layout(&document, 80, &options, table.glyphs);
    let (bar, dash, cross) = match table.glyphs {
        Glyphs::Ascii => ("|", '-', '+'),
        _ => ("│", '─', '┼'),
    };
    let is_divider = |line: &String| line.starts_with(dash);
    let lines = texts(&laid);
    let divider = lines.iter().find(|line| is_divider(line)).unwrap();
    let widths: Vec<usize> = divider
        .split(cross)
        .map(|part| width_of(part, options.width) - 2)
        .collect();
    prop_assert_eq!(widths.len(), table.columns);
    let bar_width = width_of(bar, options.width);
    let expected = expected(&document, divider, &widths, (bar, bar_width));
    prop_assert_eq!(laid.lines.len(), expected.len());
    for (i, (line, expected)) in laid.lines.iter().zip(expected).enumerate() {
        let units = laid.map.units(i).collect();
        let text = text(line);
        prop_assert_eq!(Seen { text, units }, expected, "line {}", i);
        // What is drawn has the class it had, blanks aside.
        for run in line.runs.iter().filter(|run| !run.text.trim().is_empty()) {
            let border = |c: char| [' ', dash].contains(&c) || bar.contains(c) || c == cross;
            let of_border = run.text.chars().all(border);
            let class = if of_border { "table.border" } else { "text" };
            prop_assert_eq!(&run.class, class, "line {}: {:?}", i, &run.text);
        }
    }
    Ok(laid)
}

fn any_table() -> impl Strategy<Value = Table> {
    let file = prop::sample::select(&[File::Markdown, File::Delimited, File::Sparse][..]);
    let glyphs = prop::sample::select(&[Glyphs::Unicode, Glyphs::Ascii][..]);
    let ambiguous = prop::sample::select(&[AmbiguousWidth::Narrow, AmbiguousWidth::Wide][..]);
    (
        file,
        1usize..80,
        any::<prop::sample::Index>(),
        100usize..600,
        0usize..250,
        glyphs,
        ambiguous,
    )
        .prop_map(
            |(file, columns, wide, words, records, glyphs, ambiguous)| Table {
                file,
                columns,
                wide: wide.index(columns),
                words,
                records,
                glyphs,
                ambiguous,
            },
        )
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn guard_a_wide_cell_beside_many_columns_is_drawn_by_the_rules(table in any_table()) {
        check(&table)?;
    }
}

/// The same for a capped table of each kind of file, with the wide cell first,
/// between others and last.
#[test]
fn guard_a_capped_table_of_many_columns_is_drawn_by_the_rules() {
    for (file, wide) in [
        (File::Markdown, 0),
        (File::Markdown, 31),
        (File::Markdown, 59),
        (File::Delimited, 0),
        (File::Delimited, 31),
        (File::Delimited, 59),
        // The records end before any other column.
        (File::Sparse, 0),
    ] {
        let table = Table {
            file,
            columns: 60,
            wide,
            words: 600,
            records: 250,
            glyphs: Glyphs::Unicode,
            ambiguous: AmbiguousWidth::Narrow,
        };
        let laid = check(&table).unwrap_or_else(|e| panic!("{file:?}, {wide}: {e}"));
        let header = laid.tables[0].frozen.unwrap().header_lines;
        assert!(header > 3, "{file:?}, {wide}: {header} lines, not capped");
    }
}

/// A table with little padding for its size is not capped, however many empty
/// cells a wrapped header would have beside the wide one.
#[test]
fn guard_an_ordinary_wide_cell_beside_many_columns_is_on_one_line() {
    for file in [File::Markdown, File::Delimited] {
        let table = Table {
            file,
            columns: 60,
            wide: 3,
            words: 40,
            records: 20,
            glyphs: Glyphs::Unicode,
            ambiguous: AmbiguousWidth::Narrow,
        };
        let laid = check(&table).unwrap_or_else(|e| panic!("{file:?}: {e}"));
        assert_eq!(laid.tables[0].stage, TableStage::Scroll);
        assert_eq!(laid.lines.len(), 22, "{file:?}");
    }
}
