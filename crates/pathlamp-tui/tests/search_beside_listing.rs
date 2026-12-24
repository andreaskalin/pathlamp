//! While the directory pane is searched the marks are those of the listing,
//! and none is drawn over the document beside it (release 2,
//! marks-of-a-chopped-long-line, found by its review): the listing's
//! matches are places in the listing, not in the file.

use std::sync::mpsc;

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, ColorDepth, Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(ColorDepth::Rgb),
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

fn ok(view: &mut EventLoop, method: &str, params: Value) -> Value {
    let (reply, answer) = mpsc::channel();
    view.sender()
        .send(Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
    loop {
        view.turn().unwrap();
        if let Ok(result) = answer.try_recv() {
            return result.unwrap_or_else(|e| panic!("{method}: {e:?}"));
        }
    }
}

/// The reversed cells of the document's part of row 1, wrapping on or off,
/// after a search for `t` in the listing.
fn marked_beside_the_listing(source: &str, wrap: bool) -> usize {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-search-beside-")
        .tempdir()
        .unwrap();
    std::fs::create_dir(tmp.path().join("sub")).unwrap();
    for name in ["l.txt", "q.txt", "t.csv"] {
        std::fs::write(tmp.path().join(name), "x\n").unwrap();
    }
    let path = tmp.path().join("p.txt");
    std::fs::write(&path, source).unwrap();
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let size = Size {
        width: 40,
        height: 8,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), size);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    ok(&mut view, "view.wrap", json!({ "enabled": wrap }));
    ok(&mut view, "pane.toggle", json!({ "name": "dir" }));
    let found = ok(
        &mut view,
        "search.start",
        json!({ "pattern": "t", "mode": "regex" }),
    );
    assert!(found["match"].is_object(), "the premise: {found}");
    ok(&mut view, "search.accept", json!({}));
    view.draw().unwrap();

    let screen = ok(&mut view, "view.render", json!({}));
    let row: Vec<char> = screen["lines"][1].as_str().unwrap().chars().collect();
    let start: Vec<char> = source.chars().take(5).collect();
    let from = row
        .windows(start.len())
        .position(|cells| cells == start)
        .unwrap_or_else(|| panic!("the premise: the document is in row 1 of {screen}"));
    (from..usize::from(size.width))
        .filter(|&x| {
            let style = view.front_end().style_at(u16::try_from(x).unwrap(), 1);
            style.is_some_and(|style| style.reverse)
        })
        .count()
}

#[test]
fn the_document_beside_a_searched_listing_has_no_marks() {
    let long = format!("{}\n", "zz ab ".repeat(20));
    assert_eq!(marked_beside_the_listing(&long, false), 0, "a long line");
    let short = "hello hello hello hi\n";
    for wrap in [false, true] {
        assert_eq!(marked_beside_the_listing(short, wrap), 0, "wrap {wrap}");
    }
}
