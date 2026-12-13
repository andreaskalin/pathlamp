//! Coloured text to document model: SGR sequences become span styles,
//! every other escape sequence is skipped.
//!
//! Coloured input (`git diff --color | pathlamp -`, a CI log) holds
//! escape sequences. The document keeps them in its text, since the
//! text is never discarded (`doc.text` gives them sanitised, `^[[31m`),
//! and its `line` blocks' spans cover only the stretches between them:
//! a sequence lies between two spans as a markdown delimiter does, and
//! layout, which draws spans, never draws it.
//!
//! # The state machine
//!
//! Each line is read byte by byte. A byte other than ESC is text. An ESC
//! starts a sequence, which ends as a terminal ends it:
//!
//! * `ESC [`: a CSI, parameter bytes (`0x30`–`0x3F`), intermediate bytes
//!   (`0x20`–`0x2F`), a final byte (`0x40`–`0x7E`). It is SGR when the
//!   final byte is `m`, there is no intermediate, and the parameters are
//!   digits and separators only (so `CSI > 4 ; 2 m`, with a private
//!   marker, is not); SGR changes the style in force.
//! * `ESC ]`: an OSC, ended by BEL or `ESC \`.
//! * `ESC P`, `ESC X`, `ESC ^`, `ESC _`: a DCS, SOS, PM or APC, ended by
//!   `ESC \`. CAN and SUB abort any of these control strings (ECMA-48):
//!   the string ends before them and they are text again.
//! * `ESC`, intermediate bytes, a final byte (`0x30`–`0x7E`): `ESC 7`,
//!   `ESC c`, `ESC ( B`.
//! * `ESC` and any other byte: the ESC alone.
//!
//! A sequence never runs past the end of its line. One that is cut, by
//! the end of the line or by a byte that cannot continue it, ends where
//! it was cut: an ESC there starts the next sequence, any other byte is
//! text again. Every byte of the line is so either in a sequence, which
//! no span covers, or text, which a span covers: nothing is lost, and no
//! ESC is ever inside a span.
//!
//! Positions are counted as the parser walks a line, from the block's
//! start, not asked of the store per span: a long line of many spans
//! parses in time linear in its length.
//!
//! The style in force carries over a line ending, as on a terminal,
//! until a reset. A line that holds sequences but no text has one empty
//! span at its end, so that layout tells it from a plain line, which has
//! no span and is laid out as its source.

use pathlamp_model::{Document, Span, SpanKind, SpanStyle};
use pathlamp_text::{Pos, Range, TextStore};

const ESC: u8 = 0x1b;
const BEL: u8 = 0x07;
const CAN: u8 = 0x18;
const SUB: u8 = 0x1a;

/// Bytes of a text that [`has_sgr`] looks at.
const SNIFF_BYTES: usize = 4096;

/// The eight colours of SGR 30–37, in the theme's names; 90–97 are their
/// `bright-` variants.
const COLOURS: [&str; 8] = [
    "black", "red", "green", "yellow", "blue", "magenta", "cyan", "white",
];

/// Whether the first 4 096 bytes of `text` hold an SGR sequence.
pub fn has_sgr(text: &str) -> bool {
    let bytes = text.as_bytes();
    let prefix = &bytes[..bytes.len().min(SNIFF_BYTES)];
    prefix.split(|&b| b == b'\n' || b == b'\r').any(|line| {
        let mut at = 0;
        while at < line.len() {
            if line[at] == ESC {
                let (end, sgr) = sequence(line, at);
                if sgr.is_some() {
                    return true;
                }
                at = end;
            } else {
                at += 1;
            }
        }
        false
    })
}

/// A document of kind `text` for coloured `text`: one `line` block per
/// line, whose spans cover the visible stretches with the style in
/// force.
pub fn parse_ansi(path: &str, text: TextStore) -> Document {
    let mut document = Document::from_text(path, text);
    let Document { text, blocks, .. } = &mut document;
    let source = text.text();
    let mut style = SpanStyle::default();
    for block in blocks.iter_mut() {
        let base = block.source.start.offset;
        let mut cursor = Cursor {
            source,
            at: block.source.start,
        };
        let mut span = |start: usize, end: usize, style: &SpanStyle| {
            let range = Range {
                start: cursor.pos(start),
                end: cursor.pos(end),
            };
            let mut span = Span::new(SpanKind::Text, range, &source[start..end]);
            span.style = (!style.is_plain()).then(|| style.clone());
            span
        };
        let line = &source.as_bytes()[base..block.source.end.offset];
        let mut text_from = None;
        let mut sequences = false;
        let mut at = 0;
        while at < line.len() {
            if line[at] == ESC {
                if let Some(from) = text_from.take() {
                    block.spans.push(span(base + from, base + at, &style));
                }
                sequences = true;
                let (end, sgr) = sequence(line, at);
                if let Some(parameters) = sgr {
                    apply(&mut style, parameters);
                }
                at = end;
            } else {
                text_from.get_or_insert(at);
                at += 1;
            }
        }
        if let Some(from) = text_from {
            block
                .spans
                .push(span(base + from, base + line.len(), &style));
        }
        if sequences && block.spans.is_empty() {
            let end = base + line.len();
            block.spans.push(span(end, end, &style));
        }
    }
    document
}

/// The position of offsets of one line, asked for in increasing order:
/// each is counted on from the last, so a line of many spans costs its
/// length once, not once per span.
struct Cursor<'a> {
    source: &'a str,
    at: Pos,
}

