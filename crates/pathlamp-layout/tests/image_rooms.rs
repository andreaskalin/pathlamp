//! An image alone on its line in a paragraph may have a picture, whose room is
//! as that of a formula there (markdown 6, images-in-the-core): the text above
//! it ends where the room begins and goes on under it. Any other image is text.

mod common;
mod picture_common;

use std::ops::Range;

use common::{doc, lay, text, texts, width};
use pathlamp_layout::{
    DrawnId, Glyphs, Image, Layout, LayoutOptions, code_rooms, formulas_in, images_in, layout,
};
use pathlamp_model::{Block, Document};
use picture_common::{CONTEXTS, inside, sized};

/// The images that may have a picture, with the block each is in, at any
/// depth, in order.
fn images(document: &Document) -> Vec<(&Block, Image<'_>)> {
    fn of<'a>(blocks: &'a [Block], found: &mut Vec<(&'a Block, Image<'a>)>) {
        for block in blocks {
            found.extend(images_in(block).map(|image| (block, image)));
            of(&block.children, found);
        }
    }
    let mut found = Vec::new();
    of(&document.blocks, &mut found);
    found
}

/// The source of each such image of `md`, with the file it names.
fn found(md: &str) -> Vec<(String, String)> {
    let document = doc(md);
    let images = images(&document).into_iter();
    let found = images.map(|(block, image)| {
        let source = source_of(&image);
        let place = image.id.span.expect("an image has a place in its block");
        assert_eq!(image.id.block, block.id);
        assert_eq!(block.source.start.offset + place, source.start);
        (md[source].to_owned(), image.target.to_owned())
    });
    found.collect()
}

fn source_of(image: &Image) -> Range<usize> {
    image.span.source.start.offset..image.span.source.end.offset
}

/// `md` laid out with a picture of 6 by 3 cells for each such image.
fn drawn(document: &Document, join_lines: bool) -> Layout {
    let mut options = LayoutOptions {
        join_lines,
        ..LayoutOptions::default()
    };
    for (_, image) in images(document) {
        options.drawings.insert(image.id, sized(6, 3));
    }
    layout(document, 40, &options, Glyphs::Unicode)
}

const ONE: &str = "![a *b*](img/x.png \"t\")";

#[test]
fn an_image_alone_on_its_line_may_have_a_picture() {
    for (before, after) in [
        ("", ""),
        ("", "\nbelow"),
        ("above\n", "\nbelow"),
        ("above  \n", "\\\nbelow"),
        ("above\n", ""),
        ("", " \t\nbelow"),
    ] {
        let md = format!("{before}{ONE}{after}\n");
        let right = [(ONE.to_owned(), "img/x.png".to_owned())];
        assert_eq!(found(&md), right, "{md:?}");
    }
    let two = found("![a](1.png)\n![](2.png)\ntext\n![][r]\n\n[r]: 3.png\n");
    let files: Vec<&str> = two.iter().map(|(_, file)| file.as_str()).collect();
    assert_eq!(files, ["1.png", "2.png", "3.png"]);
}

/// It is known by the link then, all of which its picture stands for.
#[test]
fn an_image_within_a_link_may_have_one_too() {
    for link in ["[![a](i.png)](url)", "[ ![a](i.png) ](url)"] {
        let right = [(link.to_owned(), "i.png".to_owned())];
        assert_eq!(found(&format!("above\n{link}\nbelow\n")), right, "{link}");
    }
}

#[test]
fn any_other_image_may_have_none() {
    for md in [
        "so ![a](i.png)\n",
        "![a](i.png).\n",
        "![a](i.png) ![b](j.png)\n",
        "![a](i.png)![b](j.png)\n",
        "[![a](i.png) text](url)\n",
        "[![a](i.png)![b](j.png)](url)\n",
        "*![a](i.png)*\n",
        "# ![a](i.png)\n",
        "![a](i.png)\n===\n",
        "| ![a](i.png) |\n|---|\n",
        "<img src=\"i.png\">\n",
        "text\n<img src=\"i.png\">\ntext\n",
        "[a](i.png)\n",
        "a[^1]\n\n[^1]: b\n",
    ] {
        assert_eq!(found(md), [], "{md:?}");
    }
}

/// Who asks for the formulas is given no image.
#[test]
fn an_image_is_no_formula() {
    let document = doc("above\n![a](i.png)\n$$x$$\n");
    let (block, all) = (&document.blocks[0], 0..usize::MAX);
    let formulas = formulas_in(document.text.text(), block, all);
    assert_eq!(formulas.len(), 1);
    assert_eq!(images(&document).len(), 1);
}

#[test]
fn the_text_ends_above_the_room_and_goes_on_under_it() {
    let document = doc("above\n[![a](i.png)](url)\nbelow\n");
    let source = 6..24;
    for join_lines in [true, false] {
        let l = drawn(&document, join_lines);
        let blank = " ".repeat(8);
        assert_eq!(texts(&l), ["above", &blank, &blank, &blank, "below"]);
        for (row, line) in l.lines[1..4].iter().enumerate() {
            let picture = line.picture.as_ref().expect("a row of the room");
            let of = DrawnId {
                block: "b1".to_owned(),
                span: Some(source.start),
            };
            assert_eq!((&picture.of, picture.col, picture.row), (&of, 1, row));
            let shown = line.source.start.offset..line.source.end.offset;
            assert_eq!(shown, source);
            assert_eq!(line.runs[0].class, "image");
        }
        for offset in source.clone() {
            let cell = l.map.to_cell(offset).expect("the image is shown");
            assert!((1..4).contains(&cell.line), "{offset} is at {cell:?}");
        }
    }
}

/// Beside the marker of an item or a box, behind the bar of a quote, in a
/// footnote.
#[test]
fn in_a_container_every_row_has_the_prefix_of_a_paragraph_there() {
    for context in CONTEXTS {
        let md = inside(context, &format!("{ONE}\nbelow\n")).unwrap();
        let document = doc(&md);
        let l = drawn(&document, true);
        let rows = l.lines.iter().filter(|line| line.picture.is_some());
        let rows: Vec<String> = rows.map(text).collect();
        let (first, others) = context.shown;
        let row = |prefix: &str| format!("{prefix}{}", " ".repeat(8));
        assert_eq!(rows, [row(first), row(others), row(others)], "{md:?}");
        let below = l.lines.iter().rposition(|line| line.picture.is_some());
        let below = text(&l.lines[below.unwrap() + 1]);
        assert_eq!(below, format!("{others}below"), "{md:?}");
    }
}

#[test]
fn without_a_picture_it_is_the_text_it_was() {
    let document = doc("above\n![a](i.png)\nbelow\n");
    assert_eq!(texts(&lay(&document)), ["above [image: a] below"]);
}

/// So that a picture is no wider than the text.
#[test]
fn its_paragraph_has_a_room() {
    let document = doc("- item\n  - ![a](i.png)\n\nso ![a](i.png)\n");
    let id = images(&document)[0].1.id.block.clone();
    let options = LayoutOptions::default();
    let ids = [id.clone(), "b2".to_owned()];
    let rooms = code_rooms(&document, &ids, 40, &options, Glyphs::Unicode);
    assert_eq!(rooms.into_iter().collect::<Vec<_>>(), [(id, 34)]);
    let l = drawn(&document, true);
    let widest = l.lines.iter().filter(|line| line.picture.is_some());
    assert_eq!(widest.map(width).max(), Some(40 - 34 - 2 + 8));
}
