//! Text within very many blocks has room (`docs/architecture.md`, "Nesting has
//! a limit on a line"): at least 8 columns, or half of the width if that is
//! less. What the outermost blocks would draw before it is left out where there
//! is no room, a whole bar or indent at a time and no more than it takes, on
//! every row of the block alike.
//!
//! Half of an odd width is rounded down. The box of a task is drawn by its item,
//! so the text beside it has its columns too; the `#` of a heading is its own
//! text, and the frame of code or a drawing is within the columns.
//!
//! The blocks here are put around the text by hand, so that how deep they are
//! does not hang on what the parser takes. Each of them draws two columns, so
//! at 20 columns the 6 innermost are drawn, at 30 there are 11, at 80 there are
//! 36, and at 10, where half of the width is less, 2.

mod common;

use common::{block, cells, doc, text, texts};
use pathlamp_draw::mermaid_text;
use pathlamp_layout::{
    Cell, Glyphs, Layout, LayoutOptions, Line, code_rooms, heights, layout, layout_in_parts,
    line_width,
};
use pathlamp_model::{AlertKind, Block, BlockKind, Document, DocumentKind};
use std::sync::Arc;

/// The widths and how many blocks of two columns are drawn there at most.
const WIDTHS: [(usize, usize); 6] = [(80, 36), (42, 17), (30, 11), (20, 6), (12, 3), (10, 2)];

