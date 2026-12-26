//! Random tables for the tests that compare the measure of a table with
//! its layout, and the layout with what it was: markdown tables, alone and
//! in lists and quotes, and delimited files.
//!
//! One generator serves the properties, which draw its choices with
//! `proptest`, and the pins, which draw them from a seed. A choice of 0 is
//! always the simplest one, so that a failing table shrinks.

#![allow(dead_code)]

use pathlamp_layout::{BlockMode, Glyphs, Layout, LayoutOptions, TALL_ROW, TableStage, layout};
use pathlamp_markdown::parse;
use pathlamp_model::{
    Alignment, Block, BlockKind, Document, DocumentKind, INITIAL_REVISION, Span, SpanKind,
};
use pathlamp_text::{AmbiguousWidth, Range, TextStore};
use proptest::prelude::*;
use std::collections::BTreeSet;

/// Where the choices of a table come from.
pub struct Dice(Box<dyn FnMut() -> u16>);

impl Dice {
    /// The choices given, and 0 after them.
    fn from_choices(choices: Vec<u16>) -> Self {
        let mut choices = choices.into_iter();
        Dice(Box::new(move || choices.next().unwrap_or(0)))
    }

    /// Choices without end from `seed` (splitmix64).
    fn from_seed(seed: u64) -> Self {
        let mut state = seed;
        Dice(Box::new(move || {
            state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = state;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            ((z ^ (z >> 31)) >> 48) as u16
        }))
    }

    /// A number from `range`, the first of it for a choice of 0.
    fn from(&mut self, range: std::ops::RangeInclusive<usize>) -> usize {
        range.start() + usize::from((self.0)()) % (range.end() - range.start() + 1)
    }

    /// Yes once in `n` times, no for a choice of 0.
    fn once_in(&mut self, n: usize) -> bool {
        self.from(1..=n) == n
    }

    fn pick<'a, T>(&mut self, from: &'a [T]) -> &'a T {
        &from[self.from(0..=from.len() - 1)]
    }
}

/// A document with a table, and how it is laid out.
#[derive(Clone)]
pub struct Case {
    pub document: Document,
    pub width: usize,
    pub options: LayoutOptions,
    pub glyphs: Glyphs,
    /// The kinds of text and shapes that the table has.
    pub kinds: BTreeSet<&'static str>,
}

impl std::fmt::Debug for Case {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "{:?} at {}, {:?}", self.kinds, self.width, self.glyphs)?;
        let options = &self.options;
        writeln!(
            f,
            "tabs of {}, {:?}, modes {:?}, join_lines {}, wrap_lines {}",
            options.tab_width,
            options.width.ambiguous,
            options.block_modes,
            options.join_lines,
            options.wrap_lines
        )?;
        writeln!(f, "{:?}", self.document.text.text())?;
        // Breaks and missing cells are not all in the text.
        for table in tables(&self.document.blocks) {
            for row in &table.rows {
                let cells: Vec<_> = row.iter().map(|spans| shape(spans)).collect();
                writeln!(f, "{cells:?}")?;
            }
        }
        Ok(())
    }
}

/// The text of `spans`, with the kinds of those that are not plain text.
fn shape(spans: &[Span]) -> String {
    let one = |span: &Span| match span.kind {
        SpanKind::Text => format!("{:?}", span.text),
        SpanKind::Break if span.is_soft_break() => "SoftBreak".to_string(),
        kind => format!("{kind:?}({:?} {})", span.text, shape(&span.children)),
    };
    spans.iter().map(one).collect::<Vec<_>>().join(" ")
}

/// The tables among `blocks`, at any depth.
pub fn tables(blocks: &[Block]) -> Vec<&Block> {
    let mut found = Vec::new();
    for block in blocks {
        if matches!(block.kind, BlockKind::Table { .. }) {
            found.push(block);
        }
        found.extend(tables(&block.children));
    }
    found
}

