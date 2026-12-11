//! Decoding the bytes a terminal sends into keys, pastes and replies.
//! Pure: bytes in, tokens out, however the bytes were split.
//!
//! Keys decode as crossterm decoded them before (its parser is not
//! public, and it turns replies such as DA2, XTVERSION and OSC colours
//! into keystrokes): control bytes as Ctrl and a letter, `ESC` and a
//! key as that key with Alt, the xterm CSI and SS3 keys with their
//! modifier parameter, and the Linux console's `ESC [ [ A` to `E` as
//! F1 to F5. A reply to a query is a [`Token::Reply`]; anything else
//! that is a complete escape sequence (mouse and focus reports, kitty
//! keys, XTGETTCAP, kitty graphics APC, unknown OSC) is
//! [`Token::Ignored`] whole. An SGR mouse report is parsed
//! ([`parse_sgr_mouse`]) and folded into a gesture by the decoder's
//! [`MouseAggregator`]: a click, a drag or a wheel turn is a
//! [`Token::Mouse`], the reports that only start or continue a gesture
//! are [`Token::Ignored`]. A sequence broken off by a new `ESC` is
//! dropped up to that `ESC`. Nothing that starts as an escape sequence
//! ever comes out as typed text.
//!
//! A string (OSC, DCS, APC) runs until its terminator and so would
//! swallow every key typed after it: it is only taken for one when the
//! bytes after the introducer start a reply (`ESC ] digit`, `ESC P >|`,
//! `ESC P 1$r`, `0$r`, `1+r`, `0+r`, `ESC _ G`). `ESC` and an
//! introducer followed by anything else, as when Esc and `]` are typed
//! quickly, is that key with Alt, as crossterm had it; PM and SOS
//! (`ESC ^`, `ESC X`) never come as replies and are always Alt keys.
//!
//! Giving up on what is held back ([`Decoder::flush`]) never types it
//! either: `ESC` alone is Escape, `ESC` and one key that key with Alt,
//! an incomplete CSI sequence is dropped together with the parameter
//! and final bytes that arrive for it later, anything else is
//! dropped. A bracketed paste is never given up on: it waits for its
//! end marker, and one longer than the limit is dropped up to that
//! marker.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::mouse::{MouseAggregator, MouseReport, parse_sgr_mouse};
use crate::query::{ColorSlot, Reply, Rgb};

const ESC: u8 = 0x1b;
const BEL: u8 = 0x07;

/// The longest CSI sequence taken; a longer one is dropped.
const MAX_CSI: usize = 256;
/// The longest OSC, DCS or APC string taken.
const MAX_STRING: usize = 64 * 1024;
/// The longest bracketed paste taken.
const MAX_PASTE: usize = 16 * 1024 * 1024;

/// The most bytes of a bracketed paste the decoder keeps: 64 KiB, as
/// much as a prompt takes (`codeless_text::PASTE_LIMIT`). A longer
/// paste is cut to its first bytes ([`Token::PasteCut`]).
pub const PASTE_LIMIT: usize = 64 * 1024;

const PASTE_START: &[u8] = b"\x1b[200~";
const PASTE_END: &[u8] = b"\x1b[201~";

/// DCS replies: XTVERSION, DECRQSS and XTGETTCAP.
const DCS_REPLIES: &[&[u8]] = &[b">|", b"1$r", b"0$r", b"1+r", b"0+r"];
/// APC replies: kitty graphics.
const APC_REPLIES: &[&[u8]] = &[b"G"];

/// One thing the terminal sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Token {
    /// A key.
    Key(KeyEvent),
    /// A bracketed paste.
    Paste(String),
    /// A bracketed paste longer than the limit: its first bytes, cut at
    /// a character boundary; the rest was dropped.
    PasteCut(String),
    /// A reply to a query.
    Reply(Reply),
    /// A click, a drag or a wheel turn.
    Mouse(crate::input::MouseEvent),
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
    /// A bracketed paste, not ended yet.
    Paste,
}

/// Bytes in, [`Token`]s out; see the module documentation.
#[derive(Debug)]
pub struct Decoder {
    buffer: Vec<u8>,
    /// Where in `buffer` what is held back starts: what is before it
    /// is decoded, and is dropped now and then, not per token.
    read: usize,
    /// How far into what is held back a paste's end marker has been
    /// looked for, so that each read does not start over.
    scanned: usize,
    paste_limit: usize,
    skip: Option<Skip>,
    mouse: MouseAggregator,
}

/// Bytes being dropped as they come.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Skip {
    /// The rest of a CSI sequence given up on: parameter and
    /// intermediate bytes up to and including a final byte.
    CsiTail,
    /// A paste too long to keep, up to its end marker.
    Paste,
}

