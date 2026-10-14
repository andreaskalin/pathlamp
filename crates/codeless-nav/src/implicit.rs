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
//! A line and a column are part of the candidate, in `fs.resolve`'s
//! grammar for a target: `path:40`, `path:40:5`, `path#L40` (written
//! `path:40` in the target), and, after a space in a `text` span,
//! `path (40,5)` (spaces inside the parentheses are free) and
//! `path line 40`. The source of the candidate covers the suffix. A
//! `:` that no number follows ends the path. Nothing else is a suffix.
//!
//! A token that touches the edge of its span is a candidate only when
//! the document text beyond the edge could end a word: white space,
//! punctuation, or an emphasis mark. `docs/a\_b.md` is cut by its
//! escape into `docs/a`, `_` and `b.md`, and none of them is a path.
//!
//! [`identifiers`] reads the inline `code` spans whose whole text is one
//! identifier (`dispatch`, `Point::new`, `self.run`): segments of
//! letters, digits and `_` not starting with a digit, joined by `::` or
//! `.`. The name to look up is the last segment.
//!
//! [`weave`] puts a link of the kind of each verified [`Found`]
//! (`implicit-path` or `implicit-symbol`) on a span of its own, and
//! numbers them after the written links (`l<N+1>`, `l<N+2>`, ...) in
//! document order, so that a written link keeps its id whether
//! detection has run or not.

use codeless_model::{Block, Document, DocumentKind, Link, LinkKind, Span, SpanKind};
use codeless_text::{Range, TextStore};

use crate::is_external_url;

/// A path-like token of a markdown document's `text` and `code` spans.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    /// Byte offsets in the document's text, `end` exclusive. For a
    /// `code` span, the span's own source, backticks included.
    pub start: usize,
    pub end: usize,
    /// The target of its link: the token with the surrounding
    /// punctuation stripped, and a line and column written as
    /// `path:line` or `path:line:col`.
    pub path: String,
}

/// A candidate that was verified: what [`weave`] puts in a document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub start: usize,
    pub end: usize,
    pub target: String,
    /// The files, relative to the project root and in path order, that
    /// a name matching several files by suffix names; empty for every
    /// other link (`basename-resolution`).
    pub candidates: Vec<String>,
    /// `ImplicitPath` for a path, `ImplicitSymbol` for an identifier.
    pub kind: LinkKind,
}

/// An identifier of a markdown document: an inline `code` span whose
/// whole text is one (see [`identifiers`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identifier {
    /// Byte offsets of the span's source, backticks included; `end`
    /// exclusive.
    pub start: usize,
    pub end: usize,
    /// The identifier as written, `Point::new` or `self.dispatch`.
    pub text: String,
    /// Its last segment, `new` or `dispatch`: the name to look up.
    pub name: String,
}

impl Identifier {
    /// The identifier, verified: a link of kind `implicit-symbol` to
    /// `sym:` and the text as written.
    pub fn found(self) -> Found {
        Found {
            start: self.start,
            end: self.end,
            target: format!("sym:{}", self.text),
            candidates: Vec::new(),
            kind: LinkKind::ImplicitSymbol,
        }
    }
}

impl Candidate {
    /// The candidate, verified.
    pub fn found(self) -> Found {
        Found {
            start: self.start,
            end: self.end,
            target: self.path,
            candidates: Vec::new(),
            kind: LinkKind::ImplicitPath,
        }
    }
}

/// `target` cut into the path and the position written after it
/// (`:line` or `:line:col`, or nothing).
pub fn split_position(target: &str) -> (&str, &str) {
    let mut path = target;
    for _ in 0..2 {
        match path.rsplit_once(':') {
            Some((rest, digits)) if number(digits).is_some() => path = rest,
            _ => break,
        }
    }
    target.split_at(path.len())
}

/// The `files` (paths relative to the project root, `/` separated)
/// that `name` names by suffix: those equal to it or ending with `/`
/// and it. A name that is absolute, goes up with `..`, or holds a
/// control character names none.
pub fn suffix_matches(name: &str, files: &[String]) -> Vec<String> {
    let name = name.strip_prefix("./").unwrap_or(name);
    if name.is_empty()
        || name.starts_with('/')
        || name.split('/').any(|part| part == "..")
        || name.contains(char::is_control)
    {
        return Vec::new();
    }
    let tail = format!("/{name}");
    files
        .iter()
        .filter(|file| file.as_str() == name || file.ends_with(&tail))
        .cloned()
        .collect()
}

