//! The text store and position types.

use std::fmt;
use std::sync::Arc;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// How a line was terminated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineEnding {
    /// `\n`
    Lf,
    /// `\r\n`
    CrLf,
    /// A lone `\r`
    Cr,
    /// The last line, which has no terminator.
    None,
}

impl LineEnding {
    fn len(self) -> usize {
        match self {
            LineEnding::Lf | LineEnding::Cr => 1,
            LineEnding::CrLf => 2,
            LineEnding::None => 0,
        }
    }
}

/// Where an invalid byte sequence was replaced by U+FFFD.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Replacement {
    /// Byte offset of the U+FFFD in the decoded text.
    pub offset: usize,
    /// Byte offset of the invalid sequence in the original bytes.
    pub original_offset: usize,
    /// Byte length of the invalid sequence in the original bytes.
    pub original_len: usize,
}

/// A position: byte offset, 1-based line, 1-based column in scalar values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Pos {
    pub offset: usize,
    pub line: usize,
    pub col: usize,
}

/// A range of text; `end` is exclusive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Range {
    pub start: Pos,
    pub end: Pos,
}

/// A position as given by a caller: an `offset`, or a `line` with an
/// optional `col` (default 1). If `offset` and `line` are both given they
/// must agree, otherwise resolving fails with [`TextError::Mismatch`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
pub struct PosSpec {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub col: Option<usize>,
}

impl PosSpec {
    pub fn at_offset(offset: usize) -> Self {
        PosSpec {
            offset: Some(offset),
            line: None,
            col: None,
        }
    }

    pub fn at_line_col(line: usize, col: usize) -> Self {
        PosSpec {
            offset: None,
            line: Some(line),
            col: Some(col),
        }
    }
}

/// A range as given by a caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct RangeSpec {
    pub start: PosSpec,
    pub end: PosSpec,
}

/// Why a position could not be resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextError {
    /// Offset is greater than the text length.
    OffsetOutOfRange,
    /// Offset is inside a multi-byte character.
    NotCharBoundary,
    /// Line is 0 or past the last line.
    LineOutOfRange,
    /// Column is 0 or past the end of the line.
    ColOutOfRange,
    /// Neither an offset nor a line was given, or `col` came without `line`.
    Incomplete,
    /// `offset` and `line`/`col` were both given and disagree.
    Mismatch,
    /// A range whose start is after its end.
    ReversedRange,
}

impl fmt::Display for TextError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            TextError::OffsetOutOfRange => "offset is past the end of the text",
            TextError::NotCharBoundary => "offset is not on a character boundary",
            TextError::LineOutOfRange => "line is out of range",
            TextError::ColOutOfRange => "column is out of range",
            TextError::Incomplete => "position needs an offset or a line",
            TextError::Mismatch => "offset and line/col disagree",
            TextError::ReversedRange => "range start is after its end",
        })
    }
}

impl std::error::Error for TextError {}

/// Decoded text with a line index.
///
/// On the wire a store is `{ "text": ..., "replacements": [...] }`; the
/// line index is rebuilt from the text on deserialisation.
///
/// It never changes, and a clone shares it: a worker thread that reads a
/// text while the session goes on has no copy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "TextStoreWire", into = "TextStoreWire")]
pub struct TextStore(Arc<Stored>);

/// What the clones of a [`TextStore`] share.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Stored {
    text: String,
    replacements: Vec<Replacement>,
    /// Byte offset of every line start. Always begins with 0. After a
    /// trailing terminator it holds one more, empty, line.
    line_starts: Vec<usize>,
    /// Ending of each entry in `line_starts`.
    endings: Vec<LineEnding>,
}

/// The serialised form of a [`TextStore`].
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "TextStore")]
struct TextStoreWire {
    text: String,
    replacements: Vec<Replacement>,
}

impl From<TextStoreWire> for TextStore {
    fn from(wire: TextStoreWire) -> Self {
        TextStore::index(wire.text, wire.replacements)
    }
}

impl From<TextStore> for TextStoreWire {
    fn from(store: TextStore) -> Self {
        let store = Arc::unwrap_or_clone(store.0);
        TextStoreWire {
            text: store.text,
            replacements: store.replacements,
        }
    }
}

impl JsonSchema for TextStore {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        TextStoreWire::schema_name()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        TextStoreWire::json_schema(generator)
    }
}

