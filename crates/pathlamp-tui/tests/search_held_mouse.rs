//! The mouse waits behind a key whose command waits for the search worker
//! (keys-never-wait-for-a-search, release 2; point 2 of its review).

mod search_held_common;

use pathlamp_core::runtime::{Mouse, MouseButton};
use pathlamp_term::Caps;
use pathlamp_tui::{Client, Event};
use search_held_common::*;
use serde_json::json;

const WHEEL: Mouse = Mouse::Wheel {
    down: true,
    col: 5,
    row: 5,
};

fn click(row: u16) -> Mouse {
    Mouse::Click {
        button: MouseButton::Left,
        col: 3,
        row,
    }
}

const DRAG: Mouse = Mouse::Drag {
    button: MouseButton::Left,
    from: (2, 4),
    to: (5, 6),
};

/// Sixty lines with a `beta` in every tenth.
fn text() -> String {
    let line = |n| match n % 10 {
        0 => format!("{n} beta\n"),
        _ => format!("{n} row\n"),
    };
    (1..=60).map(line).collect()
}

/// `view` on a terminal with a mouse.
fn with_mouse(mut view: Viewer) -> Viewer {
    let caps = Caps {
        mouse: true,
        ..caps()
    };
    *view.view.front_end_mut() = Client::new_virtual(caps);
    view.run("view.redraw", json!({}));
    view
}

/// `/beta` accepted.
fn accepted(view: &mut Viewer) {
    view.key("/");
    view.type_keys("beta");
    view.key("enter");
    view.settle();
    assert_eq!(view.line(), 10, "the premise");
}

/// `n` and then `gestures`, and `j`, end as with an instant search.
fn waits_behind_n(gestures: &[Mouse]) {
    let steps = |view: &mut Viewer| {
        view.key("n");
        for &gesture in gestures {
            view.send(Event::Mouse(gesture));
        }
        view.key("j");
    };
    let mut twin = with_mouse(Viewer::instant(&text()));
    accepted(&mut twin);
    let before = twin.seen();
    twin.keys(&["n", "j"]);
    let without = twin.seen();
    let mut twin = with_mouse(Viewer::instant(&text()));
    accepted(&mut twin);
    steps(&mut twin);
    assert_ne!(
        twin.seen(),
        without,
        "the fixture: the mouse does something"
    );

    let mut view = with_mouse(Viewer::held(&text()));
    accepted(&mut view);
    view.close();
    steps(&mut view);
    assert!(view.shows("searching…"), "{:#?}", view.screen());
    assert_eq!(view.at(), before.at, "nothing has run");
    view.release();
    assert_eq!(view.seen(), twin.seen());
}

#[test]
fn the_wheel_waits_behind_n() {
    waits_behind_n(&[WHEEL, WHEEL]);
}

#[test]
fn a_click_waits_behind_n() {
    waits_behind_n(&[click(4)]);
}

#[test]
fn a_drag_and_a_click_wait_behind_n_in_their_order() {
    waits_behind_n(&[DRAG, WHEEL, click(6)]);
}

/// The mouse does nothing in a prompt, and is not kept for later there.
#[test]
fn while_a_pattern_is_only_typed_the_mouse_does_not_wait() {
    let steps = |view: &mut Viewer| {
        view.key("/");
        view.type_keys("be");
        view.send(Event::Mouse(WHEEL));
        view.send(Event::Mouse(click(4)));
    };
    let mut twin = with_mouse(Viewer::instant(&text()));
    steps(&mut twin);
    let mut view = with_mouse(Viewer::held(&text()));
    view.close();
    steps(&mut view);
    view.release();
    assert_eq!(view.seen(), twin.seen());
}
