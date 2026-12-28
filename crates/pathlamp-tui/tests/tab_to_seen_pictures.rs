//! `tab` on a link of a formula that is drawn as a picture in a cell of a
//! table (tab-selects-what-is-seen, release 5). The selected link's picture is
//! underlined.

mod draw_common;
mod drawn_copy_common;
mod less_links_common;
mod mouse_select_common;
mod tab_to_seen_common;

use draw_common::{Pictures, in_line, mouse_common, pictures_on, settle};
use drawn_copy_common::pictured;
use less_links_common::{SIZE, ok};
use mouse_common::no_watch;
use pathlamp_tui::view::render_screen;
use pathlamp_tui::{EventLoop, Viewing};
use ratatui::style::Modifier;
use serde_json::json;
use tab_to_seen_common::*;

/// The TeX of the pictures on the screen that are underlined.
fn underlined(view: &mut EventLoop) -> Vec<String> {
    settle(view);
    let shown = pictures_on(view);
    let screen = render_screen(view.view_mut(), SIZE);
    let marked = shown.into_iter().filter(|picture| {
        let cell = &screen.buffer[picture.at];
        cell.modifier.contains(Modifier::UNDERLINED)
    });
    marked.map(|picture| picture.tex).collect()
}

#[test]
fn a_linked_picture_beside_the_screen_is_scrolled_to() {
    let words = "w".repeat(45);
    let text = format!(
        "| h | h | h | h |\n|---|---|---|---|\n| {words} | [$x$]({}) | {words} | [$y$]({}) |\n",
        url(0),
        url(1)
    );
    let given = Pictures::default();
    given.put(&in_line("x"), (6, 1));
    given.put(&in_line("y"), (7, 1));
    let mut v = pictured(&text, (SIZE.width, SIZE.height), &given);
    let view = &mut v.view;
    ok(view, "view.wrap", json!({ "enabled": false }));
    settle(view);
    assert_eq!(pictures_on(view), [], "premise");
    next(view);
    assert_eq!(underlined(view), [in_line("x")]);
    // A part of the picture is enough.
    let near = hscroll(view) + u64::from(pictures_on(view)[0].at.0) + 3;
    assert_eq!(sideways(view, near), near);
    assert_eq!(underlined(view), [in_line("x")], "premise");
    prev(view);
    assert_eq!(hscroll(view), near);
    next(view);
    assert_eq!(underlined(view), [in_line("y")]);
    prev(view);
    assert_eq!(underlined(view), [in_line("x")]);
}
