//! XML: a checker that the text is one well-formed document, and a
//! scanner that splits one line of such a document into rows.
//!
//! Both are iterative: the open elements are a stack on the heap, so a
//! document of a million nested elements cannot overflow the call
//! stack. Entities are not resolved and no DTD is read.
//!
//! The checker also finds the elements that are **kept as written**:
//! those with text that is not white space among their content (text
//! only, or mixed with child elements; a CDATA section counts as text),
//! those with `xml:space="preserve"`, and those with no content at all
//! (`<a></a>`). Only the outermost of nested kept elements is listed.
//!
//! The scanner works on one line at a time from a [`LineStart`], the
//! state the document is in where the line starts; the plan records one
//! per line by running the scanner over the whole text once.

use std::ops::Range;

use crate::plan::{Class, Event, Piece, Stopped};

const BOM: &str = "\u{feff}";

fn stopped(offset: usize, message: &str) -> Stopped {
    Stopped {
        offset,
        message: message.to_string(),
    }
}

fn is_white_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r')
}

/// The first byte of a name: a letter, `_`, `:` or any character
/// outside ASCII.
fn is_name_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || matches!(b, b'_' | b':') || b >= 0x80
}

fn is_name_byte(b: u8) -> bool {
    is_name_start(b) || b.is_ascii_digit() || matches!(b, b'-' | b'.')
}

/// The offset after the name that starts at `i`, or `None` when no name
/// starts there.
fn name_end(b: &[u8], i: usize) -> Option<usize> {
    if !b.get(i).copied().is_some_and(is_name_start) {
        return None;
    }
    let mut k = i + 1;
    while b.get(k).copied().is_some_and(is_name_byte) {
        k += 1;
    }
    Some(k)
}

fn skip_white_space(b: &[u8], mut i: usize) -> usize {
    while b.get(i).copied().is_some_and(is_white_space) {
        i += 1;
    }
    i
}

/// The offset after the first `needle` at or after `from`.
fn find(text: &str, from: usize, needle: &str) -> Option<usize> {
    text.get(from..)?
        .find(needle)
        .map(|k| from + k + needle.len())
}

/// The offset after the `>` that ends a DOCTYPE whose inside starts at
/// `from`: quotes, brackets of the internal subset and comments in it
/// are skipped.
fn doctype_end(b: &[u8], from: usize) -> Option<usize> {
    let mut state = Doctype::default();
    let mut k = from;
    while k < b.len() {
        let (next, done) = state.step(b, k);
        k = next;
        if done {
            return Some(k);
        }
    }
    None
}

/// Where the scanner is inside a DOCTYPE.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Doctype {
    brackets: u32,
    quote: Option<u8>,
    comment: bool,
}

impl Doctype {
    /// Takes the byte at `k` (and the rest of `-->` or `<!--` when it
    /// starts one); returns the next offset and whether the DOCTYPE
    /// ended there.
    fn step(&mut self, b: &[u8], k: usize) -> (usize, bool) {
        let c = b[k];
        if self.comment {
            if b[k..].starts_with(b"-->") {
                self.comment = false;
                return (k + 3, false);
            }
            return (k + 1, false);
        }
        if let Some(q) = self.quote {
            if c == q {
                self.quote = None;
            }
            return (k + 1, false);
        }
        match c {
            b'<' if b[k..].starts_with(b"<!--") => {
                self.comment = true;
                return (k + 4, false);
            }
            b'"' | b'\'' => self.quote = Some(c),
            b'[' => self.brackets += 1,
            b']' => self.brackets = self.brackets.saturating_sub(1),
            b'>' if self.brackets == 0 => return (k + 1, true),
            _ => {}
        }
        (k + 1, false)
    }
}

/// An element whose end tag has not been read yet.
struct Open {
    /// Where its start tag starts.
    start: usize,
    name: Range<usize>,
    preserve: bool,
    /// Text that is not white space, or a CDATA section, in its content.
    has_text: bool,
    /// Anything at all in its content.
    has_content: bool,
}

