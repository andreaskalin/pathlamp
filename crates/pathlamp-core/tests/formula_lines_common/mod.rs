//! What the tests of the formulas within a line of text share, beside
//! `formula_pictures_common`: such a formula by its place, and what its picture
//! is to be.

#![allow(dead_code)]

use std::collections::BTreeSet;
use std::sync::Arc;

use pathlamp_core::{Bitmap, PictureLook};
use pathlamp_draw::{formula_line_bitmap, formula_svg};
use pathlamp_layout::{Drawing, Drawings, DrawnId, Glyphs, PictureSize};
use pathlamp_model::Block;
use pathlamp_text::WidthOptions;

use crate::formula_pictures_common::Client;

/// The formula in `block` whose source begins with `written`, the first of
/// such.
#[track_caller]
pub fn at(client: &Client, block: &str, written: &str) -> DrawnId {
    fn find<'a>(blocks: &'a [Block], id: &str) -> Option<&'a Block> {
        let mut blocks = blocks.iter();
        blocks.find_map(|b| match b.id == id {
            true => Some(b),
            false => find(&b.children, id),
        })
    }
    let found = find(&client.document.blocks, block).unwrap_or_else(|| panic!("no {block}"));
    let source = found.source.start.offset..found.source.end.offset;
    let place = client.document.text.text()[source].find(written);
    DrawnId {
        block: block.to_owned(),
        span: Some(place.unwrap_or_else(|| panic!("no {written} in {block}"))),
    }
}

/// All formulas within the text of the document, by their source, in order.
/// They are of dollar signs that nothing else in the text has.
pub fn all(client: &Client) -> Vec<(DrawnId, String)> {
    let text = client.document.text.text();
    let there = pathlamp_core::drawables(&client.document, 0..text.len()).into_iter();
    let there = there.filter(|(id, _)| id.span.is_some());
    there
        .map(|(id, source)| (id, text[source].to_owned()))
        .collect()
}

/// The formula `tex` within a line, for `look`.
#[track_caller]
pub fn line(tex: &str, look: PictureLook) -> Bitmap {
    let made = formula_svg(tex, false).and_then(|set| formula_line_bitmap(&set, look));
    made.unwrap_or_else(|why| panic!("{why:?}: {tex}"))
}

pub fn bitmap(client: &Client, id: &DrawnId) -> Option<Arc<Bitmap>> {
    client.session.bitmap(&client.document, id)
}

pub fn cannot(client: &Client, id: &DrawnId) -> bool {
    client.session.cannot_be_drawn(&client.document, id.clone())
}

/// A turn, as [`Client::ask`], for formulas whose bitmap may be gone.
pub fn ask(client: &mut Client) -> (Drawings, bool) {
    let on_screen: Vec<DrawnId> = client.on_screen.iter().map(|b| b.as_str().into()).collect();
    ask_at(client, &on_screen)
}

/// The same with the places in the text that are on the screen.
pub fn ask_at(client: &mut Client, on_screen: &[DrawnId]) -> (Drawings, bool) {
    let (measured, glyphs) = (WidthOptions::default(), Glyphs::Unicode);
    let (session, document) = (&mut client.session, &client.document);
    session.drawings_at(document, client.width, measured, glyphs, on_screen, true)
}

/// Checks that `client` has drawings of `expected` and of nothing else, each
/// the picture that its TeX is within a line.
#[track_caller]
pub fn assert_lines(
    client: &mut Client,
    look: PictureLook,
    expected: &[(DrawnId, &str)],
    what: &str,
) {
    let known = client.known();
    let ids: BTreeSet<_> = expected.iter().map(|(id, _)| id).collect();
    assert_eq!(known.keys().collect::<BTreeSet<_>>(), ids, "{what}");
    for (id, tex) in expected {
        let right = line(tex, look);
        let size = PictureSize {
            cols: right.cols,
            rows: 1,
        };
        assert_eq!(known[id], Drawing::Picture(size), "{what}: {id:?}");
        let found = bitmap(client, id);
        assert!(found.as_deref() == Some(&right), "{what}: {id:?} is wrong");
        assert!(!cannot(client, id), "{what}: {id:?}");
    }
}
