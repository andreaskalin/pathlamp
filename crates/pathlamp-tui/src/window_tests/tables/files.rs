//! The files with a table that the tests here open: random ones, and tables
//! of any number of rows that are all alike.

use proptest::prelude::*;
use proptest::sample::Index;

/// The most source of a random table: some five pieces of 16 KiB.
const MOST_BYTES: usize = 80 * 1024;

/// What a record of a random table is like. Its first cell has a token no
/// other record has, unless all its cells are empty.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    /// A word in each cell.
    Words,
    /// So many words in the last cell.
    Long(usize),
    /// So many words in a cell of a CSV file, with a line break between
    /// some of them.
    Broken(usize),
    /// Long and broken cells beside each other.
    TwoLong(usize),
    /// Every other cell is empty.
    Gaps,
    /// Every cell is empty.
    Empty,
    /// The last cells are missing.
    Short,
    /// With two blank lines after it, in a CSV file.
    Apart,
    /// Names a file, which becomes a link in markdown.
    Names,
}

fn kind() -> impl Strategy<Value = Kind> {
    prop_oneof![
        6 => Just(Kind::Words),
        2 => (4usize..30).prop_map(Kind::Long),
        2 => (4usize..30).prop_map(Kind::Broken),
        1 => (4usize..20).prop_map(Kind::TwoLong),
        1 => (150usize..260).prop_map(Kind::Broken),
        1 => (150usize..260).prop_map(Kind::Long),
        2 => Just(Kind::Gaps),
        2 => Just(Kind::Empty),
        1 => Just(Kind::Short),
        1 => Just(Kind::Apart),
        1 => Just(Kind::Names),
    ]
}

const WORDS: [&str; 9] = [
    "oak",
    "elm",
    "yew",
    "ashes",
    "rowanberry",
    "å",
    "日本",
    "e\u{301}m",
    "larch",
];

fn words(from: usize, count: usize, break_every: Option<usize>) -> String {
    let mut out = String::new();
    for at in 0..count {
        if at > 0 {
            let breaks = break_every.is_some_and(|every| at % every == 0);
            out.push(if breaks { '\n' } else { ' ' });
        }
        out.push_str(WORDS[(from + at) % WORDS.len()]);
    }
    out
}

/// A file with a table, and in markdown maybe other blocks around it.
#[derive(Clone)]
pub struct TableFile {
    pub csv: bool,
    columns: usize,
    above: String,
    header: String,
    /// Each with the line breaks after it.
    records: Vec<String>,
    below: String,
}

impl std::fmt::Debug for TableFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let text = self.text();
        let start: String = text.chars().take(1_500).collect();
        write!(
            f,
            "{} records of {} columns, {} bytes, {}: {start:?}",
            self.records.len(),
            self.columns,
            text.len(),
            self.name()
        )
    }
}

impl TableFile {
    pub fn name(&self) -> &'static str {
        if self.csv { "table.csv" } else { "table.md" }
    }

    pub fn text(&self) -> String {
        let records = self.records.concat();
        format!("{}{}{records}{}", self.above, self.header, self.below)
    }

    /// The source lines, without what is after the last line break.
    pub fn lines(&self) -> usize {
        self.text().lines().count()
    }

    pub fn records(&self) -> usize {
        self.records.len()
    }

    /// The file with the records from record `at` on, `removed` of them,
    /// taken out and `added` new ones in their place.
    pub fn edited(&self, at: usize, removed: usize, added: usize) -> TableFile {
        let mut file = self.clone();
        let at = at.min(self.records.len());
        let end = (at + removed).min(self.records.len());
        let new = (0..added).map(|i| self.record(&format!("n{i}x"), i, Kind::Words));
        file.records.splice(at..end, new);
        file
    }

    fn record(&self, token: &str, i: usize, kind: Kind) -> String {
        record(self.csv, self.columns, token, i, kind)
    }
}

