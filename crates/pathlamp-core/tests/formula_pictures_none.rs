//! Where there are no pictures (markdown 6, formula-bitmaps): a session that is
//! never told what they are for, in every build, and a client that asks for
//! them in a build without the feature `pictures`.

mod formula_lines_common;
mod formula_pictures_common;

use formula_lines_common::{all, bitmap, cannot};
use formula_pictures_common::{Client, everywhere};
#[cfg(not(feature = "pictures"))]
use formula_pictures_common::{DIAGRAM, SMALL};
use pathlamp_core::jobs::State;
use pathlamp_layout::Glyphs;
use pathlamp_text::WidthOptions;

/// `all_drawings` is for a caller that shows text (`pathlamp render`), whose
/// session is never told what pictures are for.
#[test]
fn all_drawings_of_a_session_without_pictures_are_the_diagrams() {
    let mut client = Client::of(&everywhere(), None);
    let (measured, glyphs) = (WidthOptions::default(), Glyphs::Unicode);
    let session = &mut client.session;
    let drawn = session.all_drawings(&client.document, 80, measured, glyphs);
    let found: Vec<_> = drawn.keys().map(|id| id.block.as_str()).collect();
    assert_eq!(found, ["b2"]);
    assert_eq!(client.states(), [State::Done]);
}

#[cfg(not(feature = "pictures"))]
#[test]
fn a_client_that_asks_for_pictures_is_given_none() {
    let mut client = Client::of("$$x$$\n\n```math\ny\n```\n", Some(SMALL));
    client.finish();
    assert!(client.ask().0.is_empty());
    assert_eq!(client.cannot(&["b1", "b2"]), [true; 2]);
    assert!(client.states().is_empty());
}

#[cfg(not(feature = "pictures"))]
#[test]
fn it_is_given_its_diagrams() {
    let mut client = Client::of(&format!("$$x$$\n\n{DIAGRAM}"), Some(SMALL));
    client.turn_until(|drawn| drawn.contains_key(&"b2".into()));
    assert_eq!(client.known().len(), 1);
    assert_eq!(client.states(), [State::Done]);
}

const IN_LINES: &str = "so $x$ is\n\n# Of $$y$$.\n\n| $z$ |\n|---|\n";

/// None of them has a picture, which is known from the start.
fn assert_none_in_lines(client: &mut Client) {
    client.finish();
    assert!(client.known().is_empty());
    let there = all(client);
    assert_eq!(there.len(), 3, "the premise");
    for (id, source) in there {
        assert!(cannot(client, &id), "{source}");
        assert!(bitmap(client, &id).is_none(), "{source}");
    }
    let (measured, glyphs) = (WidthOptions::default(), Glyphs::Unicode);
    let session = &mut client.session;
    let drawn = session.all_drawings(&client.document, 80, measured, glyphs);
    assert!(drawn.is_empty());
    assert!(client.states().is_empty());
}

#[test]
fn the_formulas_within_lines_have_none_without_pictures() {
    assert_none_in_lines(&mut Client::of(IN_LINES, None));
}

#[cfg(not(feature = "pictures"))]
#[test]
fn a_client_that_asks_for_pictures_is_given_none_within_lines() {
    assert_none_in_lines(&mut Client::of(IN_LINES, Some(SMALL)));
}