/// The bytes of the byte order mark that `text`, the start of a file,
/// starts with: 0 without one. It is no part of the file's content, so
/// what the first line is told by starts after it.
pub fn byte_order_mark_len(text: &str) -> usize {
    const MARK: char = '\u{feff}';
    if text.starts_with(MARK) {
        MARK.len_utf8()
    } else {
        0
    }
}

/// How many leading bytes of `bytes`, a chunk of a stream, can be
/// decoded now: all of them, except an incomplete multi-byte character
/// at the end, which may be completed by the next chunk. Bytes that
/// can never become a character are not held back.
pub fn complete_prefix_len(bytes: &[u8]) -> usize {
    let Some(last) = bytes.utf8_chunks().last() else {
        return 0;
    };
    let tail = last.invalid();
    let wanted = match tail.first() {
        Some(0xC2..=0xDF) => 2,
        Some(0xE0..=0xEF) => 3,
        Some(0xF0..=0xF4) => 4,
        _ => 0,
    };
    // `utf8_chunks` ends a chunk at the first byte that cannot continue
    // a sequence, so an invalid tail that is the end of the input and
    // is shorter than its lead byte asks for is a prefix: more may come.
    if last.valid().len() + tail.len() == bytes.len() && tail.len() < wanted {
        bytes.len() - tail.len()
    } else {
        bytes.len()
    }
}

impl TextStore {
    /// Whether this is the very text of `other`: a clone of it, not one
    /// read again.
    pub fn is_same(&self, other: &TextStore) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    /// Whether this is `older` with text added at its end, or the same text:
    /// each position in `older` is then the same place here.
    pub fn extends(&self, older: &TextStore) -> bool {
        if self.is_same(older) {
            return true;
        }
        let added = self.text().strip_prefix(older.text());
        // A line feed after a lone CR at the end makes them one line end.
        added.is_some_and(|added| !(older.text().ends_with('\r') && added.starts_with('\n')))
    }

    /// Decode `bytes` lossily and build the line index.
    pub fn from_bytes(bytes: &[u8]) -> Self {
        let mut text = String::with_capacity(bytes.len());
        let mut replacements = Vec::new();
        let mut original = 0;
        for chunk in bytes.utf8_chunks() {
            let valid = chunk.valid();
            text.push_str(valid);
            original += valid.len();
            let invalid = chunk.invalid();
            if !invalid.is_empty() {
                replacements.push(Replacement {
                    offset: text.len(),
                    original_offset: original,
                    original_len: invalid.len(),
                });
                text.push('\u{FFFD}');
                original += invalid.len();
            }
        }

        Self::index(text, replacements)
    }

    /// Decode `bytes` as ISO 8859-1 (Latin-1) and build the line index:
    /// each byte is the code point of the same number, so every byte
    /// sequence is valid and there are no replacements. A byte from
    /// 0x80 on is two bytes of the decoded text, which is what offsets
    /// count; nothing maps them back to the original bytes. The bytes
    /// 0x80 to 0x9F become the C1 controls, which [`crate::sanitise`]
    /// replaces like any other.
    pub fn from_latin1(bytes: &[u8]) -> Self {
        Self::index(bytes.iter().copied().map(char::from).collect(), Vec::new())
    }

    /// Build the line index over already decoded text.
    fn index(text: String, replacements: Vec<Replacement>) -> Self {
        let raw = text.as_bytes();
        let mut line_starts = vec![0];
        let mut endings = Vec::new();
        let mut i = 0;
        while i < raw.len() {
            let ending = match raw[i] {
                b'\n' => LineEnding::Lf,
                b'\r' if raw.get(i + 1) == Some(&b'\n') => LineEnding::CrLf,
                b'\r' => LineEnding::Cr,
                _ => {
                    i += 1;
                    continue;
                }
            };
            i += ending.len();
            endings.push(ending);
            line_starts.push(i);
        }
        endings.push(LineEnding::None);

        TextStore(Arc::new(Stored {
            text,
            replacements,
            line_starts,
            endings,
        }))
    }

    /// The decoded text.
    pub fn text(&self) -> &str {
        &self.0.text
    }

    /// Every place an invalid sequence was replaced, in order.
    pub fn replacements(&self) -> &[Replacement] {
        &self.0.replacements
    }