fn tables_mut<'a>(blocks: &'a mut [Block], change: &mut dyn FnMut(&mut Block)) {
    for block in blocks {
        if matches!(block.kind, BlockKind::Table { .. }) {
            change(block);
        }
        tables_mut(&mut block.children, change);
    }
}

/// Text of printable ASCII.
const ASCII: &[&str] = &[
    "a",
    "word",
    " ",
    "bc",
    "x y",
    "some words",
    "12.50",
    "ten-letter",
    "  ",
    " and ",
    "of it ",
    "abcdefghijklmnopqrstuvwxyz0123456789",
];

/// The other kinds of text, each under its name.
const OTHER: &[(&str, &[&str])] = &[
    ("letters", &["å", "ä ö", "smörgåsbord", "é"]),
    ("wide", &["日本", "界", "ｆｕｌｌ", "😀", "\u{3000}"]),
    (
        "combining",
        &[
            "e\u{301}",
            "\u{301}",
            "\u{9cb}",
            "\u{1933}\u{11D93}",
            "\u{600}",
            "\u{200d}",
            "👨\u{200d}👩\u{200d}👧",
            "🇸🇪",
            "🇸",
            "\u{fe0f}",
        ],
    ),
    ("ambiguous", &["±", "α", "—", "…", "│", "“x”"]),
    ("tab", &["\t", "a\tb", "\t\t"]),
    (
        "replaced",
        &["\x1b[31m", "\x07", "\x7f", "\u{202e}", "\u{85}", "\u{200b}"],
    ),
    ("space", &["\u{a0}", "\u{2003}", "\u{202f}", "\u{2007}"]),
];

/// Text that is written otherwise in markdown.
const WRITTEN: &[(&str, &[&str])] = &[
    ("escape", &["\\|", "\\*", "&amp;", "&copy;", "&fjlig;"]),
    ("tab", &["&Tab;"]),
    ("line ending", &["&#10;", "&NewLine;"]),
    ("html", &["<b>", "<br>"]),
];

struct Maker {
    dice: Dice,
    kinds: BTreeSet<&'static str>,
}

