//! Paths in prose: the scan of a markdown document for candidates and
//! the weave of verified links into it. Pure: whether a candidate names
//! a file is for the caller to find out.
//!
//! [`candidates`] reads the leaf `text` and `code` spans of the parse
//! (paragraphs, headings, items, quotes, table cells; never inside a
//! `link` or an `image`, and a code block has no spans). A `text` span
//! is split on whitespace; the punctuation around a token is stripped;
//! what is left is a candidate when it is not an external URL and has a
//! `/`, or a final `.` followed by one to eight letters or digits (the
//! extension; a `:12:5` or `#L9` after it does not count). A `code`
//! span is a candidate as a whole or not at all.
//!
//! A token that touches the edge of its span is a candidate only when
//! the document text beyond the edge could end a word: white space,
//! punctuation, or an emphasis mark. `docs/a\_b.md` is cut by its
//! escape into `docs/a`, `_` and `b.md`, and none of them is a path.
//!
//! [`weave`] puts a link of kind `implicit-path` on a span of its own
//! for each verified candidate, and numbers it after the written links
//! (`l<N+1>`, `l<N+2>`, ...), so that a written link keeps its id
//! whether detection has run or not.

use codeless_model::{Block, BlockKind, Document, DocumentKind, Link, LinkKind, Span, SpanKind};
use codeless_text::{Range, TextStore};

use crate::is_external_url;

/// A path-like token of a markdown document's `text` and `code` spans.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    /// Byte offsets in the document's text, `end` exclusive. For a
    /// `code` span, the span's own source, backticks included.
    pub start: usize,
    pub end: usize,
    /// The token as written, with the surrounding punctuation stripped:
    /// the target of its link.
    pub path: String,
}

/// A candidate that was verified: what [`weave`] puts in a document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub start: usize,
    pub end: usize,
    pub target: String,
}

impl Candidate {
    /// The candidate, verified.
    pub fn found(self) -> Found {
        Found {
            start: self.start,
            end: self.end,
            target: self.path,
        }
    }
}

/// What may stand in front of a token and is not part of it.
const LEADING: &[char] = &['(', '[', '{', '<', '"', '\'', '`'];
/// What may follow a token and is not part of it.
const TRAILING: &[char] = &[
    ')', ']', '}', '>', '"', '\'', '.', ',', ';', ':', '!', '?', '`',
];
/// What else may touch a token across the edge of its span.
const EDGE: &[char] = &['*', '_', '~', '|'];

/// The longest extension that makes a token a candidate.
const MAX_EXTENSION: usize = 8;

/// The candidates of a `markdown` document, in document order; none for
/// a document of another kind.
pub fn candidates(document: &Document) -> Vec<Candidate> {
    let mut out = Vec::new();
    if document.kind == DocumentKind::Markdown {
        scan_blocks(document.text.text(), &document.blocks, &mut out);
    }
    out
}

fn has_prose(block: &Block) -> bool {
    !matches!(
        block.kind,
        BlockKind::Code { .. } | BlockKind::Html | BlockKind::Image
    )
}

fn scan_blocks(text: &str, blocks: &[Block], out: &mut Vec<Candidate>) {
    for block in blocks.iter().filter(|b| has_prose(b)) {
        scan_spans(text, &block.spans, out);
        for cell in &block.rows {
            for spans in cell {
                scan_spans(text, spans, out);
            }
        }
        scan_blocks(text, &block.children, out);
    }
}

fn is_container(kind: SpanKind) -> bool {
    matches!(
        kind,
        SpanKind::Emphasis | SpanKind::Strong | SpanKind::Strike
    )
}

fn is_plain_text(span: &Span) -> bool {
    span.kind == SpanKind::Text && span.children.is_empty() && span.class.is_none()
}

fn is_inline_code(span: &Span) -> bool {
    span.kind == SpanKind::Code
        && span.children.is_empty()
        && span.class.as_deref().is_none_or(|c| c == "code.inline")
}

