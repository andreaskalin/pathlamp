//! The reports of mode 1004, `ESC [ I` and `ESC [ O`: the focus gained
//! and lost, never a key, however the bytes are split.

use pathlamp_term::input::{Decoder, Token};

fn decode(reads: &[&[u8]]) -> Vec<Token> {
    let mut decoder = Decoder::default();
    let mut tokens = Vec::new();
    for read in reads {
        decoder.feed(read);
        tokens.extend(decoder.by_ref());
    }
    tokens
}

#[test]
fn a_focus_report_says_whether_the_focus_came_or_went() {
    assert_eq!(decode(&[b"\x1b[I"]), [Token::FocusIn]);
    assert_eq!(decode(&[b"\x1b[O"]), [Token::FocusOut]);
    assert_eq!(
        decode(&[b"\x1b[O\x1b[I\x1b[O"]),
        [Token::FocusOut, Token::FocusIn, Token::FocusOut]
    );
}

#[test]
fn a_focus_report_split_over_reads_is_the_same_report() {
    for (bytes, token) in [(b"\x1b[I", Token::FocusIn), (b"\x1b[O", Token::FocusOut)] {
        for at in 1..bytes.len() {
            let (first, rest) = bytes.split_at(at);
            assert_eq!(
                decode(&[first, rest]),
                std::slice::from_ref(&token),
                "split at {at}"
            );
        }
        assert_eq!(
            decode(&[&bytes[..1], &bytes[1..2], &bytes[2..]]),
            std::slice::from_ref(&token)
        );
    }
}
