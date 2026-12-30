//! The bitmaps of a document's images (markdown 6, images-in-the-core): each is
//! decoded for its room, on a worker, and comes into the room that is there.

#![cfg(feature = "pictures")]

mod images_common;

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, SystemTime};

use images_common::{Client, damaged, look, paragraphs, pixels, png, sizes, write};
use pathlamp_core::ImageStep::{Picture, Size};
use pathlamp_draw::image_bitmap;

#[test]
fn the_size_is_known_before_the_image_is_decoded_and_the_room_stays() {
    let file = png(1600, 900);
    let mut client = Client::of("![a](a.png)\n", &[("a.png", file.clone())]);
    client.door.hold("a.png", Picture);
    let known = client.turn_until(|_, sizes| !sizes.is_empty());
    let drawn = client.ask().0;
    client.door.wait_for(2);
    assert_eq!(known[&client.at("a.png")], (80, 23));
    assert!(client.bitmap("a.png").is_none());
    assert!(!client.cannot("a.png"));
    client.door.let_go("a.png");
    client.turn_until(|client, _| client.bitmap("a.png").is_some());
    assert_eq!(client.known(), drawn);
    let bitmap = client.bitmap("a.png").unwrap();
    assert_eq!((bitmap.cols, bitmap.rows), (80, 23));
    let right = image_bitmap(&file, 1, (800, 600), (10, 20)).unwrap();
    assert!(bitmap.png == right.png);
    client.finish();
    let again = client.bitmap("a.png").unwrap();
    assert!(Arc::ptr_eq(&bitmap, &again), "it is shared");
    assert_eq!(client.door.begun().len(), 2);
}

#[test]
fn those_on_the_screen_are_decoded_first_and_then_the_nearest() {
    let names = ["0.png", "1.png", "2.png", "3.png", "4.png", "5.png"];
    let mut client = Client::of(&paragraphs(names), &names.map(|n| (n, png(10, 20))));
    client.on_screen = vec!["b4".into(), "b5".into()];
    client.finish();
    let decoded = client.door.of(Picture);
    let right = ["3.png", "4.png", "2.png", "5.png", "1.png", "0.png"];
    assert_eq!(decoded, right);
    for name in names {
        assert!(client.bitmap(name).is_some(), "{name}");
    }
}

/// Its header has told a size, and then the decoder refuses it.
#[test]
fn an_image_that_the_decoder_refuses_goes_back_to_its_text_once() {
    let text = paragraphs(["bad.png", "a.png"]);
    let files = [("bad.png", damaged(100, 100)), ("a.png", png(10, 20))];
    let mut client = Client::of(&text, &files);
    client.door.hold("bad.png", Picture);
    client.turn_until(|_, sizes| sizes.len() == 2);
    client.door.let_go("bad.png");
    client.finish();
    assert_eq!(client.drawn(), ["a.png"]);
    assert!(client.cannot("bad.png") && client.bitmap("bad.png").is_none());
    client.width = 40;
    client.finish();
    // After a reload its file is looked at, but the room does not come back.
    client.reload(&format!("more\n\n{text}"));
    for _ in 0..4 {
        assert_eq!(sizes(&client.ask().0).len(), 1);
        if client.running() > 0 {
            client.wait();
        }
    }
    client.finish();
    let decoded = client.door.of(Picture);
    assert_eq!(decoded.iter().filter(|file| *file == "bad.png").count(), 1);
    // It is another file then.
    write(&client.path("bad.png"), &png(100, 100));
    client.reload(&text);
    client.finish();
    assert_eq!(client.drawn(), ["bad.png", "a.png"]);
    assert!(client.bitmap("bad.png").is_some());
}