impl Cursor<'_> {
    /// The position of `offset`, at or after the last one asked for and
    /// on the same line.
    fn pos(&mut self, offset: usize) -> Pos {
        self.at.col += self.source[self.at.offset..offset].chars().count();
        self.at.offset = offset;
        self.at
    }
}

/// The end of the sequence that starts with the ESC at `line[at]`, and
/// its parameters if it is SGR.
fn sequence(line: &[u8], at: usize) -> (usize, Option<&[u8]>) {
    match line.get(at + 1) {
        None => (line.len(), None),
        Some(b'[') => csi(line, at + 2),
        Some(b']') => (string(line, at + 2, true), None),
        Some(b'P' | b'X' | b'^' | b'_') => (string(line, at + 2, false), None),
        Some(0x20..=0x2f) => {
            let end = skip(line, at + 1, 0x20..=0x2f);
            match line.get(end) {
                Some(0x30..=0x7e) => (end + 1, None),
                _ => (end, None),
            }
        }
        Some(0x30..=0x7e) => (at + 2, None),
        Some(_) => (at + 1, None),
    }
}

/// A CSI whose parameters start at `from`: its end, and its parameters
/// if it is SGR.
fn csi(line: &[u8], from: usize) -> (usize, Option<&[u8]>) {
    let parameters_end = skip(line, from, 0x30..=0x3f);
    let end = skip(line, parameters_end, 0x20..=0x2f);
    match line.get(end) {
        Some(&last @ 0x40..=0x7e) => {
            let parameters = &line[from..parameters_end];
            let sgr = last == b'm'
                && parameters_end == end
                && parameters
                    .iter()
                    .all(|&b| b.is_ascii_digit() || b == b';' || b == b':');
            (end + 1, sgr.then_some(parameters))
        }
        _ => (end, None),
    }
}

/// The end of a control string (OSC, DCS, SOS, PM, APC) whose payload
/// starts at `from`: after `ESC \`, or after BEL for an OSC (`bel`). An
/// ESC that is not `ESC \` ends it where it is and starts the next
/// sequence; CAN and SUB abort it (ECMA-48) and are text again, as a byte
/// that cuts a CSI is.
fn string(line: &[u8], from: usize, bel: bool) -> usize {
    let mut at = from;
    while at < line.len() {
        match line[at] {
            BEL if bel => return at + 1,
            CAN | SUB => return at,
            ESC if line.get(at + 1) == Some(&b'\\') => return at + 2,
            ESC => return at,
            _ => at += 1,
        }
    }
    at
}

/// The first offset from `from` whose byte is not in `bytes`.
fn skip(line: &[u8], from: usize, bytes: std::ops::RangeInclusive<u8>) -> usize {
    let mut at = from;
    while line.get(at).is_some_and(|b| bytes.contains(b)) {
        at += 1;
    }
    at
}

/// `style` changed by the SGR `parameters`. An empty parameter is 0, a
/// reset; a parameter that is not mapped, or holds a sub-parameter
/// (`4:3`), is ignored.
fn apply(style: &mut SpanStyle, parameters: &[u8]) {
    let codes: Vec<Option<u16>> = parameters
        .split(|&b| b == b';')
        .map(|p| {
            if p.is_empty() {
                Some(0)
            } else {
                std::str::from_utf8(p).ok()?.parse().ok()
            }
        })
        .collect();
    let code = |i: usize| codes.get(i).copied().flatten();
    let byte = |i: usize| code(i).and_then(|c| u8::try_from(c).ok());
    let mut i = 0;
    while i < codes.len() {
        match code(i) {
            Some(0) => *style = SpanStyle::default(),
            Some(1) => style.bold = true,
            Some(2) => style.dim = true,
            Some(3) => style.italic = true,
            Some(4) => style.underline = true,
            Some(7) => style.reverse = true,
            Some(9) => style.strike = true,
            Some(22) => (style.bold, style.dim) = (false, false),
            Some(23) => style.italic = false,
            Some(24) => style.underline = false,
            Some(27) => style.reverse = false,
            Some(29) => style.strike = false,
            Some(c @ 30..=37) => style.fg = Some(named(c - 30, false)),
            Some(39) => style.fg = None,
            Some(c @ 40..=47) => style.bg = Some(named(c - 40, false)),
            Some(49) => style.bg = None,
            Some(c @ 90..=97) => style.fg = Some(named(c - 90, true)),
            Some(c @ 100..=107) => style.bg = Some(named(c - 100, true)),
            Some(c @ (38 | 48)) => {
                // `38;5;N` and `38;2;R;G;B`; the parameters of a cut or
                // out-of-range one are passed over.
                let (colour, used) = match code(i + 1) {
                    Some(5) => (byte(i + 2).map(|n| format!("indexed:{n}")), 2),
                    Some(2) => {
                        let colour = match (byte(i + 2), byte(i + 3), byte(i + 4)) {
                            (Some(r), Some(g), Some(b)) => Some(format!("#{r:02x}{g:02x}{b:02x}")),
                            _ => None,
                        };
                        (colour, 4)
                    }
                    _ => (None, 0),
                };
                if colour.is_some() {
                    if c == 38 {
                        style.fg = colour;
                    } else {
                        style.bg = colour;
                    }
                }
                i += used;
            }
            _ => {}
        }
        i += 1;
    }
}

/// The theme's name of colour `index` (0–7) of SGR, `bright` or not.
fn named(index: u16, bright: bool) -> String {
    let name = COLOURS[usize::from(index)];
    if bright {
        format!("bright-{name}")
    } else {
        name.to_owned()
    }
}