    /// Number of lines. A terminator at the very end does not start a new
    /// line; empty text counts as one (empty) line.
    pub fn line_count(&self) -> usize {
        let n = self.0.line_starts.len();
        if n > 1 && self.0.text.len() == self.0.line_starts[n - 1] {
            n - 1
        } else {
            n
        }
    }

    /// The byte offset of the start of every line, in order: of line 1
    /// first. After a line end at the very end there is one more, empty,
    /// line, which starts at the end of the text.
    pub fn line_starts(&self) -> &[usize] {
        &self.0.line_starts
    }

    /// The length in bytes of the longest line, terminators not counted;
    /// the same as the longest of every [`TextStore::line_text`], read
    /// off the line index without slicing the text.
    pub fn longest_line_len(&self) -> usize {
        (0..self.line_count())
            .map(|idx| self.line_end(idx) - self.0.line_starts[idx] - self.0.endings[idx].len())
            .max()
            .unwrap_or(0)
    }

    /// The ending of 1-based `line`, or `None` if out of range.
    pub fn line_ending(&self, line: usize) -> Option<LineEnding> {
        (1..=self.line_count())
            .contains(&line)
            .then(|| self.0.endings[line - 1])
    }

    /// The text of 1-based `line` without its terminator.
    pub fn line_text(&self, line: usize) -> Option<&str> {
        let ending = self.line_ending(line)?;
        Some(&self.0.text[self.0.line_starts[line - 1]..self.line_end(line - 1) - ending.len()])
    }

    /// End (exclusive, terminator included) of 0-based line index `idx`.
    fn line_end(&self, idx: usize) -> usize {
        self.0
            .line_starts
            .get(idx + 1)
            .copied()
            .unwrap_or(self.0.text.len())
    }

    /// Convert a byte offset to a full position.
    pub fn offset_to_pos(&self, offset: usize) -> Result<Pos, TextError> {
        let start = Pos {
            offset: 0,
            line: 1,
            col: 1,
        };
        self.offset_to_pos_from(start, offset)
    }

    /// What [`offset_to_pos`](TextStore::offset_to_pos) gives, counted on
    /// from `known`, a position in this text: on the same line at or after
    /// it, that costs only the characters between the two.
    pub fn offset_to_pos_from(&self, known: Pos, offset: usize) -> Result<Pos, TextError> {
        if offset > self.0.text.len() {
            return Err(TextError::OffsetOutOfRange);
        }
        if !self.0.text.is_char_boundary(offset) {
            return Err(TextError::NotCharBoundary);
        }
        let next_line = self.0.line_starts.get(known.line);
        let from = if known.offset <= offset && next_line.is_none_or(|&next| offset < next) {
            known
        } else {
            let line = self.0.line_starts.partition_point(|&s| s <= offset);
            Pos {
                offset: self.0.line_starts[line - 1],
                line,
                col: 1,
            }
        };
        Ok(Pos {
            offset,
            line: from.line,
            col: from.col + self.0.text[from.offset..offset].chars().count(),
        })
    }

    /// Convert a position spec to a byte offset.
    pub fn pos_to_offset(&self, spec: &PosSpec) -> Result<usize, TextError> {
        self.resolve(spec).map(|p| p.offset)
    }

    /// Resolve a position spec to a full position.
    pub fn resolve(&self, spec: &PosSpec) -> Result<Pos, TextError> {
        match (spec.offset, spec.line) {
            (Some(offset), None) if spec.col.is_none() => self.offset_to_pos(offset),
            (Some(offset), Some(_)) => {
                let pos = self.offset_to_pos(offset)?;
                let other = self.line_col_to_pos(spec.line, spec.col)?;
                if pos == other {
                    Ok(pos)
                } else {
                    Err(TextError::Mismatch)
                }
            }
            (None, Some(_)) => self.line_col_to_pos(spec.line, spec.col),
            _ => Err(TextError::Incomplete),
        }
    }

