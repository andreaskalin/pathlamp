//! Decoding the bytes a terminal sends into keys, pastes and replies.
//! Pure: bytes in, tokens out, however the bytes were split.
//!
//! Keys decode as crossterm decoded them before (its parser is not
//! public, and it turns replies such as DA2, XTVERSION and OSC colours
//! into keystrokes): control bytes as Ctrl and a letter, `ESC` and a
//! key as that key with Alt, the xterm CSI and SS3 keys with their
//! modifier parameter. A reply to a query is a [`Token::Reply`];
//! anything else that is a complete escape sequence (mouse and focus
//! reports, kitty keys, XTGETTCAP, APC, unknown OSC) is
//! [`Token::Ignored`] whole. A sequence broken off by a new `ESC` is
//! dropped up to that `ESC`. Nothing that starts as an escape sequence
//! ever comes out as typed text.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::query::{ColorSlot, Reply, Rgb};

const ESC: u8 = 0x1b;
const BEL: u8 = 0x07;

/// The longest CSI sequence taken; a longer one is dropped.
const MAX_CSI: usize = 256;
/// The longest OSC, DCS or APC string taken.
const MAX_STRING: usize = 64 * 1024;
/// The longest bracketed paste taken.
const MAX_PASTE: usize = 16 * 1024 * 1024;

const PASTE_END: &[u8] = b"\x1b[201~";

/// One thing the terminal sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Token {
    /// A key.
    Key(KeyEvent),
    /// A bracketed paste.
    Paste(String),
    /// A reply to a query.
    Reply(Reply),
    /// A sequence that is neither: swallowed.
    Ignored,
}

/// What [`Decoder`] holds that is not a token yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pending {
    Nothing,
    /// A lone `ESC`: the Escape key, or the start of a sequence.
    Escape,
    /// An incomplete sequence or character.
    Sequence,
}

/// Bytes in, [`Token`]s out; see the module documentation.
#[derive(Debug, Default)]
pub struct Decoder {
    buffer: Vec<u8>,
}

impl Decoder {
    /// Adds bytes read from the terminal.
    pub fn feed(&mut self, bytes: &[u8]) {
        self.buffer.extend_from_slice(bytes);
    }

    /// What is held back, waiting for more bytes.
    pub fn pending(&self) -> Pending {
        match self.buffer.as_slice() {
            [] => Pending::Nothing,
            [ESC] => Pending::Escape,
            _ => Pending::Sequence,
        }
    }

    /// Stops waiting for more: a lone `ESC` is the Escape key, anything
    /// else held back is dropped as [`Token::Ignored`]. `None` when
    /// nothing is held back.
    pub fn flush(&mut self) -> Option<Token> {
        let token = match self.pending() {
            Pending::Nothing => return None,
            Pending::Escape => Token::Key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE)),
            Pending::Sequence => Token::Ignored,
        };
        self.buffer.clear();
        Some(token)
    }
}

impl Iterator for Decoder {
    type Item = Token;

    /// The next complete token, or `None` when what is left is empty
    /// or incomplete.
    fn next(&mut self) -> Option<Token> {
        if self.buffer.is_empty() {
            return None;
        }
        match step(&self.buffer) {
            Step::Done(token, used) => {
                self.buffer.drain(..used);
                Some(token)
            }
            Step::Incomplete => None,
        }
    }
}

enum Step {
    /// A token, from this many bytes.
    Done(Token, usize),
    Incomplete,
}

fn step(buffer: &[u8]) -> Step {
    if buffer[0] == ESC {
        escape(buffer)
    } else {
        plain(buffer)
    }
}

fn key(code: KeyCode, modifiers: KeyModifiers) -> Step {
    Step::Done(Token::Key(KeyEvent::new(code, modifiers)), 1)
}