/// Checks that `text` is one well-formed XML document (one U+FEFF may
/// come first): the tokens are well formed, the tags balance with
/// matching names, and there is one root element. Returns the elements
/// kept as written, outermost only, in the order of the text.
pub(crate) fn validate(text: &str) -> Result<Vec<Range<usize>>, Stopped> {
    let b = text.as_bytes();
    let mut i = if text.starts_with(BOM) { BOM.len() } else { 0 };
    let mut stack: Vec<Open> = Vec::new();
    let mut kept: Vec<Range<usize>> = Vec::new();
    let mut root_seen = false;
    let mut doctype_seen = false;
    while i < b.len() {
        if b[i] != b'<' {
            let end = text[i..].find('<').map_or(b.len(), |k| i + k);
            let first = skip_white_space(b, i);
            match stack.last_mut() {
                None if first < end => {
                    return Err(stopped(first, "text outside the root element"));
                }
                None => {}
                Some(top) => {
                    top.has_content = true;
                    top.has_text |= first < end;
                }
            }
            i = end;
            continue;
        }
        let rest = &b[i..];
        if rest.starts_with(b"<!--") {
            i = find(text, i + 4, "-->").ok_or_else(|| stopped(b.len(), "unterminated comment"))?;
            if let Some(top) = stack.last_mut() {
                top.has_content = true;
            }
        } else if rest.starts_with(b"<![CDATA[") {
            let Some(top) = stack.last_mut() else {
                return Err(stopped(i, "a CDATA section outside the root element"));
            };
            top.has_content = true;
            top.has_text = true;
            i = find(text, i + 9, "]]>")
                .ok_or_else(|| stopped(b.len(), "unterminated CDATA section"))?;
        } else if rest.starts_with(b"<?") {
            if name_end(b, i + 2).is_none() {
                return Err(stopped(
                    (i + 2).min(b.len()),
                    "expected a name after <? in a processing instruction",
                ));
            }
            i = find(text, i + 2, "?>")
                .ok_or_else(|| stopped(b.len(), "unterminated processing instruction"))?;
            if let Some(top) = stack.last_mut() {
                top.has_content = true;
            }
        } else if rest.starts_with(b"<!DOCTYPE") {
            if root_seen || doctype_seen {
                return Err(stopped(
                    i,
                    "a DOCTYPE is only allowed once, before the root",
                ));
            }
            doctype_seen = true;
            i = doctype_end(b, i + 9).ok_or_else(|| stopped(b.len(), "unterminated DOCTYPE"))?;
        } else if rest.starts_with(b"<!") {
            return Err(stopped(i, "unknown markup after <!"));
        } else if rest.starts_with(b"</") {
            let name_start = i + 2;
            let Some(name_stop) = name_end(b, name_start) else {
                return Err(stopped(
                    name_start.min(b.len()),
                    "expected a name in an end tag",
                ));
            };
            let close = skip_white_space(b, name_stop);
            match b.get(close) {
                Some(b'>') => {}
                Some(_) => return Err(stopped(close, "expected > to end an end tag")),
                None => return Err(stopped(b.len(), "unterminated end tag")),
            }
            let end = close + 1;
            let Some(open) = stack.pop() else {
                return Err(stopped(i, "an end tag with no element open"));
            };
            if text[open.name.clone()] != text[name_start..name_stop] {
                return Err(stopped(
                    name_start,
                    "the end tag's name is not the open element's",
                ));
            }
            if let Some(parent) = stack.last_mut() {
                parent.has_content = true;
            }
            if open.preserve || open.has_text || !open.has_content {
                while kept.last().is_some_and(|k| k.start > open.start) {
                    kept.pop();
                }
                kept.push(open.start..end);
            }
            i = end;
        } else {
            if root_seen && stack.is_empty() {
                return Err(stopped(i, "a second root element"));
            }
            let (end, open) = start_tag(text, i)?;
            root_seen = true;
            if let Some(parent) = stack.last_mut() {
                parent.has_content = true;
            }
            if let Some(open) = open {
                stack.push(open);
            }
            i = end;
        }
    }
    if !stack.is_empty() {
        return Err(stopped(b.len(), "an element is not closed"));
    }
    if !root_seen {
        return Err(stopped(b.len(), "no root element"));
    }
    Ok(kept)
}

