//! What a terminal is sent of a formula in a document whose picture stands in
//! its room there: the picture, where the room is, and as much of it as is on
//! the screen.

use pathlamp_core::Session;
use pathlamp_layout::{Glyphs, PictureSize};
use pathlamp_term::pictures::{Part, Placement};
use pathlamp_tui::{Client, EventLoop, Size, Viewing};
use serde_json::json;

use crate::common::{Reader, expected, picture, picture_caps, send_all, whole};
use crate::no_watch;
use crate::viewer::{dispatch, settle};

#[test]
fn a_terminal_shows_the_picture_of_a_formula_where_its_room_is() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("doc.md");
    let lines = "a line\n\n".repeat(20);
    std::fs::write(&path, format!("above\n\n$$x^2$$\n\n{lines}")).unwrap();
    let formula = picture(10, 4, 3000);
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    session.set_cache_dir(None);
    no_watch::unwatched(&mut session);
    session.set_pictures(|_| Some(PictureSize { cols: 10, rows: 4 }));
    let size = Size {
        width: 40,
        height: 12,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(picture_caps()), size);
    let given = formula.clone();
    view.view_mut()
        .set_pictures(move |_, _| Some(given.clone()));
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    let mut reader = Reader::new();
    let mut shows = |view: &mut EventLoop, placements: &[Placement], what: &str| {
        settle(view);
        send_all(view.front_end_mut());
        reader.read(view.front_end());
        assert_eq!(reader.terminal.shown(), expected(placements), "{what}");
    };
    let all = [whole(&formula, 1, 3)];
    shows(&mut view, &all, "opened");
    let ok = |view: &mut EventLoop, method: &str, params| {
        dispatch(view, method, params).unwrap();
    };
    ok(
        &mut view,
        "search.start",
        json!({"pattern": "x^2", "mode": "plain"}),
    );
    shows(&mut view, &[], "its source");
    ok(&mut view, "search.clear", json!({}));
    shows(&mut view, &all, "cleared");
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": 3}),
    );
    let top = dispatch(&mut view, "view.info", json!({})).unwrap()["top"].clone();
    assert_eq!(top, 2, "the premise");
    shows(&mut view, &[whole(&formula, 1, 1)], "at the top");
    ok(
        &mut view,
        "view.scroll",
        json!({"unit": "page", "count": 1}),
    );
    shows(&mut view, &[], "scrolled past it");
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": 3}),
    );
    ok(&mut view, "view.resize", json!({"width": 40, "height": 5}));
    let cut = Placement {
        part: Part {
            x: 0,
            y: 0,
            cols: 10,
            rows: 3,
        },
        ..whole(&formula, 1, 1)
    };
    shows(&mut view, &[cut], "a low screen");
}
