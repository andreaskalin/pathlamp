//! A read of an image file that does not end holds up nothing but its own image
//! (markdown 6, images-in-the-core): a mount can be gone. The reader stands at a
//! door here in place of that.

#![cfg(feature = "pictures")]

mod images_common;

use std::time::Duration;

use images_common::{Client, TIMEOUT, paragraphs, png, write};
use pathlamp_core::ImageStep::{self, Picture, Size};
use serde_json::json;

/// Long enough for the read of a small file on a machine under load; one that
/// takes longer is text for a while only.
const PATIENCE: Duration = Duration::from_millis(500);

const OTHERS: &str = "$$\nx^2\n$$\n\n```mermaid\nflowchart TD\n    a --> b\n```\n";

fn small(names: &[&'static str]) -> Vec<(&'static str, Vec<u8>)> {
    names.iter().map(|name| (*name, png(10, 20))).collect()
}

/// A client whose reads count as hung soon, and are none yet.
fn client(text: &str, names: &[&'static str]) -> Client {
    let mut client = Client::of(text, &small(names));
    client.session.image_patience(PATIENCE);
    client
}

#[track_caller]
fn assert_others_go_on(step: ImageStep) {
    let text = format!("{}{OTHERS}", paragraphs(["hangs.png", "a.png", "b.png"]));
    let mut client = client(&text, &["hangs.png", "a.png", "b.png"]);
    // All on the screen, so that a reader has no other reason to end.
    client.on_screen = client.images().into_iter().map(|(id, _)| id).collect();
    client.door.hold("hangs.png", step);
    client.turn_until(|client, sizes| {
        let is_there = |file: &str| client.bitmap(file).is_some();
        let is_drawn = |id: &str| sizes.contains_key(&id.into());
        is_there("a.png") && is_there("b.png") && is_drawn("b4") && client.cannot("hangs.png")
    });
    // The diagram is no picture.
    while !client.known().contains_key(&"b5".into()) {
        client.wait();
        client.ask();
    }
    assert_eq!(client.drawn(), ["a.png", "b.png"]);
    assert!(client.bitmap("hangs.png").is_none());
    // It answers in the end, and is shown then.
    client.door.let_go("hangs.png");
    client.turn_until(|client, _| client.bitmap("hangs.png").is_some());
    client.finish();
    assert_eq!(client.drawn(), ["hangs.png", "a.png", "b.png"]);
    let steps = client.door.begun().into_iter();
    let hung = steps.filter(|(file, of)| file == "hangs.png" && *of == step);
    assert_eq!(
        hung.count(),
        1,
        "its answer is taken, and not asked for again"
    );
    // Nor does the thread left behind go on with what others have read.
    assert_eq!(client.door.of(Size), ["hangs.png", "a.png", "b.png"]);
}

#[test]
fn with_a_size_that_is_never_read_all_else_is_drawn() {
    assert_others_go_on(Size);
}

#[test]
fn with_a_picture_that_is_never_read_all_else_is_drawn() {
    assert_others_go_on(Picture);
}

/// Two threads more than the one there is, and no more: then images are text
/// until one of the reads answers.
#[test]
fn after_three_reads_that_hang_images_are_text_until_one_answers() {
    let hang = ["1.png", "2.png", "3.png"];
    let names = ["1.png", "2.png", "3.png", "new.png", "there.png"];
    let mut client = client(&paragraphs(["there.png"]), &names);
    client.finish();
    for file in hang {
        client.door.hold(file, Size);
    }
    let all = paragraphs(["there.png", "1.png", "2.png", "3.png", "new.png"]);
    client.reload(&all);
    client.turn_until(|client, _| hang.iter().all(|file| client.cannot(file)));
    assert!(!client.session.drawings_under_way(&client.document));
    assert_eq!(client.drawn(), ["there.png"]);
    assert!(client.bitmap("there.png").is_some());
    let looked = || ["there.png", "1.png", "2.png", "3.png"];
    assert_eq!(client.door.of(Size), looked());
    // A picture for another room is not begun either.
    write(&client.path("large.png"), &png(100, 100));
    client.reload(&format!("{all}{}", paragraphs(["large.png"])));
    client.ask();
    assert_eq!(client.door.of(Size), looked());
    assert!(client.cannot("new.png"));
    client.door.let_go("2.png");
    client.turn_until(|client, _| client.bitmap("large.png").is_some());
    client.finish();
    assert_eq!(
        client.drawn(),
        ["there.png", "2.png", "new.png", "large.png"]
    );
}

/// A decoder may take much of the memory there is.
#[test]
fn there_is_one_reader_for_all_documents() {
    let mut client = Client::of(&paragraphs(["a.png"]), &small(&["a.png", "b.png"]));
    client.session.image_patience(TIMEOUT);
    client.door.hold("a.png", Picture);
    client.turn_until(|_, sizes| !sizes.is_empty());
    client.door.wait_for(2);
    client.open("b.md", &format!("{}{OTHERS}", paragraphs(["b.png"])));
    client.turn_until(|_, sizes| sizes.contains_key(&"b2".into()));
    assert!(client.session.drawings_under_way(&client.document));
    assert_eq!(client.door.begun().len(), 2);
    client.door.let_go("a.png");
    client.turn_until(|client, _| client.bitmap("b.png").is_some());
}

/// Nor does what it was to read next keep the next document waiting.
#[test]
fn a_document_that_is_closed_stops_its_reads() {
    let text = paragraphs(["a.png", "b.png", "c.png"]);
    let mut client = Client::of(&text, &small(&["a.png", "b.png", "c.png", "d.png"]));
    client.session.image_patience(TIMEOUT);
    client.door.hold("a.png", Size);
    client.ask();
    client.door.wait_for(1);
    client.session.dispatch("doc.close", json!({})).unwrap();
    client.open("b.md", &paragraphs(["d.png"]));
    client.ask();
    client.door.let_go("a.png");
    client.turn_until(|client, _| client.bitmap("d.png").is_some());
    assert_eq!(client.door.of(Size), ["a.png", "d.png"]);
}

#[test]
fn a_document_closed_while_its_read_hangs_leaves_the_images_of_others() {
    let mut client = client(&paragraphs(["a.png"]), &["a.png", "b.png"]);
    client.door.hold("a.png", Size);
    client.ask();
    client.door.wait_for(1);
    client.session.dispatch("doc.close", json!({})).unwrap();
    client.open("b.md", &paragraphs(["b.png"]));
    client.turn_until(|client, _| client.bitmap("b.png").is_some());
    client.door.let_go("a.png");
    client.finish();
}

/// Each time that it was read again would leave another thread behind.
#[test]
fn a_file_that_hangs_is_not_read_again_in_a_document_opened_again() {
    let text = paragraphs(["a.png", "b.png"]);
    let mut client = client(&text, &["a.png", "b.png", "c.png"]);
    client.door.hold("a.png", Size);
    for _ in 0..4 {
        client.turn_until(|client, _| client.cannot("a.png") && client.bitmap("b.png").is_some());
        client.session.dispatch("doc.close", json!({})).unwrap();
        client.open("a.md", &text);
    }
    let looked = client.door.of(Size).into_iter();
    assert_eq!(looked.filter(|file| file == "a.png").count(), 1);
    client.open("c.md", &paragraphs(["c.png"]));
    client.turn_until(|client, _| client.bitmap("c.png").is_some());
    client.open("a.md", &text);
    client.ask();
    client.door.let_go("a.png");
    client.turn_until(|client, _| client.bitmap("a.png").is_some());
}

/// The same when it was its picture that was read, and the document was not
/// closed.
#[test]
fn a_picture_that_hangs_is_not_read_again_for_another_room_or_after_a_reload() {
    let text = paragraphs(["a.png"]);
    let mut client = Client::of(&text, &[("a.png", png(1000, 100))]);
    client.session.image_patience(PATIENCE);
    client.door.hold("a.png", Picture);
    client.turn_until(|client, sizes| sizes.is_empty() && client.cannot("a.png"));
    client.width = 40;
    client.ask();
    client.reload(&format!("more\n\n{text}"));
    client.ask();
    assert!(client.cannot("a.png"));
    assert!(!client.session.drawings_under_way(&client.document));
    assert_eq!(client.door.of(Picture).len(), 1);
    client.door.let_go("a.png");
    client.turn_until(|client, _| client.bitmap("a.png").is_some());
}
