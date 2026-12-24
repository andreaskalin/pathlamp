//! What the Windows console delivers, translated by
//! `pathlamp_platform::console`, decodes to the same keys as the bytes a
//! terminal sends on Linux. Platform-free.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use pathlamp_platform::console::{Key, Output, Record, Translator, VK_MENU};
use pathlamp_term::input::{Decoder, Pending, Token};

fn record(down: bool, unit: u16, virtual_key: u16) -> Record {
    Record::Key(Key {
        down,
        repeat: 1,
        unit,
        virtual_key,
    })
}

/// Every unit of `text` going down and up, as the console delivers it.
fn typed(text: &str) -> Vec<Record> {
    text.encode_utf16()
        .flat_map(|unit| [record(true, unit, 0), record(false, unit, 0)])
        .collect()
}

/// A decoder fed with what `records` translate to, one record a call.
fn decoder_of(records: &[Record]) -> Decoder {
    let mut translator = Translator::default();
    let mut decoder = Decoder::default();
    for record in records {
        for output in translator.feed(std::slice::from_ref(record)) {
            match output {
                Output::Bytes(bytes) => decoder.feed(&bytes),
                Output::Resize => panic!("a resize from keys"),
            }
        }
    }
    decoder
}

fn key(code: KeyCode) -> Token {
    Token::Key(KeyEvent::new(code, KeyModifiers::NONE))
}

#[test]
fn records_decode_to_the_keys_of_the_same_bytes() {
    for text in [
        "jG åäö 😀",
        "\r\t\x7f\x03\x1a",
        "\x1b[A\x1b[B\x1b[C\x1b[D\x1b[H\x1b[F\x1bOP\x1b[1;5C\x1b[5~\x1b[6~\x1b[Z",
        "\x1bx",
        "\x1b[200~two\rlines å 😀\x1b[201~",
    ] {
        let mut direct = Decoder::default();
        direct.feed(text.as_bytes());
        let expected: Vec<Token> = direct.by_ref().collect();
        assert!(!expected.is_empty(), "{text:?}");
        let tokens: Vec<Token> = decoder_of(&typed(text)).by_ref().collect();
        assert_eq!(tokens, expected, "{text:?}");
    }
}

#[test]
fn a_lone_escape_is_the_escape_key_once_given_up_on() {
    let mut decoder = decoder_of(&typed("\x1b"));
    assert_eq!(decoder.next(), None);
    assert_eq!(decoder.pending(), Pending::Escape);
    assert_eq!(decoder.flush(), Some(key(KeyCode::Esc)));
}

#[test]
fn a_character_typed_with_alt_and_the_keypad_is_that_key() {
    let mut decoder = decoder_of(&[record(true, 0, VK_MENU), record(false, 0x00e5, VK_MENU)]);
    assert_eq!(decoder.next(), Some(key(KeyCode::Char('å'))));
    assert_eq!(decoder.next(), None);
}
