//! A formula that has a picture ([`Drawing::Picture`]) is laid out as the
//! room of the picture (markdown 6, room-for-pictures): as many rows as that
//! has, blank, with no frame and no fence, and a blank column at each side of
//! the picture. Each row says which row of whose picture it is, and stands
//! for the whole block, marks included. Layout knows no picture but its size,
//! which the tests give.

mod common;
mod picture_common;

use common::{doc, text, texts, width};
use pathlamp_layout::{
    BlockHeight, BlockMode, Cell, Drawing, DrawnId, Glyphs, Layout, LayoutOptions, Line,
    PictureRow, code_rooms, heights, heights_pieces, layout, layout_blocks, layout_pieces,
    line_width, pieces_with_tables,
};
use pathlamp_model::Document;
use pathlamp_text::width_of;
use picture_common::{
    CONTEXTS, FORMULAS, PARAGRAPHS, formulas, inside, paragraph, sized, standing,
};
use proptest::prelude::*;

fn lay(d: &Document, w: usize, options: &LayoutOptions) -> Layout {
    layout(d, w, options, Glyphs::Unicode)
}

/// The options with a picture of `cols` by `rows` cells for the block `id`.
fn with(id: &str, cols: u16, rows: u16) -> LayoutOptions {
    let mut options = LayoutOptions::default();
    options.drawings.insert(id.into(), sized(cols, rows));
    options
}

/// The lines of `l` that are a picture's, as the place of the first and all
/// of them.
fn room(l: &Layout) -> (usize, Vec<&Line>) {
    let first = l.lines.iter().position(|line| line.picture.is_some());
    let first = first.unwrap_or_else(|| panic!("no room: {:#?}", texts(l)));
    let rows = l.lines[first..].iter();
    let rows: Vec<&Line> = rows.take_while(|line| line.picture.is_some()).collect();
    let others = l.lines[first + rows.len()..].iter();
    assert!(others.clone().all(|line| line.picture.is_none()), "in one");
    (first, rows)
}

/// Checks that the block `id` of `d` is the room of a picture of `cols` by
/// `rows` cells in `l`, with `before` in front of its first row and `under` in
/// front of the others.
#[track_caller]
fn assert_room(
    d: &Document,
    l: &Layout,
    id: &str,
    (cols, rows): (u16, u16),
    (before, under): (&str, &str),
    what: &str,
) {
    let block = common::block(&d.blocks, id).unwrap();
    let (start, end) = (block.source.start.offset, block.source.end.offset);
    let (first, lines) = room(l);
    assert_eq!(lines.len(), usize::from(rows), "{what}: {:#?}", texts(l));
    for (row, line) in lines.iter().enumerate() {
        let what = format!("{what}, row {row}: {:#?}", texts(l));
        let prefix = if row == 0 { before } else { under };
        let col = width_of(prefix, Default::default()) + 1;
        let blank = " ".repeat(usize::from(cols) + 2);
        assert_eq!(text(line), format!("{prefix}{blank}"), "{what}");
        let of = id.into();
        assert_eq!(line.picture, Some(PictureRow { of, col, row }), "{what}");
        assert_eq!((line.block.as_str(), line.row), (id, None), "{what}");
        assert_eq!(line.source, block.source, "{what}");
        for at in 0..width(line) {
            let shown = l.map.to_source(Cell {
                line: first + row,
                col: at,
            });
            let expected = (at + 1 >= col).then_some(start);
            assert_eq!(shown, expected, "{what}: column {at}");
        }
    }
    for at in start..end {
        let cell = l.map.to_cell(at).expect("the formula is shown");
        let rows = first..first + lines.len();
        assert!(rows.contains(&cell.line), "{what}: {at} is at {cell:?}");
    }
}