fn scan_spans(text: &str, spans: &[Span], out: &mut Vec<Candidate>) {
    for span in spans.iter().filter(|s| s.link.is_none()) {
        if is_container(span.kind) {
            scan_spans(text, &span.children, out);
        } else if is_inline_code(span) {
            if is_candidate(&span.text) && !span.text.contains(char::is_whitespace) {
                out.push(Candidate {
                    start: span.source.start.offset,
                    end: span.source.end.offset,
                    path: span.text.clone(),
                });
            }
        } else if is_plain_text(span) && as_written(text, span) {
            scan_text(text, span, out);
        }
    }
}

/// Whether the span's `text` is byte for byte the document text of its
/// `source`: an escape or an entity makes the two differ.
fn as_written(text: &str, span: &Span) -> bool {
    text.get(span.source.start.offset..span.source.end.offset) == Some(span.text.as_str())
}

fn scan_text(text: &str, span: &Span, out: &mut Vec<Candidate>) {
    let base = span.source.start.offset;
    for word in span.text.split_whitespace() {
        let at = base + (word.as_ptr() as usize - span.text.as_ptr() as usize);
        let trimmed = word.trim_start_matches(LEADING);
        let start = at + (word.len() - trimmed.len());
        let token = trimmed.trim_end_matches(TRAILING);
        let end = start + token.len();
        if is_candidate(token) && ends_a_word(text, start, end) {
            out.push(Candidate {
                start,
                end,
                path: token.to_owned(),
            });
        }
    }
}

/// Whether the text on both sides of `start..end` could end a word.
fn ends_a_word(text: &str, start: usize, end: usize) -> bool {
    let ends = |c: char| c.is_whitespace() || LEADING.contains(&c) || EDGE.contains(&c);
    let before = text[..start].chars().next_back().is_none_or(ends);
    let after = text[end..]
        .chars()
        .next()
        .is_none_or(|c| ends(c) || TRAILING.contains(&c));
    before && after
}

/// Whether `token` has the shape of a path: not an external URL, with a
/// letter or digit in its path, and a `/` or an extension.
fn is_candidate(token: &str) -> bool {
    if token.is_empty() || is_external_url(token) {
        return false;
    }
    let path = token.split_once('#').map_or(token, |(path, _)| path);
    path.contains(|c: char| c.is_alphanumeric()) && (path.contains('/') || has_extension(path))
}

/// Whether the file name ends in `.` and one to [`MAX_EXTENSION`] ASCII
/// letters or digits, once a `:line` or `:line:col` is taken off.
fn has_extension(path: &str) -> bool {
    let mut name = path;
    for _ in 0..2 {
        match name.rsplit_once(':') {
            Some((rest, digits))
                if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) =>
            {
                name = rest;
            }
            _ => break,
        }
    }
    name.rsplit_once('.').is_some_and(|(_, extension)| {
        (1..=MAX_EXTENSION).contains(&extension.len())
            && extension.bytes().all(|b| b.is_ascii_alphanumeric())
    })
}

/// Puts a link of kind `implicit-path` on a span of its own for each of
/// `found` that lies inside a leaf `text` span (cut in up to three) or
/// is exactly an inline `code` span (which keeps its class). A found
/// anywhere else (inside a link, across spans, in a span whose text is
/// not its source) is left out. The new links get the ids after the
/// document's links so far; no other id changes.
pub fn weave(document: &mut Document, found: &[Found]) {
    let mut found: Vec<&Found> = found.iter().filter(|f| f.start < f.end).collect();
    if found.is_empty() {
        return;
    }
    found.sort_by_key(|f| (f.start, f.end));
    let written = document.links().count();
    let Document { text, blocks, .. } = document;
    weave_blocks(text, blocks, &found);
    let mut next = written + 1;
    number_blocks(blocks, &mut next);
}

