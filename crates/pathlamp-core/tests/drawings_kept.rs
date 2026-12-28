//! The drawings of a document are made once for all who ask, until something
//! in them changes (markdown 6, many-formulas-stop-nothing): a client asks at
//! every key, and a document can have thousands of formulas.
//!
//! What is counted is how often they were made (`Session::drawings_made`), and
//! not time. That they are the right ones is `drawings_kept_props.rs`'s to say.

#![cfg(feature = "pictures")]

mod formula_pictures_common;

use formula_pictures_common::{Client, DIAGRAM, Gate, LARGE, SMALL, ids, look, many};
use pathlamp_core::PictureLook;
use pathlamp_layout::{Drawings, Glyphs, PictureSize};
use pathlamp_text::WidthOptions;
use serde_json::json;

/// Formulas as blocks, in a paragraph and in a table, and a diagram.
fn mixed() -> String {
    format!(
        "{}\nso $x_1$ and\n$$y_1$$\nis\n\n| a | $x_2$ |\n|---|---|\n| b | $x_3$ |\n\n{DIAGRAM}",
        many(5)
    )
}

/// A client of `text` that has all its drawings.
fn drawn(text: &str) -> Client {
    let mut client = Client::of(text, Some(SMALL));
    client.finish();
    client
}

/// The drawings known, and nothing else asked of the session.
fn known(client: &mut Client) -> Drawings {
    let (measured, glyphs) = (WidthOptions::default(), Glyphs::Unicode);
    let (session, document) = (&mut client.session, &client.document);
    session.known_drawings(document, client.width, measured, glyphs)
}

/// The drawings of a turn, with what is missing started.
fn ask(client: &mut Client) -> Drawings {
    let (measured, glyphs) = (WidthOptions::default(), Glyphs::Unicode);
    let (session, document) = (&mut client.session, &client.document);
    let on_screen = &client.on_screen;
    let (drawings, _) = session.drawings(document, client.width, measured, glyphs, on_screen);
    drawings
}

/// Has `change` make the drawings `most` times at the most, asked for once
/// after it, and returns them.
#[track_caller]
fn made(client: &mut Client, most: usize, change: impl FnOnce(&mut Client)) -> Drawings {
    let before = client.session.drawings_made();
    change(client);
    let drawings = ask(client);
    let made = client.session.drawings_made() - before;
    assert!(made <= most, "made {made} times and not {most}");
    drawings
}

#[test]
fn all_who_ask_are_given_the_same_drawings() {
    let mut client = drawn(&mixed());
    let first = known(&mut client);
    assert_eq!(first.len(), 10, "the premise");
    let made = client.session.drawings_made();
    for on_screen in [0..0, 1..3, 4..9] {
        client.on_screen = ids(on_screen);
        assert!(ask(&mut client).is_same(&first));
        assert!(known(&mut client).is_same(&first));
    }
    assert_eq!(client.session.drawings_made(), made, "none was made");
}

/// While the workers are held nothing comes, however often it is asked for.
#[test]
fn what_is_under_way_changes_nothing_before_it_comes() {
    let mut client = Client::of(&many(300), Some(SMALL));
    client.on_screen = ids(1..=20);
    let gate = Gate::hold(&mut client.session);
    let first = ask(&mut client);
    let made = client.session.drawings_made();
    for _ in 0..5 {
        assert!(ask(&mut client).is_same(&first));
        assert!(known(&mut client).is_same(&first));
    }
    assert_eq!(client.session.drawings_made(), made);
    gate.open();
}

/// Four jobs, of diagrams and of formulas, that have all ended when the
/// client asks again.
#[test]
fn the_jobs_that_have_ended_together_have_the_drawings_made_once() {
    let diagram = |n: usize| DIAGRAM.replace("Alpha", &format!("Alpha{n}"));
    let text = format!("{}{}\n{}", many(3), diagram(1), diagram(2));
    let mut client = Client::of(&text, Some(SMALL));
    client.on_screen = ids(1..=1);
    let gate = Gate::hold(&mut client.session);
    ask(&mut client);
    assert_eq!(client.running(), 4, "the premise");
    gate.open();
    while client.running() > 0 {
        client.wait();
    }
    let drawings = made(&mut client, 1, |_| {});
    assert_eq!(drawings.len(), 5);
    let again = made(&mut client, 0, |_| {});
    assert!(again.is_same(&drawings));
}

#[test]
fn what_is_told_again_as_it_is_makes_none() {
    let mut client = drawn(&mixed());
    let first = known(&mut client);
    let same = made(&mut client, 0, |client| {
        client.show(Some(SMALL));
        let draw = json!({"name": "view.draw", "value": true});
        client.session.dispatch("config.set", draw).unwrap();
        client.session.dispatch("doc.blocks", json!({})).unwrap();
        client.session.collect_jobs();
    });
    assert!(same.is_same(&first));
}

