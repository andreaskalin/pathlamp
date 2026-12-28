//! How long the bitmap of a formula within a line of text is kept (markdown 6,
//! inline-formulas): over a reload, not for another colour or another cell,
//! and within the limit in bytes that a document's pictures have.

#![cfg(feature = "pictures")]

mod formula_lines_common;
mod formula_pictures_common;

use std::sync::Arc;

use formula_lines_common::{all, ask, assert_lines, at, bitmap, cannot, line};
use formula_pictures_common::{Client, Gate, LARGE, SMALL, look};
use pathlamp_core::jobs::State;
use pathlamp_layout::{Drawings, DrawnId};

// ---- A reload ----

/// Moved in its line, into a heading, a table and other dollar signs, it is
/// known at once where it is now, and nowhere else.
#[test]
fn a_reload_keeps_the_bitmaps_of_those_that_are_still_there() {
    let mut client = Client::of("so $x^2$ and $y$\n", Some(SMALL));
    client.finish();
    let made = ["$x^2$", "$y$"].map(|tex| bitmap(&client, &at(&client, "b1", tex)).unwrap());
    let jobs = client.states().len();
    for (text, places) in [
        ("and so $x^2$ and\n$y$\n", [("b1", "$x^2$"), ("b1", "$y$")]),
        ("*$y$* or $x^2$\n", [("b1", "$x^2$"), ("b1", "$y$")]),
        (
            "# On $x^2$\n\n| a |\n|---|\n| $y$ |\n",
            [("b1", "$x^2$"), ("b2", "$y$")],
        ),
        (
            "- so $$x^2$$.\n\n> $y$\n",
            [("b1.1.1", "$$x^2$$"), ("b2.1", "$y$")],
        ),
    ] {
        client.reload(text);
        client.ask();
        assert_eq!(client.known().len(), 2, "{text:?}");
        for ((block, source), made) in places.into_iter().zip(&made) {
            let found = bitmap(&client, &at(&client, block, source));
            let found = found.unwrap_or_else(|| panic!("no {source}: {text:?}"));
            assert!(Arc::ptr_eq(&found, made), "{source}: {text:?}");
        }
        assert_eq!(client.states().len(), jobs, "made again: {text:?}");
    }
    // One is another, in the same place, and one has a block of its own now.
    client.reload("so $z^2$\n\n$$y$$\n");
    client.ask();
    let other = at(&client, "b1", "$z^2$");
    assert!(bitmap(&client, &other).is_none(), "the old one");
    assert!(client.bitmap("b2").is_none(), "that of a line in a block");
    client.finish();
    assert!(*bitmap(&client, &other).unwrap() == line("z^2", SMALL));
    client.assert_right();
}

#[test]
fn a_reload_cancels_the_jobs_of_those_that_are_gone() {
    let text: String = (1..=50).map(|n| format!("so $x_{{{n}}}$\n\n")).collect();
    let mut client = Client::of(&text, Some(SMALL));
    let gate = Gate::hold(&mut client.session);
    client.on_screen = vec!["b1".into()];
    client.ask();
    assert_eq!(client.states(), [State::Running; 2]);
    client.reload("so $new$\n");
    assert_eq!(client.states(), [State::Cancelled; 2]);
    gate.open();
    client.turn_until(|drawn| drawn.len() == 1);
    let id = at(&client, "b1", "$new$");
    assert_lines(&mut client, SMALL, &[(id, "new")], "the new one");
}

// ---- Another colour, another cell ----

/// The place of each stays, blank, for another colour: no text moves.
#[test]
fn another_colour_or_cell_makes_new_bitmaps_and_none_of_the_old_is_given() {
    let text = "so $x^2$ and\n\n| $y$ |\n|---|\n";
    for other in [
        look((9, 17), (1, 2, 3)),
        look((10, 17), (220, 220, 220)),
        LARGE,
    ] {
        let mut client = Client::of(text, Some(SMALL));
        client.finish();
        let expected = [("b1", "x^2"), ("b2", "y")];
        let expected = expected.map(|(block, tex)| (at(&client, block, &format!("${tex}$")), tex));
        let sizes = client.known();
        for look in [other, SMALL] {
            client.show(Some(look));
            let known = known(&mut client);
            if other.cell == SMALL.cell {
                assert_eq!(known, sizes, "{look:?}");
            } else {
                assert!(known.is_empty(), "{look:?}: {known:?}");
            }
            for (id, _) in &expected {
                assert!(bitmap(&client, id).is_none(), "of the old: {look:?}");
                assert!(!cannot(&client, id), "{look:?}");
            }
            finish(&mut client);
            assert_lines(&mut client, look, &expected, &format!("{look:?}"));
        }
    }
}

