//! The columns that a picture may have in a paragraph (`code_rooms`) are what
//! the containers leave of the layout, whatever the text of the paragraph is
//! (markdown 6, long-paragraph-few-layouts): the row of a picture one cell wide
//! at its beginning says how much they take. That no text is laid out to find them is
//! `src/room_tests.rs`'s to say.

mod common;

use common::doc;
use pathlamp_layout::{
    BlockId, Drawing, DrawnId, Glyphs, LayoutOptions, Line, PictureSize, code_rooms, formulas_in,
    layout, line_width,
};
use pathlamp_model::{Block, Document};
use pathlamp_text::{AmbiguousWidth, WidthOptions};
use proptest::prelude::*;

/// What the row of a picture has beside the picture: a blank at each side.
const EDGES: usize = 2;

/// The place in [`CONTAINERS`] of a task whose box is on a line of its own.
/// What is before the rows of a list in it is not the same on all of them, so
/// the property leaves it out, and only [`RECORDED`] has it.
const BOX_ALONE: usize = 12;

/// A container of the text: what its first line begins with, and the others.
/// The last ones have a block before the text, or in the line above it.
const CONTAINERS: [(&str, &str); 13] = [
    ("> ", "> "),
    ("> [!NOTE]\n> ", "> "),
    ("> [!WARNING] 日本語 ①\n> ", "> "),
    ("- ", "  "),
    ("- [ ] ", "  "),
    ("- [x] ", "  "),
    ("1. ", "   "),
    ("99. ", "    "),
    ("9. 日本語\n10. ", "    "),
    ("998. a\n999. b\n1000. ", "      "),
    ("- one\n\n  > two\n- ", "  "),
    ("[a]: b\n", ""),
    ("- [ ]\n  ", "  "),
];

/// The words around the formulas, some of them of wide and of ambiguous
/// characters, some longer than any width here.
const WORDS: [&str; 6] = [
    "a",
    "some words that go on",
    "日本語の文章です",
    "① ② ③ ± ×",
    "👩‍👩‍👧 e\u{301}",
    "wwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwww",
];

/// `text` within the containers, the first of them outermost.
fn within(text: &str, containers: &[usize]) -> String {
    containers.iter().rev().fold(text.to_owned(), |text, &at| {
        let (first, others) = CONTAINERS[at];
        let lines = text.lines().enumerate();
        lines
            .map(|(n, line)| format!("{}{line}\n", if n == 0 { first } else { others }))
            .collect()
    })
}

/// The paragraphs of `blocks` with a formula on lines of its own, at any depth,
/// and the first such formula of each.
fn rooms_of(document: &Document) -> Vec<(BlockId, DrawnId)> {
    fn of(text: &str, blocks: &[Block], found: &mut Vec<(BlockId, DrawnId)>) {
        for block in blocks {
            let formulas = formulas_in(text, block, 0..usize::MAX);
            let first = formulas.into_iter().find(|formula| formula.has_lines);
            found.extend(first.map(|formula| (block.id.clone(), formula.id)));
            of(text, &block.children, found);
        }
    }
    let mut found = Vec::new();
    of(document.text.text(), &document.blocks, &mut found);
    found
}

/// The rooms there were before they were found without a layout: for each nest of
/// containers those of its paragraphs, at each of [`LAYOUTS`].
const RECORDED: &str = include_str!("paragraph_room_width.txt");

/// The columns, the glyphs, and whether ambiguous characters are wide.
const LAYOUTS: [(usize, Glyphs, bool); 5] = [
    (12, Glyphs::Unicode, false),
    (30, Glyphs::Unicode, false),
    (30, Glyphs::Unicode, true),
    (61, Glyphs::Ascii, false),
    (90, Glyphs::Basic, true),
];