/// A key that does not start with `ESC`.
fn plain(buffer: &[u8]) -> Step {
    match buffer[0] {
        b'\r' => key(KeyCode::Enter, KeyModifiers::NONE),
        b'\t' => key(KeyCode::Tab, KeyModifiers::NONE),
        0x7f => key(KeyCode::Backspace, KeyModifiers::NONE),
        0 => key(KeyCode::Char(' '), KeyModifiers::CONTROL),
        byte @ 0x01..=0x1a => key(
            KeyCode::Char(char::from(byte - 0x01 + b'a')),
            KeyModifiers::CONTROL,
        ),
        byte @ 0x1c..=0x1f => key(
            KeyCode::Char(char::from(byte - 0x1c + b'4')),
            KeyModifiers::CONTROL,
        ),
        _ => character(buffer),
    }
}

/// A UTF-8 character; a byte that cannot start or continue one is
/// dropped.
fn character(buffer: &[u8]) -> Step {
    let length = match buffer[0] {
        0x00..=0x7f => 1,
        0xc2..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0..=0xf4 => 4,
        _ => return Step::Done(Token::Ignored, 1),
    };
    let available = &buffer[..length.min(buffer.len())];
    if available[1..]
        .iter()
        .any(|byte| !(0x80..=0xbf).contains(byte))
    {
        return Step::Done(Token::Ignored, 1);
    }
    if available.len() < length {
        return Step::Incomplete;
    }
    match std::str::from_utf8(available)
        .ok()
        .and_then(|text| text.chars().next())
    {
        Some(c) => {
            let modifiers = if c.is_uppercase() {
                KeyModifiers::SHIFT
            } else {
                KeyModifiers::NONE
            };
            Step::Done(
                Token::Key(KeyEvent::new(KeyCode::Char(c), modifiers)),
                length,
            )
        }
        None => Step::Done(Token::Ignored, 1),
    }
}

/// Whatever starts with `ESC`.
fn escape(buffer: &[u8]) -> Step {
    let Some(&next) = buffer.get(1) else {
        return Step::Incomplete;
    };
    match next {
        b'[' => csi(buffer),
        b'O' => ss3(buffer),
        b']' => string(buffer, true, osc),
        b'P' => string(buffer, false, dcs),
        b'_' | b'^' | b'X' => string(buffer, false, |_| Token::Ignored),
        ESC => key(KeyCode::Esc, KeyModifiers::NONE),
        _ => match plain(&buffer[1..]) {
            Step::Done(Token::Key(mut event), used) => {
                event.modifiers |= KeyModifiers::ALT;
                Step::Done(Token::Key(event), used + 1)
            }
            Step::Done(token, used) => Step::Done(token, used + 1),
            Step::Incomplete => Step::Incomplete,
        },
    }
}

/// `ESC O` and one byte: the keys in application cursor mode.
fn ss3(buffer: &[u8]) -> Step {
    let Some(&last) = buffer.get(2) else {
        return Step::Incomplete;
    };
    let code = match last {
        b'A' => KeyCode::Up,
        b'B' => KeyCode::Down,
        b'C' => KeyCode::Right,
        b'D' => KeyCode::Left,
        b'H' => KeyCode::Home,
        b'F' => KeyCode::End,
        b'P'..=b'S' => KeyCode::F(1 + last - b'P'),
        _ => return Step::Done(Token::Ignored, 3),
    };
    Step::Done(Token::Key(KeyEvent::new(code, KeyModifiers::NONE)), 3)
}

/// An OSC, DCS, APC, PM or SOS string from `ESC` and its introducer to
/// the string terminator, `ESC \` (or BEL, when `bel_ends`: xterm ends
/// OSC replies with it), read by `read`.
fn string(buffer: &[u8], bel_ends: bool, read: impl Fn(&[u8]) -> Token) -> Step {
    let mut i = 2;
    while i < buffer.len() {
        match buffer[i] {
            BEL if bel_ends => return Step::Done(read(&buffer[2..i]), i + 1),
            ESC => {
                return match buffer.get(i + 1) {
                    Some(b'\\') => Step::Done(read(&buffer[2..i]), i + 2),
                    Some(_) => Step::Done(Token::Ignored, i),
                    None => Step::Incomplete,
                };
            }
            _ => i += 1,
        }
    }
    if buffer.len() > MAX_STRING {
        Step::Done(Token::Ignored, buffer.len())
    } else {
        Step::Incomplete
    }
}