/// [`Client::known`] for formulas whose bitmap may be gone.
fn known(client: &mut Client) -> Drawings {
    use pathlamp_layout::Glyphs;
    use pathlamp_text::WidthOptions;
    let (measured, glyphs) = (WidthOptions::default(), Glyphs::Unicode);
    let (session, document) = (&mut client.session, &client.document);
    session.known_drawings(document, client.width, measured, glyphs)
}

/// Turns until nothing is started any more.
#[track_caller]
fn finish(client: &mut Client) -> Drawings {
    for _ in 0..60 {
        let (drawn, news) = ask(client);
        if client.running() > 0 {
            client.wait();
        } else if !news {
            return drawn;
        }
    }
    panic!("it goes on and on");
}

// ---- The limit in bytes ----

/// `count` formulas, one to a block: in a sentence, a heading and a list by
/// turns.
fn some(count: usize) -> String {
    let one = |n: usize| match n % 3 {
        0 => format!("# On $x_{{{n}}} + y$\n\n"),
        1 => format!("so $x_{{{n}}} + y$ is\n\n"),
        _ => format!("> so $x_{{{n}}} + y$ is\n\n"),
    };
    (1..=count).map(one).collect()
}

/// The places among all formulas, from 1, of those whose bitmap is there, and
/// the bytes of all of them that are not of the blocks `on`.
fn there(client: &Client, on: &[String]) -> (Vec<usize>, usize) {
    let mut bytes = 0;
    let mut places = Vec::new();
    for (n, (id, _)) in all(client).iter().enumerate() {
        if let Some(bitmap) = bitmap(client, id) {
            places.push(n + 1);
            let top = |block: &str| block.split('.').next().unwrap().to_owned();
            if !on.contains(&top(&id.block)) {
                bytes += bitmap.png.len();
            }
        }
    }
    (places, bytes)
}

fn blocks(numbers: std::ops::RangeInclusive<usize>) -> Vec<String> {
    numbers.map(|n| format!("b{n}")).collect()
}

/// Those on the screen are there, and the nearest of the others as far as the
/// limit goes. A dropped one keeps its place in the text, and comes back.
#[test]
fn over_the_limit_the_nearest_to_the_screen_are_kept_and_the_sizes_of_all_drawn() {
    let limit = line("x_{45} + y", SMALL).png.len() * 12;
    let mut client = Client::of(&some(90), Some(SMALL));
    client.session.limit_pictures(limit);
    // Of a quote the paragraph in it is on the screen.
    client.on_screen = blocks(40..=44);
    client.on_screen.extend(["b41.1".into(), "b44.1".into()]);
    let sizes = finish(&mut client);
    let (places, bytes) = there(&client, &client.on_screen);
    assert!(bytes <= limit, "{bytes} bytes");
    let (first, last) = (places[0], *places.last().unwrap());
    assert_eq!(places.len(), last + 1 - first, "with gaps: {places:?}");
    assert!((40 - first).abs_diff(last - 44) <= 1, "{first} to {last}");
    assert!(40 - first > 2, "the premise: {first} to {last}");
    assert!(sizes.len() > places.len(), "the sizes stay");

    let dropped = |id: &&DrawnId| bitmap(&client, id).is_none();
    let id = sizes.keys().find(dropped).unwrap().clone();
    assert!(!cannot(&client, &id));
    client.on_screen = vec![id.block.clone()];
    let (drawn, news) = ask(&mut client);
    assert!(news && drawn == sizes, "begun, and nothing moves");
    let drawn = finish(&mut client);
    assert!(sizes.iter().all(|(id, size)| drawn.get(id) == Some(size)));
    assert!(bitmap(&client, &id).is_some());
    let jobs = client.states().len();
    for _ in 0..3 {
        assert!(!ask(&mut client).1);
    }
    assert_eq!(client.states().len(), jobs, "it is at rest");
}

#[test]
fn what_is_on_the_screen_is_there_however_low_the_limit_is() {
    let mut client = Client::of(&some(60), Some(SMALL));
    client.session.limit_pictures(0);
    client.on_screen = blocks(30..=31);
    finish(&mut client);
    assert_eq!(there(&client, &[]).0, [30, 31]);
}
