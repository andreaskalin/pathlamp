//! The images of a document, for a client that shows them (markdown 6,
//! images-in-the-core): the size of each is known before it is decoded, and its
//! room follows from that.

#![cfg(feature = "pictures")]

mod images_common;

use images_common::{Client, damaged, look, paragraphs, png, sizes, write};
use pathlamp_core::ImageStep::{self, Picture, Size};
use serde_json::json;

/// With cells of 10 by 20 pixels, 80 columns for a picture and an area of 40
/// rows, of which it may take 30.
#[test]
fn a_room_is_no_larger_than_the_image_the_text_or_three_quarters_of_the_area() {
    let files: Vec<(&str, Vec<u8>)> = vec![
        // As large as it is, in whole cells.
        ("small.png", png(100, 40)),
        ("more.png", png(101, 41)),
        ("dot.png", png(1, 1)),
        ("just.png", png(800, 600)),
        // Made smaller: for its width, its height, and both.
        ("wide.png", png(1600, 100)),
        ("high.png", png(100, 1200)),
        ("both.png", png(1600, 1800)),
        ("line.png", png(9000, 3)),
    ];
    let names: Vec<&str> = files.iter().map(|(name, _)| *name).collect();
    let mut client = Client::of(&paragraphs(names.iter().copied()), &files);
    let sizes = client.finish();
    let found = names.iter().map(|name| (*name, sizes[&client.at(name)]));
    let right = [
        ("small.png", (10, 2)),
        ("more.png", (11, 3)),
        ("dot.png", (1, 1)),
        ("just.png", (80, 30)),
        ("wide.png", (80, 3)),
        ("high.png", (5, 30)),
        ("both.png", (54, 30)),
        ("line.png", (80, 1)),
    ];
    assert_eq!(found.collect::<Vec<_>>(), right);
}

#[test]
fn a_room_follows_the_width_the_height_of_the_area_and_the_cell() {
    let mut client = Client::of("![a](a.png)\n", &[("a.png", png(800, 600))]);
    client.finish();
    let room = |client: &mut Client| {
        let id = client.at("a.png");
        client.finish()[&id]
    };
    assert_eq!(room(&mut client), (80, 30));
    client.width = 42;
    assert_eq!(room(&mut client), (40, 15));
    client.session.show_images(Some(16));
    assert_eq!(room(&mut client), (32, 12));
    client.session.show_images(Some(1));
    assert_eq!(room(&mut client), (3, 1));
    client.session.show_images(Some(1000));
    client.session.show_pictures(Some(look((20, 20), 200)));
    assert_eq!(room(&mut client), (40, 30));
    // Each file was looked at once for its size.
    assert_eq!(client.door.of(ImageStep::Size), ["a.png"]);
}

/// Nor has a file without a picture in it: none of them is shown, and whoever
/// asks is told so.
#[test]
fn what_is_no_image_of_the_project_has_no_room() {
    let text = paragraphs([
        "../out.png",
        "missing.png",
        "https://example.org/x.png",
        "dir",
        "text.png",
        "large.png",
        "many.png",
        "a.png",
    ]);
    let mut long = png(10, 10);
    long.resize((64 << 20) + 1, 0);
    let files = [
        ("a.png", png(10, 20)),
        ("dir/b.png", png(10, 20)),
        ("text.png", b"no image".to_vec()),
        ("large.png", long),
        // More pixels than are decoded.
        ("many.png", damaged(10_000, 5_000)),
    ];
    let mut client = Client::of(&text, &files);
    client.finish();
    assert_eq!(client.drawn(), ["a.png"]);
    for (_, file) in client.images() {
        assert_eq!(client.cannot(&file), file != "a.png", "{file}");
    }
}

/// The project is that of the document wherever that is read from.
#[test]
fn the_files_are_taken_from_where_the_document_is() {
    let files = [
        (".git/HEAD", Vec::new()),
        ("img/a.png", png(10, 20)),
        ("docs/b.png", png(10, 20)),
    ];
    let mut client = Client::of("none\n", &files);
    client.open(
        "docs/c.md",
        &paragraphs(["../img/a.png", "/img/a.png", "b.png"]),
    );
    client.finish();
    assert_eq!(client.drawn(), ["../img/a.png", "/img/a.png", "b.png"]);
}

/// In every place where it is alone on its line, and in no other.
#[test]
fn only_an_image_alone_on_its_line_is_looked_at() {
    let text = "above\n![](1.png)\nbelow\n\n- [![](2.png)](u)\n\n> ![](3.png)\n\n\
                so ![](4.png)\n\n# ![](5.png)\n\n| ![](6.png) |\n|---|\n\n\
                <img src=\"7.png\">\n\na[^1]\n\n[^1]: ![](8.png)\n";
    let files: Vec<String> = (1..9).map(|n| format!("{n}.png")).collect();
    let files: Vec<_> = files.iter().map(|f| (f.as_str(), png(10, 20))).collect();
    let mut client = Client::of(text, &files);
    let sizes = client.finish();
    assert_eq!(client.drawn(), ["1.png", "2.png", "3.png", "8.png"]);
    assert_eq!(sizes.len(), 4);
    let mut looked = client.door.of(ImageStep::Size);
    looked.sort();
    assert_eq!(looked, ["1.png", "2.png", "3.png", "8.png"]);
}

