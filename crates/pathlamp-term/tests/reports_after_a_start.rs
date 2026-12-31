//! A report that comes while the start of another sequence is held is the
//! report, whole: an `ESC` ends what was begun, and nothing of the report
//! is typed.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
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

const ALT_O: Token = Token::Key(KeyEvent::new(
    KeyCode::Char('O'),
    KeyModifiers::ALT.union(KeyModifiers::SHIFT),
));

#[test]
fn alt_o_and_a_focus_report_are_that_key_and_that_report() {
    for (report, token) in [(b"\x1b[I", Token::FocusIn), (b"\x1b[O", Token::FocusOut)] {
        let expected = [ALT_O, token];
        assert_eq!(decode(&[b"\x1bO", report]), expected);
        assert_eq!(decode(&[&[b"\x1bO", &report[..]].concat()]), expected);
        assert_eq!(
            decode(&[b"\x1bO", &report[..1], &report[1..2], &report[2..]]),
            expected
        );
    }
}

/// Every place at which a sequence can be broken off, for each kind.
#[test]
fn a_focus_report_after_any_start_of_a_sequence_is_whole() {
    for sequence in [
        &b"\x1bOP"[..],
        b"\x1b[[A",
        b"\x1b[M #!",
        b"\x1b[<0;10;5M",
        b"\x1b[200",
        b"\x1b[?62c",
        b"\x1b]11;rgb:0/0/0\x1b\\",
        b"\x1bP>|kitty\x1b\\",
        b"\x1b_Gi=1;OK\x1b\\",
        b"\x1b\xc3\xa9",
        b"\xe2\x82\xac",
    ] {
        for at in 1..sequence.len() {
            let tokens = decode(&[&sequence[..at], b"\x1b[O"]);
            let (last, before) = tokens.split_last().unwrap();
            assert_eq!(last, &Token::FocusOut, "{:?}", &sequence[..at]);
            let typed = |token: &Token| match token {
                Token::Key(key) => key.code == KeyCode::Char('['),
                _ => false,
            };
            assert!(!before.iter().any(typed), "{at}: {before:?}");
        }
    }
}
