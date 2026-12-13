//! The abstract style: a foreground colour and modifiers. There is no
//! background field, so "themes never set a background" cannot be broken.

use std::fmt;
use std::str::FromStr;

use serde::de::{self, Deserialize, Deserializer};

/// A foreground colour: one of the 16 named ANSI colours, a 256-colour
/// palette index, or true colour.
///
/// Named colours are roles the terminal's own palette fills in; `Rgb` is
/// for user themes and token themes. `Indexed` is a position in the
/// xterm 256-colour palette (written `indexed:N`); it is what `Rgb`
/// degrades to on a 256-colour terminal, and built-in themes do not use
/// it. Degrading any of them to what the terminal can show is
/// `pathlamp-term`'s job.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Color {
    Black,
    Red,
    Green,
    Yellow,
    Blue,
    Magenta,
    Cyan,
    White,
    BrightBlack,
    BrightRed,
    BrightGreen,
    BrightYellow,
    BrightBlue,
    BrightMagenta,
    BrightCyan,
    BrightWhite,
    Indexed(u8),
    Rgb(u8, u8, u8),
}

const NAMES: [(&str, Color); 16] = [
    ("black", Color::Black),
    ("red", Color::Red),
    ("green", Color::Green),
    ("yellow", Color::Yellow),
    ("blue", Color::Blue),
    ("magenta", Color::Magenta),
    ("cyan", Color::Cyan),
    ("white", Color::White),
    ("bright-black", Color::BrightBlack),
    ("bright-red", Color::BrightRed),
    ("bright-green", Color::BrightGreen),
    ("bright-yellow", Color::BrightYellow),
    ("bright-blue", Color::BrightBlue),
    ("bright-magenta", Color::BrightMagenta),
    ("bright-cyan", Color::BrightCyan),
    ("bright-white", Color::BrightWhite),
];

impl FromStr for Color {
    type Err = String;

    /// A colour name (`red`, `bright-blue`, ...), `indexed:N` (0-255) or
    /// `#rrggbb`.
    fn from_str(s: &str) -> Result<Self, String> {
        if let Some(n) = s.strip_prefix("indexed:") {
            let ok = !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit());
            return n
                .parse::<u8>()
                .ok()
                .filter(|_| ok)
                .map(Color::Indexed)
                .ok_or_else(|| {
                    format!("invalid colour `{s}`: expected `indexed:N` with N in 0..=255")
                });
        }
        if let Some(hex) = s.strip_prefix('#') {
            let ok = hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit());
            if !ok {
                return Err(format!("invalid colour `{s}`: expected `#rrggbb`"));
            }
            let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).unwrap_or(0);
            return Ok(Color::Rgb(byte(0), byte(2), byte(4)));
        }
        NAMES
            .iter()
            .find(|(name, _)| *name == s)
            .map(|(_, c)| *c)
            .ok_or_else(|| {
                format!("invalid colour `{s}`: expected a name such as `red` or `bright-blue`, or `#rrggbb`")
            })
    }
}

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Color::Rgb(r, g, b) => write!(f, "#{r:02x}{g:02x}{b:02x}"),
            Color::Indexed(n) => write!(f, "indexed:{n}"),
            named => {
                let name = NAMES
                    .iter()
                    .find(|(_, c)| c == named)
                    .map_or("", |(n, _)| *n);
                f.write_str(name)
            }
        }
    }
}

impl<'de> Deserialize<'de> for Color {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        s.parse().map_err(de::Error::custom)
    }
}

/// Underline kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Hash, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Underline {
    #[default]
    None,
    Single,
    Curly,
}

/// What a class looks like: a foreground colour and modifiers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Hash, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Style {
    pub fg: Option<Color>,
    pub bold: bool,
    pub italic: bool,
    pub underline: Underline,
    pub strikethrough: bool,
    /// Swaps the foreground and the background the terminal has. An
    /// attribute, not a colour: themes still set no background.
    pub reverse: bool,
}
