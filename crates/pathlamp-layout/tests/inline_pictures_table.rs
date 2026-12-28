//! A picture within a line in the cell of a table (markdown 6,
//! room-in-a-line): in each stage of the table it is one word, and no column
//! is narrower than its widest picture, so that a table may have to scroll
//! sideways for it. There it is never its source.

mod common;
mod inline_common;
mod picture_common;

use common::{doc, text, texts, width};
use inline_common::{Case, within_lines};
use pathlamp_layout::{
    BlockMode, Glyphs, Layout, LayoutOptions, TableLayout, TableStage, layout_record,
};
use picture_common::{CONTEXTS, inside, sized};

const TABLE: &str = "\
| name | what $a$ is |
|---|---|
| $x$ | the one that is first in $y$ and ($z$), or so it is said |
| a $u$$v$ | *so [it is $w$](u)* |
";

const COLS: [usize; 7] = [2, 5, 4, 7, 1, 3, 6];

fn table(l: &Layout) -> &TableLayout {
    let [table] = &l.tables[..] else {
        panic!("{} tables", l.tables.len());
    };
    table
}

/// The columns of the pictures of `l`, in the order of the rows.
fn pictures(l: &Layout) -> Vec<usize> {
    let pictures = l.lines.iter().flat_map(|line| &line.inline);
    pictures.map(|picture| picture.width).collect()
}

fn options() -> LayoutOptions {
    LayoutOptions::default()
}

fn mode(block: &str, mode: BlockMode) -> LayoutOptions {
    let mut options = options();
    options.block_modes.insert(block.to_owned(), mode);
    options
}

/// Natural, with its cells wrapped, and scrolled sideways: by its width and as
/// the reader says.
#[test]
fn in_each_stage_of_a_table_it_is_a_word_of_its_cell() {
    let case = Case::all(TABLE, &COLS);
    for (width, stage) in [
        (100, TableStage::Natural),
        (50, TableStage::ShrinkWrap),
        (40, TableStage::ShrinkWrap),
        (16, TableStage::Scroll),
    ] {
        let l = case.assert_is_as_letters(width, &options());
        assert_eq!(table(&l).stage, stage, "at {width}");
        assert_eq!(pictures(&l).len(), 7, "at {width}");
    }
    let l = case.assert_is_as_letters(100, &mode("b1", BlockMode::Scroll));
    assert_eq!(table(&l).stage, TableStage::Scroll);
    let l = case.assert_is_as_letters(30, &mode("b1", BlockMode::Wrap));
    assert_eq!(table(&l).stage, TableStage::ShrinkWrap);
}

#[test]
fn the_cells_beside_it_are_under_their_columns() {
    let md = "| a | b |\n|---|---|\n| $x$ | c |\n| de | $y$ |\n";
    let case = Case::all(md, &[4, 3]);
    let l = case.assert_is_as_letters(40, &options());
    let expected = [
        " a    │ b   ",
        "──────┼─────",
        "      │ c   ",
        " de   │     ",
    ];
    assert_eq!(texts(&l), expected);
    let at: Vec<_> = l.lines.iter().map(|line| line.inline.first()).collect();
    let at: Vec<_> = at.iter().map(|p| p.map(|p| (p.col, p.width))).collect();
    assert_eq!(at, [None, None, Some((1, 4)), Some((8, 3))]);
}

/// A column is as wide as its widest picture, narrower than its source or
/// wider.
#[test]
fn the_width_of_a_column_is_that_of_the_picture() {
    let md = "| a |\n|---|\n| $x + y + z$ |\n";
    for cols in [1, 2, 11, 30] {
        let l = Case::all(md, &[cols]).assert_is_as_letters(40, &options());
        assert_eq!(table(&l).width, cols + 2, "{cols}");
    }
}

