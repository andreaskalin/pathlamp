//! The pictures that are kept for a document have a limit in bytes (markdown
//! 6, formula-bitmaps): those on the screen are always there, of the others
//! the nearest, and the size of one that was dropped stays known.
//!
//! The limit is that of a test, some twenty small formulas.

#![cfg(feature = "pictures")]

mod formula_pictures_common;

use formula_pictures_common::{Client, SMALL, formulas, ids, look, many};
use pathlamp_layout::{Drawing, Drawings, Glyphs};
use pathlamp_text::WidthOptions;

const LIMIT: usize = 20_000;

fn limited(text: &str, limit: usize, on_screen: &[String]) -> Client {
    let mut client = Client::of(text, Some(SMALL));
    client.session.limit_pictures(limit);
    client.on_screen = on_screen.to_vec();
    client
}

/// A turn, as [`Client::ask`], for formulas whose room may be empty.
fn ask(client: &mut Client) -> (Drawings, bool) {
    let (measured, glyphs) = (WidthOptions::default(), Glyphs::Unicode);
    let (session, document) = (&mut client.session, &client.document);
    let given = session.drawings(document, client.width, measured, glyphs, &client.on_screen);
    assert!(beside_the_screen(client) <= LIMIT, "over the limit");
    given
}

/// Turns until nothing is started any more. What is on the screen is there
/// then.
#[track_caller]
fn finish(client: &mut Client) -> Drawings {
    for _ in 0..60 {
        let (drawn, news) = ask(client);
        if client.running() > 0 {
            client.wait();
        } else if !news {
            for id in &client.on_screen {
                let is_formula = formulas(&client.document.blocks).iter().any(|f| f.0 == *id);
                assert!(!is_formula || client.bitmap(id).is_some(), "{id} is empty");
            }
            return drawn;
        }
    }
    panic!("it goes on and on");
}

/// The bytes of the pictures of the formulas that are not on the screen.
fn beside_the_screen(client: &Client) -> usize {
    let there = there(client).into_iter();
    let beside = there.filter(|id| !client.on_screen.contains(id));
    beside.map(|id| client.bitmap(&id).unwrap().png.len()).sum()
}

/// The formulas whose bitmap is there.
fn there(client: &Client) -> Vec<String> {
    let all = formulas(&client.document.blocks).into_iter();
    let ids = all.map(|(id, _)| id);
    ids.filter(|id| client.bitmap(id).is_some()).collect()
}

/// The place of the first and of the last formula that is there, between which
/// all are.
#[track_caller]
fn around(client: &Client) -> (usize, usize) {
    let there = there(client);
    let all = formulas(&client.document.blocks);
    let place = |id: &String| all.iter().position(|(of, _)| of == id).unwrap() + 1;
    let (first, last) = (place(&there[0]), place(there.last().unwrap()));
    assert_eq!(there.len(), last + 1 - first, "with gaps: {there:?}");
    (first, last)
}

/// A dropped one: its size is known.
fn dropped(client: &Client, drawn: &Drawings) -> Vec<String> {
    let there = there(client);
    let known = drawn.keys().map(|id| id.block.clone());
    known.filter(|id| !there.contains(id)).collect()
}

#[test]
fn over_the_limit_the_nearest_to_the_screen_are_kept() {
    let mut client = limited(&many(90), LIMIT, &ids(40..=44));
    let drawn = finish(&mut client);
    let (first, last) = around(&client);
    let (before, after) = (40 - first, last - 44);
    assert!(before.abs_diff(after) <= 1, "{first} to {last}");
    assert!(before > 3, "the premise: {first} to {last}");
    assert!(!dropped(&client, &drawn).is_empty(), "the sizes stay");
}

/// The place of the screen is known when no formula is on it, and `b9` is
/// before `b10`.
#[test]
fn the_nearest_are_found_from_a_screen_of_text() {
    let one = |n: usize| format!("$$\n\\frac{{a_{{{n}}} + b}}{{c}}\n$$\n\ntext\n\n");
    let text: String = (1..=90).map(one).collect();
    let mut client = limited(&text, LIMIT / 2, &ids([100]));
    finish(&mut client);
    let (first, last) = around(&client);
    // The fiftieth is before that text, the next after it.
    assert!((51 - first).abs_diff(last - 50) <= 1, "{first} to {last}");
}

