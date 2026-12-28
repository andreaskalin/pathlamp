//! What is made again, and what is not lost while other work ends (markdown 6,
//! formula-bitmaps).

#![cfg(feature = "pictures")]

mod formula_pictures_common;

use std::sync::Arc;

use formula_pictures_common::{Client, Gate, SMALL, ids, look, many};
use pathlamp_layout::{Drawings, Glyphs};
use pathlamp_text::WidthOptions;
use serde_json::json;

/// It is made smaller for each of three widths; that of a width passed on the
/// way comes when the client is back at another.
#[test]
fn the_picture_on_the_screen_is_kept_when_one_for_another_width_comes() {
    let mut client = Client::of("$$\n\\rule{50em}{1em}\n$$\n", Some(SMALL));
    for width in [80, 75] {
        client.width = width;
        client.finish();
    }
    client.width = 80;
    assert_eq!(client.ask().0.len(), 1);
    let shown = client.bitmap("b1").unwrap();
    let gate = Gate::hold(&mut client.session);
    client.width = 70;
    client.ask();
    client.width = 80;
    assert_eq!(client.ask().0.len(), 1);
    gate.open();
    client.wait();
    assert_eq!(client.ask().0.len(), 1, "dropped");
    assert!(Arc::ptr_eq(&shown, &client.bitmap("b1").unwrap()));
}

#[test]
fn a_reload_forgets_that_a_job_was_cancelled() {
    let mut client = Client::of(&many(30), Some(SMALL));
    let gate = Gate::hold(&mut client.session);
    client.ask();
    let cancel = json!({"job": "j1"});
    client.session.dispatch("job.cancel", cancel).unwrap();
    gate.open();
    client.finish();
    assert!(client.drawn().is_empty(), "not started again");
    client.width = 60;
    client.finish();
    assert!(client.drawn().is_empty(), "nor at another width");
    client.reload(&format!("{}\ntext\n", many(30)));
    client.finish();
    assert_eq!(client.drawn().len(), 30);
    client.assert_right();
}

/// A turn, as [`Client::ask`], for formulas whose room may be empty.
fn ask(client: &mut Client) -> (Drawings, bool) {
    let (measured, glyphs) = (WidthOptions::default(), Glyphs::Unicode);
    let (session, document) = (&mut client.session, &client.document);
    session.drawings(document, client.width, measured, glyphs, &client.on_screen)
}

/// Cancels the job that was started last.
fn cancel_the_last(client: &mut Client) {
    let job = format!("j{}", client.states().len());
    let cancel = json!({"job": job});
    client.session.dispatch("job.cancel", cancel).unwrap();
}

/// Its room would be empty for good: it is its source, until a reload or
/// another look.
#[test]
fn a_dropped_picture_whose_job_is_cancelled_is_its_source() {
    for reloads in [true, false] {
        let mut client = Client::of(&many(3), Some(SMALL));
        client.finish();
        let sizes = client.known();
        let gate = Gate::hold(&mut client.session);
        client.show(Some(look((9, 17), (1, 2, 3))));
        assert_eq!(ask(&mut client), (sizes.clone(), true));
        cancel_the_last(&mut client);
        let (drawn, news) = ask(&mut client);
        assert!(drawn.is_empty() && news, "{news}, {drawn:?}");
        assert_eq!(client.cannot(&["b1", "b2", "b3"]), [true; 3]);
        gate.open();
        let jobs = client.states().len();
        client.finish();
        assert!(client.drawn().is_empty());
        assert_eq!(client.states().len(), jobs, "started again");
        if reloads {
            client.reload(&format!("{}\ntext\n", many(3)));
        } else {
            client.show(Some(SMALL));
        }
        while client.running() > 0 || ask(&mut client).1 {
            if client.running() > 0 {
                client.wait();
            }
        }
        client.assert_right();
        assert_eq!(client.known(), sizes);
        assert_eq!(client.cannot(&["b1", "b2", "b3"]), [false; 3]);
    }
}

/// The job for another width was cancelled. Its picture for this one is shown,
/// and is made again like any other when it was dropped.
#[test]
fn a_picture_that_is_there_is_shown_though_a_job_of_its_formula_was_cancelled() {
    let mut client = Client::of("$$\n\\rule{50em}{1em}\n$$\n", Some(SMALL));
    client.finish();
    let sizes = client.known();
    let gate = Gate::hold(&mut client.session);
    client.width = 70;
    client.ask();
    cancel_the_last(&mut client);
    assert!(client.ask().0.is_empty());
    gate.open();
    client.width = 80;
    assert_eq!(client.ask().0, sizes);
    assert_eq!(client.cannot(&["b1"]), [false]);
    client.session.limit_pictures(0);
    for _ in 0..2 {
        assert_eq!(ask(&mut client).0, sizes, "its size stays");
        assert!(client.bitmap("b1").is_none(), "dropped");
    }
    client.on_screen = ids(1..=1);
    assert_eq!(ask(&mut client), (sizes, true));
    while client.running() > 0 {
        client.wait();
    }
    client.finish();
    client.assert_right();
}