/// `path` as a link target that `fs.resolve` reads back as the same
/// path: `%` and control characters percent-encoded.
pub fn encode_path(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    for c in path.chars() {
        if c == '%' || c.is_control() {
            let mut bytes = [0; 4];
            for byte in c.encode_utf8(&mut bytes).bytes() {
                out.push_str(&format!("%{byte:02X}"));
            }
        } else {
            out.push(c);
        }
    }
    out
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

/// The identifiers of a `markdown` document, in document order.
pub fn identifiers(document: &Document) -> Vec<Identifier> {
    let mut out = Vec::new();
    if document.kind == DocumentKind::Markdown {
        identifiers_in_blocks(&document.blocks, &mut out);
    }
    out
}

fn identifiers_in_blocks(blocks: &[Block], out: &mut Vec<Identifier>) {
    for block in blocks {
        identifiers_in_spans(&block.spans, out);
        for cell in &block.rows {
            for spans in cell {
                identifiers_in_spans(spans, out);
            }
        }
        identifiers_in_blocks(&block.children, out);
    }
}

fn identifiers_in_spans(spans: &[Span], out: &mut Vec<Identifier>) {
    for span in spans.iter().filter(|s| s.link.is_none()) {
        if is_container(span.kind) {
            identifiers_in_spans(&span.children, out);
        } else if is_inline_code(span)
            && let Some(name) = last_segment(&span.text)
        {
            out.push(Identifier {
                start: span.source.start.offset,
                end: span.source.end.offset,
                text: span.text.clone(),
                name: name.to_owned(),
            });
        }
    }
}

/// The last segment of `text` when it is one identifier: segments of
/// letters, digits and `_` that do not start with a digit, joined by
/// `::` or `.`.
fn last_segment(text: &str) -> Option<&str> {
    let mut last = None;
    let mut rest = text;
    loop {
        let end = rest
            .find(|c: char| !(c.is_alphanumeric() || c == '_'))
            .unwrap_or(rest.len());
        let (segment, after) = rest.split_at(end);
        let first = segment.chars().next()?;
        if first.is_numeric() || !(first.is_alphabetic() || first == '_') {
            return None;
        }
        last = Some(segment);
        rest = match after {
            "" => return last,
            _ => after
                .strip_prefix("::")
                .or_else(|| after.strip_prefix('.'))?,
        };
    }
}

/// The candidates of a `markdown` document, in document order; none for
/// a document of another kind.
pub fn candidates(document: &Document) -> Vec<Candidate> {
    let mut out = Vec::new();
    if document.kind == DocumentKind::Markdown {
        scan_blocks(document.text.text(), &document.blocks, &mut out);
    }
    out
}

fn scan_blocks(text: &str, blocks: &[Block], out: &mut Vec<Candidate>) {
    for block in blocks {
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
                let (path, line_col, _) = split_token(&span.text);
                out.push(Candidate {
                    start: span.source.start.offset,
                    end: span.source.end.offset,
                    path: target_of(path, line_col),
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
    let mut reached = base;
    for word in span.text.split_whitespace() {
        let at = base + (word.as_ptr() as usize - span.text.as_ptr() as usize);
        let trimmed = word.trim_start_matches(LEADING);
        let start = at + (word.len() - trimmed.len());
        let token = trimmed.trim_end_matches(TRAILING);
        if start < reached || !is_candidate(token) {
            continue;
        }
        let (path, line_col, used) = split_token(token);
        let end = start + used;
        if !ends_a_word(text, start, end) {
            continue;
        }
        let mut target = target_of(path, line_col);
        let mut end = end;
        if line_col.is_none()
            && used == token.len()
            && let Some((used, line, col)) = spelled_suffix(&span.text[end - base..])
            && ends_a_word(text, start, end + used)
        {
            end += used;
            target = target_of(path, Some((line, col)));
        }
        reached = end;
        out.push(Candidate {
            start,
            end,
            path: target,
        });
    }
}

/// A line and, maybe, a column.
type LineCol = (usize, Option<usize>);

/// The token cut into the path that is verified and the position
/// written after it (`:l`, `:l:c`, `#Ll`), if any. The source of the
/// candidate is the path and the position. A `:` that is not followed
/// by a number ends the path. The third is how many bytes of the token
/// are the candidate.
fn split_token(token: &str) -> (&str, Option<LineCol>, usize) {
    if let Some((path, fragment)) = token.split_once('#')
        && let Some(line) = fragment.strip_prefix('L').and_then(number)
    {
        return (path, Some((line, None)), token.len());
    }
    let mut path = token;
    let mut numbers = Vec::new();
    while let Some((rest, digits)) = path.rsplit_once(':')
        && let Some(n) = number(digits)
    {
        numbers.push(n);
        path = rest;
    }
    let position = match numbers[..] {
        [col, line] => Some((line, Some(col))),
        [line] => Some((line, None)),
        _ => None,
    };
    if position.is_none()
        && let Some((head, _)) = token.split_once(':')
        && is_candidate(head)
    {
        return (head, None, head.len());
    }
    (path, position, token.len())
}

/// `path`, with `:line` and `:col` if there are any: the target.
fn target_of(path: &str, line_col: Option<LineCol>) -> String {
    match line_col {
        Some((line, Some(col))) => format!("{path}:{line}:{col}"),
        Some((line, None)) => format!("{path}:{line}"),
        None => path.to_owned(),
    }
}

fn number(digits: &str) -> Option<usize> {
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

/// The position spelled after a path, in `rest` (the text after it in
/// its span): ` (line,col)` or ` line N`. How many bytes it takes, and
/// the position.
fn spelled_suffix(rest: &str) -> Option<(usize, usize, Option<usize>)> {
    let word = rest.trim_start_matches(' ');
    if word.len() == rest.len() {
        return None;
    }
    let lead = rest.len() - word.len();
    let (used, line, col) = if let Some(inner) = word.strip_prefix('(') {
        let close = inner.find(')')?;
        let (line, col) = inner[..close].split_once(',')?;
        (
            1 + close + 1,
            number(line.trim_matches(' '))?,
            Some(number(col.trim_matches(' '))?),
        )
    } else {
        let after = word.strip_prefix("line")?;
        let digits = after.trim_start_matches(' ');
        if digits.len() == after.len() {
            return None;
        }
        let count = digits.bytes().take_while(u8::is_ascii_digit).count();
        let used = word.len() - digits.len() + count;
        (used, number(&digits[..count])?, None)
    };
    Some((lead + used, line, col))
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

/// Puts a link of each found's kind on a span of its own for each of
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
    for block in blocks.iter_mut() {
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

fn implicit(found: &Found) -> Link {
    Link::new(&found.target, found.kind)
}

fn link_code(mut span: Span, found: &[&Found]) -> Span {
    let (start, end) = (span.source.start.offset, span.source.end.offset);
    if let Some(f) = found.iter().find(|f| f.start == start && f.end == end) {
        span.link = Some(implicit(f));
    }
    span
}

/// Pushes `span` as the pieces the `found` inside it cut it into.
fn cut(text: &TextStore, span: Span, found: &[&Found], out: &mut Vec<Span>) {
    let (start, end) = (span.source.start.offset, span.source.end.offset);
    // Only what starts inside the span; `found` is sorted by start. (A
    // mutant of the second bound is equivalent: the end test below
    // skips the same, but the bound keeps the weave linear.)
    let first = found.partition_point(|f| f.start < start);
    let last = found.partition_point(|f| f.start < end).max(first);
    let mut cursor = start;
    let mut pieces = Vec::new();
    for f in &found[first..last] {
        if f.end > end || f.start < cursor {
            continue;
        }
        let (Ok(from), Ok(to)) = (text.offset_to_pos(f.start), text.offset_to_pos(f.end)) else {
            continue;
        };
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
        linked.link = Some(implicit(f));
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
            && matches!(link.kind, LinkKind::ImplicitPath | LinkKind::ImplicitSymbol)
            && link.id.is_empty()
        {
            link.id = format!("l{next}");
            *next += 1;
        }
        number_spans(&mut span.children, next);
    }
}
