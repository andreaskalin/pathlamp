//! The motion of a drag reaches the caller as it happens: while a
//! button is held, every motion report is a `MouseEvent::Motion` from
//! the press cell to the pointer, so that a client can follow the
//! pointer; the release is still the one `Drag` (or `Click`) of
//! `mouse.rs`.

use pathlamp_term::input::{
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
fn every_motion_with_the_button_held_is_a_motion_from_the_press_cell() {
    assert_eq!(
        mice(b"\x1b[<0;5;3M\x1b[<32;6;3M\x1b[<32;8;4M\x1b[<0;9;4m"),
        vec![
            MouseEvent::Motion {
                button: Button::Left,
                from: cell(5, 3),
                to: cell(6, 3)
            },
            MouseEvent::Motion {
                button: Button::Left,
                from: cell(5, 3),
                to: cell(8, 4)
            },
            MouseEvent::Drag {
                button: Button::Left,
                from: cell(5, 3),
                to: cell(9, 4)
            },
        ]
    );
}

#[test]
fn a_motion_back_to_the_press_cell_is_delivered_and_the_release_there_is_a_click() {
    let mut aggregator = MouseAggregator::default();
    let press = MouseReport::Press(Button::Left, cell(5, 3));
    assert_eq!(aggregator.feed(press), None);
    assert_eq!(
        aggregator.feed(MouseReport::Motion(Button::Left, cell(5, 3))),
        Some(MouseEvent::Motion {
            button: Button::Left,
            from: cell(5, 3),
            to: cell(5, 3)
        })
    );
    assert_eq!(
        aggregator.feed(MouseReport::Release(Button::Left, cell(5, 3))),
        Some(MouseEvent::Click {
            button: Button::Left,
            at: cell(5, 3)
        })
    );
}

#[test]
fn a_right_button_drag_reports_its_motion_with_its_button() {
    assert_eq!(
        mice(b"\x1b[<2;5;3M\x1b[<34;6;3M"),
        vec![MouseEvent::Motion {
            button: Button::Right,
            from: cell(5, 3),
            to: cell(6, 3)
        }]
    );
}

#[test]
fn reports_split_over_reads_give_the_same_motions() {
    let bytes = b"\x1b[<0;5;3M\x1b[<32;6;3M\x1b[<32;8;4M\x1b[<0;9;4m";
    let whole = mice(bytes);
    let mut decoder = Decoder::default();
    let mut split = Vec::new();
    for byte in bytes {
        decoder.feed(&[*byte]);
        split.extend(decoder.by_ref().filter_map(|token| match token {
            Token::Mouse(event) => Some(event),
            _ => None,
        }));
    }
    assert_eq!(split, whole);
    assert_eq!(whole.len(), 3);
}
