//! No bitmap is made of a formula that keeps its source within its text
//! (markdown 6, formula-in-a-paragraph), nor of any while nothing is drawn.

#![cfg(feature = "pictures")]

mod formula_pictures_common;

use formula_pictures_common::{Client, SMALL};
use serde_json::json;

/// What the layout has no room for: a formula beside text on its line or in
/// other markup, in a heading and in a table, and one in other marks.
#[test]
fn a_formula_that_is_not_on_lines_of_its_own_is_not_drawn() {
    for text in [
        "above\nso $$x$$\nbelow\n",
        "above\n$$x$$.\nbelow\n",
        "above\n$$x$$ $$y$$\nbelow\n",
        "*above\n$$x$$\nbelow*\n",
        "above\n[$$x$$](u)\nbelow\n",
        "above\n$$x$$\n---\n",
        "| a |\n|---|\n| $$x$$ |\n",
        "above\n$x$\nbelow\n",
    ] {
        let mut client = Client::of(text, Some(SMALL));
        client.finish();
        assert!(client.known().is_empty(), "{text:?}");
        assert!(client.states().is_empty(), "{text:?}: something was begun");
    }
}

#[test]
fn nothing_in_a_paragraph_is_drawn_without_pictures_or_with_view_draw_off() {
    let text = "above\n$$x$$\nbelow\n";
    let mut client = Client::of(text, None);
    client.finish();
    assert!(client.known().is_empty() && client.states().is_empty());
    let mut client = Client::of(text, Some(SMALL));
    let off = json!({"name": "view.draw", "value": false});
    client.session.dispatch("config.set", off).unwrap();
    client.finish();
    assert!(client.known().is_empty() && client.states().is_empty());
}
