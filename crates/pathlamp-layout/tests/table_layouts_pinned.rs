//! Tables of every stage and kind are laid out as they were before a table
//! was measured without its layout (release 5,
//! table-measured-without-layout, criterion 2): the same lines, position
//! map and table entries.
//!
//! The layouts are too many to be written out, so each is pinned as a line
//! of `table_layouts_pinned.txt`: how the table came out, and a digest of
//! all that its layout says. The tables are drawn from seeds, by the
//! generator of `table_measured.rs`. The other pins of tables show whole
//! layouts to read, and `map_compact.rs` compares with an oracle, but that
//! one is older than capped columns, short rows, wide bars and delimited
//! files, and draws hardly any table that wraps.
//!
//! A change that is meant to draw tables otherwise, or to parse them
//! otherwise, takes the new lines from the failure of the test.

mod table_measured_common;

use pathlamp_layout::{Glyphs, Layout, LayoutOptions, layout, line_width};
use pathlamp_markdown::parse;
use pathlamp_text::TextStore;
use std::fmt::Write;
use table_measured_common::{Case, outcomes, seeded};

/// How many tables are pinned.
const TABLES: u64 = 400;

/// FNV-1a: the same on every platform and with every compiler.
struct Digest(u64);

impl Write for Digest {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        for byte in s.bytes() {
            self.0 = (self.0 ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
        }
        Ok(())
    }
}

/// All that `laid` says, by way of its public parts.
fn digest(case: &Case, laid: &Layout) -> u64 {
    let mut out = Digest(0xcbf2_9ce4_8422_2325);
    let mut all = || -> std::fmt::Result {
        for (i, line) in laid.lines.iter().enumerate() {
            let source = line.source.start.offset..line.source.end.offset;
            write!(out, "{source:?} {} {:?}:", line.block, line.row)?;
            for run in &line.runs {
                write!(out, "{:?} {} {:?},", run.text, run.class, run.link)?;
            }
            for unit in laid.map.units(i) {
                write!(out, "{} {} {},", unit.col, unit.width, unit.offset)?;
            }
        }
        for offset in 0..=case.document.text.text().len() {
            let cell = laid.map.to_cell(offset).map(|cell| (cell.line, cell.col));
            write!(out, "{cell:?}")?;
        }
        for table in &laid.tables {
            let frozen = table.frozen;
            let frozen = frozen.map(|f| (f.header_lines, f.first_column_width));
            write!(
                out,
                "{} {:?} {} {frozen:?}",
                table.block, table.stage, table.width
            )?;
        }
        Ok(())
    };
    all().unwrap();
    out.0
}

/// The line that pins the layout of `case`, the table of `seed`.
fn pin(seed: u64, case: &Case, laid: &Layout) -> String {
    let outcomes: Vec<_> = outcomes(case, laid).into_iter().collect();
    let widest = laid
        .lines
        .iter()
        .map(|line| line_width(line, &case.options));
    format!(
        "{seed}: {}, {} lines of {}, {:016x}",
        outcomes.join(", "),
        laid.lines.len(),
        widest.max().unwrap_or(0),
        digest(case, laid)
    )
}

#[test]
fn tables_of_every_stage_and_kind_are_laid_out_as_before() {
    let want = include_str!("table_layouts_pinned.txt");
    let mut want = want.lines();
    let mut others = Vec::new();
    for seed in 0..TABLES {
        let case = seeded(seed);
        let laid = case.layout();
        let got = pin(seed, &case, &laid);
        if want.next() != Some(&got) {
            others.push((got, case, laid));
        }
    }
    assert_eq!(want.next(), None, "more pins than tables");
    if let Some((got, case, laid)) = others.first() {
        let drawn: Vec<String> = laid.lines.iter().take(40).map(text).collect();
        println!("the first, {got}:\n{case:?}\n{}", drawn.join("\n"));
        let pins: Vec<&str> = others.iter().map(|(pin, ..)| pin.as_str()).collect();
        println!("laid out otherwise than pinned:\n{}", pins.join("\n"));
    }
    assert!(
        others.is_empty(),
        "{} of {TABLES} tables are laid out otherwise than pinned",
        others.len()
    );
}

/// Two columns alike in an odd room: the cell left over goes to the first.
#[test]
fn a_cell_left_over_by_equal_columns_goes_to_the_leftmost() {
    let md = "| alpha betas gamma | alpha betas gamma |\n|---|---|\n| a | b |";
    let document = parse("t.md", TextStore::from_bytes(md.as_bytes()));
    let laid = layout(&document, 30, &LayoutOptions::default(), Glyphs::Ascii);
    let drawn: Vec<String> = laid.lines.iter().map(text).collect();
    assert_eq!(
        drawn,
        [
            "[ alpha betas   | alpha betas  ]",
            "[ gamma         | gamma        ]",
            "[---------------+--------------]",
            "[ a             | b            ]",
        ]
    );
}

fn text(line: &pathlamp_layout::Line) -> String {
    let text: String = line.runs.iter().map(|run| run.text.as_str()).collect();
    format!("[{text}]")
}