    /// The position of column `col` on the line of `from`, a position in
    /// this text at or before it, counting on from there: what
    /// [`resolve`](TextStore::resolve) gives for that line and column,
    /// at the cost of the characters between the two.
    pub fn along_line(&self, from: Pos, col: usize) -> Result<Pos, TextError> {
        if col < from.col {
            return Err(TextError::ColOutOfRange);
        }
        let end = self.line_end(from.line - 1);
        let is_last = from.line == self.0.line_starts.len();
        let mut offset = from.offset;
        let mut chars = self.0.text[offset..end].chars();
        for _ in from.col..col {
            offset += chars.next().ok_or(TextError::ColOutOfRange)?.len_utf8();
        }
        // Past the last character is only valid on the last line, where it
        // is the end of the text; elsewhere that offset is the next line.
        if offset == end && !is_last && col > 1 {
            return Err(TextError::ColOutOfRange);
        }
        Ok(Pos {
            offset,
            line: from.line,
            col,
        })
    }

    fn line_col_to_pos(&self, line: Option<usize>, col: Option<usize>) -> Result<Pos, TextError> {
        let line = line.ok_or(TextError::Incomplete)?;
        let col = col.unwrap_or(1);
        if line == 0 || line > self.0.line_starts.len() {
            return Err(TextError::LineOutOfRange);
        }
        let start = Pos {
            offset: self.0.line_starts[line - 1],
            line,
            col: 1,
        };
        self.along_line(start, col)
    }

