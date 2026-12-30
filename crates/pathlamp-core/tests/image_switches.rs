//! `view.images` and `view.draw` turn the images off (markdown 6,
//! images-in-the-core): then no file is looked at, not even whether it is there.

#![cfg(feature = "pictures")]

mod images_common;

use std::sync::Arc;

use images_common::{Client, TIMEOUT, paragraphs, png};
use pathlamp_core::ImageStep::{Picture, Size};
use serde_json::json;

const NAMES: [&str; 3] = ["a.png", "b.png", "c.png"];

fn client() -> Client {
    let text = format!("{}$$\nx^2\n$$\n", paragraphs(NAMES));
    Client::of(&text, &NAMES.map(|name| (name, png(10, 20))))
}

#[test]
fn no_file_is_looked_at_with_either_off() {
    for option in ["view.images", "view.draw"] {
        let mut client = client();
        client.set(option, false);
        let formulas = usize::from(option == "view.images");
        assert_eq!(client.finish().len(), formulas, "{option}");
        client.width = 40;
        client.session.show_images(Some(20));
        client.reload(&format!("more\n\n{}", paragraphs(NAMES)));
        assert!(client.finish().is_empty(), "{option}");
        assert!(NAMES.iter().all(|file| client.cannot(file)), "{option}");
        assert_eq!(client.door.begun(), [], "{option}");
        client.set(option, true);
        assert_eq!(client.finish().len(), 3, "{option}");
    }
}

/// Not when the client turns next: with the command.
#[test]
fn a_job_that_reads_stops_when_they_are_turned_off() {
    for (command, params) in [
        ("config.set", json!({"name": "view.images", "value": false})),
        ("config.set", json!({"name": "view.draw", "value": false})),
        ("config.toggle", json!({"name": "view.images"})),
    ] {
        let mut client = client();
        client.session.image_patience(TIMEOUT);
        client.door.hold("a.png", Size);
        client.ask();
        client.door.wait_for(1);
        client.session.dispatch(command, params.clone()).unwrap();
        client.door.let_go("a.png");
        let option = params["name"].as_str().unwrap().to_owned();
        client.set(&option, true);
        client.door.hold("b.png", Size);
        // That a reader begins wakes nobody.
        client.turn_until_it_is_so(|client| client.door.begun().len() > 1);
        // Another job begins anew.
        let looked = client.door.of(Size);
        assert_eq!(looked[..2], ["a.png", "a.png"], "{command} {params}");
        client.door.let_all_go();
        assert_eq!(client.finish().len(), 4);
    }
}

#[test]
fn turned_off_and_on_again_they_are_text_and_then_have_their_rooms_at_once() {
    let mut client = client();
    let sizes = client.finish();
    let formula = |client: &Client| client.session.bitmap(&client.document, &"b4".into());
    let drawn = formula(&client).expect("the premise");
    client.set("view.images", false);
    assert_eq!(client.finish().len(), 1);
    assert!(client.bitmap("a.png").is_none());
    assert!(Arc::ptr_eq(&formula(&client).unwrap(), &drawn));
    client.set("view.images", true);
    client.door.hold("a.png", Picture);
    assert_eq!(images_common::sizes(&client.ask().0), sizes);
    client.door.let_go("a.png");
    client.finish();
    assert!(client.bitmap("c.png").is_some());
    assert_eq!(client.door.of(Size), NAMES);
    assert_eq!(client.door.of(Picture).len(), 6, "none is kept meanwhile");
}