/// An OSC string: a colour reply, or ignored.
fn osc(body: &[u8]) -> Token {
    let Ok(text) = std::str::from_utf8(body) else {
        return Token::Ignored;
    };
    let mut parts = text.split(';');
    let slot = match parts.next() {
        Some("10") => ColorSlot::Foreground,
        Some("11") => ColorSlot::Background,
        Some("4") => match parts.next().and_then(|index| index.parse().ok()) {
            Some(index) => ColorSlot::Palette(index),
            None => return Token::Ignored,
        },
        _ => return Token::Ignored,
    };
    match (parts.next().and_then(rgb), parts.next()) {
        (Some(rgb), None) => Token::Reply(Reply::Color { slot, rgb }),
        _ => Token::Ignored,
    }
}

/// `rgb:r/g/b`, one to four hex digits a channel.
fn rgb(spec: &str) -> Option<Rgb> {
    let mut channels = spec.strip_prefix("rgb:")?.split('/').map(channel);
    let rgb = Rgb {
        r: channels.next()??,
        g: channels.next()??,
        b: channels.next()??,
    };
    channels.next().is_none().then_some(rgb)
}

/// A channel of 1 to 4 hex digits, scaled to 0-255.
fn channel(digits: &str) -> Option<u8> {
    if digits.is_empty() || digits.len() > 4 {
        return None;
    }
    let value = u32::from_str_radix(digits, 16).ok()?;
    let max = (1u32 << (4 * digits.len())) - 1;
    u8::try_from((value * 255 + max / 2) / max).ok()
}

/// A DCS string: the XTVERSION reply, or ignored.
fn dcs(body: &[u8]) -> Token {
    match body.strip_prefix(b">|") {
        Some(text) => Token::Reply(Reply::Version(
            String::from_utf8_lossy(text)
                .chars()
                .filter(|c| !c.is_control())
                .collect(),
        )),
        None => Token::Ignored,
    }
}

/// A CSI sequence: parameter bytes, intermediate bytes, a final byte.
fn csi(buffer: &[u8]) -> Step {
    // The X10 mouse report: three raw bytes follow `ESC [ M`.
    if buffer.get(2) == Some(&b'M') {
        return if buffer.len() >= 6 {
            Step::Done(Token::Ignored, 6)
        } else {
            Step::Incomplete
        };
    }
    for (i, &byte) in buffer.iter().enumerate().skip(2) {
        match byte {
            0x20..=0x3f if i < MAX_CSI => {}
            0x40..=0x7e => return finish(buffer, i),
            _ => return Step::Done(Token::Ignored, i),
        }
    }
    Step::Incomplete
}

/// The CSI sequence of `buffer` whose final byte is at `end`.
fn finish(buffer: &[u8], end: usize) -> Step {
    let body = &buffer[2..end];
    let last = buffer[end];
    let used = end + 1;
    let (marker, body) = match body.first() {
        Some(&marker @ (b'<' | b'=' | b'>' | b'?')) => (Some(marker), &body[1..]),
        _ => (None, body),
    };
    let split = body
        .iter()
        .position(|byte| (0x20..=0x2f).contains(byte))
        .unwrap_or(body.len());
    let (params, intermediates) = body.split_at(split);
    if marker.is_none() && intermediates.is_empty() && params == b"200" && last == b'~' {
        return paste(buffer, used);
    }
    let numbers = numbers(params);
    let token = match (marker, intermediates, last) {
        (Some(b'?'), b"", b'c') => Token::Reply(Reply::PrimaryAttributes(numbers)),
        (Some(b'>'), b"", b'c') => Token::Reply(Reply::SecondaryAttributes(numbers)),
        (Some(b'?'), b"", b'u') => {
            Token::Reply(Reply::KittyKeyboard(numbers.first().copied().unwrap_or(0)))
        }
        (Some(b'?'), b"$", b'y') => match numbers[..] {
            [mode, setting] => Token::Reply(Reply::Mode { mode, setting }),
            _ => Token::Ignored,
        },
        (None, b"", last) => csi_key(last, &numbers).map_or(Token::Ignored, Token::Key),
        _ => Token::Ignored,
    };
    Step::Done(token, used)
}

