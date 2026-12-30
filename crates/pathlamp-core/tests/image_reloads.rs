//! A reload looks at the files of the images again (markdown 6,
//! images-in-the-core): one that has changed is shown as it is now, and all
//! others stay as they are.

#![cfg(feature = "pictures")]

mod images_common;

use std::sync::Arc;
use std::time::Duration;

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
    client.on_screen = vec![client.at("b.png")];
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

/// Nobody sees it, and each new size by itself is a layout of the document.
#[test]
fn many_that_have_changed_beside_the_screen_have_their_sizes_together() {
    let names: Vec<String> = (0..300).map(|n| format!("{n}.png")).collect();
    let files: Vec<_> = names.iter().map(|n| (n.as_str(), png(20, 20))).collect();
    let text = paragraphs(names.iter().map(String::as_str));
    let mut client = Client::of(&text, &files);
    client.on_screen = vec![client.at("7.png")];
    client.finish();
    for name in &names {
        write(&client.path(name), &png(20, 50));
    }
    client.reload(&text);
    let (mut last, mut layouts) = (client.known(), 0);
    loop {
        let (now, news) = client.ask();
        layouts += usize::from(now != last);
        last = now;
        if !news && !client.session.drawings_under_way(&client.document) {
            break;
        }
        if client.running() > 0 {
            client.wait();
        }
    }
    let new = images_common::sizes(&last);
    assert!(new.len() == 300 && new.values().all(|size| *size == (2, 3)));
    assert!(layouts <= 25, "{layouts} layouts");
}

/// It was looked at for the reload before, while the job was still at others.
#[test]
fn a_file_that_changes_between_two_quick_reloads_is_shown_as_it_is() {
    let mut client = client();
    client.door.hold("b.png", Size);
    client.reload(&paragraphs(NAMES));
    client.ask();
    while client.door.of(Size).len() < 5 {
        client.wait_or(|client| client.door.of(Size).len() == 5);
    }
    write(&client.path("a.png"), &png(50, 200));
    client.reload(&paragraphs(NAMES));
    client.ask();
    client.door.let_all_go();
    client.finish();
    assert_eq!(pixels(&client.bitmap("a.png").unwrap()), (50, 200));
}

#[test]
fn a_file_that_comes_while_a_job_reads_is_there_after_the_reload() {
    let files = [("b.png", png(100, 100))];
    let text = paragraphs(["a.png", "b.png"]);
    let mut client = Client::of(&text, &files);
    client.door.hold("b.png", Size);
    client.ask();
    client.door.wait_for(2);
    write(&client.path("a.png"), &png(50, 200));
    client.reload(&text);
    client.ask();
    client.door.let_all_go();
    client.finish();
    assert_eq!(client.drawn(), ["a.png", "b.png"]);
}

/// Its picture is there: that it was away for a moment is nothing to show.
#[test]
fn a_file_that_was_away_before_the_reload_keeps_its_picture() {
    let mut client = client();
    let sizes = client.finish();
    let (from, aside) = (client.path("a.png"), client.path("aside.png"));
    std::fs::rename(&from, &aside).unwrap();
    client.door.hold("b.png", Size);
    client.reload(&paragraphs(NAMES));
    client.ask();
    client.door.wait_for(8);
    std::fs::rename(&aside, &from).unwrap();
    client.reload(&paragraphs(NAMES));
    client.door.let_all_go();
    client.turn_until(|client, now| {
        assert_eq!(*now, sizes);
        client.door.of(Size).len() >= 9 && client.running() == 0
    });
}

/// The answer of a read that hung is of before the reload too.
#[test]
fn a_file_that_hung_over_a_reload_is_looked_at_again() {
    let text = paragraphs(["a.png"]);
    let mut client = Client::of(&text, &[]);
    client.session.image_patience(Duration::from_millis(100));
    client.door.hold("a.png", Size);
    client.turn_until(|client, _| client.cannot("a.png"));
    client.reload(&text);
    client.ask();
    client.session.image_patience(images_common::TIMEOUT);
    client.door.let_go("a.png");
    // The thread left behind tells of its end: it has found nothing.
    client.wait();
    write(&client.path("a.png"), &png(50, 200));
    client.finish();
    assert_eq!(client.drawn(), ["a.png"]);
}

/// Under another name, and in another room.
#[test]
fn a_changed_file_is_renewed_under_all_its_names() {
    let text = "![](a.png)\n\n- ![](a.png)\n\n![](./a.png)\n";
    let mut client = Client::of(text, &[("a.png", png(1000, 100))]);
    client.on_screen = client.images().into_iter().map(|(id, _)| id).collect();
    client.finish();
    write(&client.path("a.png"), &png(1000, 140));
    client.reload(text);
    client.finish();
    let made = client.images().into_iter().map(|(id, _)| {
        let bitmap = client.session.bitmap(&client.document, &id);
        pixels(&bitmap.expect("each has its picture"))
    });
    assert_eq!(
        made.collect::<Vec<_>>(),
        [(800, 120), (780, 120), (800, 120)]
    );
}
