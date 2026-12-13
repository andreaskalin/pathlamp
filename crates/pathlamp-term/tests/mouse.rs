//! SGR mouse reports: parsed to clicks, drags and wheel turns, however
//! the bytes are split, and never typed as text.

use pathlamp_term::input::{
    Button, Cell, Decoder, MouseAggregator, MouseEvent, MouseReport, Token, Wheel, parse_sgr_mouse,
};
use proptest::prelude::*;

fn cell(col: u16, row: u16) -> Cell {
    Cell { col, row }
}

fn decode(bytes: &[u8]) -> Vec<Token> {
    let mut decoder = Decoder::default();
    decoder.feed(bytes);
    decoder.by_ref().collect()
}

fn mice(tokens: Vec<Token>) -> Vec<MouseEvent> {
    tokens
        .into_iter()
        .filter_map(|token| match token {
            Token::Mouse(event) => Some(event),
            _ => None,
        })
        .collect()
}

#[test]
fn a_report_parses_to_its_button_and_the_terminals_cell() {
    assert_eq!(
        parse_sgr_mouse(b"\x1b[<0;5;3M"),
        Some(MouseReport::Press(Button::Left, cell(5, 3)))
    );
    assert_eq!(
        parse_sgr_mouse(b"\x1b[<0;5;3m"),
        Some(MouseReport::Release(Button::Left, cell(5, 3)))
    );
    assert_eq!(
        parse_sgr_mouse(b"\x1b[<1;7;2M"),
        Some(MouseReport::Press(Button::Middle, cell(7, 2)))
    );
    assert_eq!(
        parse_sgr_mouse(b"\x1b[<2;7;2M"),
        Some(MouseReport::Press(Button::Right, cell(7, 2)))
    );
    assert_eq!(
        parse_sgr_mouse(b"\x1b[<32;6;3M"),
        Some(MouseReport::Motion(Button::Left, cell(6, 3)))
    );
}

#[test]
fn a_left_click_at_column_5_row_3() {
    assert_eq!(
        mice(decode(b"\x1b[<0;5;3M\x1b[<0;5;3m")),
        vec![MouseEvent::Click {
            button: Button::Left,
            at: cell(5, 3)
        }]
    );
}

#[test]
fn press_motion_and_release_are_one_drag() {
    // Each motion is reported as it happens (`mouse_motion.rs`); the
    // release is still the one drag, from the press to the release.
    let tokens = decode(b"\x1b[<0;5;3M\x1b[<32;6;3M\x1b[<32;8;4M\x1b[<0;9;4m");
    let motion = |to| MouseEvent::Motion {
        button: Button::Left,
        from: cell(5, 3),
        to,
    };
    assert_eq!(
        mice(tokens),
        vec![
            motion(cell(6, 3)),
            motion(cell(8, 4)),
            MouseEvent::Drag {
                button: Button::Left,
                from: cell(5, 3),
                to: cell(9, 4)
            }
        ]
    );
}

#[test]
fn a_release_elsewhere_with_no_motion_seen_is_still_a_drag() {
    let mut aggregator = MouseAggregator::default();
    assert_eq!(
        aggregator.feed(MouseReport::Press(Button::Right, cell(1, 1))),
        None
    );
    assert_eq!(
        aggregator.feed(MouseReport::Release(Button::Right, cell(4, 1))),
        Some(MouseEvent::Drag {
            button: Button::Right,
            from: cell(1, 1),
            to: cell(4, 1)
        })
    );
}

#[test]
fn a_release_or_motion_with_no_press_is_nothing() {
    let mut aggregator = MouseAggregator::default();
    assert_eq!(
        aggregator.feed(MouseReport::Release(Button::Left, cell(2, 2))),
        None
    );
    assert_eq!(
        aggregator.feed(MouseReport::Motion(Button::Left, cell(3, 2))),
        None
    );
}

#[test]
fn a_gesture_is_over_after_its_release() {
    let events = mice(decode(b"\x1b[<0;5;3M\x1b[<0;5;3m\x1b[<32;6;3M\x1b[<0;6;3m"));
    assert_eq!(events.len(), 1);
}

#[test]
fn wheel_up_and_down_carry_no_button() {
    assert_eq!(
        parse_sgr_mouse(b"\x1b[<64;10;5M"),
        Some(MouseReport::Wheel(Wheel::Up, cell(10, 5)))
    );
    assert_eq!(
        mice(decode(b"\x1b[<64;10;5M\x1b[<65;11;6M")),
        vec![
            MouseEvent::Wheel {
                direction: Wheel::Up,
                at: cell(10, 5)
            },
            MouseEvent::Wheel {
                direction: Wheel::Down,
                at: cell(11, 6)
            },
        ]
    );
}

#[test]
fn modifiers_change_nothing_about_a_wheel_turn() {
    // Ctrl is 16: no special handling, the same wheel turn.
    assert_eq!(
        mice(decode(b"\x1b[<80;10;5M")),
        vec![MouseEvent::Wheel {
            direction: Wheel::Up,
            at: cell(10, 5)
        }]
    );
}

#[test]
fn an_sgr_report_fed_one_byte_at_a_time_parses_once_complete() {
    let bytes = b"\x1b[<0;123;45M\x1b[<0;123;45m";
    let mut decoder = Decoder::default();
    let mut tokens = Vec::new();
    for byte in bytes {
        decoder.feed(&[*byte]);
        tokens.extend(decoder.by_ref());
    }
    assert_eq!(
        mice(tokens),
        vec![MouseEvent::Click {
            button: Button::Left,
            at: cell(123, 45)
        }]
    );
}