/// Reads the start tag or empty-element tag at `i`: the offset after it
/// and, for a start tag, the element it opens.
fn start_tag(text: &str, i: usize) -> Result<(usize, Option<Open>), Stopped> {
    let b = text.as_bytes();
    let Some(name_stop) = name_end(b, i + 1) else {
        return Err(stopped((i + 1).min(b.len()), "expected a name after <"));
    };
    let mut preserve = false;
    let mut k = name_stop;
    loop {
        let after_space = skip_white_space(b, k);
        let spaced = after_space > k;
        k = after_space;
        match b.get(k) {
            None => return Err(stopped(b.len(), "unterminated tag")),
            Some(b'>') => {
                let open = Open {
                    start: i,
                    name: i + 1..name_stop,
                    preserve,
                    has_text: false,
                    has_content: false,
                };
                return Ok((k + 1, Some(open)));
            }
            Some(b'/') => {
                return match b.get(k + 1) {
                    Some(b'>') => Ok((k + 2, None)),
                    None => Err(stopped(b.len(), "unterminated tag")),
                    Some(_) => Err(stopped(k + 1, "expected > after / in a tag")),
                };
            }
            Some(_) if !spaced => {
                return Err(stopped(k, "expected white space before an attribute"));
            }
            Some(_) => {}
        }
        let Some(attribute_stop) = name_end(b, k) else {
            return Err(stopped(k, "expected an attribute name"));
        };
        let attribute = k..attribute_stop;
        k = skip_white_space(b, attribute_stop);
        match b.get(k) {
            Some(b'=') => {}
            None => return Err(stopped(b.len(), "unterminated tag")),
            Some(_) => return Err(stopped(k, "expected = after an attribute name")),
        }
        k = skip_white_space(b, k + 1);
        let quote = match b.get(k) {
            Some(&q @ (b'"' | b'\'')) => q,
            None => return Err(stopped(b.len(), "unterminated tag")),
            Some(_) => return Err(stopped(k, "expected a quoted attribute value")),
        };
        let value_start = k + 1;
        let mut v = value_start;
        loop {
            match b.get(v) {
                None => return Err(stopped(b.len(), "unterminated attribute value")),
                Some(&c) if c == quote => break,
                Some(_) => v += 1,
            }
        }
        if &text[attribute] == "xml:space" && &text[value_start..v] == "preserve" {
            preserve = true;
        }
        k = v + 1;
    }
}

/// What the lines of a document start inside.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Lex {
    /// Between markup: text, or white space between tags.
    #[default]
    Content,
    /// Inside a tag after its name; `start` for a start tag (or an
    /// empty-element tag), `quote` inside an attribute value.
    Tag {
        start: bool,
        quote: Option<u8>,
    },
    Comment,
    Pi,
    Cdata,
    Doctype(Doctype),
}

/// The state of the document where a line starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct LineStart {
    /// How many elements laid out by rows are open.
    depth: usize,
    lex: Lex,
    /// The end of the kept element the line is inside; the line is
    /// inside none when it starts at or after this offset.
    kept_end: usize,
}

/// The state at the start of each line of a valid document: `lines`
/// are the lines' ranges, in order.
pub(crate) fn line_starts(
    text: &str,
    kept: &[Range<usize>],
    lines: impl Iterator<Item = Range<usize>>,
) -> Vec<LineStart> {
    let mut state = LineStart::default();
    let mut starts = Vec::new();
    for range in lines {
        starts.push(state);
        scan(text, kept, range, &mut state, &mut |_| {});
    }
    starts
}

