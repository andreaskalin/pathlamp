//! The outline of a data document: the keys of a JSON text and the
//! elements of an XML text, by depth.

use crate::{Kind, json, xml};

/// One entry of the outline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The depth, from 1.
    pub level: u8,
    /// The key as written (without its quotes, not unescaped), `[n]`
    /// for an object or array that is an element of an array, the
    /// element's name for XML, or `… N more`.
    pub name: String,
    /// The byte offset of the start of the key or of the element.
    pub offset: usize,
}

/// The most entries listed; the rest are counted in a last entry.
const MAX_ENTRIES: usize = 2_000;

/// Collects entries up to the cap and counts the ones left out.
struct Collector {
    depth: usize,
    entries: Vec<Entry>,
    left_out: usize,
    first_left_out: Option<(u8, usize)>,
}

impl Collector {
    fn new(depth: u8) -> Self {
        Collector {
            depth: usize::from(depth),
            entries: Vec::new(),
            left_out: 0,
            first_left_out: None,
        }
    }

    /// Takes an entry at `level` (from 1) if it is within the depth.
    fn add(&mut self, level: usize, name: &str, offset: usize) {
        if level > self.depth {
            return;
        }
        let level = u8::try_from(level).unwrap_or(u8::MAX);
        if self.entries.len() < MAX_ENTRIES {
            self.entries.push(Entry {
                level,
                name: name.to_owned(),
                offset,
            });
        } else {
            self.left_out += 1;
            self.first_left_out.get_or_insert((level, offset));
        }
    }

    fn finish(mut self) -> Vec<Entry> {
        if let Some((level, offset)) = self.first_left_out {
            self.entries.push(Entry {
                level,
                name: format!("\u{2026} {} more", self.left_out),
                offset,
            });
        }
        self.entries
    }
}

/// The entries of `text` of `kind` down to `depth`; none for JSON
/// Lines and for text that is not valid. A key's offset is that of its
/// opening quote, an array element's that of its `{` or `[`, an XML
/// element's that of its `<`.
pub fn outline(text: &str, kind: Kind, depth: u8) -> Vec<Entry> {
    let mut collector = Collector::new(depth);
    match kind {
        Kind::JsonLines => return Vec::new(),
        Kind::Json => {
            if json::validate(text, true, None).is_err() {
                return Vec::new();
            }
            keys(text, &mut collector);
        }
        Kind::Xml => {
            if xml::validate(text).is_err() {
                return Vec::new();
            }
            xml::elements(text, |level, name, offset| {
                collector.add(level, name, offset);
            });
        }
    }
    collector.finish()
}

/// What a container of the valid JSON text is.
enum Frame {
    Object {
        expect_key: bool,
    },
    /// The index the next element gets.
    Array {
        next: usize,
    },
}

/// Walks the valid JSON `text`.
fn keys(text: &str, out: &mut Collector) {
    let b = text.as_bytes();
    let mut stack: Vec<Frame> = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        match c {
            b'"' => {
                let end = string_end(b, i);
                match stack.last_mut() {
                    Some(Frame::Object { expect_key }) if *expect_key => {
                        *expect_key = false;
                        out.add(stack.len(), &text[i + 1..end - 1], i);
                    }
                    Some(Frame::Array { next }) => *next += 1,
                    _ => {}
                }
                i = end;
                continue;
            }
            b'{' | b'[' => {
                if let Some(Frame::Array { next }) = stack.last_mut() {
                    let index = *next;
                    *next += 1;
                    out.add(stack.len(), &format!("[{index}]"), i);
                }
                stack.push(if c == b'{' {
                    Frame::Object { expect_key: true }
                } else {
                    Frame::Array { next: 0 }
                });
            }
            b'}' | b']' => {
                stack.pop();
            }
            b',' => {
                if let Some(Frame::Object { expect_key }) = stack.last_mut() {
                    *expect_key = true;
                }
            }
            b'-' | b'0'..=b'9' | b't' | b'f' | b'n' => {
                // A scalar: it is one element of an array, once.
                if let Some(Frame::Array { next }) = stack.last_mut() {
                    *next += 1;
                }
                i += 1;
                while b
                    .get(i)
                    .is_some_and(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'+' | b'-'))
                {
                    i += 1;
                }
                continue;
            }
            _ => {}
        }
        i += 1;
    }
}

/// The offset after the closing quote of the string that opens at `i`.
fn string_end(b: &[u8], mut i: usize) -> usize {
    i += 1;
    while let Some(&c) = b.get(i) {
        match c {
            b'"' => return i + 1,
            b'\\' => i += 2,
            _ => i += 1,
        }
    }
    b.len()
}