impl Default for Decoder {
    fn default() -> Self {
        Decoder::with_paste_limit(MAX_PASTE)
    }
}

impl Decoder {
    /// A decoder that keeps pastes of up to `limit` bytes; a longer one
    /// is dropped whole. The default is 16 MiB.
    pub fn with_paste_limit(limit: usize) -> Decoder {
        Decoder {
            buffer: Vec::new(),
            read: 0,
            scanned: 0,
            paste_limit: limit,
            skip: None,
            mouse: MouseAggregator::default(),
        }
    }

    /// How many bytes the decoder holds that it has not given out as a
    /// token yet, the kept part of a paste included.
    pub fn held_bytes(&self) -> usize {
        self.buffer.len()
    }

    /// Adds bytes read from the terminal.
    pub fn feed(&mut self, bytes: &[u8]) {
        self.buffer.extend_from_slice(bytes);
    }

    /// What is held back.
    fn held(&self) -> &[u8] {
        &self.buffer[self.read..]
    }

    /// Takes `used` bytes off the front of what is held back. The
    /// buffer is compacted once the bytes read are half of it, so that
    /// a stream of small tokens costs time in proportion to its size.
    fn consume(&mut self, used: usize) {
        self.read += used;
        self.scanned = 0;
        if self.read == self.buffer.len() {
            self.buffer.clear();
            self.read = 0;
        } else if self.read > self.buffer.len() / 2 {
            self.buffer.drain(..self.read);
            self.read = 0;
        }
    }

    /// Whether what is held back, which starts with a paste's start
    /// marker, holds its end marker. Looks only at what was not
    /// looked at before, backing up for a marker split across reads.
    fn paste_ends(&mut self) -> bool {
        let from = self.scanned.max(PASTE_START.len());
        let found = find(&self.held()[from..], PASTE_END).is_some();
        if !found {
            self.scanned = self.held().len().saturating_sub(PASTE_END.len() - 1);
        }
        found
    }

    /// What is held back, waiting for more bytes.
    pub fn pending(&self) -> Pending {
        match self.skip {
            Some(Skip::Paste) => return Pending::Paste,
            Some(Skip::CsiTail) => return Pending::Sequence,
            None => {}
        }
        match self.held() {
            [] => Pending::Nothing,
            [ESC] => Pending::Escape,
            held if held.starts_with(PASTE_START) => Pending::Paste,
            _ => Pending::Sequence,
        }
    }

    /// Stops waiting for more; see the module documentation. Does
    /// nothing to a paste, and returns `None` then and when nothing is
    /// held back.
    pub fn flush(&mut self) -> Option<Token> {
        match self.pending() {
            Pending::Nothing | Pending::Paste => return None,
            Pending::Escape => {
                self.consume(self.held().len());
                return Some(Token::Key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE)));
            }
            Pending::Sequence => {}
        }
        if self.skip.take().is_some() {
            return Some(Token::Ignored);
        }
        let held = self.held().to_vec();
        self.consume(held.len());
        if let [ESC, _] = held[..]
            && let Step::Done(token @ Token::Key(_), _) = alt(&held)
        {
            return Some(token);
        }
        if held.starts_with(b"\x1b[") {
            self.skip = Some(Skip::CsiTail);
        }
        Some(Token::Ignored)
    }

    /// Drops what [`Skip`] says from the front of the buffer; whether
    /// it is done skipping.
    fn skip(&mut self) -> bool {
        let done = match self.skip {
            None => true,
            Some(Skip::CsiTail) => {
                let mut used = 0;
                let mut done = false;
                for &byte in self.held() {
                    match byte {
                        0x20..=0x3f => used += 1,
                        0x40..=0x7e => {
                            used += 1;
                            done = true;
                            break;
                        }
                        _ => {
                            done = true;
                            break;
                        }
                    }
                }
                self.consume(used);
                done
            }
            Some(Skip::Paste) => match find(self.held(), PASTE_END) {
                Some(at) => {
                    self.consume(at + PASTE_END.len());
                    true
                }
                None => {
                    // Keep what may be the start of the end marker.
                    let keep = PASTE_END.len() - 1;
                    let drop = self.held().len().saturating_sub(keep);
                    self.consume(drop);
                    false
                }
            },
        };
        if done {
            self.skip = None;
        }
        done
    }
}

impl Iterator for Decoder {
    type Item = Token;

    /// The next complete token, or `None` when what is left is empty
    /// or incomplete.
    fn next(&mut self) -> Option<Token> {
        if !self.skip() || self.held().is_empty() {
            return None;
        }
        if self.held().starts_with(PASTE_START) && !self.paste_ends() {
            if self.held().len() <= self.paste_limit {
                return None;
            }
            self.consume(PASTE_START.len());
            self.skip = Some(Skip::Paste);
            return Some(Token::Ignored);
        }
        match step(self.held()) {
            Step::Done(token, used) => {
                self.consume(used);
                Some(token)
            }
            Step::Mouse(report, used) => {
                self.consume(used);
                Some(self.mouse.feed(report).map_or(Token::Ignored, Token::Mouse))
            }
            Step::Incomplete => None,
        }
    }
}