/// The rows of one line, `text[range]`, of a valid document, from the
/// state the line starts in; `state` becomes the state after the line.
///
/// A line that starts inside a token or a kept element is shown as
/// written up to where that ends, in a row of depth 0 (no indent: its
/// white space is the file's). Outside them every token starts a row:
/// an end tag one level out, anything else at the depth of the open
/// elements; white space between tokens is not shown.
pub(crate) fn scan(
    text: &str,
    kept: &[Range<usize>],
    range: Range<usize>,
    state: &mut LineStart,
    emit: &mut impl FnMut(Event),
) {
    let b = text.as_bytes();
    let end = range.end.min(b.len());
    let mut i = range.start;
    if i == 0 && text.starts_with(BOM) {
        i = BOM.len();
    }
    let mut out = Out { emit, rows: 0 };
    if state.lex != Lex::Content || state.kept_end > i {
        out.row(0);
    }
    while i < end {
        let in_kept = i < state.kept_end;
        match state.lex {
            Lex::Content if b[i] == b'<' => {
                let rest = &b[i..end];
                let start_tag = !rest.starts_with(b"</")
                    && !rest.starts_with(b"<!")
                    && !rest.starts_with(b"<?");
                if !in_kept {
                    if rest.starts_with(b"</") {
                        state.depth = state.depth.saturating_sub(1);
                    }
                    out.row(state.depth);
                    if start_tag {
                        let k = kept.partition_point(|k| k.start < i);
                        if let Some(element) = kept.get(k).filter(|k| k.start == i) {
                            state.kept_end = element.end;
                        }
                    }
                }
                let (opener, lex, class) = if rest.starts_with(b"<!--") {
                    (4, Lex::Comment, Class::Comment)
                } else if rest.starts_with(b"<![CDATA[") {
                    (9, Lex::Cdata, Class::Text)
                } else if rest.starts_with(b"<!") {
                    (2, Lex::Doctype(Doctype::default()), Class::Tag)
                } else if rest.starts_with(b"<?") {
                    (2, Lex::Pi, Class::Tag)
                } else if rest.starts_with(b"</") {
                    let lex = Lex::Tag {
                        start: false,
                        quote: None,
                    };
                    (2, lex, Class::Punctuation)
                } else {
                    let lex = Lex::Tag {
                        start: true,
                        quote: None,
                    };
                    (1, lex, Class::Punctuation)
                };
                let opener_end = (i + opener).min(end);
                out.piece(i..opener_end, class);
                i = opener_end;
                state.lex = lex;
                if matches!(lex, Lex::Tag { .. }) {
                    let name_stop = name_end(&b[..end], i).unwrap_or(i);
                    out.piece(i..name_stop, Class::Tag);
                    i = name_stop;
                }
            }
            Lex::Content => {
                let stop = text[i..end].find('<').map_or(end, |k| i + k);
                if in_kept {
                    out.piece(i..stop, Class::Text);
                    i = stop;
                } else {
                    // White space between tags, which is not shown; any
                    // other text (not in a valid document) is a row.
                    let first = skip_white_space(&b[..stop], i);
                    if first < stop {
                        out.row(state.depth);
                        out.piece(first..stop, Class::Text);
                    }
                    i = stop;
                }
            }
            Lex::Tag {
                start,
                quote: Some(q),
            } => {
                let stop = match b[i..end].iter().position(|&c| c == q) {
                    Some(k) => {
                        state.lex = Lex::Tag { start, quote: None };
                        i + k + 1
                    }
                    None => end,
                };
                out.piece(i..stop, Class::String);
                i = stop;
            }
            Lex::Tag { start, quote: None } => {
                let c = b[i];
                if is_white_space(c) {
                    let stop = skip_white_space(&b[..end], i);
                    out.piece(i..stop, Class::Plain);
                    i = stop;
                } else if c == b'"' || c == b'\'' {
                    state.lex = Lex::Tag {
                        start,
                        quote: Some(c),
                    };
                    let stop = match b[i + 1..end].iter().position(|&x| x == c) {
                        Some(k) => {
                            state.lex = Lex::Tag { start, quote: None };
                            i + 1 + k + 1
                        }
                        None => end,
                    };
                    out.piece(i..stop, Class::String);
                    i = stop;
                } else if c == b'>' || (c == b'/' && b.get(i + 1) == Some(&b'>') && i + 1 < end) {
                    let stop = if c == b'>' { i + 1 } else { i + 2 };
                    out.piece(i..stop, Class::Punctuation);
                    if c == b'>' && start && !in_kept {
                        state.depth += 1;
                    }
                    state.lex = Lex::Content;
                    i = stop;
                } else if let Some(stop) = name_end(&b[..end], i) {
                    out.piece(i..stop, Class::Attribute);
                    i = stop;
                } else {
                    let stop = next_char(text, i, end);
                    out.piece(i..stop, Class::Punctuation);
                    i = stop;
                }
            }
            Lex::Comment => i = until(text, i, end, "-->", Class::Comment, state, &mut out),
            Lex::Pi => i = until(text, i, end, "?>", Class::Tag, state, &mut out),
            Lex::Cdata => i = until(text, i, end, "]]>", Class::Text, state, &mut out),
            Lex::Doctype(mut doctype) => {
                let mut k = i;
                let mut done = false;
                while k < end && !done {
                    (k, done) = doctype.step(&b[..end], k);
                }
                state.lex = if done {
                    Lex::Content
                } else {
                    Lex::Doctype(doctype)
                };
                out.piece(i..k, Class::Tag);
                i = k;
            }
        }
    }
    if out.rows == 0 {
        out.row(state.depth);
    }
}

/// Shows `text[i..]` up to and with `closer`, or to the line's `end`;
/// at `closer` the token ends and the scanner is between markup again.
fn until<E: FnMut(Event)>(
    text: &str,
    i: usize,
    end: usize,
    closer: &str,
    class: Class,
    state: &mut LineStart,
    out: &mut Out<'_, E>,
) -> usize {
    let stop = match text[i..end].find(closer) {
        Some(k) => {
            state.lex = Lex::Content;
            i + k + closer.len()
        }
        None => end,
    };
    out.piece(i..stop, class);
    stop
}

