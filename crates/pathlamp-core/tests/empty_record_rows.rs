//! A record whose cells are all empty is on its own line: the row the
//! layout draws for it starts on the line it is written on, and the rows'
//! starts rise.
//!
//! Empty lines between the records of a delimited file are no records. With
//! one column an empty record is written `""`: an empty line is not one.

use pathlamp_layout::{Glyphs, Layout, LayoutOptions, layout};
use pathlamp_model::Document;
use pathlamp_text::TextStore;
use proptest::prelude::*;

/// Wide enough for every table here: one line for each row.
const WIDTH: usize = 1_000;

/// A table as a file, with the source line of each of its rows.
#[derive(Debug, Clone)]
struct Written {
    path: &'static str,
    text: String,
    lines: Vec<usize>,
}

impl Written {
    fn document(&self) -> Document {
        let text = TextStore::from_bytes(self.text.as_bytes());
        if self.path.ends_with(".md") {
            pathlamp_markdown::parse(self.path, text)
        } else {
            pathlamp_source::parse_table(self.path, text)
        }
    }
}

/// The table's lines but the divider, which is the second.
fn rows(laid: &Layout) -> Vec<pathlamp_text::Range> {
    let sources = laid.lines.iter().filter(|line| line.row.is_some());
    let mut rows: Vec<_> = sources.map(|line| line.source).collect();
    rows.remove(1);
    rows
}

fn assert_rows_on_their_lines(table: &Written) -> Result<(), TestCaseError> {
    let document = table.document();
    let options = LayoutOptions::default();
    let laid = layout(&document, WIDTH, &options, Glyphs::Unicode);
    let rows = rows(&laid);
    let lines: Vec<_> = rows.iter().map(|row| row.start.line).collect();
    prop_assert_eq!(&lines, &table.lines, "{:?}", table.text);
    for pair in rows.windows(2) {
        prop_assert!(
            pair[0].start.offset < pair[1].start.offset,
            "{:?}: {pair:?}",
            table.text
        );
    }
    // The divider is between the header and the first row.
    let all: Vec<_> = laid.lines.iter().map(|line| line.source).collect();
    for pair in all.windows(2) {
        prop_assert!(
            pair[0].start.offset <= pair[1].start.offset,
            "{:?}: {pair:?}",
            table.text
        );
    }
    Ok(())
}

/// What a record of a delimited file is written as.
#[derive(Debug, Clone, Copy)]
enum Record {
    /// Delimiters alone.
    Empty,
    /// Every field `""`.
    Quoted,
    Filled,
}

/// A delimited file of `records`, each after as many empty lines as it
/// says, then `after` more.
fn delimited(
    path: &'static str,
    columns: usize,
    records: &[(usize, Record)],
    after: usize,
    end: &str,
    last_ended: bool,
) -> Written {
    let delimiter = if path.ends_with(".tsv") { "\t" } else { "," };
    let mut text = String::new();
    let mut lines = Vec::new();
    let mut line = 1;
    for &(above, record) in records {
        text.push_str(&end.repeat(above));
        line += above;
        lines.push(line);
        // With one column, nothing at all is an empty line.
        let record = match record {
            Record::Empty if columns == 1 => Record::Quoted,
            other => other,
        };
        let field = match record {
            Record::Empty => "",
            Record::Quoted => "\"\"",
            Record::Filled => "v",
        };
        text.push_str(&vec![field; columns].join(delimiter));
        text.push_str(end);
        line += 1;
    }
    text.push_str(&end.repeat(after));
    if after == 0 && !last_ended {
        text.truncate(text.len() - end.len());
    }
    Written { path, text, lines }
}

/// A markdown table whose rows are empty or not, the header first, each
/// line begun by `before`.
fn markdown(columns: usize, empty: &[bool], before: &str, end: &str) -> Written {
    let row = |cell: &str| format!("{before}|{}{end}", format!(" {cell} |").repeat(columns));
    let mut text = String::new();
    for (i, &empty) in empty.iter().enumerate() {
        text.push_str(&row(if empty { " " } else { "v" }));
        if i == 0 {
            text.push_str(&row("---"));
        }
    }
    // The divider is on line 2.
    let lines = (0..empty.len()).map(|i| if i == 0 { 1 } else { i + 2 });
    Written {
        path: "t.md",
        text,
        lines: lines.collect(),
    }
}

/// Empty rows as the header, first, in the middle, last and two in a row.
fn fixed() -> Vec<Written> {
    use Record::{Empty, Filled, Quoted};
    let records = [
        (0, Empty),
        (0, Empty),
        (0, Filled),
        (0, Quoted),
        (0, Empty),
        (1, Filled),
        (2, Empty),
    ];
    let mut tables = Vec::new();
    for end in ["\n", "\r\n"] {
        for last_ended in [true, false] {
            tables.push(delimited("t.csv", 3, &records, 0, end, last_ended));
        }
        tables.push(delimited("t.tsv", 2, &records, 2, end, true));
        tables.push(delimited("t.csv", 1, &records, 0, end, false));
        let empty = [true, true, false, true, true, false, true];
        tables.push(markdown(2, &empty, "", end));
        tables.push(markdown(2, &empty, "> ", end));
    }
    tables
}

#[test]
fn an_empty_row_of_a_table_starts_on_its_line() {
    for table in fixed() {
        assert_rows_on_their_lines(&table).unwrap();
    }
}

fn record() -> impl Strategy<Value = (usize, Record)> {
    let kind = prop_oneof![
        3 => Just(Record::Empty),
        1 => Just(Record::Quoted),
        2 => Just(Record::Filled),
    ];
    (prop_oneof![3 => Just(0), 1 => 1..3usize], kind)
}

fn line_end() -> impl Strategy<Value = &'static str> {
    prop::sample::select(vec!["\n", "\r\n"])
}

fn table() -> impl Strategy<Value = Written> {
    let delimited = (
        prop::sample::select(vec!["t.csv", "t.tsv"]),
        1..4usize,
        prop::collection::vec(record(), 1..9),
        0..3usize,
        line_end(),
        any::<bool>(),
    )
        .prop_map(|(path, columns, records, after, end, ended)| {
            delimited(path, columns, &records, after, end, ended)
        });
    let markdown = (
        1..4usize,
        prop::collection::vec(prop::bool::weighted(0.6), 1..9),
        prop::sample::select(vec!["", "> ", "> > "]),
        line_end(),
    )
        .prop_map(|(columns, empty, before, end)| markdown(columns, &empty, before, end));
    prop_oneof![delimited, markdown]
}

proptest! {
    #[test]
    fn the_line_of_each_row_is_the_line_of_its_record(table in table()) {
        assert_rows_on_their_lines(&table)?;
    }
}
