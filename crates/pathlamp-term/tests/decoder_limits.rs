//! The decoder's limits, at their exact edges, and what it does with
//! bytes that arrive in pieces.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use pathlamp_term::input::{Decoder, Token};
use pathlamp_term::query::{ColorSlot, Reply, Rgb};

fn key(code: KeyCode) -> Token {
    Token::Key(KeyEvent::new(code, KeyModifiers::NONE))
}

fn tokens(decoder: &mut Decoder, bytes: &[u8]) -> Vec<Token> {
    decoder.feed(bytes);
    decoder.by_ref().collect()
}

fn decode(bytes: &[u8]) -> Vec<Token> {
    tokens(&mut Decoder::default(), bytes)
}

/// The most bytes of a string without its terminator that are waited on.
const MAX_STRING: usize = 64 * 1024;

#[test]
fn a_string_without_its_end_is_waited_on_up_to_64_kib_and_then_dropped() {
    let mut longest = b"\x1bP>|".to_vec();
    longest.resize(MAX_STRING, b'x');
    let mut decoder = Decoder::default();
    assert_eq!(tokens(&mut decoder, &longest), []);
    let version = "x".repeat(MAX_STRING - 4);
    assert_eq!(
        tokens(&mut decoder, b"\x1b\\"),
        [Token::Reply(Reply::Version(version))],
        "one of just that length is still taken"
    );

    for over in [1, 4096] {
        longest.resize(MAX_STRING + over, b'x');
        let mut decoder = Decoder::default();
        assert_eq!(tokens(&mut decoder, &longest), [Token::Ignored], "{over}");
        assert_eq!(decoder.held_bytes(), 0, "{over}");
    }
}

/// `ESC [`, `parameters` bytes of them and `A`: Up with Ctrl.
fn long_ctrl_up(parameters: usize) -> Vec<u8> {
    let mut bytes = b"\x1b[".to_vec();
    bytes.resize(2 + parameters - 3, b'0');
    bytes.extend_from_slice(b"1;5A");
    // The `1` of `1;5` is the last digit of the first parameter.
    assert_eq!(bytes.len(), 2 + parameters + 1);
    bytes
}

#[test]
fn a_csi_sequence_is_taken_with_254_parameter_bytes_and_not_with_255() {
    let up = Token::Key(KeyEvent::new(KeyCode::Up, KeyModifiers::CONTROL));
    assert_eq!(decode(&long_ctrl_up(254)), [up]);
    assert_eq!(decode(&long_ctrl_up(255)).first(), Some(&Token::Ignored));

    // The same without its final byte: waited on, then dropped.
    let mut unended = long_ctrl_up(254);
    unended.pop();
    let mut decoder = Decoder::default();
    assert_eq!(tokens(&mut decoder, &unended), []);
    assert_eq!(tokens(&mut decoder, b"0").first(), Some(&Token::Ignored));
}

#[test]
fn a_paste_is_cut_as_soon_as_no_end_marker_could_make_it_fit() {
    // Four bytes are kept; the end marker has six.
    let mut decoder = Decoder::with_paste_limit(4);
    assert_eq!(tokens(&mut decoder, b"\x1b[200~abcdefghi"), []);
    assert_eq!(tokens(&mut decoder, b"j"), [Token::PasteCut("abcd".into())]);
}

/// What the decoder holds is bounded: of a paste that was cut, no more
/// than may be the start of its end marker.
#[test]
fn of_a_cut_paste_only_what_may_start_its_end_marker_is_held() {
    let mut decoder = Decoder::with_paste_limit(4);
    assert_eq!(
        tokens(&mut decoder, b"\x1b[200~abcdefghij"),
        [Token::PasteCut("abcd".into())]
    );
    assert_eq!(tokens(&mut decoder, &[b'x'; 100]), []);
    assert_eq!(decoder.held_bytes(), 5);
}

/// Decoded bytes are dropped once they are more than half of the buffer,
/// not for each token, which would cost time in the square of the size.
#[test]
fn the_decoder_drops_what_it_has_decoded_once_that_is_past_half() {
    let mut decoder = Decoder::default();
    decoder.feed(b"abcdefghij");
    assert_eq!(decoder.held_bytes(), 10);
    for held in [10, 10, 10, 10, 10, 4] {
        assert!(decoder.next().is_some());
        assert_eq!(decoder.held_bytes(), held);
    }
}

#[test]
fn a_character_split_between_two_reads_is_one_key() {
    for c in ['é', '語', '😀'] {
        let mut bytes = [0; 4];
        let bytes = c.encode_utf8(&mut bytes).as_bytes();
        for at in 1..bytes.len() {
            let mut decoder = Decoder::default();
            assert_eq!(tokens(&mut decoder, &bytes[..at]), [], "{c} at {at}");
            assert_eq!(
                tokens(&mut decoder, &bytes[at..]),
                [key(KeyCode::Char(c))],
                "{c} at {at}"
            );
        }
    }
}

/// Over a slow line the start of a paste can take more than one timeout.
#[test]
fn a_paste_start_given_up_on_twice_is_still_a_paste() {
    let bytes = b"\x1b[200~hi\x1b[201~";
    for first in 2..5 {
        for second in first + 1..6 {
            let mut decoder = Decoder::default();
            let mut came = tokens(&mut decoder, &bytes[..first]);
            came.extend(decoder.flush());
            came.extend(tokens(&mut decoder, &bytes[first..second]));
            came.extend(decoder.flush());
            came.extend(tokens(&mut decoder, &bytes[second..]));
            came.retain(|token| *token != Token::Ignored);
            assert_eq!(came, [Token::Paste("hi".into())], "{first}, {second}");
        }
    }
}

/// `ESC [` given up on, then digits that begin like a paste's start
/// marker and do not go on like it: they were the rest of a CSI sequence.
#[test]
fn the_digits_of_a_csi_that_only_began_like_a_paste_are_not_typed() {
    for digits in ["2", "20"] {
        let mut decoder = Decoder::default();
        assert_eq!(tokens(&mut decoder, b"\x1b["), []);
        assert_eq!(decoder.flush(), Some(Token::Ignored));
        let mut came = tokens(&mut decoder, format!("{digits}\r").as_bytes());
        came.retain(|token| *token != Token::Ignored);
        assert_eq!(came, [key(KeyCode::Enter)], "{digits}");
    }
}

#[test]
fn a_colour_channel_has_one_to_four_hex_digits() {
    let reply = |channel: &str| decode(format!("\x1b]11;rgb:{channel}/0/0\x1b\\").as_bytes());
    // Scaled to eight bits, rounded.
    for (channel, r) in [
        ("f", 255),
        ("8", 136),
        ("80", 128),
        ("800", 128),
        ("8000", 128),
        ("ffff", 255),
    ] {
        let colour = Reply::Color {
            slot: ColorSlot::Background,
            rgb: Rgb { r, g: 0, b: 0 },
        };
        assert_eq!(reply(channel), [Token::Reply(colour)], "{channel}");
    }
    for channel in ["", "00000", "fffff", "ffffffff"] {
        assert_eq!(reply(channel), [Token::Ignored], "{channel:?}");
    }
}

/// `CSI I` and `CSI O` are the focus reports only without a parameter.
#[test]
fn a_csi_i_or_o_with_a_parameter_is_no_focus_report() {
    assert_eq!(decode(b"\x1b[I\x1b[O"), [Token::FocusIn, Token::FocusOut]);
    for bytes in ["\x1b[1I", "\x1b[1O", "\x1b[1;5I"] {
        assert_eq!(decode(bytes.as_bytes()), [Token::Ignored], "{bytes:?}");
    }
}
