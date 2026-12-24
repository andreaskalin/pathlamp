//! With ambiguous characters narrow, tables, records and lists are laid
//! out as they were before the two-cell bar and marker were measured
//! (story table-bars-ambiguous-wide). The expected text is what that
//! code drew.

mod common;

use common::{doc, texts};
use pathlamp_layout::{Glyphs, Layout, LayoutOptions, layout, layout_record};

const TABLE: &str = "| name | a longer description | n |\n|:--|:-:|--:|\n\
                     | ±α | some words that wrap in here | 1 |\n| 界面 | e\u{301} — “x” | 22 |";

const LIST: &str = "- alpha beta gamma delta\n\n  ```rust\n  let x = 1;\n  ```\n\n  \
                    > quoted words that wrap\n\n  | b | cc |\n  |---|---|\n  | d | e |\n\n  \
                    > [!NOTE]\n  > some words here\n\n  - [ ] task words that wrap\n    \
                    - - deeper words here\n9. nine nine nine nine nine\n10. [x] ten ten ten ten";

/// Each line of the layout after a header of the tables' stages and
/// frozen regions.
fn drawn(l: &Layout) -> String {
    let mut out: Vec<String> = l
        .tables
        .iter()
        .map(|t| {
            let frozen = t.frozen.map(|f| (f.header_lines, f.first_column_width));
            format!("{:?} {frozen:?}", t.stage)
        })
        .collect();
    out.extend(texts(l).iter().map(|t| format!("[{t}]")));
    out.join("\n")
}

fn laid(md: &str, w: usize, glyphs: Glyphs) -> String {
    drawn(&layout(&doc(md), w, &LayoutOptions::default(), glyphs))
}

fn record(w: usize, row: usize, glyphs: Glyphs) -> String {
    let d = doc(TABLE);
    let id = &d.blocks[0].id;
    let o = LayoutOptions::default();
    drawn(&layout_record(&d, id, row, w, &o, glyphs))
}

/// Every pinned case, under its name.
fn cases() -> Vec<(String, String)> {
    let mut out = Vec::new();
    for g in [Glyphs::Unicode, Glyphs::Ascii] {
        for w in [60, 33, 32, 24, 12] {
            out.push((format!("table {w} {g:?}"), laid(TABLE, w, g)));
        }
        for w in [40, 14, 6] {
            out.push((format!("record {w} {g:?}"), record(w, 1, g)));
        }
        for w in [40, 16] {
            out.push((format!("list {w} {g:?}"), laid(LIST, w, g)));
        }
    }
    out
}

fn text() -> String {
    cases()
        .iter()
        .map(|(name, drawn)| format!("== {name}\n{drawn}\n"))
        .collect()
}

#[test]
fn narrow_tables_records_and_lists_are_drawn_as_before() {
    let want = include_str!("narrow_layouts_pinned.txt");
    let got = text();
    for (got, want) in got.lines().zip(want.lines()) {
        assert_eq!(got, want);
    }
    assert_eq!(got, want);
}
