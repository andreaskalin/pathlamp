//! The room of an image is of its link, so that what follows a link finds it as
//! any other (markdown 6, images-in-the-terminal): that round the image if there
//! is one, else its own, on every row and only where the picture is. The room of
//! a formula is of none.

mod common;
mod picture_common;

use common::doc;
use pathlamp_layout::{Glyphs, Layout, LayoutOptions, Line, formulas_in, images_in, layout};
use pathlamp_model::{Block, Document, Span, SpanKind};
use picture_common::{CONTEXTS, inside, sized};

const COLS: usize = 6;

/// `document` with a picture of 6 by 3 cells for each image and formula.
fn drawn(document: &Document) -> Layout {
    fn give(document: &Document, blocks: &[Block], options: &mut LayoutOptions) {
        for block in blocks {
            for image in images_in(block) {
                options.drawings.insert(image.id, sized(6, 3));
            }
            for formula in formulas_in(document.text.text(), block, 0..usize::MAX) {
                options.drawings.insert(formula.id, sized(6, 3));
            }
            give(document, &block.children, options);
        }
    }
    let mut options = LayoutOptions::default();
    give(document, &document.blocks, &mut options);
    layout(document, 40, &options, Glyphs::Unicode)
}

/// The link of each cell of `line`, none of whose characters is a wide one.
fn links(line: &Line) -> Vec<Option<&str>> {
    let runs = line.runs.iter();
    runs.flat_map(|run| run.text.chars().map(|_| run.link.as_deref()))
        .collect()
}

/// The link of each picture in order, whose rows are all of it between the
/// blank columns at the sides, and nothing else of the line.
#[track_caller]
fn of_rooms(layout: &Layout, what: &str) -> Vec<Option<String>> {
    let mut found = Vec::new();
    for line in &layout.lines {
        let Some(picture) = &line.picture else {
            continue;
        };
        let links = links(line);
        let link = links[picture.col];
        let mut right = vec![None; picture.col];
        right.extend([link; COLS]);
        right.push(None);
        assert_eq!(links, right, "{what}, row {}", picture.row);
        let link = link.map(str::to_owned);
        if picture.row == 0 {
            found.push(link);
        } else {
            assert_eq!(found.last(), Some(&link), "{what}, row {}", picture.row);
        }
    }
    found
}

/// The ids of the links of `document` in order: of a link the outer one alone.
fn ids(document: &Document) -> Vec<Option<String>> {
    fn of_spans(spans: &[Span], found: &mut Vec<Option<String>>) {
        for span in spans {
            match &span.link {
                Some(link) if matches!(span.kind, SpanKind::Link | SpanKind::Image) => {
                    found.push(Some(link.id.clone()));
                }
                _ => of_spans(&span.children, found),
            }
        }
    }
    fn of(blocks: &[Block], found: &mut Vec<Option<String>>) {
        for block in blocks {
            of_spans(&block.spans, found);
            of(&block.children, found);
        }
    }
    let mut found = Vec::new();
    of(&document.blocks, &mut found);
    found
}

#[test]
fn the_room_of_an_image_is_of_its_link() {
    for md in [
        "![a](i.png)\n",
        "above\n![](i.png)\nbelow\n",
        "![a][r]\n\n[r]: i.png\n",
        "![a](i.png)\n![b](j.png)\n![a](i.png)\n",
    ] {
        let document = doc(md);
        let right = ids(&document);
        assert!(right.iter().all(Option::is_some) && !right.is_empty());
        assert_eq!(of_rooms(&drawn(&document), md), right, "{md:?}");
    }
}

#[test]
fn the_room_of_an_image_within_a_link_is_of_that_link() {
    for md in [
        "[![a](i.png)](u.md)\n",
        "above\n[ ![a](i.png) ](u.md)\nbelow\n",
        "[![a][r]][s]\n\n[r]: i.png\n[s]: u.md\n",
        "[![a](i.png)](u.md)\n![b](j.png)\n",
    ] {
        let document = doc(md);
        assert_eq!(of_rooms(&drawn(&document), md), ids(&document), "{md:?}");
    }
}

/// The marker of an item, a box and the bar of a quote are of no link.
#[test]
fn so_it_is_in_a_container() {
    for context in CONTEXTS {
        for image in ["![a](i.png)", "[![a](i.png)](u.md)"] {
            let md = inside(context, &format!("{image}\nbelow\n")).unwrap();
            let document = doc(&md);
            let is_reference = |id: &&Option<String>| id.is_some();
            // The reference to a footnote comes before it.
            let right = ids(&document).iter().rfind(is_reference).cloned();
            let rooms = of_rooms(&drawn(&document), &md);
            assert_eq!(rooms, [right.unwrap()], "{md:?}");
        }
    }
}

/// The unit of a row is all of the image, whatever its runs are.
#[test]
fn every_cell_of_the_room_is_of_the_source_of_the_image() {
    for md in ["![a](i.png)\n", "[![a](i.png)](u.md)\n"] {
        let l = drawn(&doc(md));
        for line in 0..l.lines.len() {
            let units: Vec<_> = l.map.units(line).collect();
            assert_eq!(units.len(), 1, "{md:?}: {units:?}");
            for col in 0..COLS + 2 {
                let at = l.map.to_source(pathlamp_layout::Cell { line, col });
                assert_eq!(at, Some(0), "{md:?} at ({line}, {col})");
            }
        }
    }
}

#[test]
fn the_room_of_a_formula_is_of_no_link() {
    let document = doc("a [b](u.md)\n$$x$$\nc\n");
    assert_eq!(of_rooms(&drawn(&document), "a formula"), [None]);
}