/// Checks that the lines of `drawn` that are not of the block `id` are those
/// of `plain`, the blank ones above it too.
#[track_caller]
fn assert_the_rest_is_the_same(plain: &Layout, drawn: &Layout, id: &str, what: &str) {
    let rest = |l: &Layout| -> Vec<Line> {
        let of_text = |line: &&Line| line.block != id || line.source.start == line.source.end;
        l.lines.iter().filter(of_text).cloned().collect()
    };
    assert_eq!(rest(drawn), rest(plain), "{what}");
}

/// One row high, one column wide, as wide as there is room for in forty
/// columns, wider than that and wider than the window.
const SIZES: [(u16, u16); 6] = [(10, 3), (12, 1), (1, 1), (1, 4), (38, 2), (70, 2)];

#[test]
fn a_formula_with_a_picture_has_the_rows_of_the_picture() {
    for formula in FORMULAS {
        for size in SIZES {
            let d = doc(&format!("before\n\n{formula}\nafter\n"));
            let l = lay(&d, 40, &with("b2", size.0, size.1));
            let what = format!("{formula:?} {size:?}");
            assert_room(&d, &l, "b2", size, ("", ""), &what);
            let blank = " ".repeat(usize::from(size.0) + 2);
            let mut shown = vec!["before".to_owned(), String::new()];
            shown.extend((0..size.1).map(|_| blank.clone()));
            shown.extend([String::new(), "after".to_owned()]);
            assert_eq!(texts(&l), shown, "{what}");
            let plain = lay(&d, 40, &LayoutOptions::default());
            assert_the_rest_is_the_same(&plain, &l, "b2", &what);
        }
    }
}

/// In a list as the first thing of an item, whose marker is on the first row,
/// and later; in a task beside its box; in a quote, whose bar is on each row;
/// in a footnote; in a quote in a list and a list in a quote.
#[test]
fn in_a_container_a_picture_has_the_prefixes_of_a_block_there() {
    for context in CONTEXTS {
        for formula in FORMULAS {
            for size in SIZES {
                let Some(md) = inside(context, formula) else {
                    continue;
                };
                let d = doc(&md);
                let ids = formulas(&d.blocks);
                let [id] = &ids[..] else {
                    panic!("{ids:?} in {md:?}");
                };
                let l = lay(&d, 40, &with(id, size.0, size.1));
                let what = format!("{md:?} {size:?}");
                assert_room(&d, &l, id, size, context.shown, &what);
                let plain = lay(&d, 40, &LayoutOptions::default());
                assert_the_rest_is_the_same(&plain, &l, id, &what);
            }
        }
    }
}

/// How the lines of a fence are fitted and numbered says nothing of a
/// picture, which has no gutter that would stay in place.
#[test]
fn the_mode_and_the_line_numbers_of_a_block_do_not_change_its_room() {
    for formula in FORMULAS {
        let d = doc(formula);
        for size in [(10, 3), (70, 2)] {
            let options = with("b1", size.0, size.1);
            let expected = lay(&d, 40, &options);
            assert_room(&d, &expected, "b1", size, ("", ""), formula);
            for mode in [None, Some(BlockMode::Wrap), Some(BlockMode::Scroll)] {
                let mut options = options.clone();
                options.code_line_numbers = true;
                options.join_lines = false;
                let modes = mode.map(|mode| ("b1".to_owned(), mode));
                options.block_modes = modes.into_iter().collect();
                assert_eq!(lay(&d, 40, &options), expected, "{formula:?} {mode:?}");
            }
        }
    }
}

#[test]
fn a_room_is_the_same_with_every_glyph_set() {
    let d = doc(FORMULAS[2]);
    for glyphs in [Glyphs::Unicode, Glyphs::Basic, Glyphs::Ascii] {
        let l = layout(&d, 40, &with("b1", 10, 3), glyphs);
        assert_room(&d, &l, "b1", (10, 3), ("", ""), &format!("{glyphs:?}"));
    }
}

