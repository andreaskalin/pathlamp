//! A press is told before its release only when it may be the one that
//! brought the focus back, the first after `ESC [ I`, or when the one before
//! it was never let go.

use pathlamp_term::input::{Button, Cell, Decoder, MouseEvent, Token};

/// The mouse events of `bytes`.
fn mice(bytes: &str) -> Vec<MouseEvent> {
    let mut decoder = Decoder::default();
    decoder.feed(bytes.as_bytes());
    let told = decoder.by_ref().filter_map(|token| match token {
        Token::Mouse(event) => Some(event),
        _ => None,
    });
    told.collect()
}

const CLICK: &str = "\x1b[<0;5;3M\x1b[<0;5;3m";
const AT: Cell = Cell { col: 5, row: 3 };

fn pressed() -> MouseEvent {
    MouseEvent::Press {
        button: Button::Left,
        at: AT,
    }
}

fn clicked() -> MouseEvent {
    MouseEvent::Click {
        button: Button::Left,
        at: AT,
    }
}

#[test]
fn only_the_first_press_after_the_focus_came_is_told() {
    assert_eq!(
        mice(&format!("\x1b[I{CLICK}{CLICK}")),
        [pressed(), clicked(), clicked()]
    );
}

#[test]
fn guard_without_the_focus_coming_no_press_is_told() {
    assert_eq!(mice(CLICK), [clicked()]);
    assert_eq!(mice(&format!("\x1b[I\x1b[O{CLICK}")), [clicked()]);
}

/// tmux keeps the release of a press that is let go in another pane.
#[test]
fn a_press_after_one_that_was_never_let_go_is_told() {
    let press = "\x1b[<0;5;3M";
    assert_eq!(
        mice(&format!("\x1b[I{press}{CLICK}{CLICK}")),
        [pressed(), pressed(), clicked(), clicked()]
    );
}

#[test]
fn a_press_while_another_button_is_held_is_told() {
    let right = MouseEvent::Press {
        button: Button::Right,
        at: AT,
    };
    assert_eq!(
        mice(&format!("\x1b[I\x1b[<2;5;3M{CLICK}\x1b[<2;5;3m")),
        [right, pressed(), clicked()]
    );
}

/// The release of another button ends what was held, and nothing comes of it.
#[test]
fn a_press_after_one_that_another_button_s_release_ended_is_told() {
    assert_eq!(
        mice(&format!("\x1b[I\x1b[<0;5;3M\x1b[<2;5;3m{CLICK}{CLICK}")),
        [pressed(), pressed(), clicked(), clicked()]
    );
}