impl Maker {
    /// A piece of text without markup; `plain` of printable ASCII only.
    fn atom(&mut self, markdown: bool, plain: bool) -> &'static str {
        if plain || !self.dice.once_in(3) {
            return self.dice.pick(ASCII);
        }
        let written = markdown && self.dice.once_in(4);
        let (kind, atoms) = *self.dice.pick(if written { WRITTEN } else { OTHER });
        self.kinds.insert(kind);
        self.dice.pick(atoms)
    }

    fn atoms(&mut self, markdown: bool, plain: bool, most: usize) -> String {
        let count = self.dice.from(1..=most);
        (0..count).map(|_| self.atom(markdown, plain)).collect()
    }

    /// A piece of a markdown cell, `depth` spans deep at most.
    fn inline(&mut self, plain: bool, depth: usize) -> String {
        if depth == 0 || !self.dice.once_in(3) {
            return self.atoms(true, plain, 3);
        }
        let (kind, open, close) = *self.dice.pick(&[
            ("emphasis", "*", "*"),
            ("emphasis", "**", "**"),
            ("emphasis", "~~", "~~"),
            ("code", "`", "`"),
            ("link", "[", "](u)"),
            ("image", "![", "](u)"),
        ]);
        let inside = if kind == "code" {
            self.atoms(true, plain, 3)
        } else {
            let first = self.atoms(true, plain, 2);
            first + &self.inline(plain, depth - 1)
        };
        self.kinds.insert(kind);
        if depth < 3 {
            self.kinds.insert("nested");
        }
        format!("{open}{inside}{close}")
    }

    /// A cell of up to `most` pieces, empty for none.
    fn cell(&mut self, markdown: bool, plain: bool, most: usize) -> String {
        let pieces = self.dice.from(0..=most);
        let cell: String = (0..pieces)
            .map(|_| {
                let piece = if markdown {
                    self.inline(plain, 3)
                } else {
                    self.atoms(false, plain, 3)
                };
                let space = if self.dice.once_in(2) { "" } else { " " };
                piece + space
            })
            .collect();
        if cell.trim().is_empty() {
            self.kinds.insert("empty cell");
        }
        cell
    }

    /// The cells of a table, the header's first, each row as long as it is
    /// written.
    fn rows(&mut self, markdown: bool) -> Vec<Vec<String>> {
        let plain = self.dice.once_in(4);
        if plain {
            self.kinds.insert("plain");
        }
        // Small, with many words, with many columns, with a very wide cell.
        let shape = *self.dice.pick(&[0, 0, 0, 1, 1, 1, 2, 3]);
        let (columns, rows, most) = match shape {
            0 => (self.dice.from(1..=5), self.dice.from(0..=5), 3),
            1 => (self.dice.from(1..=4), self.dice.from(1..=3), 14),
            2 => (self.dice.from(6..=16), self.dice.from(1..=3), 1),
            _ => (self.dice.from(1..=4), self.dice.from(1..=3), 1),
        };
        let mut out = vec![
            (0..columns)
                .map(|_| self.cell(markdown, plain, most))
                .collect(),
        ];
        for _ in 0..rows {
            let mut cells = columns;
            if self.dice.once_in(4) {
                cells = self.dice.from(1..=columns);
                if cells < columns {
                    self.kinds.insert("short row");
                }
            }
            let row: Vec<String> = (0..cells)
                .map(|_| self.cell(markdown, plain, most))
                .collect();
            if row.iter().all(|cell| cell.trim().is_empty()) {
                self.kinds.insert("empty row");
            }
            out.push(row);
        }
        if shape == 3 {
            self.widen(markdown, plain, &mut out);
        }
        out
    }

    /// Puts some very wide cells into a table, and many short rows under
    /// it.
    fn widen(&mut self, markdown: bool, plain: bool, rows: &mut Vec<Vec<String>>) {
        for _ in 0..self.dice.from(1..=2) {
            let phrase = format!("{} ", self.atoms(markdown, plain, 4).trim());
            let times = self.dice.from(400..=1500) / phrase.chars().count();
            let row = self.dice.from(0..=rows.len() - 1);
            let cell = self.dice.from(0..=rows[row].len() - 1);
            rows[row][cell] = phrase.repeat(times);
        }
        let columns = rows[0].len();
        let short = vec!["x".to_string(); columns];
        let count = self.dice.from(40..=160);
        rows.extend(std::iter::repeat_n(short, count));
    }

    /// A markdown document with a table.
    fn markdown(&mut self) -> Document {
        let rows = self.rows(true);
        let line = |cells: &[String]| format!("| {} |", cells.join(" | "));
        let marks: Vec<&str> = rows[0]
            .iter()
            .map(|_| *self.dice.pick(&["---", ":---", "---:", ":---:"]))
            .collect();
        for mark in &marks {
            self.kinds.insert(match *mark {
                ":---" => "left",
                "---:" => "right",
                ":---:" => "centre",
                _ => "no alignment",
            });
        }
        let mut table = vec![line(&rows[0]), format!("|{}|", marks.join("|"))];
        table.extend(rows[1..].iter().map(|row| line(row)));
        let mut md = table.join("\n");
        if self.dice.once_in(6) {
            md = format!("# head\n\n{md}");
            self.kinds.insert("under a heading");
        }
        for _ in 0..self.dice.from(0..=2) {
            let (kind, first, rest) = *self.dice.pick(&[
                ("none", "", ""),
                ("quote", "> ", "> "),
                ("list", "- ", "  "),
                ("list", "12. ", "    "),
                ("list", "- [x] task\n\n  ", "  "),
                ("quote", "> [!NOTE]\n> ", "> "),
            ]);
            md = first.to_string() + &md.replace('\n', &format!("\n{rest}"));
            self.kinds.insert(kind);
        }
        if self.dice.once_in(6) {
            md = format!("some words above\n\n{md}\n\n| k | v |\n|---|---|\n| a | b |\n");
            self.kinds.insert("among others");
        }
        let mut document = parse("t.md", TextStore::from_bytes(md.as_bytes()));
        if self.dice.once_in(4) {
            tables_mut(&mut document.blocks, &mut |table| self.breaks(table));
        }
        document
    }

    /// Puts breaks into some cells of `table`: hard ones, soft ones and
    /// line endings in the text. The markdown parser makes none in a cell,
    /// the model has them.
    fn breaks(&mut self, table: &mut Block) {
        for spans in table.rows.iter_mut().flatten() {
            if spans.is_empty() || !self.dice.once_in(2) {
                continue;
            }
            for _ in 0..self.dice.from(1..=3) {
                self.put_break(spans);
            }
        }
    }

    fn put_break(&mut self, spans: &mut Vec<Span>) {
        let index = self.dice.from(0..=spans.len() - 1);
        let span = &mut spans[index];
        if !span.children.is_empty() && self.dice.once_in(2) {
            return self.put_break(&mut span.children);
        }
        let end = span.source.end;
        let at = Range { start: end, end };
        let (kind, made) = match self.dice.from(0..=3) {
            0 | 1 => ("hard break", Span::line_break(at, true)),
            2 => ("soft break", Span::line_break(at, false)),
            _ => ("line ending", Span::new(SpanKind::Text, at, "\r\n")),
        };
        self.kinds.insert(kind);
        spans.insert(index + 1, made);
    }

    /// A delimited file, its table as the parser of such files makes it: a
    /// cell is one span over its field as written, whose text is the
    /// field's value with line breaks as spaces, and an empty one has none.
    fn delimited(&mut self) -> Document {
        self.kinds.insert("delimited");
        let mut rows = self.rows(false);
        for value in rows.iter_mut().flatten() {
            if self.dice.once_in(6) {
                let (kind, extra) = *self.dice.pick(&[
                    ("quoted line break", "\n"),
                    ("quoted line break", "\r\n"),
                    ("quoted line break", "one\n\ntwo\rthree"),
                    ("doubled quote", "\""),
                    ("quoted delimiter", ","),
                ]);
                value.push_str(extra);
                value.push_str(self.atom(false, true));
                self.kinds.insert(kind);
            }
        }
        let mut text = String::new();
        // Each field's place and value.
        let mut fields = Vec::new();
        for row in &rows {
            let mut places = Vec::new();
            for (c, value) in row.iter().enumerate() {
                if c > 0 {
                    text.push(',');
                }
                let start = text.len();
                if value.contains(['"', ',', '\n', '\r']) || self.dice.once_in(4) {
                    text.push_str(&format!("\"{}\"", value.replace('"', "\"\"")));
                } else {
                    text.push_str(value);
                }
                let shown = value.replace("\r\n", " ").replace(['\n', '\r'], " ");
                places.push((start..text.len(), shown));
            }
            text.push('\n');
            fields.push(places);
        }
        let store = TextStore::from_bytes(text.as_bytes());
        assert_eq!(store.text(), text);
        let pos = |offset| store.offset_to_pos(offset).unwrap();
        let range = |place: &std::ops::Range<usize>| Range {
            start: pos(place.start),
            end: pos(place.end),
        };
        let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
        // Short records are filled up, or in a file that misses very many
        // fields left as they are.
        let filled = !self.dice.once_in(2);
        let cells = fields
            .iter()
            .enumerate()
            .map(|(i, places)| {
                let mut row: Vec<Vec<Span>> = places
                    .iter()
                    .map(|(place, shown)| match shown.as_str() {
                        "" => Vec::new(),
                        shown => vec![Span::new(SpanKind::Text, range(place), shown)],
                    })
                    .collect();
                if filled || i == 0 {
                    row.resize(columns, Vec::new());
                } else if row.len() < columns {
                    self.kinds.insert("row not filled up");
                }
                row
            })
            .collect();
        let end = text.trim_end_matches('\n').len();
        let kind = BlockKind::Table {
            alignments: vec![Alignment::None; columns],
            widths: vec![0; columns],
        };
        let mut block = Block::new(kind, range(&(0..end)));
        block.rows = cells;
        let kind = DocumentKind::Table;
        Document::new("t.csv", kind, "t.csv", INITIAL_REVISION, store, vec![block])
    }

    fn case(mut self) -> Case {
        let width = match self.dice.from(0..=4) {
            0 | 1 => self.dice.from(60..=200),
            2 => self.dice.from(1..=12),
            _ => self.dice.from(12..=70),
        };
        let mut options = LayoutOptions {
            tab_width: self.dice.from(0..=8),
            join_lines: !self.dice.once_in(2),
            wrap_lines: !self.dice.once_in(2),
            ..LayoutOptions::default()
        };
        if self.dice.once_in(3) {
            options.width.ambiguous = AmbiguousWidth::Wide;
            self.kinds.insert("ambiguous wide");
        }
        let glyphs = *self
            .dice
            .pick(&[Glyphs::Unicode, Glyphs::Basic, Glyphs::Ascii]);
        let wrap = Some(BlockMode::Wrap);
        let mode = *self
            .dice
            .pick(&[None, None, None, wrap, wrap, Some(BlockMode::Scroll)]);
        let document = if self.dice.once_in(3) {
            self.delimited()
        } else {
            self.markdown()
        };
        if let Some(mode) = mode {
            for table in tables(&document.blocks) {
                options.block_modes.insert(table.id.clone(), mode);
            }
        }
        Case {
            document,
            width,
            options,
            glyphs,
            kinds: self.kinds,
        }
    }
}

