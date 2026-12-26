//! Where the columns of a table with far too much padding are capped, and
//! how its wrapped cells are drawn.

mod common;

use common::{doc, texts, width};
use pathlamp_layout::{Cell, Glyphs, Layout, LayoutOptions, TableStage, layout};

fn lay(md: &str, width: usize) -> Layout {
    layout(&doc(md), width, &LayoutOptions::default(), Glyphs::Unicode)
}

/// `words` words of four columns, spaces between them.
fn words(words: usize) -> String {
    vec!["word"; words].join(" ")
}

/// A centred header of 2,558 columns, right of a short one, over 512 rows.
fn wide_header() -> String {
    format!(
        "| k | {} end |\n|--:|:-:|\n{}",
        words(511),
        "|x|y|\n".repeat(512)
    )
}

#[test]
fn a_capped_table_is_wrapped_at_words_and_padded_to_the_cap() {
    let md = wide_header();
    let laid = lay(&md, 80);
    // 32 cells for each of the 5,650 bytes allow 353 for each of the 513
    // rows: the 2,558 columns are halved to 319.
    let cap = 319;
    let row = |k: &str, w: &str| format!(" {k:>1} │ {w:^cap$} ");
    let mut expected = vec![row("k", &words(64))];
    expected.extend(vec![row("", &words(64)); 6]);
    expected.push(row("", &format!("{} end", words(63))));
    expected.push(format!("{}┼{}", "─".repeat(3), "─".repeat(cap + 2)));
    expected.extend(vec![row("x", "y"); 512]);
    assert_eq!(texts(&laid), expected);
    let table = &laid.tables[0];
    assert_eq!(table.stage, TableStage::Scroll);
    assert_eq!(table.width, cap + 6);
    let frozen = table.frozen.unwrap();
    assert_eq!((frozen.header_lines, frozen.first_column_width), (9, 4));
}

#[test]
fn the_text_of_a_wrapped_cell_maps_to_its_source_and_back() {
    let md = wide_header();
    let laid = lay(&md, 80);
    let end = md.find("end").unwrap();
    let cell = laid.map.to_cell(end).unwrap();
    // 63 words and their spaces, after one column of padding on the left:
    // 1 is left over from 319 less 318.
    assert_eq!(
        cell,
        Cell {
            line: 7,
            col: 5 + 63 * 5
        }
    );
    assert_eq!(laid.map.to_source(cell), Some(end));
    // The second word of the second line.
    let second = Cell { line: 1, col: 10 };
    let word = md.find("word").unwrap() + 65 * 5;
    assert_eq!(laid.map.to_source(second), Some(word));
}

/// Two bytes a row would allow 64 columns.
#[test]
fn a_row_of_a_capped_table_is_not_narrower_than_the_layout() {
    let md = format!("{}\n|-|\n{}", words(1000), "x\n".repeat(3000));
    for (at, container) in [(80, ""), (200, ""), (200, "> ")] {
        let md: String = md.lines().map(|l| format!("{container}{l}\n")).collect();
        let laid = lay(&md, at);
        assert_eq!(laid.tables[0].width, at, "{container:?}");
        assert!(laid.lines.iter().all(|line| width(line) == at));
    }
}

/// Each further line of a row has a cell for every column: a thousand short
/// columns beside the wide one are not drawn in hundreds of them.
#[test]
fn a_wide_cell_beside_many_columns_does_not_add_more_than_it_saves() {
    let columns = 1000;
    let md = format!(
        "|{}{}|\n{}|\n{}",
        "abcde|".repeat(columns - 1),
        words(1600),
        "|-".repeat(columns),
        "|x\n".repeat(110)
    );
    let document = doc(&md);
    let cells: usize = document.blocks[0].rows.iter().map(Vec::len).sum();
    assert!(cells > 100 * columns, "the rows are filled up");
    let laid = layout(&document, 80, &LayoutOptions::default(), Glyphs::Unicode);
    let drawn = laid.lines.iter().map(|line| line.runs.len()).sum::<usize>() / 3;
    assert!(drawn <= 2 * cells, "{drawn} cells drawn for {cells}");
}
