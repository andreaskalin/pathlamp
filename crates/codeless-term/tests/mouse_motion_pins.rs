//! What a motion is not: no event for a press alone, none for motion
//! of a button that is not the one held or after the release. These
//! hold while motion is delivered as `MouseEvent::Motion`
//! (`mouse_motion.rs`).

use codeless_term::input::{
    Button, Cell, Decoder, MouseAggregator, MouseEvent, MouseReport, Token,
};

fn cell(col: u16, row: u16) -> Cell {
    Cell { col, row }
}

fn mice(bytes: &[u8]) -> Vec<MouseEvent> {
    let mut decoder = Decoder::default();
    decoder.feed(bytes);
    decoder
        .by_ref()
        .filter_map(|token| match token {
            Token::Mouse(event) => Some(event),
            _ => None,
        })
        .collect()
}

#[test]
fn a_press_alone_is_no_event_and_a_click_has_no_motion() {
    assert_eq!(mice(b"\x1b[<0;5;3M"), vec![]);
    assert_eq!(
        mice(b"\x1b[<0;5;3M\x1b[<0;5;3m"),
        vec![MouseEvent::Click {
            button: Button::Left,
            at: cell(5, 3)
        }]
    );
}

#[test]
fn motion_of_another_button_than_the_held_one_or_after_the_release_is_nothing() {
    let mut aggregator = MouseAggregator::default();
    aggregator.feed(MouseReport::Press(Button::Left, cell(5, 3)));
    assert_eq!(
        aggregator.feed(MouseReport::Motion(Button::Right, cell(6, 3))),
        None
    );
    aggregator.feed(MouseReport::Release(Button::Left, cell(7, 3)));
    assert_eq!(
        aggregator.feed(MouseReport::Motion(Button::Left, cell(8, 3))),
        None
    );
}