fn case(dice: Dice) -> Case {
    let kinds = BTreeSet::new();
    Maker { dice, kinds }.case()
}

/// The table of `seed`, the same one always.
pub fn seeded(seed: u64) -> Case {
    case(Dice::from_seed(seed))
}

/// Any table.
pub fn any_case() -> impl Strategy<Value = Case> {
    prop::collection::vec(any::<u16>(), 0..1200)
        .prop_map(|choices| case(Dice::from_choices(choices)))
}

impl Case {
    pub fn layout(&self) -> Layout {
        layout(&self.document, self.width, &self.options, self.glyphs)
    }
}

/// How each table of `case`, laid out as `laid`, came out: its stage, and
/// what makes it one that is hard to measure.
pub fn outcomes(case: &Case, laid: &Layout) -> BTreeSet<&'static str> {
    let mut out = BTreeSet::new();
    for table in &laid.tables {
        let tallest = tallest_row(laid, &table.block);
        out.insert(match table.stage {
            TableStage::Natural => "natural",
            TableStage::ShrinkWrap => "shrunk",
            _ => "scrolled",
        });
        match table.stage {
            TableStage::ShrinkWrap if tallest > TALL_ROW => {
                out.insert("shrunk and tall");
            }
            TableStage::Scroll if tallest > 1 => {
                out.insert("capped");
            }
            _ => {}
        }
        // One that scrolls but not when it is told to wrap has a row that
        // would be too tall.
        if table.stage == TableStage::Scroll && !case.options.block_modes.contains_key(&table.block)
        {
            let mut wrapping = case.clone();
            let id = table.block.clone();
            wrapping.options.block_modes.insert(id, BlockMode::Wrap);
            let wrapped = wrapping.layout();
            let mut tables = wrapped.tables.iter().filter(|t| t.block == table.block);
            if tables.any(|t| t.stage == TableStage::ShrinkWrap) {
                out.insert("scrolled for a tall row");
            }
        }
    }
    out
}

/// The lines of the tallest row of the table `id`, the divider not counted.
pub fn tallest_row(laid: &Layout, id: &str) -> usize {
    let mut heights = std::collections::BTreeMap::new();
    for line in laid.lines.iter().filter(|line| line.block == id) {
        if let Some(row) = line.row {
            *heights.entry(row).or_insert(0) += 1;
        }
    }
    // The divider is a line of the header.
    if let Some(header) = heights.get_mut(&0) {
        *header -= 1;
    }
    heights.into_values().max().unwrap_or(0)
}
