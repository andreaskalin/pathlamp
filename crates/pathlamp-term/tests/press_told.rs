//! A press is told before its release only when it may be the one that
//! brought the focus back: the first after `ESC [ I`.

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