/// Each container, each in each other, and some that are deeper.
fn nests() -> Vec<Vec<usize>> {
    let all = 0..CONTAINERS.len();
    let mut nests = vec![Vec::new()];
    nests.extend(all.clone().map(|at| vec![at]));
    nests.extend(
        all.clone()
            .flat_map(|a| all.clone().map(move |b| vec![a, b])),
    );
    let deeper = (0..150usize).map(|n| {
        let depth = 3 + n % 4;
        let at = |level: usize| (n * 7 + level * level * 5 + n / 13 * level) % CONTAINERS.len();
        (0..depth).map(at).collect()
    });
    nests.extend(deeper);
    nests
}

#[test]
fn the_rooms_are_those_recorded() {
    let mut found = String::new();
    for nest in nests() {
        let text = within("日本語 a\n$$x$$\nb\n", &nest);
        let document = doc(&format!("{text}\n***\n\n{text}"));
        let ids: Vec<BlockId> = rooms_of(&document).into_iter().map(|(id, _)| id).collect();
        found.push_str(&format!("{nest:?}"));
        for (columns, glyphs, wide) in LAYOUTS {
            let rooms = code_rooms(&document, &ids, columns, &options(wide), glyphs);
            let rooms: Vec<usize> = rooms.into_values().collect();
            found.push_str(&format!(" {rooms:?}"));
        }
        found.push('\n');
    }
    if std::env::var_os("PATHLAMP_RECORD_ROOMS").is_some() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/paragraph_room_width.txt"
        );
        std::fs::write(path, &found).unwrap();
        return;
    }
    assert_eq!(found.lines().count(), RECORDED.lines().count());
    for (now, before) in found.lines().zip(RECORDED.lines()) {
        assert_eq!(now, before);
    }
}

fn options(wide: bool) -> LayoutOptions {
    let ambiguous = if wide {
        AmbiguousWidth::Wide
    } else {
        AmbiguousWidth::Narrow
    };
    LayoutOptions {
        width: WidthOptions { ambiguous },
        ..LayoutOptions::default()
    }
}

proptest! {
    #[test]
    fn the_room_of_a_paragraph_is_what_its_containers_leave(
        containers in prop::collection::vec(0..BOX_ALONE, 0..5),
        words in prop::collection::vec(0..WORDS.len(), 1..4),
        columns in prop_oneof![1..30usize, 30..120usize],
        glyphs in prop::sample::select(vec![Glyphs::Unicode, Glyphs::Basic, Glyphs::Ascii]),
        wide in any::<bool>(),
    ) {
        let text: String = words
            .iter()
            .map(|&at| format!("{0}\n$$x$$\nso $y$ {0}\n", WORDS[at]))
            .collect();
        // The same after another block, where there is a blank line above it.
        let twice = |text: &str| {
            let text = within(text, &containers);
            doc(&format!("{text}\n***\n\n{text}"))
        };
        let document = twice(&text);
        let there = rooms_of(&document);
        // No list begins right after the box of a task, for one.
        prop_assume!(!there.is_empty());
        let mut options = options(wide);
        let ids: Vec<BlockId> = there.iter().map(|(id, _)| id.clone()).collect();
        let rooms = code_rooms(&document, &ids, columns, &options, glyphs);
        prop_assert_eq!(rooms.len(), ids.len(), "{}", text);
        // The paragraphs with a picture in their first row, which has all that
        // the containers put before a row of theirs.
        let begun = twice(&format!("$$x$$\n{text}"));
        let first = rooms_of(&begun);
        prop_assert_eq!(first.len(), ids.len(), "{}", text);
        let one = PictureSize { cols: 1, rows: 1 };
        for (_, formula) in &first {
            options.drawings.insert(formula.clone(), Drawing::Picture(one));
        }
        let laid_out = layout(&begun, columns, &options, glyphs);
        for (id, (_, formula)) in ids.iter().zip(&first) {
            let is_its = |line: &&Line| line.picture.as_ref().is_some_and(|p| p.of == *formula);
            let row = laid_out.lines.iter().find(is_its).expect("it has a row");
            let taken = line_width(row, &options) - EDGES - 1;
            let left = columns.saturating_sub(taken + EDGES).max(1);
            prop_assert_eq!(rooms[id], left, "{} at {}: {}", id, columns, begun.text.text());
        }
    }
}