/// The line, or in a CSV file maybe lines, of record `i` with its `token`.
fn record(csv: bool, columns: usize, token: &str, i: usize, kind: Kind) -> String {
    let mut cells: Vec<String> = (0..columns).map(|c| words(i + c, 1, None)).collect();
    let last = columns - 1;
    let broken = csv.then_some(3);
    match kind {
        Kind::Long(count) => cells[last] = words(i, count, None),
        Kind::Broken(count) => cells[last] = words(i, count, broken),
        Kind::TwoLong(count) => {
            cells[0] = words(i, count, None);
            cells[last] = words(i, count + 5, broken);
        }
        Kind::Gaps => cells.iter_mut().skip(1).step_by(2).for_each(String::clear),
        Kind::Short => cells.truncate(columns.div_ceil(2)),
        Kind::Names => cells[last] = "see other.md for it".to_owned(),
        Kind::Words | Kind::Empty | Kind::Apart => {}
    }
    // Some words come back every so many records, for the next match.
    let seldom = if i % 90 == 7 { " seldom" } else { "" };
    cells[0] = format!("{token}{seldom} {}", cells[0]);
    if kind == Kind::Empty {
        cells.iter_mut().for_each(String::clear);
    }
    if !csv {
        return format!("| {} |\n", cells.join(" | "));
    }
    let quoted = |cell: &String| match cell.contains('\n') {
        true => format!("\"{cell}\""),
        false => cell.clone(),
    };
    let cells: Vec<String> = cells.iter().map(quoted).collect();
    // A single empty field is a blank line and no record.
    let line = match cells.concat().is_empty() && columns == 1 {
        true => "\"\"".to_owned(),
        false => cells.join(","),
    };
    let apart = if kind == Kind::Apart { "\n\n" } else { "" };
    format!("{line}\n{apart}")
}

/// The choices a random file is made of.
type Choices = (
    (bool, usize, Vec<Kind>, usize),
    Option<(Index, usize)>,
    Option<(Index, usize)>,
    (usize, usize),
);

/// A file with a table of some pieces, whose records repeat a few kinds; in
/// some a run of up to 700 records without text, longer than a piece, and in
/// some a cell of some thousand characters.
pub fn any_file() -> impl Strategy<Value = TableFile> {
    let kinds = prop::collection::vec(kind(), 1..7);
    // Up to 12 columns: down to 42 records in a piece.
    let table = (any::<bool>(), 1usize..=12, kinds, 1_600usize..3_200);
    let empty = proptest::option::weighted(0.4, (any::<Index>(), 1usize..700));
    let wide = proptest::option::weighted(0.2, (any::<Index>(), 200usize..700));
    (table, empty, wide, (0usize..40, 0usize..40)).prop_map(made)
}

fn made(((csv, columns, kinds, cells), empty, wide, around): Choices) -> TableFile {
    let header: Vec<String> = (0..columns).map(|c| format!("head{c}")).collect();
    let header = match csv {
        true => format!("{}\n", header.join(",")),
        false => format!("| {} |\n|{}\n", header.join(" | "), "---|".repeat(columns)),
    };
    let mut records = Vec::new();
    let mut bytes = 0;
    while records.len() * columns < cells && bytes < MOST_BYTES {
        let i = records.len();
        let made = record(csv, columns, &format!("r{i}x"), i, kinds[i % kinds.len()]);
        bytes += made.len();
        records.push(made);
    }
    if let Some((at, count)) = wide {
        let at = at.index(records.len());
        records[at] = record(csv, columns, &format!("r{at}x"), at, Kind::Long(count));
    }
    if let Some((at, count)) = empty {
        let at = at.index(records.len() + 1);
        let none = record(csv, columns, "", 0, Kind::Empty);
        records.splice(at..at, std::iter::repeat_n(none, count));
    }
    let paragraphs = |name: &str, count: usize| -> String {
        let one = |i| match i % 5 {
            0 => format!("## {name} {i}\n\n"),
            _ => format!("{name}{i}x {}\n\n", words(i, 3 * i, None)),
        };
        (0..count).map(one).collect()
    };
    let (mut above, mut below) = (String::new(), String::new());
    if !csv {
        above = paragraphs("above", around.0);
        below = format!("\n{}", paragraphs("below", around.1));
    }
    TableFile {
        csv,
        columns,
        above,
        header,
        records,
        below,
    }
}
