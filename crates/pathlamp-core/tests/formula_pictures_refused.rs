//! The formulas that have no bitmap (markdown 6, formula-bitmaps): those that
//! cannot be drawn, which is known at every width, and all of them for a client
//! that shows none.

#![cfg(feature = "pictures")]

mod formula_pictures_common;

use formula_pictures_common::{Client, Gate, LARGE, SMALL, everywhere, many};
use serde_json::json;

/// Over the limit in cells of any size, wrong, and one that is drawn.
const WRONG: &str = "$$\n\\rule{1em}{990em}\n$$\n\n$$\n\\nosuch\n$$\n\n$$x$$\n";

#[test]
fn a_formula_that_cannot_be_drawn_is_known_to_be_so_at_every_width() {
    let ids = ["b1", "b2", "b3"];
    let mut client = Client::of(WRONG, Some(SMALL));
    let gate = Gate::hold(&mut client.session);
    client.ask();
    assert_eq!(client.cannot(&ids), [false; 3], "not known yet");
    gate.open();
    client.finish();
    let jobs = client.states().len();
    for width in [80, 40, 41, 5, 200] {
        client.width = width;
        assert_eq!(client.cannot(&ids), [true, true, false], "{width}");
        assert_eq!(client.ask().0.len(), 1, "{width}");
        assert_eq!(client.cannot(&ids), [true, true, false], "{width}");
    }
    assert_eq!(client.states().len(), jobs, "none is tried again");
    // An edit elsewhere does not make it unknown.
    client.reload(&format!("{WRONG}\ntext\n"));
    client.ask();
    assert_eq!(client.cannot(&ids), [true, true, false]);
    assert_eq!(client.states().len(), jobs);
}

#[test]
fn a_formula_that_is_too_large_in_one_cell_is_drawn_in_a_smaller() {
    // 8,600 pixels high, and 3,700.
    let mut client = Client::of("$$\n\\rule{1em}{230em}\n$$\n", Some(LARGE));
    client.finish();
    assert_eq!(client.cannot(&["b1"]), [true]);
    assert!(client.drawn().is_empty());
    client.show(Some(SMALL));
    client.finish();
    assert_eq!(client.cannot(&["b1"]), [false]);
    assert_eq!(client.drawn(), ["b1"]);
    client.assert_right();
}

// ---- Off ----

#[test]
fn a_client_without_pictures_has_none_and_starts_nothing_for_them() {
    let mut client = Client::of(WRONG, Some(SMALL));
    client.finish();
    let jobs = client.states().len();
    assert_eq!(client.drawn(), ["b3"]);
    client.show(None);
    assert!(client.bitmap("b3").is_none());
    assert!(client.ask().0.is_empty());
    assert_eq!(client.cannot(&["b1", "b2", "b3"]), [true; 3]);
    client.reload(&many(5));
    client.finish();
    assert_eq!(client.states().len(), jobs);
    client.show(Some(SMALL));
    client.finish();
    assert_eq!(client.drawn().len(), 5);
}

#[test]
fn nothing_is_drawn_while_view_draw_is_off() {
    let mut client = Client::of(&everywhere(), Some(SMALL));
    let set = |client: &mut Client, on: bool| {
        let params = json!({"name": "view.draw", "value": on});
        client.session.dispatch("config.set", params).unwrap();
    };
    set(&mut client, false);
    for _ in 0..3 {
        assert!(client.ask().0.is_empty());
    }
    assert!(client.states().is_empty());
    set(&mut client, true);
    client.finish();
    assert_eq!(client.drawn().len(), 5);
    client.assert_right();
}
