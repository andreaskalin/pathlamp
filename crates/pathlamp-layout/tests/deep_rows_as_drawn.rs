//! Guard (release 5, rows-share-their-prefixes): what every cell of the rows of
//! a deep document shows, its class and its place in the source. A model built
//! here says what it is to be; how a row holds it, in how many runs, is not
//! compared.

mod common;

use common::doc;
use pathlamp_layout::{
    Cell, Glyphs, Layout, LayoutOptions, Line, layout, layout_blocks, layout_in_parts, render_plain,
};
use pathlamp_text::{WidthOptions, grapheme_width, graphemes};
use proptest::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Around {
    Quote,
    Item,
}
use Around::{Item, Quote};

/// One cell of a row: what is in it, its class, and the offset it is from.
#[derive(Debug, Clone, PartialEq)]
struct Shown {
    text: char,
    class: String,
    source: Option<usize>,
}

fn drawn(text: &str, class: &str) -> Vec<Shown> {
    text.chars()
        .map(|c| Shown {
            text: c,
            class: class.to_owned(),
            source: None,
        })
        .collect()
}

/// A document of blocks one in another, and the rows it is to have.
struct Model {
    md: String,
    rows: Vec<Vec<Shown>>,
    width: usize,
    ascii: bool,
}

/// What one block around a row draws before it: two columns but for an ASCII
/// box.
type Before = Vec<Shown>;

impl Model {
    fn bar(&self) -> Before {
        drawn(if self.ascii { "| " } else { "│ " }, "quote.bar")
    }

    fn indent(&self) -> Before {
        drawn("  ", "prefix")
    }

    /// The marker of an item that is the `depth`th list.
    fn marker(&self, depth: usize) -> Before {
        let set = if self.ascii {
            ['*', '-', '+']
        } else {
            ['•', '◦', '▪']
        };
        drawn(&format!("{} ", set[(depth - 1) % 3]), "list.marker")
    }

    /// A row: what the innermost of `before` draw, as many as leave the text
    /// its room, then `text`, from `at` in the source. With `boxed`, the last
    /// of them is drawn whatever the room.
    fn row(&mut self, before: &[Before], boxed: bool, text: &str, at: usize) {
        let most = self.width - 8.min(self.width / 2);
        let mut cells = 0;
        let mut first = before.len();
        while first > 0 && cells + before[first - 1].len() <= most {
            cells += before[first - 1].len();
            first -= 1;
        }
        if boxed {
            first = first.min(before.len() - 1);
        }
        let mut row: Vec<Shown> = before[first..].concat();
        row.extend(text.char_indices().map(|(i, c)| Shown {
            text: c,
            class: "text".to_owned(),
            source: Some(at + i),
        }));
        self.rows.push(row);
    }

    /// Writes `line` after `start` and returns where it begins.
    fn write(&mut self, start: &str, line: &str) -> usize {
        self.md += start;
        let at = self.md.len();
        self.md += line;
        self.md.push('\n');
        at
    }
}

/// `head`, at most 16 blocks written on one line, then `more` items each on a
/// line of its own inside the one before, with `lazy` rows written without any
/// mark under each. The deepest item is a task with `task`.
fn model(
    head: &[Around],
    more: usize,
    lazy: usize,
    task: bool,
    width: usize,
    ascii: bool,
) -> Model {
    let mut m = Model {
        md: String::new(),
        rows: Vec::new(),
        width,
        ascii,
    };
    let mut blocks = head.to_vec();
    // Only an item holds a further list without a blank line between.
    if more > 0 && blocks.last() != Some(&Item) {
        blocks.push(Item);
    }
    let mut number = 0;
    let mut word = || {
        number += 1;
        format!("w{number}")
    };
    for level in 0..=more {
        let new = if level == 0 { blocks.len() } else { 1 };
        if level > 0 {
            blocks.push(Item);
        }
        let is_box = task && level == more && blocks.last() == Some(&Item);
        // The marks of the blocks already open, then those of the new ones.
        let open = blocks.len() - new;
        let mut start: String = blocks[..open]
            .iter()
            .map(|b| if *b == Quote { "> " } else { "  " })
            .collect();
        for b in &blocks[open..] {
            start += if *b == Quote { "> " } else { "- " };
        }
        if is_box {
            start += "[ ] ";
        }
        // The first row has the markers of the items that it opens.
        let (mut first, mut next) = (Vec::new(), Vec::new());
        let mut depth = 0;
        for (i, b) in blocks.iter().enumerate() {
            if *b == Quote {
                first.push(m.bar());
                next.push(m.bar());
                continue;
            }
            depth += 1;
            first.push(if i < open {
                m.indent()
            } else {
                m.marker(depth)
            });
            next.push(m.indent());
        }
        if is_box {
            let text = if ascii { "[ ] " } else { "☐ " };
            first.push(drawn(text, "list.task.todo"));
            next.push(drawn(&" ".repeat(text.chars().count()), "prefix"));
        }
        let lines = 1 + lazy;
        for i in 0..lines {
            let text = word();
            let slash = if i + 1 < lines { "\\" } else { "" };
            let start = if i == 0 { start.as_str() } else { "" };
            let at = m.write(start, &format!("{text}{slash}"));
            let before = if i == 0 { &first } else { &next };
            m.row(before, is_box, &text, at);
        }
    }
    m
}

