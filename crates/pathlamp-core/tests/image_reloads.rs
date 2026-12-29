//! A reload looks at the files of the images again (markdown 6,
//! images-in-the-core): one that has changed is shown as it is now, and all
//! others stay as they are.

#![cfg(feature = "pictures")]

mod images_common;

use std::sync::Arc;

use images_common::{Client, damaged, paragraphs, pixels, png, write};
use pathlamp_core::ImageStep::{Picture, Size};

const NAMES: [&str; 3] = ["a.png", "b.png", "c.png"];

/// A client with all of the images shown.
fn client() -> Client {
    let files = NAMES.map(|name| (name, png(100, 100)));
    let mut client = Client::of(&paragraphs(NAMES), &files);
    client.finish();
    client
}

#[test]
fn files_that_are_the_same_are_looked_at_and_nothing_else_happens() {
    let mut client = client();
    let (drawn, kept) = (client.known(), NAMES.map(|name| client.bitmap(name)));
    client.reload(&paragraphs(NAMES));
    loop {
        let (now, news) = client.ask();
        assert_eq!(now, drawn);
        for (name, kept) in NAMES.iter().zip(&kept) {
            let now = client.bitmap(name).expect("it stays");
            assert!(Arc::ptr_eq(&now, kept.as_ref().unwrap()));
        }
        if !news && !client.session.drawings_under_way(&client.document) {
            break;
        }
        if client.running() > 0 {
            client.wait();
        }
    }
    assert_eq!(client.door.of(Size), [NAMES, NAMES].concat());
    assert_eq!(client.door.of(Picture), NAMES);
}

#[test]
fn a_file_that_has_changed_stays_until_its_new_picture_is_there() {
    let mut client = client();
    let (sizes, before) = (client.finish(), client.bitmap("b.png").unwrap());
    write(&client.path("b.png"), &png(50, 200));
    client.door.hold("b.png", Picture);
    client.reload(&paragraphs(NAMES));
    // Three looks and a picture.
    while client.door.of(Picture).len() < 4 {
        assert_eq!(images_common::sizes(&client.ask().0), sizes);
        client.wait_or(|client| client.door.of(Picture).len() == 4);
    }
    assert_eq!(images_common::sizes(&client.ask().0), sizes);
    assert!(Arc::ptr_eq(&client.bitmap("b.png").unwrap(), &before));
    client.door.let_go("b.png");
    let at = client.at("b.png");
    // With its new size its new picture is there.
    client.turn_until(|_, now| now[&at] == (5, 10));
    assert_eq!(pixels(&client.known_bitmap("b.png").unwrap()), (50, 200));
    client.finish();
    assert_eq!(client.door.of(Picture).len(), 4);
}

#[test]
fn a_file_that_is_gone_or_no_image_any_more_is_text() {
    let mut client = client();
    std::fs::remove_file(client.path("a.png")).unwrap();
    write(&client.path("b.png"), &damaged(20, 20));
    client.reload(&paragraphs(NAMES));
    client.finish();
    assert_eq!(client.drawn(), ["c.png"]);
    assert!(client.cannot("a.png") && client.cannot("b.png"));
}

/// It is what it was before the new one was decoded.
#[test]
fn a_file_that_is_put_back_has_its_old_picture() {
    let mut client = client();
    let (from, aside) = (client.path("b.png"), client.path("aside.png"));
    std::fs::rename(&from, &aside).unwrap();
    write(&from, &png(50, 200));
    client.door.hold("b.png", Picture);
    client.reload(&paragraphs(NAMES));
    while client.door.of(Picture).len() < 4 {
        client.ask();
        client.wait_or(|client| client.door.of(Picture).len() == 4);
    }
    std::fs::rename(&aside, &from).unwrap();
    client.door.let_go("b.png");
    let sizes = client.finish();
    assert_eq!(sizes[&client.at("b.png")], (10, 5));
    assert_eq!(pixels(&client.bitmap("b.png").unwrap()), (100, 100));
}

/// Each turn after a job may be a layout, and there are five hundred.
#[test]
fn many_are_looked_at_again_in_a_few_turns() {
    let names: Vec<String> = (0..500).map(|n| format!("{n}.png")).collect();
    let bytes = png(20, 20);
    let files: Vec<_> = names.iter().map(|n| (n.as_str(), bytes.clone())).collect();
    let text = paragraphs(names.iter().map(String::as_str));
    let mut client = Client::of(&text, &files);
    client.finish();
    client.reload(&text);
    let mut turns = 1;
    while client.ask().1 || client.session.drawings_under_way(&client.document) {
        turns += 1;
        if client.running() > 0 {
            client.wait();
        }
    }
    assert_eq!(client.door.of(Size).len(), 1000);
    assert_eq!(client.door.of(Picture).len(), 500);
    // A job reads for half a second.
    assert!(turns <= 25, "{turns} turns");
}
