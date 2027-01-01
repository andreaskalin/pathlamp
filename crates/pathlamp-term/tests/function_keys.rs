//! The function keys, and the other keys that have more than one form, as
//! terminals send them.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use pathlamp_term::input::{Decoder, Token};

const NONE: KeyModifiers = KeyModifiers::NONE;
const SHIFT: KeyModifiers = KeyModifiers::SHIFT;
const CONTROL: KeyModifiers = KeyModifiers::CONTROL;

#[track_caller]
fn is_the_key(bytes: &str, code: KeyCode, modifiers: KeyModifiers) {
    let mut decoder = Decoder::default();
    decoder.feed(bytes.as_bytes());
    let came: Vec<Token> = decoder.collect();
    assert_eq!(
        came,
        [Token::Key(KeyEvent::new(code, modifiers))],
        "{bytes:?}"
    );
}

/// `ESC O` and a letter: what xterm, and what says it is one, sends for
/// the cursor keys in application mode and for F1 to F4.
#[test]
fn ss3_keys() {
    for (last, code) in [
        ('A', KeyCode::Up),
        ('B', KeyCode::Down),
        ('C', KeyCode::Right),
        ('D', KeyCode::Left),
        ('H', KeyCode::Home),
        ('F', KeyCode::End),
        ('P', KeyCode::F(1)),
        ('Q', KeyCode::F(2)),
        ('R', KeyCode::F(3)),
        ('S', KeyCode::F(4)),
    ] {
        is_the_key(&format!("\x1bO{last}"), code, NONE);
    }
}

/// F1 to F4 with a modifier, from xterm: `CSI 1 ; m P` to `S`. kitty sends
/// the same but for F3, which it sends by its number.
#[test]
fn csi_f1_to_f4() {
    for (last, n) in [('P', 1), ('Q', 2), ('R', 3), ('S', 4)] {
        is_the_key(&format!("\x1b[1;5{last}"), KeyCode::F(n), CONTROL);
        is_the_key(&format!("\x1b[{last}"), KeyCode::F(n), NONE);
    }
}

/// `CSI n ~` with the numbers of the VT220, which xterm, rxvt and the
/// Linux console keep, each with its gaps.
#[test]
fn function_keys_by_number() {
    for (number, n) in [
        // F1 to F5: rxvt. xterm sends only F5 so, and kitty F3 with a
        // modifier.
        (11, 1),
        (12, 2),
        (13, 3),
        (14, 4),
        (15, 5),
        (17, 6),
        (18, 7),
        (19, 8),
        (20, 9),
        (21, 10),
        (23, 11),
        (24, 12),
        // Beyond F12: the Linux console and rxvt.
        (25, 13),
        (26, 14),
        (28, 15),
        (29, 16),
        (31, 17),
        (32, 18),
        (33, 19),
        (34, 20),
    ] {
        is_the_key(&format!("\x1b[{number}~"), KeyCode::F(n), NONE);
    }
}

/// `CSI Z` is Shift-Tab; with a modifier parameter that says Shift too it
/// is still Shift-Tab.
#[test]
fn back_tab_keeps_shift() {
    is_the_key("\x1b[Z", KeyCode::BackTab, SHIFT);
    is_the_key("\x1b[1;2Z", KeyCode::BackTab, SHIFT);
    is_the_key("\x1b[1;6Z", KeyCode::BackTab, SHIFT | CONTROL);
}