/// A dropped one comes back when it is on the screen: its place is there the
/// whole time, and that it came is news.
#[test]
fn a_dropped_picture_comes_back_on_the_screen_and_nothing_moves() {
    let mut client = limited(&many(90), LIMIT, &ids(40..=44));
    let sizes = finish(&mut client);
    let id = dropped(&client, &sizes).pop().expect("one was dropped");
    client.on_screen = vec![id.clone()];
    let (drawn, news) = ask(&mut client);
    assert!(news && drawn == sizes, "begun");
    assert!(client.bitmap(&id).is_none());
    client.wait();
    let (drawn, news) = ask(&mut client);
    assert!(news && drawn == sizes, "come");
    let bitmap = client.bitmap(&id).unwrap();
    let Drawing::Picture(size) = drawn[&id.as_str().into()] else {
        panic!("a formula is a picture");
    };
    assert_eq!((size.cols, size.rows), (bitmap.cols, bitmap.rows));
}

/// Each stop comes to rest, and the sizes that are known are never fewer.
#[test]
fn a_walk_through_the_document_draws_what_is_on_the_screen_and_no_more() {
    let mut client = limited(&many(300), LIMIT, &ids(1..=5));
    let mut known = finish(&mut client);
    assert!(
        known.len() < 200,
        "all are drawn beforehand: {}",
        known.len()
    );
    for first in [100, 290, 200, 1, 150] {
        client.on_screen = ids(first..=first + 4);
        let drawn = finish(&mut client);
        assert!(known.iter().all(|(id, size)| drawn.get(id) == Some(size)));
        assert!(drawn.len() <= known.len() + 5, "drawn beforehand");
        known = drawn;
        let jobs = client.states().len();
        for _ in 0..3 {
            assert!(!ask(&mut client).1);
        }
        assert_eq!(client.states().len(), jobs);
    }
}

#[test]
fn what_is_on_the_screen_is_there_however_low_the_limit_is() {
    let mut client = limited(&many(60), 0, &ids(20..=30));
    for _ in 0..60 {
        let (measured, glyphs) = (WidthOptions::default(), Glyphs::Unicode);
        let (session, on) = (&mut client.session, &client.on_screen);
        let (_, news) = session.drawings(&client.document, 80, measured, glyphs, on);
        if client.running() > 0 {
            client.wait();
        } else if !news {
            break;
        }
    }
    assert_eq!(there(&client), ids(20..=30));
}

/// Those made for another width go first: they are shown nowhere.
#[test]
fn what_another_width_had_gives_way() {
    let one = |n: usize| format!("$$\n\\rule{{50em}}{{1em}} {n}\n$$\n\n");
    let text: String = (10..20).map(one).collect();
    let mut client = limited(&text, usize::MAX, &[]);
    client.finish();
    let all: usize = beside_the_screen(&client);
    let limit = all * 3 / 2;
    let mut client = Client::of(&text, Some(SMALL));
    client.session.limit_pictures(limit);
    for width in [80, 75, 80, 70] {
        client.width = width;
        client.finish();
        assert_eq!(there(&client).len(), 10, "{width}");
        client.assert_right();
    }
}

#[test]
fn a_reload_to_less_draws_the_rest_beforehand_again() {
    let mut client = limited(&many(90), LIMIT, &ids(80..=84));
    finish(&mut client);
    assert!(client.bitmap("b1").is_none(), "the premise");
    let jobs = client.states().len();
    client.reload(&format!("{}\ntext\n", many(90)));
    finish(&mut client);
    assert_eq!(client.states().len(), jobs, "an edit elsewhere begins none");
    client.reload(&many(8));
    client.on_screen = Vec::new();
    finish(&mut client);
    assert_eq!(there(&client), ids(1..=8));
}

/// The limit is one of its own for the new pictures.
#[test]
fn another_ink_over_the_limit_comes_to_rest_with_the_sizes_there_were() {
    let mut client = limited(&many(90), LIMIT, &ids(40..=44));
    let sizes = finish(&mut client);
    client.show(Some(look((9, 17), (1, 2, 3))));
    let drawn = finish(&mut client);
    assert!(sizes.iter().all(|(id, size)| drawn.get(id) == Some(size)));
    let (first, last) = around(&client);
    assert!(first < 40 && last > 44, "{first} to {last}");
}