/// Any block with a picture has a room, a diagram's too.
#[test]
fn a_diagram_with_a_picture_has_no_frame() {
    let d = doc("before\n\n```mermaid\nflowchart TD\n    a --> b\n```\n\nafter\n");
    let l = lay(&d, 40, &with("b2", 10, 3));
    assert_room(&d, &l, "b2", (10, 3), ("", ""), "a diagram");
    assert_eq!(l.lines.len(), 7);
}

/// The width a picture of a block may have without rows wider than the
/// window: what is left beside the containers and the two blank columns. A
/// formula in a fence has no frame while it is drawn.
#[test]
fn a_formula_has_a_room_that_is_the_widest_picture_that_fits() {
    for formula in FORMULAS {
        let within = CONTEXTS.iter().filter_map(|c| inside(c, formula));
        for md in within.chain([formula.to_owned()]) {
            let d = doc(&md);
            let ids = formulas(&d.blocks);
            for columns in [30, 40, 81] {
                let options = LayoutOptions::default();
                let rooms = code_rooms(&d, &ids, columns, &options, Glyphs::Unicode);
                let what = format!("{md:?} at {columns}");
                assert_eq!(rooms.keys().collect::<Vec<_>>(), [&ids[0]], "{what}");
                let cells = u16::try_from(rooms[&ids[0]]).unwrap();
                let l = lay(&d, columns, &with(&ids[0], cells, 2));
                let widest = room(&l).1.into_iter().map(width).max();
                assert_eq!(widest, Some(columns), "{what}");
            }
        }
    }
    let d = doc(FORMULAS[0]);
    for columns in 1..=3 {
        let options = LayoutOptions::default();
        let rooms = code_rooms(&d, &["b1".into()], columns, &options, Glyphs::Unicode);
        assert_eq!(rooms, [("b1".to_owned(), 1)].into(), "at {columns}");
    }
}

/// What the full layout gives each top-level block: its lines are
/// consecutive.
fn expected(d: &Document, l: &Layout, options: &LayoutOptions) -> Vec<BlockHeight> {
    let of = |id: &str| -> Vec<&Line> {
        let lines = l.lines.iter();
        lines
            .filter(|line| line.block.split('.').next() == Some(id))
            .collect()
    };
    let height = |lines: Vec<&Line>| BlockHeight {
        height: lines.len(),
        first_text: lines
            .iter()
            .position(|line| line.runs.iter().any(|run| !run.text.is_empty())),
        heading_starts: Vec::new(),
        widest: lines
            .iter()
            .map(|line| line_width(line, options))
            .max()
            .unwrap_or(0),
    };
    d.blocks.iter().map(|block| height(of(&block.id))).collect()
}