/// The drawings of the one are not those of the other.
#[test]
fn a_document_come_back_to_has_the_drawings_it_had() {
    let mut client = drawn(&mixed());
    let first = known(&mut client);
    let before = client.document.clone();
    client.open("b.md", &many(3));
    client.finish();
    let other = known(&mut client);
    assert_eq!(other.len(), 3);
    let there = std::mem::replace(&mut client.document, before);
    let back = made(&mut client, 0, |_| {});
    assert!(back.is_same(&first));
    client.document = there;
    assert!(known(&mut client).is_same(&other));
}

/// Each change makes them once, and the client is given others.
#[test]
fn a_change_has_the_drawings_made_once() {
    let mut client = drawn(&mixed());
    let first = known(&mut client);
    let narrow = made(&mut client, 1, |client| client.width = 14);
    assert!(!narrow.is_same(&first));
    let large = made(&mut client, 1, |client| client.show(Some(LARGE)));
    assert!(!large.is_same(&narrow));
    client.finish();
    let large = known(&mut client);
    let less = made(&mut client, 1, |client| client.reload(&many(2)));
    assert!(!less.is_same(&large));
    assert_eq!(less.len(), 2);
}

/// The sizes are the same in another ink, so the text need not be laid out
/// again; only the bitmaps are made.
#[test]
fn another_ink_has_the_drawings_made_no_more_than_once_for_each_job() {
    const OTHER: PictureLook = look((9, 17), (1, 2, 3));
    let mut client = drawn(&many(20));
    let first = known(&mut client);
    client.on_screen = ids(1..=20);
    let shown = made(&mut client, 1, |client| client.show(Some(OTHER)));
    assert_eq!(shown, first);
    while client.running() > 0 {
        client.wait();
    }
    assert_eq!(made(&mut client, 1, |_| {}), first);
    assert!(client.bitmap("b20").is_some());
}

/// A test that compares them asks for them as they would be made: that is no
/// making of the session's, and changes nothing.
#[test]
fn the_drawings_made_anew_are_equal_and_not_counted() {
    let mut client = drawn(&mixed());
    let first = known(&mut client);
    let made = client.session.drawings_made();
    let anew = client.session.drawings_anew(&client.document);
    assert_eq!(anew, first);
    assert!(!anew.is_same(&first));
    assert!(known(&mut client).is_same(&first));
    assert_eq!(client.session.drawings_made(), made);
}

// ---- What is seldom, and has to be seen too ----

#[track_caller]
fn assert_anew(client: &mut Client, count: usize, what: &str) {
    let known = known(client);
    let anew = client.session.drawings_anew(&client.document);
    assert_eq!(known, anew, "{what}");
    assert_eq!(known.len(), count, "{what}");
}

/// The size of a formula whose bitmap was dropped stays, but not when the job
/// that was to make it again was cancelled; and another ink is a new start.
#[test]
fn an_ink_after_a_job_that_was_cancelled_brings_the_sizes_back() {
    let mut client = drawn(&many(3));
    client.on_screen = ids(1..=3);
    let gate = Gate::hold(&mut client.session);
    client.show(Some(look((9, 17), (1, 2, 3))));
    ask(&mut client);
    assert_anew(&mut client, 3, "the bitmaps are under way");
    let jobs = client.session.jobs_as_known();
    let (job, ..) = jobs.last().expect("one was started");
    let job = json!({ "job": job });
    client.session.dispatch("job.cancel", job).unwrap();
    ask(&mut client);
    assert_anew(&mut client, 0, "the job was cancelled");
    client.show(Some(look((9, 17), (3, 2, 1))));
    assert_anew(&mut client, 3, "another ink");
    gate.open();
}

/// A test sets others while the document is shown, and a caller that shows
/// text is given none of them.
#[test]
fn the_pictures_of_a_test_are_those_it_gave_last() {
    let mut client = drawn(&mixed());
    let size = |cols| Some(PictureSize { cols, rows: 1 });
    let mut before = known(&mut client);
    for cols in [3, 4] {
        client.session.set_pictures(move |_| size(cols));
        assert_anew(&mut client, 7, "in rooms, with the diagram");
        let now = known(&mut client);
        assert_ne!(now, before);
        before = now;
    }
    for cols in [3, 4] {
        client.session.set_pictures_in_lines(move |_| size(cols));
        assert_anew(&mut client, 10, "in lines too");
        let now = known(&mut client);
        assert_ne!(now, before);
        before = now;
    }
    let (measured, glyphs) = (WidthOptions::default(), Glyphs::Unicode);
    let (session, document) = (&mut client.session, &client.document);
    let text = session.all_drawings(document, client.width, measured, glyphs);
    assert_eq!(text.len(), 1, "the diagram");
    assert_anew(&mut client, 10, "after a caller that shows text");
    client.session.set_pictures(|_| None);
    client.session.set_pictures_in_lines(|_| None);
    assert_anew(&mut client, 1, "taken away");
}
