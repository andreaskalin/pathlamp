//! The bitmaps of formulas on lines of their own in a paragraph (markdown 6,
//! formula-in-a-paragraph): each is known by its place in its block, and is
//! made and kept as one that is a block is.

#![cfg(feature = "pictures")]

mod formula_pictures_common;

use std::collections::BTreeSet;
use std::sync::Arc;

use formula_pictures_common::{Client, DIAGRAM, Gate, LARGE, SMALL, THREADS, look, many};
use pathlamp_draw::{Bitmap, formula_bitmap, formula_svg};
use pathlamp_layout::{Drawing, DrawnId, PictureSize};
use pathlamp_model::Block;

/// The formula in the paragraph `block` whose source begins with `written`,
/// the first of such.
#[track_caller]
fn at(client: &Client, block: &str, written: &str) -> DrawnId {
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

fn bitmap(client: &Client, id: &DrawnId) -> Option<Arc<Bitmap>> {
    client.session.bitmap(&client.document, id)
}

fn cannot(client: &Client, id: &DrawnId) -> bool {
    client.session.cannot_be_drawn(&client.document, id.clone())
}

/// Checks that `client` has drawings of `expected` and of nothing else: each
/// with its TeX and the columns of its room, and that they are the right ones.
#[track_caller]
fn assert_drawn(client: &mut Client, expected: &[(DrawnId, &str, usize)], what: &str) {
    let known = client.known();
    let ids: BTreeSet<_> = expected.iter().map(|(id, ..)| id).collect();
    assert_eq!(known.keys().collect::<BTreeSet<_>>(), ids, "{what}");
    for (id, tex, room) in expected {
        let set = formula_svg(tex, true).unwrap();
        let right = formula_bitmap(&set, SMALL, *room).unwrap();
        let size = PictureSize {
            cols: right.cols,
            rows: right.rows,
        };
        assert_eq!(known[id], Drawing::Picture(size), "{what}: {id:?}");
        let found = bitmap(client, id);
        assert!(found.as_deref() == Some(&right), "{what}: {id:?} is wrong");
    }
}

const FRACTION: &str = "\\frac{a}{b}";
/// Eighty-eight columns wide at its whole size.
const WIDE: &str = "\\rule{50em}{1em}";

/// Beside those of its block, a formula has its own drawing, in the room it
/// has in its container: a wide one is as small as that asks for.
#[test]
fn a_formula_in_a_paragraph_is_drawn_and_found_by_its_place() {
    for (first, others, block, room) in [
        ("", "", "b1", 78),
        ("> ", "> ", "b1.1", 76),
        ("- ", "  ", "b1.1.1", 76),
        ("- > ", "  > ", "b1.1.1.1", 74),
        ("[^1]: ", "    ", "b1.1", 78),
    ] {
        for tex in [FRACTION, WIDE] {
            for lines in [
                format!("above\n$${tex}$$\nbelow\n$$\ny^2\n$$"),
                format!("$${tex}$$\n$$\ny^2\n$$"),
            ] {
                let lines = lines.lines().enumerate();
                let text: String = lines
                    .map(|(n, line)| format!("{}{line}\n", if n == 0 { first } else { others }))
                    .collect();
                let mut client = Client::of(&format!("{text}\n[^1]\n"), Some(SMALL));
                client.finish();
                let expected = [
                    (at(&client, block, &format!("$${tex}")), tex, room),
                    (at(&client, block, &format!("$$\n{others}y")), "y^2", room),
                ];
                assert_drawn(&mut client, &expected, &format!("{text:?}"));
                assert!(bitmap(&client, &block.into()).is_none(), "{text:?}");
                let mut off = expected[0].0.clone();
                off.span = off.span.map(|at| at + 1);
                assert!(bitmap(&client, &off).is_none(), "{text:?}");
            }
        }
    }
}

/// A TeX is drawn once, however many have it and whatever they are: blocks,
/// and formulas in one paragraph or in several.
#[test]
fn the_same_tex_in_a_block_and_in_paragraphs_is_one_bitmap() {
    let text = "$$x^2$$\n\na\n$$x^2$$\n$$x^2$$\n\n> b\n> $$x^2$$\n> $$y$$\n";
    let mut client = Client::of(text, Some(SMALL));
    client.finish();
    let first = at(&client, "b2", "$$x^2$$");
    let second = DrawnId {
        span: first.span.map(|at| at + 8),
        ..first.clone()
    };
    let quoted = at(&client, "b3.1", "$$x^2$$");
    let other = at(&client, "b3.1", "$$y$$");
    let ids = [DrawnId::from("b1"), first, second, quoted];
    let mut expected: Vec<_> = ids.iter().map(|id| (id.clone(), "x^2", 76)).collect();
    expected.push((other, "y", 76));
    assert_drawn(&mut client, &expected, "all of them");
    let all = ids.map(|id| bitmap(&client, &id).unwrap());
    assert!(all.iter().all(|one| Arc::ptr_eq(one, &all[0])));
}

/// It is known at every width, of that formula alone, and it is not tried
/// again; without pictures it is so of each.
#[test]
fn one_that_cannot_be_drawn_is_known_and_the_other_of_the_paragraph_is_drawn() {
    let text = "above\n$$\\nosuch$$\nbetween\n$$x$$\nbelow\n\n$$y$$\n";
    let mut client = Client::of(text, Some(SMALL));
    let wrong = at(&client, "b1", "$$\\nosuch$$");
    let right = at(&client, "b1", "$$x$$");
    let gate = Gate::hold(&mut client.session);
    client.ask();
    assert!(!cannot(&client, &wrong), "not known yet");
    gate.open();
    client.finish();
    let jobs = client.states().len();
    for width in [80, 40, 41, 5, 200] {
        client.width = width;
        client.ask();
        assert!(cannot(&client, &wrong), "{width}");
        assert!(!cannot(&client, &right), "{width}");
        assert_eq!(client.known().len(), 2, "{width}");
        assert!(bitmap(&client, &wrong).is_none(), "{width}");
    }
    assert_eq!(client.states().len(), jobs, "none is tried again");
    client.reload(&format!("new\n{text}"));
    client.ask();
    let wrong = at(&client, "b1", "$$\\nosuch$$");
    assert!(cannot(&client, &wrong), "an edit beside it");
    assert_eq!(client.states().len(), jobs);
    client.show(None);
    for id in [wrong, at(&client, "b1", "$$x$$")] {
        assert!(cannot(&client, &id), "without pictures");
        assert!(bitmap(&client, &id).is_none(), "without pictures");
    }
    assert!(client.known().is_empty());
}

/// Down in its paragraph, to another one, out of a paragraph and into one: it
/// is known at once where it is now, and nowhere else.
#[test]
fn a_reload_that_moves_it_keeps_its_bitmap() {
    let mut client = Client::of("above\n$$x^2$$\nbelow\n$$y$$\n", Some(SMALL));
    client.finish();
    let jobs = client.states().len();
    let made = ["$$x^2$$", "$$y$$"].map(|tex| bitmap(&client, &at(&client, "b1", tex)).unwrap());
    for (text, places) in [
        (
            "above\nand more\n$$x^2$$\nbelow\n$$y$$\n",
            [("b1", true), ("b1", true)],
        ),
        ("$$y$$\nabove\n$$x^2$$\n", [("b1", true), ("b1", true)]),
        (
            "new\n\nabove\n$$x^2$$\n\n> $$y$$\n> below\n",
            [("b2", true), ("b3.1", true)],
        ),
        ("$$x^2$$\n\nabove\n$$y$$\n", [("b1", false), ("b2", true)]),
        (
            "above\n$$x^2$$\nbelow\n$$y$$\n",
            [("b1", true), ("b1", true)],
        ),
    ] {
        client.reload(text);
        client.ask();
        for ((block, within), (tex, made)) in places
            .into_iter()
            .zip(["$$x^2$$", "$$y$$"].iter().zip(&made))
        {
            let id = match within {
                true => at(&client, block, tex),
                false => block.into(),
            };
            let found = bitmap(&client, &id).unwrap_or_else(|| panic!("no {tex}: {text:?}"));
            assert!(Arc::ptr_eq(&found, made), "{tex}: {text:?}");
        }
        assert_eq!(client.known().len(), 2, "{text:?}");
        assert_eq!(client.states().len(), jobs, "made again: {text:?}");
    }
    // One is another, in the same place.
    client.reload("above\n$$z^3$$\nbelow\n$$y$$\n");
    let id = at(&client, "b1", "$$z^3$$");
    client.ask();
    assert!(bitmap(&client, &id).is_none(), "the old one");
    client.finish();
    let expected = [(id, "z^3", 78), (at(&client, "b1", "$$y$$"), "y", 78)];
    assert_drawn(&mut client, &expected, "edited");
}

/// Another ink and other cells, as for a block.
#[test]
fn another_look_makes_it_again() {
    let mut client = Client::of("above\n$$x^2$$\nbelow\n", Some(LARGE));
    client.finish();
    let id = at(&client, "b1", "$$x^2$$");
    let large = bitmap(&client, &id).unwrap();
    client.show(Some(SMALL));
    client.ask();
    assert!(bitmap(&client, &id).is_none());
    client.finish();
    assert_drawn(&mut client, &[(id.clone(), "x^2", 78)], "smaller cells");
    client.show(Some(look((20, 40), (1, 2, 3))));
    client.finish();
    let again = bitmap(&client, &id).unwrap();
    assert_eq!((again.cols, again.rows), (large.cols, large.rows));
    assert!(again.png != large.png, "of the old ink");
}

/// One thread is left, so one job runs at a time. The paragraph on the screen
/// is far down, and all of its formulas are in the first.
#[test]
fn those_of_a_paragraph_on_the_screen_are_drawn_first() {
    let others: Vec<_> = (0..THREADS - 1)
        .map(|n| DIAGRAM.replace("Alpha", &format!("Alpha {n}")))
        .collect();
    let mut client = Client::of(&others.join("\n"), Some(SMALL));
    let gate = Gate::hold(&mut client.session);
    assert!(client.ask().0.is_empty());
    gate.wait_for(THREADS - 1);
    client.session.hold_drawing(|| {});

    let paragraph = "above\n$$p$$\nbetween\n$$q$$\n\n";
    client.open("b.md", &format!("{}{paragraph}{}", many(150), many(150)));
    client.on_screen = vec!["b151".into()];
    assert!(client.ask().0.is_empty());
    client.wait();
    client.ask();
    let known: Vec<_> = client.known().keys().cloned().collect();
    let expected = ["$$p$$", "$$q$$"].map(|tex| at(&client, "b151", tex));
    assert_eq!(known, expected);
}