/// The text of some blocks: a paragraph, a table, a fence of code, and the
/// formulas in every container, alone and on lines of their own in a paragraph.
fn part() -> impl Strategy<Value = String> {
    let plain = prop::sample::select(vec![
        "A paragraph with $x$ in it, long enough to wrap where it is narrow.\n",
        "```rust\nfn main() {}\n```\n",
        "| a | b |\n|---|---|\n| $x$ | d |\n",
        "- one\n- two\n",
    ]);
    let among = (prop::option::of(0..CONTEXTS.len()), 0..PARAGRAPHS.len());
    let among = among.prop_map(|(context, pieces)| {
        let written = paragraph(PARAGRAPHS[pieces]);
        context.map_or(written.clone(), |n| inside(&CONTEXTS[n], &written).unwrap())
    });
    let formula = (0..CONTEXTS.len(), 0..FORMULAS.len());
    let formula = formula.prop_filter_map("not in this container", |(context, formula)| {
        inside(&CONTEXTS[context], FORMULAS[formula])
    });
    // What is written right before the formula that a paragraph begins with.
    let after = prop::sample::select(vec![
        "[a]: b\n$$x$$\nc\n",
        "[a]: b\n[c]: d\n$$x$$\n$$y$$\n",
        "> [a]:\n>   b\n> $$x$$\n",
        "- [ ]\n  $$x$$\n  c\n",
        "- a\n  - [x]\n    $$x$$\n    $$y$$\n",
        "- [a]: b\n  [ ]\n  $$x$$\n",
    ]);
    prop_oneof![
        1 => plain.prop_map(str::to_owned),
        1 => after.prop_map(str::to_owned),
        1 => prop::sample::select(FORMULAS.to_vec()).prop_map(str::to_owned),
        2 => formula,
        3 => among,
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    /// Whichever formulas have a picture, of whatever size, at whatever
    /// width: each has all of its rows and each says so, and the heights, a
    /// window of the document and a layout that keeps what is not named agree
    /// with the full layout.
    #[test]
    fn heights_and_windows_agree_with_the_full_layout(
        parts in prop::collection::vec(part(), 1..6),
        have in prop::collection::vec(prop::option::of((1u16..60, 1u16..7)), 16),
        width in prop_oneof![1usize..50, Just(80usize)],
        cut in (0usize..64, 0usize..64),
    ) {
        let d = doc(&parts.join("\nBetween.\n\n"));
        let mut options = LayoutOptions::default();
        let blocks = formulas(&d.blocks).into_iter().map(DrawnId::from);
        let within = standing(&d).into_iter().map(|(id, _)| id);
        for (id, size) in blocks.chain(within).zip(have) {
            let size = size.map(|(cols, rows)| sized(cols, rows));
            options.drawings.extend(size.map(|size| (id, size)));
        }
        let l = lay(&d, width, &options);
        for (id, drawing) in &options.drawings {
            let Drawing::Picture(size) = drawing else { unreachable!() };
            let of_it = |line: &&Line| line.picture.as_ref().is_some_and(|p| p.of == *id);
            let rows: Vec<_> = l.lines.iter().filter(of_it).collect();
            prop_assert_eq!(rows.len(), usize::from(size.rows));
            for (row, line) in rows.into_iter().enumerate() {
                let picture = line.picture.as_ref().unwrap();
                prop_assert_eq!((&line.block, picture.row), (&id.block, row));
                let after = picture.col + usize::from(size.cols) + 1;
                prop_assert_eq!(line_width(line, &options), after);
            }
        }
        let own = options.drawings.values().map(|drawing| match drawing {
            Drawing::Picture(size) => usize::from(size.rows),
            Drawing::Text(_) => 0,
        });
        let rows = l.lines.iter().filter(|line| line.picture.is_some());
        prop_assert_eq!(rows.count(), own.sum::<usize>());

        let want = expected(&d, &l, &options);
        prop_assert_eq!(&heights(&d, width, &options, Glyphs::Unicode).blocks, &want);
        let table = pieces_with_tables(&d, width, &options, Glyphs::Unicode);
        let n = d.blocks.len();
        prop_assert_eq!(table.len(), n);
        let (a, b) = (cut.0 % (n + 1), cut.1 % (n + 1));
        let range = a.min(b)..a.max(b);
        let part = heights_pieces(&d, &table, width, &options, Glyphs::Unicode, range.clone());
        prop_assert_eq!(&part, &want[range.clone()]);
        let window =
            layout_pieces(&d, &table, width, &options, Glyphs::Unicode, range.clone(), None);
        let first: usize = want[..range.start].iter().map(|b| b.height).sum();
        let count: usize = want[range.clone()].iter().map(|b| b.height).sum();
        prop_assert_eq!(&window.lines, &l.lines[first..first + count]);
        for i in 0..count {
            let got: Vec<_> = window.map.units(i).collect();
            let full: Vec<_> = l.map.units(first + i).collect();
            prop_assert_eq!(got, full);
        }
        let some: Vec<_> = d.blocks[range].iter().map(|b| b.id.clone()).collect();
        let again = layout_blocks(&d, width, &options, Glyphs::Unicode, Some(&l), &some);
        prop_assert_eq!(again, l);
    }
}
