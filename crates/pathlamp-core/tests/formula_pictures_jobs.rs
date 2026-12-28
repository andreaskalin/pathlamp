//! The jobs that draw formulas beforehand, and what ends them (markdown 6,
//! formula-bitmaps).

#![cfg(feature = "pictures")]

mod formula_pictures_common;

use formula_pictures_common::{Client, Gate, LARGE, SMALL, ids, look, many};
use pathlamp_core::jobs::State;

#[test]
fn the_jobs_for_another_ink_or_cell_or_for_none_are_cancelled() {
    for other in [Some(look((9, 17), (1, 2, 3))), Some(LARGE), None] {
        let mut client = Client::of(&many(50), Some(SMALL));
        let gate = Gate::hold(&mut client.session);
        client.on_screen = ids(1..=5);
        client.ask();
        assert_eq!(client.states(), [State::Running; 2]);
        client.show(other);
        assert_eq!(client.states(), [State::Cancelled; 2], "{other:?}");
        gate.open();
    }
}

/// More at a time would be no fewer layouts, and would keep the diagrams from
/// their threads.
#[test]
fn one_job_at_a_time_draws_what_is_not_on_the_screen() {
    let mut client = Client::of(&many(250), Some(SMALL));
    let _gate = Gate::hold(&mut client.session);
    for _ in 0..3 {
        client.ask();
        assert_eq!(client.states().len(), 1);
    }
    client.on_screen = ids(200..=205);
    for _ in 0..3 {
        client.ask();
        assert_eq!(client.states().len(), 2, "that of the screen");
    }
}

/// It has the nearest hundred: what comes on the screen beyond them does not
/// wait for it.
#[test]
fn a_job_of_what_is_not_on_the_screen_has_a_hundred_formulas_at_the_most() {
    for (on_screen, jobs) in [(91..=100, 1), (101..=110, 2)] {
        let mut client = Client::of(&many(250), Some(SMALL));
        let _gate = Gate::hold(&mut client.session);
        client.ask();
        assert_eq!(client.states().len(), 1);
        client.on_screen = ids(on_screen.clone());
        client.ask();
        assert_eq!(client.states().len(), jobs, "{on_screen:?}");
    }
}

/// The document that the client still shows has another formula at that id.
#[test]
fn a_document_of_another_revision_is_given_no_bitmap() {
    let mut client = Client::of("$$a$$\n\n$$b$$\n", Some(SMALL));
    client.finish();
    let before = client.document.clone();
    client.reload("$$b$$\n\n$$a$$\n");
    client.finish();
    let bitmap = |document| client.session.bitmap(document, &"b1".into());
    assert!(bitmap(&client.document).is_some());
    assert!(bitmap(&before).is_none());
}