#[test]
fn a_new_height_decodes_only_images_whose_room_changes_and_no_formula() {
    let text = format!(
        "{}$$\n\\frac{{a}}{{b}}\n$$\n",
        paragraphs(["high.png", "small.png"])
    );
    let files = [("high.png", png(100, 1200)), ("small.png", png(30, 30))];
    let mut client = Client::of(&text, &files);
    client.finish();
    let formula = |client: &Client| {
        let bitmap = client.session.bitmap(&client.document, &"b3".into());
        bitmap.expect("the formula is drawn")
    };
    let (drawn, small) = (formula(&client), client.bitmap("small.png").unwrap());
    client.session.show_images(Some(20));
    let sizes = client.finish();
    assert_eq!(sizes[&client.at("high.png")], (3, 15));
    assert_eq!(pixels(&client.bitmap("high.png").unwrap()), (30, 300));
    assert!(Arc::ptr_eq(&formula(&client), &drawn));
    assert!(Arc::ptr_eq(&client.bitmap("small.png").unwrap(), &small));
    assert_eq!(
        client.door.of(Picture),
        ["high.png", "small.png", "high.png"]
    );
    // Nor has an image an ink.
    client
        .session
        .show_pictures(Some(look(images_common::CELL, 10)));
    client.finish();
    assert!(Arc::ptr_eq(&client.bitmap("small.png").unwrap(), &small));
    assert_eq!(client.door.begun().len(), 5);
}

/// What was read is what is shown: its size is that of the file as it is when
/// it is decoded.
#[test]
fn a_file_that_has_another_size_when_it_is_decoded_has_another_room() {
    let mut client = Client::of("![a](a.png)\n", &[("a.png", png(100, 100))]);
    client.door.hold("a.png", Picture);
    client.turn_until(|_, sizes| !sizes.is_empty());
    client.door.wait_for(2);
    write(&client.path("a.png"), &png(50, 200));
    client.door.let_go("a.png");
    let sizes = client.finish();
    assert_eq!(sizes[&client.at("a.png")], (5, 10));
    assert_eq!(pixels(&client.bitmap("a.png").unwrap()), (50, 200));
}

#[test]
fn a_file_that_is_gone_when_it_is_to_be_decoded_is_text() {
    let mut client = Client::of("![a](a.png)\n", &[("a.png", png(100, 100))]);
    client.door.hold("a.png", Picture);
    client.turn_until(|_, sizes| !sizes.is_empty());
    client.door.wait_for(2);
    std::fs::remove_file(client.path("a.png")).unwrap();
    client.door.let_go("a.png");
    assert!(client.finish().is_empty());
    assert!(client.cannot("a.png"));
}

#[test]
fn a_file_with_two_names_is_decoded_once_for_a_room() {
    let text = "![](a.png)\n\n![](./a.png)\n\n![](a.png)\n\n- ![](a.png)\n";
    let mut client = Client::of(text, &[("a.png", png(1000, 100))]);
    client.finish();
    // The item is narrower.
    assert_eq!(client.door.of(Picture), ["a.png", "a.png"]);
    let ids = client.images();
    let bitmaps = ids
        .iter()
        .map(|(id, _)| client.session.bitmap(&client.document, id));
    let bitmaps: Vec<_> = bitmaps.map(Option::unwrap).collect();
    assert!(Arc::ptr_eq(&bitmaps[0], &bitmaps[1]) && Arc::ptr_eq(&bitmaps[0], &bitmaps[2]));
    assert_eq!([0, 3].map(|n| bitmaps[n].cols), [80, 78]);
}

/// A photograph lies on its side in its file, and EXIF says so.
#[test]
fn the_turn_of_a_photograph_is_applied_to_its_room_and_to_its_picture() {
    let plain = include_bytes!("../../pathlamp-draw/tests/images/colour.jpg");
    let mut exif =
        b"Exif\0\0II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0".to_vec();
    let mut turned = plain[..2].to_vec();
    turned.extend([0xFF, 0xE1]);
    turned.extend((exif.len() as u16 + 2).to_be_bytes());
    turned.append(&mut exif);
    turned.extend(&plain[2..]);
    let files = [("a.jpg", plain.to_vec()), ("b.jpg", turned)];
    let mut client = Client::of(&paragraphs(["a.jpg", "b.jpg"]), &files);
    client.finish();
    // 32 by 8 pixels, and 8 by 32, in whole cells.
    let sizes = ["a.jpg", "b.jpg"].map(|file| pixels(&client.bitmap(file).unwrap()));
    assert_eq!(sizes, [(40, 20), (10, 40)]);
}