/// The cells of `line` with their classes, and their places by the map.
fn shown(laid: &Layout, index: usize) -> Vec<Shown> {
    let line: &Line = &laid.lines[index];
    let mut out = Vec::new();
    for run in &line.runs {
        assert!(run.link.is_none() && run.style.is_none(), "{run:?}");
        for g in graphemes(&run.text) {
            assert_eq!(grapheme_width(g, WidthOptions::default()), 1, "{g:?}");
            let col = out.len();
            out.push(Shown {
                text: g.chars().next().unwrap(),
                class: run.class.clone(),
                source: laid.map.to_source(Cell { line: index, col }),
            });
        }
    }
    out
}

fn glyphs(ascii: bool) -> Glyphs {
    if ascii {
        Glyphs::Ascii
    } else {
        Glyphs::Unicode
    }
}

#[track_caller]
fn assert_as_the_model(m: &Model) {
    let document = doc(&m.md);
    let options = LayoutOptions::default();
    let laid = layout(&document, m.width, &options, glyphs(m.ascii));
    let found: Vec<_> = (0..laid.lines.len()).map(|i| shown(&laid, i)).collect();
    assert_eq!(found, m.rows, "at {}:\n{}", m.width, m.md);
    // Every place of a letter is found again.
    for (line, row) in m.rows.iter().enumerate() {
        for (col, cell) in row.iter().enumerate() {
            if let Some(offset) = cell.source {
                let at = laid.map.to_cell(offset);
                assert_eq!(at, Some(Cell { line, col }), "offset {offset}:\n{}", m.md);
            }
        }
    }
    let plain: Vec<String> = m
        .rows
        .iter()
        .map(|row| {
            let text: String = row.iter().map(|cell| cell.text).collect();
            text.trim_end().to_owned()
        })
        .collect();
    assert_eq!(
        render_plain(&document, m.width, &options, glyphs(m.ascii)),
        plain
    );
    let mut parts = Vec::new();
    layout_in_parts(&document, m.width, &options, glyphs(m.ascii), |part, _| {
        parts.extend((0..part.lines.len()).map(|i| shown(&part, i)));
    });
    assert_eq!(parts, m.rows, "in parts:\n{}", m.md);
}

const WIDTHS: [usize; 7] = [10, 12, 20, 21, 47, 80, 200];

#[test]
fn a_list_of_48_levels_and_quotes_and_items_in_turns() {
    let turns: Vec<Around> = (0..16).map(|i| [Quote, Item][i % 2]).collect();
    for width in WIDTHS {
        for ascii in [false, true] {
            assert_as_the_model(&model(&[Item], 47, 2, false, width, ascii));
            assert_as_the_model(&model(&[Quote; 15], 24, 2, true, width, ascii));
            assert_as_the_model(&model(&turns, 20, 3, true, width, ascii));
            assert_as_the_model(&model(&[Quote; 16], 0, 5, false, width, ascii));
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(300))]

    #[test]
    fn the_cells_of_any_nesting_are_those_of_the_model(
        head in prop::collection::vec(prop_oneof![Just(Quote), Just(Item)], 1..=14),
        more in 0..20usize,
        lazy in 0..4usize,
        task in any::<bool>(),
        width in prop::sample::select(WIDTHS.to_vec()),
        ascii in any::<bool>(),
    ) {
        assert_as_the_model(&model(&head, more, lazy, task, width, ascii));
    }

    /// The rows of a block that is kept from the layout before are those it
    /// had, also where the block that is laid out again is as deep.
    #[test]
    fn a_kept_deep_block_beside_one_laid_out_again(
        head in prop::collection::vec(prop_oneof![Just(Quote), Just(Item)], 1..=14),
        more in 0..12usize,
        width in prop::sample::select(WIDTHS.to_vec()),
        again in 0..2usize,
    ) {
        let one = model(&head, more, 2, false, width, false);
        let md = format!("{}\nbetween\n\n{}", one.md, one.md);
        let document = doc(&md);
        let options = LayoutOptions::default();
        let fresh = layout(&document, width, &options, Glyphs::Unicode);
        let ids = [document.blocks[0].id.clone(), document.blocks.last().unwrap().id.clone()];
        let relaid = layout_blocks(
            &document,
            width,
            &options,
            Glyphs::Unicode,
            Some(&fresh),
            &[ids[again].clone()],
        );
        let kept: Vec<_> = (0..relaid.lines.len()).map(|i| shown(&relaid, i)).collect();
        let were: Vec<_> = (0..fresh.lines.len()).map(|i| shown(&fresh, i)).collect();
        prop_assert!(!kept.is_empty());
        // Only the block that was asked for and those kept: all of them.
        prop_assert_eq!(kept, were);
    }
}