/// Those that are ready together come together: a layout for each would hold
/// the loop.
#[test]
fn many_sizes_come_in_a_few_at_a_time_at_most() {
    let names: Vec<String> = (0..500).map(|n| format!("{n}.png")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let files: Vec<_> = names.iter().map(|name| (*name, damaged(10, 20))).collect();
    let mut client = Client::of(&paragraphs(names.iter().copied()), &files);
    client.door.hold("499.png", ImageStep::Size);
    client.door.hold("0.png", ImageStep::Picture);
    let (mut last, mut layouts) = (client.ask().0, 0);
    client.door.let_go("499.png");
    while sizes(&last).len() < 500 {
        client.wait();
        let drawn = client.ask().0;
        layouts += usize::from(drawn != last);
        last = drawn;
    }
    assert!(layouts <= 25, "{layouts} layouts");
}

#[test]
fn no_more_than_a_thousand_images_are_looked_for() {
    let names: Vec<String> = (0..1010).map(|n| format!("{n}.png")).collect();
    let mut client = Client::of(&paragraphs(names.iter().map(String::as_str)), &[]);
    write(&client.path("999.png"), &png(10, 20));
    write(&client.path("1000.png"), &png(10, 20));
    client.finish();
    assert_eq!(client.drawn(), ["999.png"]);
    assert_eq!(client.door.of(ImageStep::Size).len(), 1000);
    assert!(client.cannot("1000.png"));
}

/// The nearest to the screen are first.
#[test]
fn those_on_the_screen_are_looked_at_first() {
    let names = ["0.png", "1.png", "2.png", "3.png", "4.png"];
    let mut client = Client::of(&paragraphs(names), &names.map(|n| (n, png(10, 20))));
    client.on_screen = vec!["b4".into()];
    client.finish();
    let looked = client.door.of(ImageStep::Size);
    assert_eq!(looked, ["3.png", "2.png", "4.png", "1.png", "0.png"]);
}

/// The terminal client asks for them in its own story.
#[test]
fn a_client_that_does_not_say_that_it_shows_images_has_no_file_looked_at() {
    let mut client = Client::blind("![a](a.png)\n", &[("a.png", png(10, 20))]);
    assert!(client.finish().is_empty());
    assert!(client.cannot("a.png"));
    assert_eq!(client.running(), 0);
    client.session.show_images(Some(40));
    assert_eq!(client.finish().len(), 1);
    client.session.show_images(None);
    assert!(client.finish().is_empty());
    assert!(client.cannot("a.png"));
    assert_eq!(client.door.begun()[0].1, ImageStep::Size);
}

/// It is found out by the document's own path, where nothing is for a moment
/// when another program writes it anew.
#[test]
fn a_document_that_was_not_there_has_its_images_after_a_reload() {
    let text = paragraphs(["a.png"]);
    let mut client = Client::of(&text, &[("a.png", png(30, 30))]);
    std::fs::rename(client.path("a.md"), client.path("away.md")).unwrap();
    assert!(client.finish().is_empty());
    client.reload(&format!("more\n\n{text}"));
    assert_eq!(client.finish().len(), 1);
}

#[test]
fn a_reader_that_panics_at_a_file_has_that_one_be_text_and_no_other() {
    let names = ["a.png", "b.png", "c.png", "d.png"];
    let mut client = Client::of(&paragraphs(names), &names.map(|name| (name, png(30, 30))));
    client.session.hold_images(|file, step| {
        if [("b.png", Size), ("c.png", Picture)].contains(&(file, step)) {
            // As a panic, but it writes no message.
            std::panic::resume_unwind(Box::new("a test's"));
        }
    });
    client.finish();
    assert_eq!(client.drawn(), ["a.png", "d.png"]);
    assert!(client.cannot("b.png") && client.cannot("c.png"));
}

/// Its reads are not begun again and again, but by a reload.
#[test]
fn a_job_that_is_cancelled_leaves_its_images_text_until_a_reload() {
    let names = ["a.png", "b.png"];
    let text = paragraphs(names);
    let mut client = Client::of(&text, &names.map(|name| (name, png(30, 30))));
    client.door.hold("a.png", Size);
    client.ask();
    client.door.wait_for(1);
    let job = json!({"job": client.session.jobs_as_known()[0].0});
    client.session.dispatch("job.cancel", job).unwrap();
    assert!(client.finish().is_empty());
    assert!(names.iter().all(|file| client.cannot(file)));
    assert_eq!(client.door.of(Size), ["a.png"]);
    client.door.let_go("a.png");
    client.reload(&text);
    client.turn_until(|client, _| client.bitmap("b.png").is_some());
    assert!(client.bitmap("a.png").is_some());
}
