//! One key and its notation: `j`, `G`, `space`, `ctrl-o`, `alt-left`, `f1`.
//!
//! # Notation
//!
//! A key is zero or more modifiers followed by a base key, joined with
//! `-`. Modifier and named-key names are lowercase; a printable
//! character keeps its case (`g` and `G` are different keys).
//!
//! * Modifiers: `ctrl`, `alt`, `shift`. Parsing accepts any order;
//!   formatting always writes `ctrl-alt-shift`.
//! * Named keys: `space`, `enter`, `esc`, `tab`, `backspace`, `delete`,
//!   `insert`, `home`, `end`, `pgup`, `pgdn`, `up`, `down`, `left`,
//!   `right`, `f1` to `f24`.
//! * Any other single character (a Unicode scalar without control or
//!   whitespace) is a printable key, so the literal minus is `-` and
//!   with a modifier `ctrl--`. There is no `minus` alias.
//! * `shift` applies to named keys only (`shift-tab`, `shift-f5`).
//!   For printable characters shift is part of the character: write
//!   `G`, never `shift-g`, which is an error.
//! * Terminals cannot tell `ctrl-a` from `ctrl-A`, so `ctrl-<ASCII
//!   uppercase>` is accepted and normalised to lowercase.
//! * `<char>` is a pseudo-key for bindings (never typed): it matches any
//!   printable character, with no modifier. It takes no modifiers.
//! * `ctrl-i`, `ctrl-m` and `ctrl-[` are the same bytes as `tab`,
//!   `enter` and `esc`; parsing yields those keys (keeping `alt`) and
//!   they are never formatted with the ctrl spelling. `ctrl-h` stays a
//!   distinct key from `backspace`.

use std::borrow::Cow;
use std::fmt;

use pathlamp_command::did_you_mean;
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// The base of a key. A space is `Char(' ')`, written `space`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum KeyCode {
    Char(char),
    Enter,
    Esc,
    Tab,
    Backspace,
    Delete,
    Insert,
    Home,
    End,
    PageUp,
    PageDown,
    Up,
    Down,
    Left,
    Right,
    /// A function key, `1..=24`.
    F(u8),
    /// The pseudo-key `<char>`: in a binding, matches any printable
    /// character typed at that position. Never produced by a terminal.
    AnyChar,
}

/// Held modifiers. `shift` is only meaningful for non-character keys.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Modifiers {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

/// A base key plus modifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Key {
    pub code: KeyCode,
    pub mods: Modifiers,
}

/// Why a key notation string did not parse. The payload names the
/// offending part.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyParseError {
    Empty,
    /// The text before a `-` is not `ctrl`, `alt` or `shift`.
    UnknownModifier(String),
    /// The base key is neither a named key nor a single printable character.
    UnknownKey(String),
    /// A modifier is not followed by a key (`ctrl-`).
    DanglingModifier(String),
    DuplicateModifier(String),
    /// `shift` on a printable character; write the shifted character.
    ShiftOnPrintable(String),
}

impl fmt::Display for KeyParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(f, "empty key notation"),
            Self::UnknownModifier(m) => {
                write!(f, "unknown modifier {m:?}")?;
                if let Some(meant) = did_you_mean(m, MODIFIERS) {
                    write!(f, "; did you mean `{meant}`?")?;
                }
                write!(f, " (expected ctrl, alt or shift)")
            }
            Self::UnknownKey(k) => {
                write!(f, "unknown key {k:?}")?;
                match did_you_mean(k, NAMED.iter().map(|(name, _)| *name)) {
                    Some(meant) => write!(f, "; did you mean `{meant}`?"),
                    None => Ok(()),
                }
            }
            Self::DanglingModifier(m) => write!(f, "modifier {m:?} is not followed by a key"),
            Self::DuplicateModifier(m) => write!(f, "duplicate modifier {m:?}"),
            Self::ShiftOnPrintable(k) => write!(
                f,
                "shift applies to named keys only; write the shifted character instead of {k:?}"
            ),
        }
    }
}

impl std::error::Error for KeyParseError {}

/// The notation of [`KeyCode::AnyChar`].
const ANY_CHAR: &str = "<char>";

/// The modifiers a notation may start with.
const MODIFIERS: [&str; 3] = ["ctrl", "alt", "shift"];

const NAMED: &[(&str, KeyCode)] = &[
    ("space", KeyCode::Char(' ')),
    ("enter", KeyCode::Enter),
    ("esc", KeyCode::Esc),
    ("tab", KeyCode::Tab),
    ("backspace", KeyCode::Backspace),
    ("delete", KeyCode::Delete),
    ("insert", KeyCode::Insert),
    ("home", KeyCode::Home),
    ("end", KeyCode::End),
    ("pgup", KeyCode::PageUp),
    ("pgdn", KeyCode::PageDown),
    ("up", KeyCode::Up),
    ("down", KeyCode::Down),
    ("left", KeyCode::Left),
    ("right", KeyCode::Right),
];

