//! The JSON grammar (RFC 8259): a validator that records the depth at
//! which every line starts, and a scanner over one line's tokens. Both
//! are iterative: the nesting is a counter and a stack on the heap, so a
//! file of a million `[` cannot overflow the call stack.

use std::ops::Range;

use crate::plan::Stopped;

fn stopped(offset: usize, message: &str) -> Stopped {
    Stopped {
        offset,
        message: message.to_string(),
    }
}

pub(crate) fn is_white_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r')
}

const BOM: &str = "\u{feff}";

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Value,
    ValueOrClose,
    KeyOrClose,
    Key,
    Colon,
    AfterValue,
}

/// Checks that `text` is one JSON value with white space around it (and,
/// with `allow_bom`, one U+FEFF before it). When `depths` is given, it
/// gets the depth at which each line starts, line 1 first; a terminator
/// at the very end of the text gives one entry more than the text has
/// lines.
pub(crate) fn validate(
    text: &str,
    allow_bom: bool,
    mut depths: Option<&mut Vec<u32>>,
) -> Result<(), Stopped> {
    let b = text.as_bytes();
    let mut i = if allow_bom && text.starts_with(BOM) {
        BOM.len()
    } else {
        0
    };
    if let Some(d) = depths.as_deref_mut() {
        d.push(0);
    }
    // `true` for an object, `false` for an array.
    let mut stack: Vec<bool> = Vec::new();
    let mut state = State::Value;
    loop {
        i = skip_white_space(b, i, stack.len(), depths.as_deref_mut());
        let Some(&c) = b.get(i) else {
            return if state == State::AfterValue && stack.is_empty() {
                Ok(())
            } else {
                Err(stopped(i, "unexpected end of text"))
            };
        };
        match state {
            State::Value | State::ValueOrClose => match c {
                b'{' => {
                    stack.push(true);
                    state = State::KeyOrClose;
                    i += 1;
                }
                b'[' => {
                    stack.push(false);
                    state = State::ValueOrClose;
                    i += 1;
                }
                b']' if state == State::ValueOrClose => {
                    stack.pop();
                    state = State::AfterValue;
                    i += 1;
                }
                b'"' => {
                    i = string(b, i)?;
                    state = State::AfterValue;
                }
                b'-' | b'0'..=b'9' => {
                    i = number(b, i)?;
                    state = State::AfterValue;
                }
                b't' => {
                    i = literal(b, i, b"true")?;
                    state = State::AfterValue;
                }
                b'f' => {
                    i = literal(b, i, b"false")?;
                    state = State::AfterValue;
                }
                b'n' => {
                    i = literal(b, i, b"null")?;
                    state = State::AfterValue;
                }
                _ => return Err(stopped(i, "expected a value")),
            },
            State::KeyOrClose | State::Key => match c {
                b'}' if state == State::KeyOrClose => {
                    stack.pop();
                    state = State::AfterValue;
                    i += 1;
                }
                b'"' => {
                    i = string(b, i)?;
                    state = State::Colon;
                }
                _ if state == State::KeyOrClose => {
                    return Err(stopped(i, "expected a string key or }"));
                }
                _ => return Err(stopped(i, "expected a string key")),
            },
            State::Colon => {
                if c != b':' {
                    return Err(stopped(i, "expected :"));
                }
                state = State::Value;
                i += 1;
            }
            State::AfterValue => match stack.last() {
                None => return Err(stopped(i, "extra text after the value")),
                Some(true) => match c {
                    b',' => {
                        state = State::Key;
                        i += 1;
                    }
                    b'}' => {
                        stack.pop();
                        i += 1;
                    }
                    _ => return Err(stopped(i, "expected , or }")),
                },
                Some(false) => match c {
                    b',' => {
                        state = State::Value;
                        i += 1;
                    }
                    b']' => {
                        stack.pop();
                        i += 1;
                    }
                    _ => return Err(stopped(i, "expected , or ]")),
                },
            },
        }
    }
}

/// Skips white space from `i`; each line terminator passed starts a line
/// at `depth`.
fn skip_white_space(
    b: &[u8],
    mut i: usize,
    depth: usize,
    mut depths: Option<&mut Vec<u32>>,
) -> usize {
    while let Some(&c) = b.get(i) {
        if !is_white_space(c) {
            break;
        }
        i += 1;
        let ends_line = match c {
            b'\n' => true,
            b'\r' => b.get(i) != Some(&b'\n'),
            _ => false,
        };
        if ends_line && let Some(d) = depths.as_deref_mut() {
            d.push(u32::try_from(depth).unwrap_or(u32::MAX));
        }
    }
    i
}

fn hex4(b: &[u8], i: usize) -> Result<u32, Stopped> {
    let mut n = 0;
    for k in 0..4 {
        let digit = match b.get(i + k) {
            Some(c @ b'0'..=b'9') => c - b'0',
            Some(c @ b'a'..=b'f') => c - b'a' + 10,
            Some(c @ b'A'..=b'F') => c - b'A' + 10,
            Some(_) => return Err(stopped(i + k, "expected four hex digits")),
            None => return Err(stopped(b.len(), "unexpected end of text")),
        };
        n = n * 16 + u32::from(digit);
    }
    Ok(n)
}

