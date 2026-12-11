//! A paste exactly as long as the limit whose end marker arrives split
//! across two reads (release 2, paste-too-long-said): the start of the
//! marker held back is not paste text, so the paste is whole, not cut.

use codeless_term::input::{Decoder, Token};

#[test]
fn an_exact_limit_paste_whose_end_marker_is_split_is_not_said_to_be_cut() {
    let mut decoder = Decoder::with_paste_limit(8);
    decoder.feed(b"\x1b[200~01234567\x1b[201");
    let mut tokens: Vec<Token> = decoder.by_ref().collect();
    decoder.feed(b"~");
    tokens.extend(decoder.by_ref());
    assert_eq!(tokens, vec![Token::Paste("01234567".into())]);
}

#[test]
fn a_paste_one_over_the_limit_whose_end_marker_is_split_is_cut() {
    let mut decoder = Decoder::with_paste_limit(8);
    decoder.feed(b"\x1b[200~012345678\x1b[201");
    let mut tokens: Vec<Token> = decoder.by_ref().collect();
    decoder.feed(b"~j");
    tokens.extend(decoder.by_ref());
    let j = Token::Key(crossterm::event::KeyEvent::new(
        crossterm::event::KeyCode::Char('j'),
        crossterm::event::KeyModifiers::NONE,
    ));
    assert_eq!(tokens, vec![Token::PasteCut("01234567".into()), j]);
}
