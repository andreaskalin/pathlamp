//! Every kind of text in a cell is laid out as it was before a plain cell was
//! laid out in a way of its own (release 5, plain-cell-costs-little,
//! criterion 1): the same lines and position map.
//!
//! Each kind of [`cells`] is in a table of its own, in columns of every
//! alignment, in a markdown and a delimited file, on one line and wrapped,
//! with ambiguous characters narrow and wide and with ASCII glyphs. There is a
//! line for each in `table_cells_pinned.txt`: how the table comes out, a digest
//! of all that its layout says, and its first row to read.
//! `table_layouts_pinned.rs` pins random tables, where most cells are of many
//! kinds at once.
//!
//! A change that is meant to draw cells otherwise takes the new lines from the
//! failure of the test.

mod table_measured_common;

use pathlamp_layout::{Glyphs, LayoutOptions};
use pathlamp_markdown::parse;
use pathlamp_text::{AmbiguousWidth, TextStore};
use std::collections::{BTreeMap, BTreeSet};
use table_measured_common::{Case, delimited_file, digest};

/// The kinds of cells: a name and the text as it is written in the cell.
fn cells() -> Vec<(&'static str, String)> {
    let own = |kinds: &[(&'static str, &str)]| -> Vec<(&'static str, String)> {
        let kinds = kinds.iter();
        kinds
            .map(|(name, cell)| (*name, cell.to_string()))
            .collect()
    };
    own(&[
        ("plain", "some plain words"),
        ("one character", "x"),
        ("spaces inside", "two  and   three"),
        ("spaces around", "  spaced  "),
        ("long word", "abcdefghijklmnopqrstuvwxyz"),
        ("punctuation", "a-b, c.d; (e) <f>"),
        ("letters", "smörgås på åland"),
        ("wide", "日本 語の 😀 テスト"),
        ("ideographic space", "日\u{3000}本"),
        ("combining", "e\u{301}m a\u{308} o"),
        ("mark first", "\u{301}abc"),
        ("mark that takes a cell first", "\u{9cb}abc"),
        ("prepended mark", "\u{600}1 a\u{600}"),
        ("joined emoji", "👨\u{200d}👩\u{200d}👧 🇸🇪 🇸"),
        ("zero width alone", "\u{200b}"),
        ("zero width inside", "a\u{200b}b\u{200d}c\u{feff}d"),
        ("ambiguous", "±1 α — … “x”"),
        ("bars", "│ ─ ┼"),
        ("tab", "a\tb\tc"),
        ("tab first", "\tabc"),
        ("control", "a\x1b[31mb\x07c\x7f"),
        ("c1 control", "a\u{85}b\u{9b}c"),
        ("direction", "a\u{202e}b\u{2066}c"),
        ("no-break space", "ten\u{a0}km or\u{2003}so"),
        ("escape", "a\\*b \\| c\\_d"),
        ("entity", "a &amp; b &copy; &#x1F1EA; &fjlig;"),
        ("entity that is a tab", "a&Tab;b"),
        ("entity that is a line ending", "a&#10;b c"),
        ("emphasis", "*all of it*"),
        ("emphasis inside", "a **b** ~~c~~ d*e*"),
        ("emphasis with a mark", "a*\u{301}*b"),
        ("code", "`let x = 1`"),
        ("code inside", "run `a \\| b` now"),
        ("link", "[some words](other.md)"),
        ("link inside", "see [a *b* `c`](u) there"),
        ("two links", "[a](u)[b](v)"),
        ("address", "https://example.org/x"),
        ("image", "![a picture](p.png)"),
        ("html", "a<br>b <b>c</b>"),
        ("html alone", "<br>"),
        ("empty", ""),
        ("only spaces", "   "),
        ("quoted", "say \"so\", then"),
        ("line break", "one\ntwo words\r\nthree\rfour"),
        ("two line breaks", "one\n\ntwo"),
    ])
}

/// The widths that the tables are laid out at: every one fits the first,
/// nearly all are shrunk to the second and scroll at the third.
const WIDTHS: [usize; 3] = [400, 52, 20];

const LOOKS: [(&str, Glyphs, AmbiguousWidth); 3] = [
    ("", Glyphs::Unicode, AmbiguousWidth::Narrow),
    (", ambiguous wide", Glyphs::Unicode, AmbiguousWidth::Wide),
    (", ASCII", Glyphs::Ascii, AmbiguousWidth::Narrow),
];

/// The cell beside each kind, that makes the columns wide enough to wrap.
const BESIDE: &str = "words to fill it up";

/// The table of `cell`: a header, a row with it in each of four columns, a row
/// with it in every other one, a short row that starts with it.
fn rows(cell: &str) -> Vec<Vec<String>> {
    let row = |cells: &[&str]| cells.iter().map(|cell| cell.to_string()).collect();
    vec![
        row(&["one", "two", "three", "four"]),
        row(&[cell; 4]),
        row(&[cell, BESIDE, BESIDE, cell]),
        row(&[BESIDE, cell, cell, BESIDE]),
        row(&[cell, "7"]),
    ]
}

fn case(markdown: bool, cell: &str, width: usize, glyphs: Glyphs, wide: AmbiguousWidth) -> Case {
    let rows = rows(cell);
    let document = if markdown {
        let mut lines: Vec<String> = rows
            .iter()
            .map(|row| format!("| {} |\n", row.join(" | ")))
            .collect();
        lines.insert(1, "|---|:--|--:|:-:|\n".to_owned());
        parse("t.md", TextStore::from_bytes(lines.concat().as_bytes()))
    } else {
        delimited_file(&rows)
    };
    let mut options = LayoutOptions::default();
    options.width.ambiguous = wide;
    Case {
        document,
        width,
        options,
        glyphs,
        kinds: BTreeSet::new(),
    }
}

/// The lines that pin the layouts of the tables, in order.
fn pins() -> Vec<String> {
    let mut pins = Vec::new();
    let mut stages = BTreeMap::new();
    for markdown in [true, false] {
        for (name, cell) in cells() {
            // One is a line of the file in markdown.
            if markdown && cell.contains(['\n', '\r']) {
                continue;
            }
            for width in WIDTHS {
                for (look, glyphs, wide) in LOOKS {
                    let case = case(markdown, &cell, width, glyphs, wide);
                    let laid = case.layout();
                    *stages
                        .entry(format!("{:?}", laid.tables[0].stage))
                        .or_insert(0) += 1;
                    let first = laid.lines.iter().find(|line| line.row == Some(1));
                    let first = first.map(|line| {
                        let runs = line.runs.iter().map(|run| run.text.as_str());
                        runs.collect::<String>()
                    });
                    let file = if markdown { "md" } else { "csv" };
                    pins.push(format!(
                        "{file}, {name}, {width}{look}: {:?}, {} lines, {:016x} {:?}",
                        laid.tables[0].stage,
                        laid.lines.len(),
                        digest(&case, &laid),
                        first.unwrap_or_default().trim_end(),
                    ));
                }
            }
        }
    }
    let enough = |stage| stages.get(stage).is_some_and(|&tables| tables >= 200);
    assert!(
        ["Natural", "ShrinkWrap", "Scroll"].into_iter().all(enough),
        "{stages:?}"
    );
    pins
}

#[test]
fn every_kind_of_cell_is_laid_out_as_before() {
    let want: Vec<&str> = include_str!("table_cells_pinned.txt").lines().collect();
    let got = pins();
    let others = got.iter().enumerate();
    let others: Vec<&String> = others
        .filter(|&(i, pin)| want.get(i) != Some(&pin.as_str()))
        .map(|(_, pin)| pin)
        .collect();
    for pin in &others {
        println!("{pin}");
    }
    assert!(
        others.is_empty() && want.len() == got.len(),
        "{} of {} tables are laid out otherwise than pinned, of which there are {}",
        others.len(),
        got.len(),
        want.len()
    );
}
