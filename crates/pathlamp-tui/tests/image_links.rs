//! Following an image where no picture is drawn: one within a link follows
//! that link, one without leads to its own file. `Tab`, a hint and a click.

mod mouse_common;

use mouse_common::*;
use pathlamp_tui::EventLoop;
use serde_json::json;

/// An image of `other.md` within a link to `third.md`.
const LINKED: &str = "see [![abc](other.md)](third.md) now\n";

fn view_of(text: &str) -> (EventLoop, tempfile::TempDir) {
    viewing(text, 40, 12)
}

/// The file the view shows.
fn shown(view: &mut EventLoop) -> String {
    let info = ok(view, "session.info", json!({}));
    let path = info["location"]["path"].as_str().unwrap();
    path.rsplit('/').next().unwrap().to_owned()
}

fn tab(view: &mut EventLoop) {
    key(view, "tab");
}

/// The file that `moves` presses of `Tab` and a follow lead to.
fn tabbed(text: &str, moves: usize) -> String {
    let (mut view, _tmp) = view_of(text);
    for _ in 0..moves {
        tab(&mut view);
    }
    ok(&mut view, "view.follow", json!({}));
    shown(&mut view)
}

/// The file that a click on the cell `skip` cells past the start of
/// `needle` leads to.
fn clicked(text: &str, needle: &str, skip: usize) -> String {
    let (mut view, _tmp) = view_of(text);
    let (col, row) = cell_of(&mut view, needle, skip);
    click(&mut view, col, row);
    shown(&mut view)
}

/// The file that the only hint leads to.
fn hinted(text: &str) -> String {
    let (mut view, _tmp) = view_of(text);
    let result = ok(&mut view, "hints.show", json!({}));
    let labels = result["labels"].as_array().unwrap();
    assert_eq!(labels.len(), 1, "{labels:?}");
    let label = labels[0]["label"].as_str().unwrap().to_owned();
    ok(&mut view, "hints.type", json!({"key": label}));
    shown(&mut view)
}

#[test]
fn tab_follows_the_link_round_an_image() {
    assert_eq!(tabbed(LINKED, 1), "third.md");
}

#[test]
fn a_linked_image_is_one_link_to_tab() {
    let text = "[![abc](other.md)](third.md)\n\n[next](other.md)\n";
    assert_eq!(tabbed(text, 1), "third.md");
    assert_eq!(tabbed(text, 2), "other.md");
}

#[test]
fn a_hint_follows_the_link_round_an_image() {
    assert_eq!(hinted(LINKED), "third.md");
}

#[test]
fn a_click_follows_the_link_round_an_image() {
    // On what is added before the alt text, on it and after it.
    for skip in [0, 8, 11] {
        assert_eq!(clicked(LINKED, "[image", skip), "third.md", "{skip}");
    }
}

#[test]
fn an_image_without_alt_text_is_followed_to_the_link_round_it() {
    let text = "[![](other.md)](third.md)\n";
    assert_eq!(tabbed(text, 1), "third.md");
    assert_eq!(clicked(text, "[image]", 3), "third.md");
}

#[test]
fn an_image_without_a_link_leads_to_its_file() {
    let text = "see ![abc](other.md) now\n";
    assert_eq!(tabbed(text, 1), "other.md");
    assert_eq!(hinted(text), "other.md");
    for skip in [0, 8, 11] {
        assert_eq!(clicked(text, "[image", skip), "other.md", "{skip}");
    }
}

#[test]
fn an_image_without_alt_text_can_be_clicked_and_followed() {
    for text in ["![](other.md)\n", "x ![](other.md)\n", "- ![](other.md)\n"] {
        assert_eq!(tabbed(text, 1), "other.md", "{text:?}");
        assert_eq!(hinted(text), "other.md", "{text:?}");
        assert_eq!(clicked(text, "[image]", 0), "other.md", "{text:?}");
        assert_eq!(clicked(text, "[image]", 6), "other.md", "{text:?}");
    }
}
