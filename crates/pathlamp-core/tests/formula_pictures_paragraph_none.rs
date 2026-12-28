//! No bitmap is made of a formula in a paragraph or within a line while nothing
//! is drawn (markdown 6, formula-in-a-paragraph and inline-formulas), nor ever
//! of what only looks like one.

#![cfg(feature = "pictures")]

mod formula_pictures_common;

use formula_pictures_common::{Client, SMALL};
use serde_json::json;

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