/// Where the scanner reports to, and how many rows it reported.
struct Out<'e, E: FnMut(Event)> {
    emit: &'e mut E,
    rows: usize,
}

impl<E: FnMut(Event)> Out<'_, E> {
    fn row(&mut self, depth: usize) {
        self.rows += 1;
        (self.emit)(Event::Row { depth });
    }

    /// A piece, unless it is empty.
    fn piece(&mut self, range: Range<usize>, class: Class) {
        if range.start < range.end {
            (self.emit)(Event::Piece(Piece {
                range,
                class,
                space_before: false,
            }));
        }
    }
}

/// The offset after the character at `i`, at most `end`.
fn next_char(text: &str, i: usize, end: usize) -> usize {
    let len = text[i..].chars().next().map_or(1, char::len_utf8);
    (i + len).min(end)
}

#[cfg(test)]
mod tests {
    use crate::{Kind, plan};

    /// The rows of every line as text, `depth|pieces`.
    fn shown(text: &str) -> Vec<String> {
        let p = plan(text, Kind::Xml).expect("valid");
        let mut out = Vec::new();
        for (i, range) in crate::plan::line_ranges(text).enumerate() {
            for row in p.rows(text, i + 1, range) {
                let pieces: String = row.pieces.iter().map(|p| &text[p.range.clone()]).collect();
                out.push(format!("{}|{pieces}", row.depth));
            }
        }
        out
    }

    #[test]
    fn a_byte_order_mark_is_skipped_and_not_shown() {
        assert_eq!(shown("\u{feff}<a><b/></a>"), ["0|<a>", "1|<b/>", "0|</a>"]);
    }

    #[test]
    fn crlf_lines_are_lines() {
        assert_eq!(
            shown("<a>\r\n  <b/>\r\n</a>\r\n"),
            ["0|<a>", "1|<b/>", "0|</a>"]
        );
    }

    #[test]
    fn white_space_in_an_end_tag_is_shown() {
        assert_eq!(shown("<a><b/></a  >"), ["0|<a>", "1|<b/>", "0|</a  >"]);
    }

    #[test]
    fn a_doctype_with_a_comment_in_its_subset_ends_at_its_own_angle_bracket() {
        let text = "<!DOCTYPE a [<!-- ]> --><!ELEMENT a ANY>]><a><b/></a>";
        assert_eq!(
            shown(text),
            [
                "0|<!DOCTYPE a [<!-- ]> --><!ELEMENT a ANY>]>",
                "0|<a>",
                "1|<b/>",
                "0|</a>"
            ]
        );
    }

    #[test]
    fn an_element_with_only_white_space_is_two_rows_and_an_empty_one_is_one() {
        assert_eq!(
            shown("<a><b> </b><c></c></a>"),
            ["0|<a>", "1|<b>", "1|</b>", "1|<c></c>", "0|</a>"]
        );
    }

    #[test]
    fn nested_kept_elements_are_one_run() {
        assert_eq!(
            shown("<a><p>x<q>y</q></p><r/></a>"),
            ["0|<a>", "1|<p>x<q>y</q></p>", "1|<r/>", "0|</a>"]
        );
    }
}

/// Calls `found` with the depth (from 1), name and start offset of
/// every start tag and empty-element tag of the valid `text`, in order.
pub(crate) fn elements(text: &str, mut found: impl FnMut(usize, &str, usize)) {
    let b = text.as_bytes();
    let mut i = if text.starts_with(BOM) { BOM.len() } else { 0 };
    let mut depth = 0usize;
    while i < b.len() {
        if b[i] != b'<' {
            i = text[i..].find('<').map_or(b.len(), |k| i + k);
            continue;
        }
        let rest = &b[i..];
        let next = if rest.starts_with(b"<!--") {
            find(text, i + 4, "-->")
        } else if rest.starts_with(b"<![CDATA[") {
            find(text, i + 9, "]]>")
        } else if rest.starts_with(b"<?") {
            find(text, i + 2, "?>")
        } else if rest.starts_with(b"<!DOCTYPE") {
            doctype_end(b, i + 9)
        } else if rest.starts_with(b"</") {
            depth = depth.saturating_sub(1);
            find(text, i + 2, ">")
        } else {
            let Ok((end, open)) = start_tag(text, i) else {
                return;
            };
            let name_stop = name_end(b, i + 1).unwrap_or(i + 1);
            found(depth + 1, &text[i + 1..name_stop], i);
            if open.is_some() {
                depth += 1;
            }
            Some(end)
        };
        let Some(next) = next else {
            return;
        };
        i = next;
    }
}