/// The columns that text has at `width` however deep it is.
fn room(width: usize) -> usize {
    8.min(width / 2)
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Around {
    Quotes,
    Items,
    Alerts,
    Mixed,
}
use Around::{Alerts, Items, Mixed, Quotes};

const ALL: [Around; 4] = [Quotes, Items, Alerts, Mixed];

/// The blocks of `md`, all of them within `depth` blocks.
fn within(md: &str, depth: usize, around: Around) -> Document {
    let doc = doc(md);
    let mut blocks = doc.blocks;
    for i in (0..depth).rev() {
        let source = pathlamp_text::Range {
            start: blocks[0].source.start,
            end: blocks[blocks.len() - 1].source.end,
        };
        let holds = |kind, children| {
            let mut block = Block::new(kind, source);
            block.children = children;
            block
        };
        let kind = match around {
            Mixed => [Quotes, Items][i % 2],
            other => other,
        };
        blocks = vec![match kind {
            Quotes => holds(BlockKind::Quote, blocks),
            Alerts => holds(
                BlockKind::Alert {
                    alert: AlertKind::Note,
                },
                blocks,
            ),
            _ => {
                let item = holds(BlockKind::Item { task: None }, blocks);
                let list = BlockKind::List {
                    ordered: false,
                    start: None,
                    tight: true,
                };
                holds(list, vec![item])
            }
        }];
    }
    Document::new("t.md", DocumentKind::Markdown, "t.md", 1, doc.text, blocks)
}

fn lay(doc: &Document, width: usize, options: &LayoutOptions) -> Layout {
    layout(doc, width, options, Glyphs::Unicode)
}

/// How many cells of `line` the blocks around its text have drawn.
fn before(line: &Line) -> usize {
    let is_theirs =
        |class: &str| matches!(class, "quote.bar" | "alert.note" | "prefix" | "list.marker");
    let theirs = line.runs.iter().take_while(|run| is_theirs(&run.class));
    theirs.map(|run| run.text.chars().count()).sum()
}

/// The deepest blocks of `doc`.
fn leaves(doc: &Document) -> Vec<&Block> {
    let mut blocks = &doc.blocks;
    while let [Block { children, .. }] = &blocks[..]
        && !children.is_empty()
    {
        blocks = children;
    }
    blocks.iter().collect()
}

/// What each of the leaves of `doc` has drawn before all of its rows.
#[track_caller]
fn assert_before(doc: &Document, laid: &Layout, blocks: usize, what: &str) {
    for leaf in leaves(doc) {
        let lines: Vec<_> = laid
            .lines
            .iter()
            .filter(|line| line.block == leaf.id)
            .collect();
        // Blank rows above a block are its own, without an indent at their end.
        let lines = lines.iter().filter(|line| {
            line.runs.iter().any(|run| {
                !matches!(
                    run.class.as_str(),
                    "quote.bar" | "alert.note" | "prefix" | "list.marker"
                )
            })
        });
        let found: Vec<usize> = lines.map(|line| before(line)).collect();
        assert!(!found.is_empty(), "{what}: no row of {:?}", leaf.kind);
        assert!(
            found.iter().all(|&cells| cells == 2 * blocks),
            "{what}: {found:?} cells before the rows of {:?}, for {}:\n{}",
            leaf.kind,
            2 * blocks,
            texts(laid).join("\n")
        );
    }
}

fn each_case(depths: &[usize], check: impl Fn(usize, usize, usize, Around, &str)) {
    for &depth in depths {
        for (width, most) in WIDTHS {
            for around in ALL {
                let what = format!("{depth} {around:?} at {width}");
                check(depth, width, depth.min(most), around, &what);
            }
        }
    }
}

#[test]
fn a_paragraph_has_its_columns_on_every_row() {
    let md = "eightchr words of a longer text that goes on over some rows eightchr\n";
    each_case(&[16, 48], |depth, width, drawn, around, what| {
        let doc = within(md, depth, around);
        let laid = lay(&doc, width, &LayoutOptions::default());
        assert_before(&doc, &laid, drawn, what);
        let shown = texts(&laid);
        let whole = shown
            .iter()
            .filter(|line| line.contains("eightchr"))
            .count();
        assert!(whole == 2 || room(width) < 8, "{what}: {shown:#?}");
        assert!(
            laid.lines
                .iter()
                .all(|line| line_width(line, &LayoutOptions::default()) <= width)
        );
    });
}

/// Where all of the blocks have room, all of them are drawn.
#[test]
fn nothing_is_left_out_where_there_is_room() {
    for (depth, width) in [(16, 40), (16, 80), (36, 80), (6, 20), (11, 30), (48, 104)] {
        for around in ALL {
            let doc = within("some words of a text\n", depth, around);
            let laid = lay(&doc, width, &LayoutOptions::default());
            assert_before(
                &doc,
                &laid,
                depth,
                &format!("{depth} {around:?} at {width}"),
            );
        }
    }
}

/// It is the innermost blocks that are drawn: of different blocks, the
/// classes of the last ones, and an item's first row has its marker.
#[test]
fn the_innermost_blocks_are_drawn() {
    let doc = within("one two three four five six\n", 16, Mixed);
    let laid = lay(&doc, 20, &LayoutOptions::default());
    let classes =
        |line: &Line| -> Vec<String> { line.runs.iter().map(|run| run.class.clone()).collect() };
    let first = ["quote.bar", "list.marker"].repeat(3);
    let next = ["quote.bar", "prefix"].repeat(3);
    assert_eq!(classes(&laid.lines[0]), [&first[..], &["text"]].concat());
    assert!(laid.lines.len() > 2);
    for line in &laid.lines[1..] {
        assert_eq!(classes(line), [&next[..], &["text"]].concat());
    }
}

const BLOCKS: [&str; 6] = [
    "```rust\nfn main() {}\nlet x = 1;\n```\n",
    "| h | i |\n|---|---|\n| a b c | d |\n",
    "$$\nx_1 + y_2\n$$\n",
    "```math\nx_1 + y_2\n```\n",
    "<div>\nsome text\n</div>\n",
    "***\n",
];

#[test]
fn code_tables_and_formulas_have_their_columns() {
    each_case(&[16, 48], |depth, width, drawn, around, what| {
        for md in BLOCKS {
            let doc = within(md, depth, around);
            let laid = lay(&doc, width, &LayoutOptions::default());
            assert_before(&doc, &laid, drawn, &format!("{what}, {md:?}"));
        }
    });
}

/// The frame of code and of a table is within the window.
#[test]
fn frames_and_tables_are_no_wider_than_the_window() {
    // A table of one column: more of them take more than 8.
    let table = "| h |\n|---|\n| a b |\n";
    for md in [BLOCKS[0], table, BLOCKS[3]] {
        for around in ALL {
            for width in [80, 30, 20] {
                let doc = within(md, 48, around);
                let options = LayoutOptions::default();
                let laid = lay(&doc, width, &options);
                let widest = laid
                    .lines
                    .iter()
                    .map(|line| line_width(line, &options))
                    .max();
                assert!(
                    widest <= Some(width),
                    "{widest:?} at {width}: {:#?}",
                    texts(&laid)
                );
            }
        }
    }
    // A frame has 4 columns of the 8 for itself.
    let doc = within("```\nabcd\n```\n", 48, Quotes);
    let shown = texts(&lay(&doc, 20, &LayoutOptions::default()));
    assert!(
        shown.iter().any(|line| line.contains("│ abcd │")),
        "{shown:#?}"
    );
}

/// Two blocks in the same blocks have the same drawn before them, and so has
/// the blank row between them.
#[test]
fn the_blocks_beside_each_other_are_alike() {
    let md = "words before\n\n```\ncode\n```\n\n| h |\n|---|\n| a |\n\nafter it\n";
    for (width, drawn) in WIDTHS {
        let doc = within(md, 48, Quotes);
        let laid = lay(&doc, width, &LayoutOptions::default());
        assert_before(&doc, &laid, drawn, &format!("at {width}"));
        for line in &laid.lines {
            let found = before(line);
            assert_eq!(found, 2 * drawn, "at {width}: {:?}", text(line));
        }
    }
}

/// A block less deep has all of its own drawn that there is room for, also
/// beside one that is deeper.
#[test]
fn each_block_has_the_room_of_its_own_depth() {
    let inner = within("deep words\n", 14, Quotes);
    let mut doc = within("deep words\n", 14, Quotes);
    // A paragraph within three of the quotes, after the fourth.
    let paragraph = leaves(&inner)[0].clone();
    let outer = &mut doc.blocks[0].children[0].children[0];
    outer.children.push(paragraph);
    let doc = Document::new(
        "t.md",
        DocumentKind::Markdown,
        "t.md",
        1,
        doc.text,
        doc.blocks,
    );
    let laid = lay(&doc, 20, &LayoutOptions::default());
    let found: Vec<usize> = laid
        .lines
        .iter()
        .filter(|line| text(line).contains("words"))
        .map(before)
        .collect();
    assert_eq!(found, [12, 6], "{:#?}", texts(&laid));
}

/// The box of a task is drawn before its text, which has its columns as well.
#[test]
fn a_task_has_its_columns_beside_its_box() {
    let line = "- ".repeat(9);
    let doc = doc(&format!("{line}[x] some words of a task to be done\n"));
    let laid = lay(&doc, 20, &LayoutOptions::default());
    for line in &laid.lines {
        let own: usize = line
            .runs
            .iter()
            .filter(|run| run.class != "text")
            .map(|run| run.text.chars().count())
            .sum();
        assert!(own <= 12, "{own} cells before {:?}", text(line));
    }
    assert!(text(&laid.lines[0]).contains("☑ "));
}

#[test]
fn a_drawing_has_its_columns() {
    let md = "```mermaid\nflowchart TD\n    a --> b\n```\n";
    each_case(&[16, 48], |depth, width, drawn, around, what| {
        let doc = within(md, depth, around);
        let id = leaves(&doc)[0].id.clone();
        // What there is for it is what is left beside the frame.
        let options = LayoutOptions::default();
        let rooms = code_rooms(
            &doc,
            std::slice::from_ref(&id),
            width,
            &options,
            Glyphs::Unicode,
        );
        assert_eq!(rooms[&id], width - 2 * drawn - 4, "{what}");
        let drawing = mermaid_text(
            "flowchart TD\n    a --> b\n",
            40,
            pathlamp_draw::Glyphs::Unicode,
        );
        let drawing = Arc::new(drawing.expect("a drawing"));
        let mut options = LayoutOptions::default();
        options
            .drawings
            .insert(id.into(), Arc::clone(&drawing).into());
        let laid = lay(&doc, width, &options);
        assert_before(&doc, &laid, drawn, what);
        let shown = texts(&laid);
        for row in &drawing.rows {
            let row: String = row.iter().map(|run| run.text.as_str()).collect();
            assert!(
                shown.iter().any(|line| line.contains(row.trim_end())),
                "{what}: {row:?}"
            );
        }
    });
}

/// Every cell of the text is at the place of its character, and none of the
/// bars is.
#[test]
fn the_places_of_the_text_are_right() {
    let md = "eightchr words *of* a longer `text` that goes on\n\n```\nsome code\n```\n\n| h | i |\n|---|---|\n| a b c | d |\n";
    each_case(&[16, 48], |depth, width, _, around, what| {
        let doc = within(md, depth, around);
        let laid = lay(&doc, width, &LayoutOptions::default());
        let mut letters = 0;
        for (at, line) in laid.lines.iter().enumerate() {
            for (col, shown) in cells(line) {
                let source = laid.map.to_source(Cell { line: at, col });
                if col < before(line) {
                    assert_eq!(source, None, "{what}: a bar has a place");
                } else if shown.chars().all(char::is_alphanumeric)
                    && !line.runs.iter().any(|run| run.class.contains(".title"))
                {
                    letters += 1;
                    let source = source.unwrap_or_else(|| panic!("{what}: {shown} has no place"));
                    assert!(
                        md[source..].starts_with(&shown),
                        "{what}: {shown} at {source}"
                    );
                }
            }
        }
        assert!(
            letters >= md.chars().filter(|c| c.is_alphanumeric()).count(),
            "{what}"
        );
    });
}

/// The rows are counted, and laid out a part at a time, as they are drawn.
#[test]
fn heights_and_parts_are_those_of_the_layout() {
    let md = "eightchr words of a longer text\n\n```\nsome code\n```\n\n| h | i |\n|---|---|\n| a b c | d |\n";
    each_case(&[16, 48], |depth, width, _, around, what| {
        let doc = within(md, depth, around);
        let options = LayoutOptions::default();
        let laid = lay(&doc, width, &options);
        let measured = heights(&doc, width, &options, Glyphs::Unicode);
        let rows: usize = measured.blocks.iter().map(|block| block.height).sum();
        assert_eq!(rows, laid.lines.len(), "{what}");
        let mut lines = Vec::new();
        layout_in_parts(&doc, width, &options, Glyphs::Unicode, |part, _| {
            lines.extend(part.lines)
        });
        assert!(lines == laid.lines, "{what}");
        assert!(block(&doc.blocks, &laid.lines[0].block).is_some());
    });
}