enum Step {
    /// A token, from this many bytes.
    Done(Token, usize),
    /// A mouse report, from this many bytes: the decoder folds it
    /// into a gesture.
    Mouse(MouseReport, usize),
    Incomplete,
}

fn step(buffer: &[u8]) -> Step {
    if buffer[0] == ESC {
        escape(buffer)
    } else {
        plain(buffer).into()
    }
}

/// What a key without `ESC` decodes to: never a mouse report.
enum Plain {
    Done(Token, usize),
    Incomplete,
}

impl From<Plain> for Step {
    fn from(plain: Plain) -> Step {
        match plain {
            Plain::Done(token, used) => Step::Done(token, used),
            Plain::Incomplete => Step::Incomplete,
        }
    }
}

fn key(code: KeyCode, modifiers: KeyModifiers) -> Plain {
    Plain::Done(Token::Key(KeyEvent::new(code, modifiers)), 1)
}

/// A key that does not start with `ESC`.
fn plain(buffer: &[u8]) -> Plain {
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
fn character(buffer: &[u8]) -> Plain {
    let length = match buffer[0] {
        0x00..=0x7f => 1,
        0xc2..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0..=0xf4 => 4,
        _ => return Plain::Done(Token::Ignored, 1),
    };
    let available = &buffer[..length.min(buffer.len())];
    if available[1..]
        .iter()
        .any(|byte| !(0x80..=0xbf).contains(byte))
    {
        return Plain::Done(Token::Ignored, 1);
    }
    if available.len() < length {
        return Plain::Incomplete;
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
            Plain::Done(
                Token::Key(KeyEvent::new(KeyCode::Char(c), modifiers)),
                length,
            )
        }
        None => Plain::Done(Token::Ignored, 1),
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
        b']' => match buffer.get(2) {
            None => Step::Incomplete,
            Some(b'0'..=b'9') => string(buffer, true, osc),
            Some(_) => alt(buffer),
        },
        b'P' => reply_string(buffer, DCS_REPLIES, dcs),
        b'_' => reply_string(buffer, APC_REPLIES, |_| Token::Ignored),
        ESC => key(KeyCode::Esc, KeyModifiers::NONE).into(),
        _ => alt(buffer),
    }
}

/// `ESC` and a key: that key with Alt.
fn alt(buffer: &[u8]) -> Step {
    match plain(&buffer[1..]) {
        Plain::Done(Token::Key(mut event), used) => {
            event.modifiers |= KeyModifiers::ALT;
            Step::Done(Token::Key(event), used + 1)
        }
        Plain::Done(token, used) => Step::Done(token, used + 1),
        Plain::Incomplete => Step::Incomplete,
    }
}

/// A DCS or APC string when what follows the introducer starts one of
/// `replies`; otherwise the introducer is a key with Alt.
fn reply_string(buffer: &[u8], replies: &[&[u8]], read: impl Fn(&[u8]) -> Token) -> Step {
    let after = &buffer[2..];
    if replies.iter().any(|reply| after.starts_with(reply)) {
        string(buffer, false, read)
    } else if replies.iter().any(|reply| reply.starts_with(after)) {
        Step::Incomplete
    } else {
        alt(buffer)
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
    // The Linux console's F1 to F5: `ESC [ [ A` to `E`.
    if buffer.get(2) == Some(&b'[') {
        return match buffer.get(3) {
            None => Step::Incomplete,
            Some(&last @ b'A'..=b'E') => Step::Done(
                Token::Key(KeyEvent::new(
                    KeyCode::F(1 + last - b'A'),
                    KeyModifiers::NONE,
                )),
                4,
            ),
            Some(_) => Step::Done(Token::Ignored, 4),
        };
    }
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
    if matches!(
        (marker, intermediates, last),
        (Some(b'<'), b"", b'M' | b'm')
    ) {
        return match parse_sgr_mouse(&buffer[..used]) {
            Some(report) => Step::Mouse(report, used),
            None => Step::Done(Token::Ignored, used),
        };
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

/// A bracketed paste whose start marker ends before `start`; it is
/// incomplete until its end marker, however long that takes.
fn paste(buffer: &[u8], start: usize) -> Step {
    let rest = &buffer[start..];
    match find(rest, PASTE_END) {
        Some(at) => Step::Done(
            Token::Paste(String::from_utf8_lossy(&rest[..at]).into_owned()),
            start + at + PASTE_END.len(),
        ),
        None => Step::Incomplete,
    }
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}