/// `i` is at the opening quote; returns the offset after the closing one.
fn string(b: &[u8], mut i: usize) -> Result<usize, Stopped> {
    i += 1;
    loop {
        match b.get(i) {
            None => return Err(stopped(b.len(), "unterminated string")),
            Some(b'"') => return Ok(i + 1),
            Some(0..=0x1f) => return Err(stopped(i, "control character in string")),
            Some(b'\\') => match b.get(i + 1) {
                Some(b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't') => i += 2,
                Some(b'u') => {
                    let n = hex4(b, i + 2)?;
                    i += 6;
                    match n {
                        0xd800..=0xdbff => {
                            if b.get(i) != Some(&b'\\') || b.get(i + 1) != Some(&b'u') {
                                return Err(stopped(i.min(b.len()), "lone surrogate in string"));
                            }
                            if !(0xdc00..=0xdfff).contains(&hex4(b, i + 2)?) {
                                return Err(stopped(i, "lone surrogate in string"));
                            }
                            i += 6;
                        }
                        0xdc00..=0xdfff => return Err(stopped(i - 6, "lone surrogate in string")),
                        _ => {}
                    }
                }
                Some(_) => return Err(stopped(i + 1, "invalid escape in string")),
                None => return Err(stopped(b.len(), "unterminated string")),
            },
            Some(_) => i += 1,
        }
    }
}

fn digits(b: &[u8], mut i: usize) -> Result<usize, Stopped> {
    let start = i;
    while b.get(i).is_some_and(u8::is_ascii_digit) {
        i += 1;
    }
    if i == start {
        return Err(stopped(i.min(b.len()), "invalid number"));
    }
    Ok(i)
}

fn number(b: &[u8], mut i: usize) -> Result<usize, Stopped> {
    if b[i] == b'-' {
        i += 1;
    }
    match b.get(i) {
        Some(b'0') => i += 1,
        Some(b'1'..=b'9') => i = digits(b, i)?,
        _ => return Err(stopped(i.min(b.len()), "invalid number")),
    }
    if b.get(i) == Some(&b'.') {
        i = digits(b, i + 1)?;
    }
    if matches!(b.get(i), Some(b'e' | b'E')) {
        i += 1;
        if matches!(b.get(i), Some(b'+' | b'-')) {
            i += 1;
        }
        i = digits(b, i)?;
    }
    Ok(i)
}

fn literal(b: &[u8], i: usize, word: &[u8]) -> Result<usize, Stopped> {
    if b[i..].starts_with(word) {
        Ok(i + word.len())
    } else {
        Err(stopped(i, "invalid value"))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tok {
    Open,
    Close,
    Comma,
    Colon,
    Str,
    Number,
    Constant,
    Other,
}

/// The tokens of one line, as ranges of the whole text. It takes any
/// text without failing: what is no token is `Other`, one character at
/// a time.
pub(crate) struct Tokens<'a> {
    text: &'a str,
    i: usize,
    end: usize,
}

pub(crate) fn tokens(text: &str, range: Range<usize>) -> Tokens<'_> {
    let ok = range.start <= range.end
        && text.is_char_boundary(range.start)
        && text.is_char_boundary(range.end);
    let (mut i, end) = if ok { (range.start, range.end) } else { (0, 0) };
    if i == 0 && end > 0 && text.starts_with(BOM) {
        i = BOM.len();
    }
    Tokens { text, i, end }
}

impl Iterator for Tokens<'_> {
    type Item = (Range<usize>, Tok);

    fn next(&mut self) -> Option<Self::Item> {
        let b = &self.text.as_bytes()[..self.end];
        while b.get(self.i).copied().is_some_and(is_white_space) {
            self.i += 1;
        }
        let start = self.i;
        let c = *b.get(start)?;
        let tok = match c {
            b'{' | b'[' => Tok::Open,
            b'}' | b']' => Tok::Close,
            b',' => Tok::Comma,
            b':' => Tok::Colon,
            _ => Tok::Other,
        };
        if tok != Tok::Other {
            self.i += 1;
            return Some((start..self.i, tok));
        }
        let tok = if c == b'"' {
            self.i += 1;
            while let Some(&c) = b.get(self.i) {
                self.i += 1;
                match c {
                    b'"' => break,
                    b'\\' if self.i < b.len() => self.i += 1,
                    _ => {}
                }
            }
            while !self.text.is_char_boundary(self.i) {
                self.i += 1;
            }
            Tok::Str
        } else if c == b'-' || c.is_ascii_alphanumeric() {
            while b
                .get(self.i)
                .is_some_and(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'+' | b'.'))
            {
                self.i += 1;
            }
            let word = &b[start..self.i];
            if matches!(word, b"true" | b"false" | b"null") {
                Tok::Constant
            } else if c == b'-' || c.is_ascii_digit() {
                Tok::Number
            } else {
                Tok::Other
            }
        } else {
            self.i += self.text[start..].chars().next().map_or(1, char::len_utf8);
            Tok::Other
        };
        Some((start..self.i.min(self.end), tok))
    }
}