#[test]
fn malformed_reports_are_none() {
    for bytes in [
        &b""[..],
        b"\x1b[<",
        b"\x1b[<0;5;3",
        b"\x1b[<0;5M",
        b"\x1b[<0;5;3;1M",
        b"\x1b[<;5;3M",
        b"\x1b[<x;5;3M",
        b"\x1b[<0;0;3M",
        b"\x1b[<0;5;0M",
        b"\x1b[<0;99999;3M",
        b"\x1b[<3;5;3M",
        b"\x1b[<66;5;3M",
        b"\x1b[<128;5;3M",
        b"\x1b[0;5;3M",
        b"\x1b[<0;5;3H",
        b"\x1b[<0;5;3M\x1b[<0;5;3M",
    ] {
        assert_eq!(parse_sgr_mouse(bytes), None, "{bytes:?}");
    }
}

#[test]
fn an_unrecognised_report_in_the_stream_is_swallowed_not_typed() {
    assert_eq!(decode(b"\x1b[<3;5;3M"), vec![Token::Ignored]);
    assert_eq!(decode(b"\x1b[<66;5;3Mj").len(), 2);
}

fn valid() -> Vec<&'static [u8]> {
    vec![
        b"\x1b[<0;5;3M",
        b"\x1b[<0;5;3m",
        b"\x1b[<1;120;45M",
        b"\x1b[<2;7;200m",
        b"\x1b[<32;6;3M",
        b"\x1b[<64;10;5M",
        b"\x1b[<65;1;1M",
    ]
}

proptest! {
    /// Every valid report parses; every proper prefix of one does not,
    /// and fed to the decoder gives neither a mouse event nor a key.
    #[test]
    fn truncated_reports_are_none_and_never_typed(pick in 0usize..7, keep in 0usize..9) {
        let full = valid()[pick];
        prop_assert!(parse_sgr_mouse(full).is_some());
        let cut = &full[..keep.min(full.len() - 1)];
        prop_assert_eq!(parse_sgr_mouse(cut), None);
        for token in decode(cut) {
            prop_assert!(!matches!(token, Token::Mouse(_) | Token::Key(_) | Token::Paste(_)), "{:?}", token);
        }
    }

    /// However the bytes of a gesture are split, the events are the same.
    #[test]
    fn mouse_decoding_does_not_depend_on_the_split(
        cuts in prop::collection::vec(0usize..40, 0..10),
    ) {
        let bytes = b"\x1b[<0;5;3M\x1b[<32;6;3M\x1b[<0;9;4m\x1b[<64;1;1M\x1b[<0;2;2M\x1b[<0;2;2m";
        let whole = mice(decode(bytes));
        prop_assert_eq!(whole.len(), 4);
        let mut cuts: Vec<usize> = cuts.iter().map(|c| c % (bytes.len() + 1)).collect();
        cuts.sort_unstable();
        let mut decoder = Decoder::default();
        let mut tokens = Vec::new();
        let mut start = 0;
        for end in cuts.into_iter().chain([bytes.len()]) {
            decoder.feed(&bytes[start..end]);
            start = end;
            tokens.extend(decoder.by_ref());
        }
        prop_assert_eq!(mice(tokens), whole);
    }
}

#[test]
fn shift_alt_and_ctrl_change_nothing_about_a_press_or_a_motion() {
    // Shift 4, alt 8 and ctrl 16, alone and together.
    for modifiers in [4, 8, 16, 12, 20, 24, 28] {
        assert_eq!(
            parse_sgr_mouse(format!("\x1b[<{modifiers};5;3M").as_bytes()),
            Some(MouseReport::Press(Button::Left, cell(5, 3))),
            "{modifiers}"
        );
        assert_eq!(
            parse_sgr_mouse(format!("\x1b[<{};5;3m", 2 + modifiers).as_bytes()),
            Some(MouseReport::Release(Button::Right, cell(5, 3))),
            "{modifiers}"
        );
        assert_eq!(
            parse_sgr_mouse(format!("\x1b[<{};6;3M", 32 + modifiers).as_bytes()),
            Some(MouseReport::Motion(Button::Left, cell(6, 3))),
            "{modifiers}"
        );
        assert_eq!(
            parse_sgr_mouse(format!("\x1b[<{};10;5M", 64 + modifiers).as_bytes()),
            Some(MouseReport::Wheel(Wheel::Up, cell(10, 5))),
            "{modifiers}"
        );
    }
}

#[test]
fn a_coordinate_is_one_to_five_decimal_digits_that_fit_u16() {
    let report = |col: &str| parse_sgr_mouse(format!("\x1b[<0;{col};3M").as_bytes());
    assert_eq!(
        report("65535"),
        Some(MouseReport::Press(Button::Left, cell(65535, 3)))
    );
    assert_eq!(
        report("00005"),
        Some(MouseReport::Press(Button::Left, cell(5, 3)))
    );
    assert_eq!(report("65536"), None);
    // Six digits are too many, even when the value would fit.
    assert_eq!(report("000005"), None);
    assert_eq!(report("0000005"), None);
    // Only digits: `u16::from_str` alone would accept a sign.
    assert_eq!(report("+5"), None);
    assert_eq!(report(""), None);
    assert_eq!(parse_sgr_mouse(b"\x1b[<+0;5;3M"), None);
}