/// The parameters, `;`-separated; sub-parameters after `:` are left
/// out and an empty or unreadable parameter is 0.
fn numbers(params: &[u8]) -> Vec<u16> {
    if params.is_empty() {
        return Vec::new();
    }
    params
        .split(|byte| *byte == b';')
        .map(|param| {
            let main = param.split(|byte| *byte == b':').next().unwrap_or(&[]);
            std::str::from_utf8(main)
                .ok()
                .and_then(|text| text.parse().ok())
                .unwrap_or(0)
        })
        .collect()
}

/// The xterm key a CSI sequence with no marker is.
fn csi_key(last: u8, numbers: &[u16]) -> Option<KeyEvent> {
    let modifiers = modifiers(numbers.get(1).copied().unwrap_or(1));
    let code = match last {
        b'A' => KeyCode::Up,
        b'B' => KeyCode::Down,
        b'C' => KeyCode::Right,
        b'D' => KeyCode::Left,
        b'H' => KeyCode::Home,
        b'F' => KeyCode::End,
        b'P'..=b'S' => KeyCode::F(1 + last - b'P'),
        b'Z' => {
            return Some(KeyEvent::new(
                KeyCode::BackTab,
                modifiers | KeyModifiers::SHIFT,
            ));
        }
        b'~' => tilde_key(*numbers.first()?)?,
        _ => return None,
    };
    Some(KeyEvent::new(code, modifiers))
}

/// The key of `CSI number ~`.
fn tilde_key(number: u16) -> Option<KeyCode> {
    let function = |n: u16| u8::try_from(n).ok().map(KeyCode::F);
    match number {
        1 | 7 => Some(KeyCode::Home),
        2 => Some(KeyCode::Insert),
        3 => Some(KeyCode::Delete),
        4 | 8 => Some(KeyCode::End),
        5 => Some(KeyCode::PageUp),
        6 => Some(KeyCode::PageDown),
        11..=15 => function(number - 10),
        17..=21 => function(number - 11),
        23..=26 => function(number - 12),
        28..=29 => function(number - 13),
        31..=34 => function(number - 14),
        _ => None,
    }
}

/// The xterm modifier parameter: one more than a bit set of shift,
/// alt, ctrl, super, hyper and meta.
fn modifiers(parameter: u16) -> KeyModifiers {
    let bits = parameter.saturating_sub(1);
    [
        KeyModifiers::SHIFT,
        KeyModifiers::ALT,
        KeyModifiers::CONTROL,
        KeyModifiers::SUPER,
        KeyModifiers::HYPER,
        KeyModifiers::META,
    ]
    .into_iter()
    .enumerate()
    .filter(|(bit, _)| bits & (1 << bit) != 0)
    .fold(KeyModifiers::NONE, |all, (_, modifier)| all | modifier)
}

/// A bracketed paste whose start marker ends before `start`.
fn paste(buffer: &[u8], start: usize) -> Step {
    let rest = &buffer[start..];
    match rest
        .windows(PASTE_END.len())
        .position(|window| window == PASTE_END)
    {
        Some(at) => Step::Done(
            Token::Paste(String::from_utf8_lossy(&rest[..at]).into_owned()),
            start + at + PASTE_END.len(),
        ),
        None if buffer.len() > MAX_PASTE => Step::Done(Token::Ignored, buffer.len()),
        None => Step::Incomplete,
    }
}