    /// Resolve a range spec; the start must not be after the end.
    pub fn resolve_range(&self, spec: &RangeSpec) -> Result<Range, TextError> {
        let start = self.resolve(&spec.start)?;
        let end = self.resolve(&spec.end)?;
        if start.offset > end.offset {
            return Err(TextError::ReversedRange);
        }
        Ok(Range { start, end })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clone_shares_the_text_and_is_the_same_one() {
        let s = TextStore::from_bytes(b"one\ntwo");
        let clone = s.clone();
        assert_eq!(clone.text().as_ptr(), s.text().as_ptr());
        assert!(clone.is_same(&s));
        let read_again = TextStore::from_bytes(b"one\ntwo");
        assert_eq!(read_again, s);
        assert!(!read_again.is_same(&s));
    }

    #[test]
    fn a_text_extends_what_it_begins_with() {
        let store = |text: &str| TextStore::from_bytes(text.as_bytes());
        for (old, new, extends) in [
            ("", "a", true),
            ("a\nb", "a\nb", true),
            ("a\nb", "a\nbc\nd", true),
            ("a\nb", "a\nc", false),
            ("a\nb", "a\n", false),
            // The end of the last line moves.
            ("a\r", "a\r\n", false),
            ("a\r", "a\rb", true),
        ] {
            assert_eq!(store(new).extends(&store(old)), extends, "{old:?} {new:?}");
        }
    }

    #[test]
    fn one_byte_order_mark_at_the_start_is_counted() {
        assert_eq!(byte_order_mark_len("\u{feff}a"), 3);
        assert_eq!(byte_order_mark_len("\u{feff}\u{feff}a"), 3);
        assert_eq!(byte_order_mark_len("a\u{feff}"), 0);
        assert_eq!(byte_order_mark_len(""), 0);
    }
    use proptest::prelude::*;

    #[test]
    fn a_column_counted_on_from_an_earlier_one_is_the_one_resolved() {
        for text in ["a\u{e4}b\nc\u{1f600}\r\n\nlast \u{e4}", "one\n", ""] {
            let s = TextStore::from_bytes(text.as_bytes());
            for line in 1..=s.line_count() {
                for from in
                    (1..=8).filter_map(|col| s.resolve(&PosSpec::at_line_col(line, col)).ok())
                {
                    for col in from.col..=9 {
                        let resolved = s.resolve(&PosSpec::at_line_col(line, col));
                        assert_eq!(s.along_line(from, col), resolved, "{text:?} {from:?} {col}");
                    }
                    assert_eq!(
                        s.along_line(from, from.col - 1),
                        Err(TextError::ColOutOfRange)
                    );
                }
            }
        }
    }

    #[test]
    fn a_position_counted_on_from_any_other_is_the_one_of_its_offset() {
        for text in [
            "a\u{e4}b\nc\u{1f600}\r\n\r\r\nlast \u{e4}",
            "one\n",
            "one\r",
            "",
        ] {
            let s = TextStore::from_bytes(text.as_bytes());
            for known in (0..=text.len()).filter_map(|at| s.offset_to_pos(at).ok()) {
                for offset in 0..=text.len() + 1 {
                    assert_eq!(
                        s.offset_to_pos_from(known, offset),
                        s.offset_to_pos(offset),
                        "{text:?} {known:?} {offset}"
                    );
                }
            }
        }
    }

    #[test]
    fn every_line_start_is_listed_with_the_one_after_the_last_line_end() {
        for (text, starts) in [
            ("", &[0][..]),
            ("ab", &[0]),
            ("a\n\u{e4}\r\nb\r\r\nc", &[0, 2, 6, 8, 10]),
            ("a\r\n", &[0, 3]),
        ] {
            let s = TextStore::from_bytes(text.as_bytes());
            assert_eq!(s.line_starts(), starts, "{text:?}");
        }
    }

    #[test]
    fn the_longest_line_leaves_out_terminators_and_counts_the_last_line() {
        for (text, longest) in [
            ("", 0),
            ("\n", 0),
            ("ab\r\ncde\nf", 3),
            ("ab\r\ncd\r\n", 2),
            ("a\rbcd\r", 3),
            ("a\nb\nlonger", 6),
            ("\u{e5}\u{e4}\n", 4),
        ] {
            let s = TextStore::from_bytes(text.as_bytes());
            assert_eq!(s.longest_line_len(), longest, "{text:?}");
        }
    }

    #[test]
    fn store_serialises_text_and_replacements() {
        let s = TextStore::from_bytes(b"a\xffb\nc");
        let v = serde_json::to_value(&s).unwrap();
        assert_eq!(v["text"], "a\u{FFFD}b\nc");
        assert_eq!(v["replacements"][0]["original_len"], 1);
    }

    #[test]
    fn store_round_trips_with_line_index() {
        let s = TextStore::from_bytes(b"one\r\ntwo\xff\rthree\n");
        let back: TextStore = serde_json::from_value(serde_json::to_value(&s).unwrap()).unwrap();
        assert_eq!(back.text(), s.text());
        assert_eq!(back.replacements(), s.replacements());
        assert_eq!(back.line_count(), s.line_count());
        assert_eq!(back.line_ending(1), s.line_ending(1));
        assert_eq!(back.line_text(3), s.line_text(3));
    }

    #[test]
    fn store_schema_has_text_and_replacements() {
        let v = serde_json::to_value(schemars::schema_for!(TextStore)).unwrap();
        assert!(v["properties"]["text"].is_object());
        assert!(v["properties"]["replacements"].is_object());
    }

    const CRLF: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/text/crlf.txt"
    ));
    const MIXED: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/text/mixed-line-endings.txt"
    ));
    const INVALID: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/hostile/invalid-utf8.txt"
    ));

    #[test]
    fn crlf_line_count_and_endings() {
        let s = TextStore::from_bytes(CRLF);
        assert_eq!(s.line_count(), 3);
        for l in 1..=3 {
            assert_eq!(s.line_ending(l), Some(LineEnding::CrLf));
        }
        assert_eq!(s.line_ending(4), None);
        assert_eq!(s.line_text(2), Some("Line 2"));
    }

    #[test]
    fn invalid_utf8_reports_replacement_locations() {
        let s = TextStore::from_bytes(INVALID);
        assert!(!s.replacements().is_empty());
        let first = s.replacements()[0];
        let at = INVALID.iter().position(|&b| b == 0x80).unwrap();
        assert_eq!(first.original_offset, at);
        assert_eq!(first.original_len, 1);
        assert_eq!(first.offset, at);
        assert!(s.text()[first.offset..].starts_with('\u{FFFD}'));
        for r in s.replacements() {
            assert!(s.text()[r.offset..].starts_with('\u{FFFD}'));
        }
    }

    #[test]
    fn latin1_decodes_bytes_that_are_invalid_utf8_without_replacements() {
        let s = TextStore::from_latin1(b"caf\xe9\r\nna\xefve \xa3\n");
        assert_eq!(s.text(), "caf\u{e9}\r\nna\u{ef}ve \u{a3}\n");
        assert!(s.replacements().is_empty());
        assert_eq!(s.line_count(), 2);
        assert_eq!(s.line_ending(1), Some(LineEnding::CrLf));
        assert_eq!(s.line_text(2), Some("na\u{ef}ve \u{a3}"));
    }

    #[test]
    fn latin1_offsets_are_into_the_decoded_text() {
        let s = TextStore::from_latin1(b"\xe9\xe9x\n\xfc");
        // offsets: é0(2 bytes) é2 x4 \n5 | ü6
        assert_eq!(
            s.offset_to_pos(4).unwrap(),
            Pos {
                offset: 4,
                line: 1,
                col: 3
            }
        );
        assert_eq!(s.pos_to_offset(&PosSpec::at_line_col(2, 1)).unwrap(), 6);
        assert_eq!(s.offset_to_pos(1), Err(TextError::NotCharBoundary));
    }

    #[test]
    fn latin1_c1_bytes_become_c1_code_points_that_sanitising_replaces() {
        let s = TextStore::from_latin1(b"a\x9b31m\x85\x9cb");
        assert_eq!(s.text(), "a\u{9b}31m\u{85}\u{9c}b");
        assert_eq!(crate::sanitise(s.text()), "a\u{fffd}31m\u{fffd}\u{fffd}b");
    }

    #[test]
    fn decoded_offsets_shift_after_multibyte_replacement() {
        let s = TextStore::from_bytes(b"a\xC0\xAFb\xFFc");
        assert_eq!(s.text(), "a\u{FFFD}\u{FFFD}b\u{FFFD}c");
        let r = s.replacements();
        assert_eq!(r.len(), 3);
        assert_eq!(
            (r[2].offset, r[2].original_offset, r[2].original_len),
            (1 + 3 + 3 + 1, 4, 1)
        );
    }

    #[test]
    fn offset_to_pos_table() {
        let s = TextStore::from_bytes("ab\nc\u{e9}d\n\nend".as_bytes());
        // offsets: a0 b1 \n2 | c3 é4(2 bytes) d6 \n7 | \n8 | e9 n10 d11
        let table = [
            (0, 1, 1),
            (2, 1, 3), // line end, before the terminator
            (3, 2, 1), // line start
            (6, 2, 3), // after a two-byte char: col counts scalars
            (8, 3, 1), // empty line
            (9, 4, 1),
            (12, 4, 4), // end of text
        ];
        for (offset, line, col) in table {
            assert_eq!(
                s.offset_to_pos(offset),
                Ok(Pos { offset, line, col }),
                "offset {offset}"
            );
        }
    }

    #[test]
    fn errors_never_panic() {
        let s = TextStore::from_bytes("a\u{e9}\nb".as_bytes());
        assert_eq!(s.offset_to_pos(99), Err(TextError::OffsetOutOfRange));
        assert_eq!(s.offset_to_pos(2), Err(TextError::NotCharBoundary));
        assert_eq!(
            s.resolve(&PosSpec::at_line_col(0, 1)),
            Err(TextError::LineOutOfRange)
        );
        assert_eq!(
            s.resolve(&PosSpec::at_line_col(3, 1)),
            Err(TextError::LineOutOfRange)
        );
        assert_eq!(
            s.resolve(&PosSpec::at_line_col(1, 0)),
            Err(TextError::ColOutOfRange)
        );
        assert_eq!(
            s.resolve(&PosSpec::at_line_col(1, 9)),
            Err(TextError::ColOutOfRange)
        );
        assert_eq!(
            s.resolve(&PosSpec::at_line_col(1, 5)),
            Err(TextError::ColOutOfRange)
        );
        assert_eq!(s.resolve(&PosSpec::default()), Err(TextError::Incomplete));
        assert_eq!(
            s.resolve(&PosSpec {
                col: Some(1),
                ..Default::default()
            }),
            Err(TextError::Incomplete)
        );
    }

    #[test]
    fn line_col_input_matches_offset_to_pos() {
        let s = TextStore::from_bytes("ab\nc\u{e9}d\n\nend".as_bytes());
        for o in [0, 2, 3, 6, 8, 9, 12] {
            let pos = s.offset_to_pos(o).unwrap();
            let spec = PosSpec::at_line_col(pos.line, pos.col);
            assert_eq!(s.pos_to_offset(&spec), Ok(o));
            assert_eq!(s.resolve(&spec), Ok(pos));
        }
    }

    #[test]
    fn line_only_defaults_col_to_one() {
        let s = TextStore::from_bytes(b"one\ntwo\nthree\nfour\nfive");
        let spec: RangeSpec =
            serde_json::from_str(r#"{"start":{"line":1},"end":{"line":4}}"#).unwrap();
        let r = s.resolve_range(&spec).unwrap();
        assert_eq!((r.start.offset, r.end.offset), (0, 14));
        let by_offset: PosSpec = serde_json::from_str(r#"{"offset":4}"#).unwrap();
        assert_eq!(s.resolve(&by_offset).unwrap().line, 2);
    }

    #[test]
    fn offset_and_line_must_agree() {
        let s = TextStore::from_bytes(b"one\ntwo");
        let ok = PosSpec {
            offset: Some(4),
            line: Some(2),
            col: None,
        };
        assert_eq!(s.resolve(&ok).unwrap().offset, 4);
        let bad = PosSpec {
            offset: Some(4),
            line: Some(1),
            col: Some(1),
        };
        assert_eq!(s.resolve(&bad), Err(TextError::Mismatch));
        let rev = RangeSpec {
            start: PosSpec::at_offset(5),
            end: PosSpec::at_offset(1),
        };
        assert_eq!(s.resolve_range(&rev), Err(TextError::ReversedRange));
    }

    #[test]
    fn lone_cr_is_a_line_break() {
        let s = TextStore::from_bytes(MIXED);
        assert_eq!(s.line_count(), 7);
        let expected = [
            LineEnding::Lf,
            LineEnding::CrLf,
            LineEnding::Lf,
            LineEnding::Cr,
            LineEnding::CrLf,
            LineEnding::Lf,
            LineEnding::None,
        ];
        for (i, e) in expected.iter().enumerate() {
            assert_eq!(s.line_ending(i + 1), Some(*e), "line {}", i + 1);
        }
        assert_eq!(s.line_text(4), Some("lone CR follows"));
        assert_eq!(s.line_text(5), Some("after the lone CR"));
        assert_eq!(s.line_ending(8), None);
        let s = TextStore::from_bytes(b"a\rb");
        assert_eq!(s.line_count(), 2);
        assert_eq!(s.line_ending(2), Some(LineEnding::None));
    }

    #[test]
    fn trailing_terminator_and_empty_text() {
        let s = TextStore::from_bytes(b"a\n");
        assert_eq!(s.line_count(), 1);
        assert_eq!(
            s.offset_to_pos(2),
            Ok(Pos {
                offset: 2,
                line: 2,
                col: 1
            })
        );
        assert_eq!(s.pos_to_offset(&PosSpec::at_line_col(2, 1)), Ok(2));
        let e = TextStore::from_bytes(b"");
        assert_eq!(e.line_count(), 1);
        assert_eq!(
            e.offset_to_pos(0),
            Ok(Pos {
                offset: 0,
                line: 1,
                col: 1
            })
        );
    }

    proptest! {
        #[test]
        fn latin1_decoding_is_lossless(
            head in proptest::collection::vec(any::<u8>(), 0..64),
            high in 0x80u8..=0xff,
            tail in proptest::collection::vec(any::<u8>(), 0..64),
        ) {
            let bytes = [head, vec![high], tail].concat();
            let s = TextStore::from_latin1(&bytes);
            let back: Vec<u8> = s.text().chars().map(|c| u8::try_from(u32::from(c)).unwrap()).collect();
            prop_assert_eq!(back, bytes);
            prop_assert!(s.replacements().is_empty());
        }

        #[test]
        fn round_trip_every_valid_offset(bytes in proptest::collection::vec(any::<u8>(), 0..512)) {
            let s = TextStore::from_bytes(&bytes);
            for o in 0..=s.text().len() {
                if !s.text().is_char_boundary(o) { continue; }
                let pos = s.offset_to_pos(o).unwrap();
                prop_assert_eq!(pos.offset, o);
                prop_assert_eq!(s.pos_to_offset(&PosSpec::at_offset(pos.offset)), Ok(o));
                prop_assert_eq!(s.pos_to_offset(&PosSpec::at_line_col(pos.line, pos.col)), Ok(o));
            }
        }

        #[test]
        fn resolve_line_col_equals_offset_to_pos(bytes in proptest::collection::vec(any::<u8>(), 0..512)) {
            let s = TextStore::from_bytes(&bytes);
            for o in 0..=s.text().len() {
                if !s.text().is_char_boundary(o) { continue; }
                let pos = s.offset_to_pos(o).unwrap();
                prop_assert_eq!(s.resolve(&PosSpec::at_line_col(pos.line, pos.col)), Ok(pos));
            }
        }
    }
}
