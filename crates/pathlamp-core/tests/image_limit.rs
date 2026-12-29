//! The bitmaps of images have a limit of their own beside what is on the screen
//! (markdown 6, images-in-the-core). Their sizes stay when they go.

#![cfg(feature = "pictures")]

mod images_common;

use std::sync::Arc;

use images_common::{Client, paragraphs, png};
use pathlamp_core::ImageStep::{Picture, Size};
use pathlamp_layout::DrawnId;

const NAMES: [&str; 7] = [
    "1.png", "2.png", "3.png", "4.png", "5.png", "6.png", "7.png",
];

/// A client of an image for each of the names, all as large, with the bytes of a
/// bitmap.
fn client(more: &str) -> (Client, usize) {
    let files = NAMES.map(|name| (name, png(100, 100)));
    let mut client = Client::of(&format!("{}{more}", paragraphs(NAMES)), &files);
    client.finish();
    let bytes = client.bitmap(NAMES[0]).unwrap().png.len();
    let text = format!("again\n\n{}{more}", paragraphs(NAMES));
    client.open("b.md", &text);
    (client, bytes)
}

/// The files whose images have a bitmap.
fn there(client: &Client) -> Vec<&'static str> {
    let is_there = |name: &&str| client.bitmap(name).is_some();
    NAMES.into_iter().filter(is_there).collect()
}

fn screen(blocks: &[&str]) -> Vec<DrawnId> {
    blocks.iter().map(|block| (*block).into()).collect()
}

#[test]
fn over_the_limit_the_farthest_from_the_screen_go_and_no_more_are_decoded() {
    let (mut client, bytes) = client("");
    client.session.limit_images(bytes * 5 / 2);
    client.on_screen = screen(&["b2", "b3"]);
    let sizes = client.finish();
    assert_eq!(sizes.len(), 7);
    assert_eq!(there(&client), ["1.png", "2.png", "3.png", "4.png"]);
    let decoded = client.door.of(Picture).len();
    client.ask();
    assert!(!client.session.drawings_under_way(&client.document));
    // Farther down: what is there now is made again, and nothing moves.
    client.on_screen = screen(&["b8"]);
    assert_eq!(client.finish(), sizes);
    assert_eq!(there(&client), ["3.png", "4.png", "7.png"]);
    assert_eq!(client.door.of(Picture).len(), decoded + 1);
    assert_eq!(client.door.of(Size).len(), 14, "once for each document");
}

#[test]
fn what_is_on_the_screen_has_its_bitmaps_whatever_the_limit() {
    let (mut client, _) = client("");
    client.session.limit_images(0);
    client.on_screen = screen(&["b3", "b4", "b5"]);
    client.finish();
    assert_eq!(there(&client), ["2.png", "3.png", "4.png"]);
}

/// Those for rooms that are not there any more go first.
#[test]
fn a_bitmap_that_nothing_shows_goes_before_one_that_is_shown() {
    let (mut client, bytes) = client("");
    client.on_screen = screen(&["b2"]);
    client.finish();
    client.session.limit_images(bytes * 6);
    client.session.show_images(Some(4));
    client.finish();
    assert_eq!(there(&client), NAMES);
}

#[test]
fn the_images_and_the_formulas_have_each_their_own_limit() {
    let (mut client, _) = client("$$\nx^2\n$$\n\n$$\ny^2\n$$\n");
    let formula = |client: &Client, id: &str| client.session.bitmap(&client.document, &id.into());
    client.on_screen = screen(&["b1"]);
    client.finish();
    let first = formula(&client, "b9").expect("the premise");
    client.session.limit_images(0);
    client.finish();
    assert_eq!(there(&client), [""; 0]);
    assert!(Arc::ptr_eq(&formula(&client, "b9").unwrap(), &first));
    client.session.limit_images(usize::MAX);
    client.session.limit_pictures(0);
    client.on_screen = screen(&["b2"]);
    client.finish();
    assert!(client.bitmap("1.png").is_some());
    assert!(formula(&client, "b9").is_none());
}

/// Another height may have made room.
#[test]
fn after_a_new_height_they_are_decoded_beforehand_again() {
    let (mut client, bytes) = client("");
    client.session.limit_images(bytes);
    client.on_screen = screen(&["b2"]);
    client.finish();
    assert!(there(&client).len() < NAMES.len(), "the premise");
    client.session.limit_images(bytes * 10);
    client.finish();
    assert!(there(&client).len() < NAMES.len(), "it stays full");
    client.session.show_images(Some(41));
    client.finish();
    assert_eq!(there(&client), NAMES);
}
