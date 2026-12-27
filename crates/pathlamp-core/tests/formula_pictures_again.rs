//! What is made again, and what is not lost while other work ends (markdown 6,
//! formula-bitmaps).

#![cfg(feature = "pictures")]

mod formula_pictures_common;

use std::sync::Arc;

use formula_pictures_common::{Client, Gate, SMALL, many};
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