/// A document that has moved, with its images: none is decoded again.
#[test]
fn a_reload_keeps_what_is_known_of_the_files_still_named() {
    let files = ["a.png", "b.png", "c.png"].map(|n| (n, png(100, 100)));
    let mut client = Client::of(&paragraphs(["a.png", "b.png"]), &files);
    client.finish();
    let kept = client.bitmap("b.png").unwrap();
    client.reload(&format!("so\n\n{}", paragraphs(["b.png", "c.png"])));
    assert!(Arc::ptr_eq(&client.known_bitmap("b.png").unwrap(), &kept));
    client.finish();
    assert_eq!(client.drawn(), ["b.png", "c.png"]);
    let looked = client.door.of(Size);
    assert_eq!(
        looked,
        ["a.png", "b.png", "c.png", "b.png"],
        "the new first"
    );
    assert_eq!(client.door.of(Picture), ["a.png", "b.png", "c.png"]);
}

/// A program that writes it without a pause must not have the core read without
/// one.
#[test]
fn a_file_that_is_another_at_each_look_is_text_until_a_reload() {
    let mut client = Client::of("![a](a.png)\n", &[("a.png", png(100, 100))]);
    let (path, looks) = (client.path("a.png"), Arc::new(AtomicU32::new(0)));
    let looked = Arc::clone(&looks);
    client.session.hold_images(move |_, _| {
        let look = looked.fetch_add(1, Ordering::SeqCst);
        // It would come to rest, but far too late.
        write(&path, &png(100 + look.min(50), 100));
    });
    assert!(client.finish().is_empty());
    assert!(client.cannot("a.png"));
    let looks = looks.load(Ordering::SeqCst);
    assert_eq!(looks, 4, "its size, and three times more");
    client.session.hold_images(|_, _| {});
    client.reload("more\n\n![a](a.png)\n");
    client.finish();
    assert!(client.bitmap("a.png").is_some());
}

/// Has the file at `path` be one that was written at that time.
fn written_at(path: &std::path::Path, time: SystemTime) {
    let file = std::fs::File::options().write(true).open(path);
    file.unwrap().set_modified(time).unwrap();
}

/// Three changes with a rest between them are not three in a row.
#[test]
fn a_file_that_changes_now_and_then_stays_a_picture() {
    let mut client = Client::of("![a](a.png)\n", &[("a.png", png(1000, 100))]);
    client.finish();
    for n in 1..6 {
        let later = SystemTime::now() + Duration::from_secs(10 * n);
        written_at(&client.path("a.png"), later);
        client.width -= 1;
        client.finish();
        let made = pixels(&client.bitmap("a.png").expect("it is shown"));
        assert_eq!(made.0, (client.width as u32 - 2) * 10);
    }
}

/// It is as long as it was and in the same place, but was written again: what is
/// kept of it for other rooms is of the old one.
#[test]
fn a_file_with_another_time_is_another_file() {
    let mut client = Client::of("![a](a.png)\n", &[("a.png", png(1000, 100))]);
    client.finish();
    let before = client.bitmap("a.png").unwrap();
    let later = SystemTime::now() + Duration::from_secs(10);
    written_at(&client.path("a.png"), later);
    client.width = 40;
    client.finish();
    client.width = 82;
    client.finish();
    assert!(!Arc::ptr_eq(&client.bitmap("a.png").unwrap(), &before));
    assert_eq!(client.door.of(Picture).len(), 3);
}
