//! No bitmap is made of a formula in a paragraph or within a line while nothing
//! is drawn (markdown 6, formula-in-a-paragraph and inline-formulas), nor ever
//! of what only looks like one.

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
fn nothing_in_a_text_is_drawn_without_pictures_or_with_view_draw_off() {
    let text = "# Of $u$\n\nabove\n$$x$$\nbelow $y$\n\n| $z$ |\n|---|\n";
    let mut client = Client::of(text, None);
    client.finish();
    assert!(client.known().is_empty() && client.states().is_empty());
    let mut client = Client::of(text, Some(SMALL));
    let off = json!({"name": "view.draw", "value": false});
    client.session.dispatch("config.set", off).unwrap();
    client.finish();
    assert!(client.known().is_empty() && client.states().is_empty());
}

#[test]
fn what_is_no_formula_or_is_in_code_is_not_drawn() {
    let text = "so `$x$` and \\$y\\$ of 5$\n\n    $x$\n\n```\n$x$\n```\n";
    let mut client = Client::of(text, Some(SMALL));
    client.finish();
    assert!(client.known().is_empty() && client.states().is_empty());
}