#[test]
fn in_a_column_to_the_right_or_centred_the_blanks_are_beside_it() {
    let md =
        "| long name | b | centre |\n|--:|:--|:-:|\n| $x$ | $y$ | $z$ |\n| so $u$ | b | a $v$ |\n";
    let case = Case::all(md, &[4, 1, 3, 2, 1]);
    for width in [60, 26, 20] {
        case.assert_is_as_letters(width, &options());
    }
    let l = case.layout(60, &options());
    let col = |row: usize, n: usize| l.lines[row].inline[n].col;
    // The name has nine columns, and the centre six.
    assert_eq!((col(2, 0), col(3, 0)), (1 + 5, 1 + 7));
    assert_eq!(text(&l.lines[2]).chars().count(), width(&l.lines[2]));
}

#[test]
fn in_a_container_a_table_has_them_as_well() {
    for context in CONTEXTS {
        // The box of a task needs text beside it.
        if !context.fence {
            continue;
        }
        let md = inside(context, TABLE).unwrap();
        let case = Case::all(&md, &COLS);
        for width in [100, 44, 20] {
            table(&case.assert_is_as_letters(width, &options()));
        }
    }
}

/// A word may be broken when a column shrinks, but a picture is not: the
/// column keeps the widest one's width, wider than the floor of any word.
#[test]
fn a_column_does_not_shrink_below_its_widest_picture() {
    let words = "and more words that are wrapped in it";
    let md = format!("| a | b |\n|---|---|\n| $x$ {words} | {words} |\n| $y$ | c |\n");
    let case = Case::all(&md, &[30, 26]);
    for width in 43..=90 {
        let l = case.layout(width, &options());
        assert_eq!(pictures(&l), [30, 26], "at {width}: {:#?}", texts(&l));
        assert_ne!(table(&l).stage, TableStage::Scroll, "at {width}");
        assert!(l.lines.iter().all(|line| common::width(line) <= width));
        case.assert_parts(&l, width, &options());
    }
    // The first column has 30 at least and the other 8, and there are five
    // cells beside them.
    let l = case.layout(42, &options());
    assert_eq!(table(&l).stage, TableStage::Scroll);
    assert_eq!(pictures(&l), [30, 26]);
    case.assert_parts(&l, 42, &options());
}

/// Wider than the window: the table scrolls sideways, whatever the reader has
/// said, and the picture is not its source as it would be in a paragraph.
#[test]
fn a_table_scrolls_sideways_for_a_picture_wider_than_the_window() {
    let md = "| a | b |\n|---|---|\n| c | so $x$ it |\n";
    let case = Case::all(md, &[60]);
    for options in [options(), mode("b1", BlockMode::Wrap)] {
        for width in [1, 10, 40, 60] {
            let l = case.layout(width, &options);
            assert_eq!(table(&l).stage, TableStage::Scroll, "at {width}");
            assert_eq!(pictures(&l), [60], "at {width}: {:#?}", texts(&l));
            assert_eq!(
                text(&l.lines[2]).trim_end().len(),
                " c │ so ".len() + 60 + 3
            );
            case.assert_parts(&l, width, &options);
        }
    }
}

/// The first column stays in place, all of it.
#[test]
fn a_frozen_first_column_is_as_wide_as_its_picture() {
    let md = "| a | b |\n|---|---|\n| $x$ | so it is and so it goes on |\n";
    for cols in [1, 9, 40] {
        let case = Case::all(md, &[cols]);
        let options = mode("b1", BlockMode::Scroll);
        let l = case.layout(20, &options);
        let frozen = table(&l).frozen.as_ref().unwrap();
        assert_eq!(frozen.first_column_width, cols + 3, "{cols}");
        assert_eq!(pictures(&l), [cols]);
        assert_eq!(l.lines[2].inline[0].col, 1);
        case.assert_parts(&l, 20, &options);
    }
}

