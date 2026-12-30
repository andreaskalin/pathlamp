//! Where nothing shows pictures an image is its text, and its file is not even
//! looked at.

use pathlamp_core::ImageStep::{Picture, Size};
use serde_json::json;

use crate::draw_common::*;
use crate::image_common::*;

const TEXT: &str = "above\n![a](red.png)\n\n- [![b](green.png)](other.md)\n";

const AS_TEXT: [&str; 3] = ["above [image: a]", "", "• [image: b]"];

fn files() -> Vec<(&'static str, Vec<u8>)> {
    ["red.png", "green.png"]
        .map(|name| (name, image(name, (60, 40))))
        .into()
}

#[track_caller]
fn assert_text(v: &mut Viewer, door: &Door, what: &str) {
    settle(&mut v.view);
    some_turns(&mut v.view);
    assert_eq!(rows_with_text(&mut v.view), AS_TEXT, "{what}");
    assert_eq!(images_on(&mut v.view), [], "{what}");
    assert_eq!(door.of(Size).len() + door.of(Picture).len(), 0, "{what}");
}

#[test]
fn a_terminal_without_pictures_shows_the_text_and_reads_no_file() {
    let door = Door::default();
    let setup = beside(&files(), (60, 20), &door);
    let mut v = viewer(TEXT, setup);
    assert_text(&mut v, &door, "opened");
    resize(&mut v.view, 50, 30);
    assert_text(&mut v, &door, "resized");
    ok(&mut v.view, "doc.reload", json!({}));
    assert_text(&mut v, &door, "reloaded");
}

#[test]
fn with_an_option_off_from_the_start_it_is_so_too() {
    for option in ["view.images", "view.draw"] {
        let door = Door::default();
        let setup = beside(&files(), (60, 20), &door);
        let prepare = setup.prepare.unwrap();
        let setup = Setup {
            caps: of_pictures(caps(false)),
            draw: option != "view.draw",
            prepare: Some(Box::new(move |dir, session| {
                prepare(dir, session);
                let value = json!({"name": option, "value": false});
                session.dispatch("config.set", value).unwrap();
            })),
            size: setup.size,
            ..Setup::default()
        };
        let mut v = viewer(TEXT, setup);
        assert_text(&mut v, &door, option);
    }
}

/// A build that cannot draw pictures.
#[cfg(not(feature = "pictures"))]
#[test]
fn without_the_feature_it_is_so_on_a_terminal_with_pictures() {
    let door = Door::default();
    let mut v = viewer_of(TEXT, &files(), (60, 20), &door);
    assert_text(&mut v, &door, "opened");
}
