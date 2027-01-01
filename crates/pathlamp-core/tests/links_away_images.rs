//! An open document that is replaced by a link to another server, or whose
//! directory is, has no images looked for or read again through the link.
//!
//! The session reads paths as Windows does, on a Unix system, where such a
//! link leads to what is beside it, so that following it would show.
#![cfg(unix)]
#![cfg(feature = "pictures")]

mod images_common;
#[path = "../../../test-support/links_away.rs"]
mod links_away;

use std::fs;
use std::sync::Arc;

use images_common::{Client, pixels, png};
use links_away::{Watched, link_to, link_to_share};
use serde_json::json;

/// A client that shows no images yet, whose document is as `replace` leaves
/// it, and which is then to show them.
fn shown_after(replace: impl FnOnce(&Client)) -> Vec<String> {
    let mut client = Client::blind("![a](a.png)\n", &[("a.png", png(100, 100))]);
    client
        .session
        .set_sight(Arc::new(Watched::default()).sight());
    client.finish();
    replace(&client);
    client.session.show_images(Some(40));
    client.finish();
    client.drawn()
}

#[test]
fn a_document_that_leads_away_by_now_has_no_images_looked_for() {
    let shown = shown_after(|client| {
        let file = client.path("a.md");
        fs::remove_file(&file).unwrap();
        fs::write(link_to_share(&file), "").unwrap();
    });
    assert!(shown.is_empty(), "{shown:?}");
}

/// The pictures have been shown before, and each width asks for them anew.
#[test]
fn nor_has_one_any_read_again_through_a_directory_that_leads_away_by_now() {
    let mut client = Client::of("# Title\n", &[("docs/in/a.png", png(400, 100))]);
    client
        .session
        .set_sight(Arc::new(Watched::default()).sight());
    client.open("docs/in/b.md", "![a](a.png)\n");
    client.finish();
    client.width = 20;
    client.finish();
    assert_eq!(client.drawn(), ["a.png"], "before");

    let docs = client.path("docs");
    fs::rename(&docs, client.path("before")).unwrap();
    fs::rename(client.path("before"), link_to_share(&docs)).unwrap();
    // Another image, which shows that it was read.
    fs::write(client.path("docs/in/a.png"), png(50, 200)).unwrap();
    let reload = client.session.dispatch("doc.reload", json!({}));
    assert_eq!(reload.unwrap_err().kind(), "doc.not_found");
    client.width = 30;
    client.finish();
    let read = client.known_bitmap("a.png").map(|bitmap| pixels(&bitmap));
    assert_eq!(read, None, "from behind the link");
    assert!(client.drawn().is_empty(), "{:?}", client.drawn());
}

#[test]
fn guard_the_images_of_a_document_that_is_a_link_that_stays_are_shown() {
    assert_eq!(shown_after(|_| {}), ["a.png"]);
    let shown = shown_after(|client| {
        let file = client.path("a.md");
        fs::rename(&file, client.path("real.md")).unwrap();
        link_to(&file, "real.md");
    });
    assert_eq!(shown, ["a.png"]);
}