fn is_printable(c: char) -> bool {
    !c.is_control() && !c.is_whitespace()
}

fn parse_code(text: &str) -> Result<KeyCode, KeyParseError> {
    if text == ANY_CHAR {
        return Ok(KeyCode::AnyChar);
    }
    let mut chars = text.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        return if is_printable(c) {
            Ok(KeyCode::Char(c))
        } else {
            Err(KeyParseError::UnknownKey(text.to_string()))
        };
    }
    if let Some((_, code)) = NAMED.iter().find(|(name, _)| *name == text) {
        return Ok(*code);
    }
    if let Some(digits) = text.strip_prefix('f')
        && !digits.starts_with('0')
        && digits.bytes().all(|b| b.is_ascii_digit())
        && let Ok(n) = digits.parse::<u8>()
        && (1..=24).contains(&n)
    {
        return Ok(KeyCode::F(n));
    }
    Err(KeyParseError::UnknownKey(text.to_string()))
}

impl Key {
    /// True when this key is what [`parse`] would produce for its
    /// spelling: no ctrl alias of `tab`/`enter`/`esc`, no ctrl-uppercase,
    /// no shift on a character, and only valid characters and F numbers.
    pub fn is_canonical(&self) -> bool {
        match self.code {
            KeyCode::Char(c) => {
                (c == ' ' || is_printable(c))
                    && !(self.mods.shift
                        || self.mods.ctrl
                            && (c.is_ascii_uppercase() || matches!(c, 'i' | 'm' | '[')))
            }
            KeyCode::F(n) => (1..=24).contains(&n),
            KeyCode::AnyChar => self.mods == Modifiers::default(),
            _ => true,
        }
    }
}

/// Parses one key. See the module documentation for the notation.
pub fn parse(s: &str) -> Result<Key, KeyParseError> {
    if s.is_empty() {
        return Err(KeyParseError::Empty);
    }
    let mut mods = Modifiers::default();
    let mut rest = s;
    let code = loop {
        let Some(i) = rest.find('-').filter(|_| rest.chars().count() > 1) else {
            break parse_code(rest)?;
        };
        let name = &rest[..i];
        let flag = match name {
            "ctrl" => &mut mods.ctrl,
            "alt" => &mut mods.alt,
            "shift" => &mut mods.shift,
            _ => return Err(KeyParseError::UnknownModifier(name.to_string())),
        };
        if std::mem::replace(flag, true) {
            return Err(KeyParseError::DuplicateModifier(name.to_string()));
        }
        rest = &rest[i + 1..];
        if rest.is_empty() {
            return Err(KeyParseError::DanglingModifier(name.to_string()));
        }
    };
    if code == KeyCode::AnyChar && mods != Modifiers::default() {
        return Err(KeyParseError::UnknownKey(s.to_string()));
    }
    let mut code = code;
    if let KeyCode::Char(c) = code {
        if mods.shift {
            return Err(KeyParseError::ShiftOnPrintable(s.to_string()));
        }
        if mods.ctrl {
            let c = c.to_ascii_lowercase();
            match c {
                'i' => (code, mods.ctrl) = (KeyCode::Tab, false),
                'm' => (code, mods.ctrl) = (KeyCode::Enter, false),
                '[' => (code, mods.ctrl) = (KeyCode::Esc, false),
                _ => code = KeyCode::Char(c),
            }
        }
    }
    Ok(Key { code, mods })
}

/// Formats a key in its canonical spelling; the inverse of [`parse`]
/// for canonical keys.
pub fn format(key: &Key) -> String {
    key.to_string()
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (on, name) in [
            (self.mods.ctrl, "ctrl"),
            (self.mods.alt, "alt"),
            (self.mods.shift, "shift"),
        ] {
            if on {
                write!(f, "{name}-")?;
            }
        }
        match self.code {
            KeyCode::Char(c) => match NAMED.iter().find(|(_, code)| *code == self.code) {
                Some((name, _)) => f.write_str(name),
                None => write!(f, "{c}"),
            },
            KeyCode::F(n) => write!(f, "f{n}"),
            KeyCode::AnyChar => f.write_str(ANY_CHAR),
            code => {
                let (name, _) = NAMED
                    .iter()
                    .find(|(_, c)| *c == code)
                    .expect("every named code is in NAMED");
                f.write_str(name)
            }
        }
    }
}

impl std::str::FromStr for Key {
    type Err = KeyParseError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        parse(s)
    }
}

impl Serialize for Key {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Key {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        parse(&s).map_err(serde::de::Error::custom)
    }
}

impl JsonSchema for Key {
    fn schema_name() -> Cow<'static, str> {
        Cow::Borrowed("Key")
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "string",
            "description": "One key in canonical notation, e.g. `j`, `G`, `ctrl-o`, `alt-left`, `f1`."
        })
    }
}