/// The columns of a table that scrolls are capped where the padding would be
/// far more than its source; never below a picture.
#[test]
fn a_capped_column_is_no_narrower_than_its_picture() {
    let words = "ab ".repeat(2_000);
    for picture in ["$x$", "so $x$ it"] {
        let mut md = format!("| a | b |\n|---|---|\n| {words} | {picture} |\n");
        md.push_str(&"| c | d |\n".repeat(1_500));
        let case = Case::all(&md, &[900]);
        let l = case.layout(80, &options());
        let table = table(&l);
        assert_eq!(table.stage, TableStage::Scroll);
        assert!(table.width < 6_000, "it is capped: {}", table.width);
        assert_eq!(pictures(&l), [900], "{picture:?}");
        let widest = l.lines.iter().map(width).max().unwrap();
        assert!(widest <= table.width, "{widest} in {}", table.width);
    }
    // Capped with a small one in the wide cell, which is wrapped.
    let mut md = format!("| a | b |\n|---|---|\n| {words} $x$ {words} | e |\n");
    md.push_str(&"| c | d |\n".repeat(1_500));
    let case = Case::all(&md, &[17]);
    let l = case.assert_is_as_letters(80, &options());
    assert!(table(&l).width < 6_000, "it is capped");
}

/// A table that is laid out in pieces has the widths of all of its pictures.
#[test]
fn a_table_in_pieces_has_the_columns_of_the_whole() {
    let mut md = String::from("| a | b |\n|---|---|\n");
    for n in 0..400 {
        let row = match n % 100 {
            50 => "| $x$ | so $y$ is |\n",
            _ => "| c | some words of it |\n",
        };
        md.push_str(row);
    }
    let case = Case::all(&md, &[3, 5, 9, 2, 1, 14, 6, 4]);
    for width in [80, 24, 12] {
        case.assert_is_as_letters(width, &options());
    }
}

/// The formula of a cell may have a bar in it, which is escaped there.
#[test]
fn a_formula_with_an_escaped_bar_is_whole() {
    let md = "| a | b |\n|---|---|\n| $a \\| b$ c | d $x$ |\n";
    let case = Case::all(md, &[6, 2]);
    for width in [40, 14] {
        case.assert_is_as_letters(width, &options());
    }
}

/// The view of one row as fields and values.
#[test]
fn a_record_has_them_in_its_labels_and_its_values() {
    let md = "| $a$ | b |\n|---|---|\n| so $x$ | the $y$ and ($z$) it is |\n";
    let d = doc(md);
    let mut options = options();
    for ((id, _), cols) in within_lines(&d).into_iter().zip([4, 5, 3, 6]) {
        options.drawings.insert(id, sized(cols, 1));
    }
    assert_eq!(options.drawings.len(), 4, "the premise");
    let record = |width| layout_record(&d, "b1", 1, width, &options, Glyphs::Unicode);
    let places = |l: &Layout| -> Vec<(usize, usize, usize)> {
        let lines = l.lines.iter().enumerate();
        let of = |(n, line)| -> Vec<_> {
            let line: &pathlamp_layout::Line = line;
            let pictures = line.inline.iter();
            pictures.map(|p| (n, p.col, p.width)).collect()
        };
        lines.flat_map(of).collect()
    };
    let l = record(60);
    assert_eq!(
        texts(&l),
        ["     │ so      ", "b    │ the     and (      ) it is"]
    );
    assert_eq!(places(&l), [(0, 0, 4), (0, 10, 5), (1, 11, 3), (1, 20, 6)]);
    for (n, line) in l.lines.iter().enumerate() {
        for picture in &line.inline {
            let unit = l.map.units(n).find(|unit| unit.col == picture.col);
            assert_eq!(unit.unwrap().width, picture.width);
        }
    }
    let l = record(21);
    let expected = [
        "     │ so      ",
        "b    │ the     and",
        "     │ (      ) it is",
    ];
    assert_eq!(texts(&l), expected);
    assert_eq!(places(&l), [(0, 0, 4), (0, 10, 5), (1, 11, 3), (2, 8, 6)]);
}