fn weave_blocks(text: &TextStore, blocks: &mut [Block], found: &[&Found]) {
    for block in blocks.iter_mut().filter(|b| has_prose(b)) {
        weave_spans(text, &mut block.spans, found);
        for cell in block.rows.iter_mut().flatten() {
            weave_spans(text, cell, found);
        }
        weave_blocks(text, &mut block.children, found);
    }
}

fn weave_spans(text: &TextStore, spans: &mut Vec<Span>, found: &[&Found]) {
    for span in std::mem::take(spans) {
        if span.link.is_some() {
            spans.push(span);
        } else if is_container(span.kind) {
            let mut span = span;
            weave_spans(text, &mut span.children, found);
            spans.push(span);
        } else if is_inline_code(&span) {
            spans.push(link_code(span, found));
        } else if is_plain_text(&span) && as_written(text.text(), &span) {
            cut(text, span, found, spans);
        } else {
            spans.push(span);
        }
    }
}

fn implicit(target: &str) -> Link {
    Link::new(target, LinkKind::ImplicitPath)
}

fn link_code(mut span: Span, found: &[&Found]) -> Span {
    let (start, end) = (span.source.start.offset, span.source.end.offset);
    if let Some(f) = found.iter().find(|f| f.start == start && f.end == end) {
        span.link = Some(implicit(&f.target));
    }
    span
}

/// Pushes `span` as the pieces the `found` inside it cut it into.
fn cut(text: &TextStore, span: Span, found: &[&Found], out: &mut Vec<Span>) {
    let (start, end) = (span.source.start.offset, span.source.end.offset);
    let first = found.partition_point(|f| f.start < start);
    let mut cursor = start;
    let mut pieces = Vec::new();
    for f in found[first..].iter().take_while(|f| f.start < end) {
        if f.end > end || f.start < cursor {
            continue;
        }
        let (Ok(from), Ok(to)) = (text.offset_to_pos(f.start), text.offset_to_pos(f.end)) else {
            continue;
        };
        if !span.text.is_char_boundary(f.start - start)
            || !span.text.is_char_boundary(f.end - start)
        {
            continue;
        }
        if f.start > cursor {
            pieces.push(piece(text, &span, cursor, f.start));
        }
        let range = Range {
            start: from,
            end: to,
        };
        let mut linked = Span::new(
            SpanKind::Text,
            range,
            &span.text[f.start - start..f.end - start],
        );
        linked.link = Some(implicit(&f.target));
        pieces.push(linked);
        cursor = f.end;
    }
    if pieces.is_empty() {
        out.push(span);
        return;
    }
    if cursor < end {
        pieces.push(piece(text, &span, cursor, end));
    }
    out.extend(pieces);
}

/// The part of the text `span` that is the document text from `from` to
/// `to`.
fn piece(text: &TextStore, span: &Span, from: usize, to: usize) -> Span {
    let start = span.source.start.offset;
    let range = Range {
        start: text.offset_to_pos(from).expect("a boundary checked"),
        end: text.offset_to_pos(to).expect("a boundary checked"),
    };
    Span::new(SpanKind::Text, range, &span.text[from - start..to - start])
}

/// Numbers the new links in the order `codeless_model::assign_ids`
/// numbers all of them: a block's spans, then its cells, then its
/// children; a span's link, then its children.
fn number_blocks(blocks: &mut [Block], next: &mut usize) {
    for block in blocks {
        number_spans(&mut block.spans, next);
        for cell in block.rows.iter_mut().flatten() {
            number_spans(cell, next);
        }
        number_blocks(&mut block.children, next);
    }
}

fn number_spans(spans: &mut [Span], next: &mut usize) {
    for span in spans {
        if let Some(link) = span.link.as_mut()
            && link.kind == LinkKind::ImplicitPath
            && link.id.is_empty()
        {
            link.id = format!("l{next}");
            *next += 1;
        }
        number_spans(&mut span.children, next);
    }
}
