//! `enter`, a hint and a click on an image that no link is round say what the
//! file is in the status line, and leave the view where it was (markdown 6,
//! enter-on-an-image-says-what-it-is).

#[path = "draw_common/mod.rs"]
mod draw_common;
#[path = "image_common/mod.rs"]
mod image_common;
#[path = "mouse_select_common/mod.rs"]
mod mouse_select_common;

use draw_common::mouse_common;
use draw_common::*;
use image_common::*;
use serde_json::{Value, json};

const SCREEN: (u16, u16) = (80, 24);

const SAID: &str = "green.png: image, 100 x 80";

/// The image, 100 by 80 pixels.
fn files() -> [(&'static str, Vec<u8>); 1] {
    [("green.png", image("green.png", (100, 80)))]
}

fn plain(text: &str) -> Viewer {
    as_text(text, &files(), SCREEN)
}

/// Whether the message of the status line is `said`: it follows the two
/// blanks that part it from the document's path.
#[track_caller]
fn assert_said(v: &mut Viewer, said: &str) {
    let line = status(&mut v.view);
    assert!(line.contains(&format!("  {said} ")), "{said:?}: {line:?}");
}

/// What must not change by a follow of an image.
fn stands(v: &mut Viewer) -> [Value; 3] {
    let cursor = ok(&mut v.view, "view.cursor", json!({}));
    let info = ok(&mut v.view, "view.info", json!({}));
    let mut location = ok(&mut v.view, "session.info", json!({}))["location"].clone();
    // A follow tells the session where the view is, for the way back.
    location.as_object_mut().unwrap().remove("view");
    [cursor, info["top"].clone(), location]
}

fn assert_no_history(v: &mut Viewer) {
    let back = dispatch(&mut v.view, "nav.back", json!({}));
    assert!(back.is_err(), "an entry in the history: {back:?}");
}

/// `tab` to the only link, then `enter`.
#[track_caller]
fn entered(v: &mut Viewer, said: &str) {
    key(&mut v.view, "tab");
    let before = stands(v);
    key(&mut v.view, "enter");
    assert_said(v, said);
    assert_eq!(stands(v), before);
    assert_no_history(v);
    // The focus is still on it.
    let again = ok(&mut v.view, "view.follow", json!({}));
    assert_eq!(again["kind"], "image", "{again}");
}

fn hinted(v: &mut Viewer, said: &str) {
    let before = stands(v);
    let hints = ok(&mut v.view, "hints.show", json!({}));
    let labels = hints["labels"].as_array().unwrap();
    assert_eq!(labels.len(), 1, "{hints}");
    let label = labels[0]["label"].as_str().unwrap().to_owned();
    key(&mut v.view, &label);
    assert_said(v, said);
    assert_eq!(stands(v), before);
    assert_no_history(v);
}

#[test]
fn enter_on_the_text_of_an_image_says_what_it_is() {
    entered(&mut plain("above\n\n![a](green.png)\n"), SAID);
}

#[test]
fn a_hint_on_the_text_of_an_image_says_what_it_is() {
    hinted(&mut plain("above\n\n![a](green.png)\n"), SAID);
}

#[test]
fn a_click_on_the_text_of_an_image_says_what_it_is() {
    let mut v = plain("above\n\n![a](green.png)\n");
    let (col, row) = cell_of(&mut v.view, "[image", 3);
    click(&mut v.view, col, row);
    assert_said(&mut v, SAID);
    assert_eq!(current(&mut v.view), "doc.md");
    assert_no_history(&mut v);
}

#[test]
fn a_link_of_ordinary_text_to_an_image_file_does_the_same() {
    entered(&mut plain("[x](green.png)\n"), SAID);
    hinted(&mut plain("[x](green.png)\n"), SAID);
    let mut v = plain("see [there](green.png)\n");
    let (col, row) = cell_of(&mut v.view, "there", 2);
    click(&mut v.view, col, row);
    assert_said(&mut v, SAID);
}

#[test]
fn an_image_within_a_link_still_follows_the_link() {
    let text = "[![a](green.png)](other.md)\n";
    let mut v = plain(text);
    key(&mut v.view, "tab");
    key(&mut v.view, "enter");
    assert_eq!(current(&mut v.view), "other.md");
    let line = status(&mut v.view);
    assert!(!line.contains(": image"), "{line:?}");
}

#[test]
fn without_a_size_in_its_header_only_the_file_is_said() {
    let files = [("bad.png", b"\x89PNG\r\n\x1a\n".to_vec())];
    let mut v = as_text("[x](bad.png)\n", &files, SCREEN);
    entered(&mut v, "bad.png: image");
}

#[test]
fn a_file_name_cannot_write_to_the_terminal_or_break_the_line() {
    let png = image("green.png", (100, 80));
    let files = [("a\u{1b}]0;x\u{7}\nb.png", png)];
    let mut v = as_text("[x](a%1B]0;x%07%0Ab.png)\n", &files, SCREEN);
    key(&mut v.view, "tab");
    key(&mut v.view, "enter");
    let line = status(&mut v.view);
    assert!(!line.chars().any(char::is_control), "{line:?}");
    assert!(
        line.contains("  a\u{fffd}]0;x\u{fffd}\u{fffd}b.png: image, 100 x 80 "),
        "{line:?}"
    );
}

#[cfg(feature = "pictures")]
mod with_a_picture {
    use super::*;

    fn shown() -> Viewer {
        let mut v = showing("above\n\n![a](green.png)\n", &files(), SCREEN);
        assert_eq!(files_on(&mut v.view), ["green.png"], "the premise");
        v
    }

    #[test]
    fn enter_says_what_it_is() {
        entered(&mut shown(), SAID);
    }

    #[test]
    fn a_hint_says_what_it_is() {
        hinted(&mut shown(), SAID);
    }

    #[test]
    fn a_click_says_what_it_is() {
        let mut v = shown();
        let at = images_on(&mut v.view)[0].at;
        click(&mut v.view, at.0 + 3, at.1 + 2);
        assert_said(&mut v, SAID);
        assert_eq!(current(&mut v.view), "doc.md");
        assert_no_history(&mut v);
    }
}

/// `view.follow` typed at the `:` prompt says what Enter says.
#[test]
fn a_typed_view_follow_says_what_the_image_is() {
    let mut v = plain("[x](green.png)\n");
    key(&mut v.view, "tab");
    let before = stands(&mut v);
    ok(&mut v.view, "prompt.open", json!({"kind": "command"}));
    ok(
        &mut v.view,
        "prompt.edit",
        json!({"action": "insert", "text": "view.follow"}),
    );
    key(&mut v.view, "enter");
    assert_said(&mut v, SAID);
    assert_eq!(stands(&mut v), before);
}

/// At 80 columns, as every test here.
#[test]
fn a_long_path_does_not_push_the_size_off_the_line() {
    let deep = "a-directory-with-a-very-long-name-for-the-pictures-of-the-release/\
                and-one-more-below-it-that-is-long-too/overview.png";
    let files = [(deep, image("green.png", (100, 80)))];
    let mut v = as_text(&format!("[x]({deep})\n"), &files, SCREEN);
    entered(&mut v, "overview.png: image, 100 x 80");
}

/// A key bound to the session's `nav.follow` says nothing of an image, so
/// what was said before it goes.
#[test]
fn a_key_bound_to_nav_follow_leaves_no_old_message() {
    let files = [
        ("green.png", image("green.png", (100, 80))),
        ("red.png", image("red.png", (100, 80))),
    ];
    let mut v = as_text("[x](green.png)\n\n[y](red.png)\n", &files, SCREEN);
    let links = ok(&mut v.view, "doc.links", json!({}))["links"].clone();
    let second = links[1]["id"].as_str().unwrap().to_owned();
    let bound = json!({
        "context": "link",
        "keys": "z",
        "command": format!("nav.follow link={second}"),
    });
    ok(&mut v.view, "keys.bind", bound);
    key(&mut v.view, "tab");
    key(&mut v.view, "enter");
    assert_said(&mut v, SAID);
    key(&mut v.view, "z");
    let line = status(&mut v.view);
    assert!(!line.contains(": image"), "{line:?}");
}
