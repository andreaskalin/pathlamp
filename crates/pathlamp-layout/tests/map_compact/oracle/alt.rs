//! Reading an image's alt text in its source.
//!
//! An image's `text` is the plain text of its alt text: what emphasis,
//! links and code spans in it show, without their markup. [`Alt`] reads
//! the markup as the parser did, so that a character is never looked for
//! in what renders nothing. First the brackets are paired and the code
//! spans found ([`marks`]); then the rendered characters are read in
//! order, past the marks that hide something.
//!
//! What the source alone does not tell is taken from the rendered text:
//!
//! * A delimiter of emphasis (`*`, `_`, `~`) is hidden when the character
//!   shown is another one, or is an escaped one after it (`**\*a**`).
//!   Where only some of a run are hidden, the first ones are taken to be
//!   shown.
//! * The brackets of a reference (`[text][label]`) and its label are
//!   hidden when the bracket is not shown: it is a link only if the label
//!   is defined. A reference to a footnote (`[^label]`) shows nothing in
//!   an alt text.
//!
//! A tag is read as text, which it is shown as. An alt text that shows
//! something else than was read (markup in a tag's attribute, a link
//! around a reference) is searched instead; see the `inline` module.

use crate::oracle::inline::{Reader, shown_code};
use std::ops::Range;

/// Markup in an alt text.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Mark {
    /// It renders nothing up to `end`.
    Hidden { end: usize },
    /// A code span up to `end`, which shows its `content`.
    Code { content: Range<usize>, end: usize },
    /// A `[` or `![` that no target follows. If it is not shown, it opens
    /// a reference, whose `]` is at `close` and whose label ends at `end`.
    Reference { close: usize, end: usize },
    /// A `run` of delimiters of emphasis, and after it the same character
    /// `escaped` that many times.
    Delimiters { run: usize, escaped: usize },
    /// A `[` or `![` that nothing closes: itself.
    Text,
}

/// Reads the alt text of an image along with its rendered form.
pub(crate) struct Alt<'s> {
    reader: Reader<'s>,
    /// Each piece of markup with where it starts, in order.
    marks: std::iter::Peekable<std::vec::IntoIter<(usize, Mark)>>,
    /// Where the alt text ends.
    end: usize,
    /// While in a code span, where its shown content and the span end.
    code: Option<(usize, usize)>,
    /// Markup further on that is hidden as what came before it was: where
    /// each starts and ends, the next one last.
    hidden: Vec<(usize, usize)>,
}

impl<'s> Alt<'s> {
    /// The alt text of the image `source`, `![alt](target)`.
    pub(crate) fn new(source: &'s str) -> Option<Self> {
        if !source.starts_with(OPENING) {
            return None;
        }
        let (marks, end) = marks(source);
        Some(Alt {
            reader: Reader::new(source, OPENING.len(), false),
            marks: marks.into_iter().peekable(),
            end,
            code: None,
            hidden: Vec::new(),
        })
    }

    /// The source of `c`, the first character of `rendered`, if the alt
    /// text goes on with it.
    pub(crate) fn next(&mut self, c: char, rendered: &str) -> Option<Range<usize>> {
        if let Some(entity) = self.reader.second(c) {
            return Some(entity);
        }
        self.reader.start_line(rendered);
        loop {
            let at = self.reader.at;
            if let Some((end, after)) = self.code {
                if at < end {
                    return self.reader.known(c, rendered);
                }
                self.code = None;
                self.reader.code = false;
                self.reader.at = after;
            } else if let Some((_, end)) = self.hidden.pop_if(|&mut (start, _)| start == at) {
                self.skip_to(end);
            } else if let Some((_, mark)) = self.marks.next_if(|&(start, _)| start == at) {
                match mark {
                    Mark::Hidden { end } => self.reader.at = end,
                    Mark::Code { content, end } => {
                        self.reader.open_code(content.start);
                        self.code = Some((content.end, end));
                        self.reader.start_line(rendered);
                    }
                    Mark::Reference { close, end } => {
                        let source = &self.reader.source[at..];
                        let bracket = &source[..opening(source)];
                        if rendered.starts_with(bracket) {
                            // Not defined, so text.
                        } else if source.starts_with("[^") {
                            self.skip_to(close + 1);
                        } else {
                            self.reader.at += bracket.len();
                            self.hidden.push((close, end));
                        }
                    }
                    Mark::Delimiters { run, escaped } => {
                        let delimiter = self.reader.source.as_bytes()[at];
                        let shown = rendered.bytes().take(run + escaped);
                        let shown = shown.take_while(|&b| b == delimiter).count();
                        let shown = shown.saturating_sub(escaped).min(run);
                        self.hidden.push((at + shown, at + run));
                    }
                    Mark::Text => {}
                }
            } else if at >= self.end {
                return None;
            } else if let Some(range) = self.reader.known(c, rendered) {
                return Some(range);
            } else if self.reader.source[at..].starts_with(['*', '_', '~']) {
                self.reader.at += 1;
            } else {
                return None;
            }
        }
    }

    /// Go on at `end`, past the markup before it.
    fn skip_to(&mut self, end: usize) {
        self.reader.at = end;
        while self.marks.next_if(|&(start, _)| start < end).is_some() {}
    }
}

/// What opens an image.
pub(crate) const OPENING: &str = "![";

/// The byte length of the `[` or `![` that `source` starts with.
fn opening(source: &str) -> usize {
    if source.starts_with(OPENING) {
        OPENING.len()
    } else {
        1
    }
}

/// The markup in the alt text of the image `source`, and where the alt
/// text ends.
fn marks(source: &str) -> (Vec<(usize, Mark)>, usize) {
    let bytes = source.as_bytes();
    let mut marks: Vec<(usize, Mark)> = Vec::new();
    // The brackets open here, as indexes into `marks`.
    let mut open: Vec<usize> = Vec::new();
    // A link holds no link: whether the `[` open here are text.
    let mut in_link = false;
    let mut ticks = Ticks::default();
    let mut at = OPENING.len();
    while at < bytes.len() {
        match bytes[at] {
            b'\\' if bytes.get(at + 1).is_some_and(u8::is_ascii_punctuation) => at += 2,
            b'*' | b'_' | b'~' => {
                let run = run_length(&bytes[at..]);
                let escape = [b'\\', bytes[at]];
                let (after, _) = bytes[at + run..].as_chunks::<2>();
                let escaped = after.iter().take_while(|&&pair| pair == escape).count();
                if escaped > 0 {
                    marks.push((at, Mark::Delimiters { run, escaped }));
                }
                at += run;
            }
            b'`' => {
                let run = run_length(&bytes[at..]);
                let content = at + run;
                at = content;
                if let Some(close) = ticks.closing(bytes, content, run) {
                    let shown = shown_code(&source[content..close]);
                    let mark = Mark::Code {
                        content: content + shown.start..content + shown.end,
                        end: close + run,
                    };
                    marks.push((content - run, mark));
                    at = close + run;
                }
            }
            b'<' => {
                at += 1;
                if let Some(length) = autolink(&source[at..]) {
                    marks.push((at - 1, Mark::Hidden { end: at }));
                    at += length;
                    marks.push((at, Mark::Hidden { end: at + 1 }));
                    at += 1;
                }
            }
            b'!' if source[at..].starts_with(OPENING) && bytes.get(at + 2) != Some(&b'^') => {
                open.push(marks.len());
                marks.push((at, Mark::Text));
                at += OPENING.len();
            }
            b'[' => {
                open.push(marks.len());
                marks.push((at, Mark::Text));
                in_link = false;
                at += 1;
            }
            b']' => {
                let Some(bracket) = open.pop() else {
                    return (marks, at);
                };
                let start = marks[bracket].0;
                let image = bytes[start] == b'!';
                let target = target(bytes, at + 1).filter(|_| image || !in_link);
                if let Some(end) = target {
                    let text = start + opening(&source[start..]);
                    marks[bracket].1 = Mark::Hidden { end: text };
                    marks.push((at, Mark::Hidden { end }));
                    in_link |= !image;
                    at = end;
                } else {
                    let close = at;
                    at += 1;
                    if image || !in_link {
                        let end = label(bytes, at).unwrap_or(at);
                        marks[bracket].1 = Mark::Reference { close, end };
                    }
                }
            }
            _ => at += 1,
        }
    }
    (marks, bytes.len())
}

/// Finds the ends of code spans.
struct Ticks {
    /// For each length of a run of backticks, whether none is left.
    none: [bool; Ticks::MAX + 1],
}

impl Ticks {
    /// The longest run that the parser lets open a code span.
    const MAX: usize = 80;

    /// Where the run of `length` backticks that closes a code span with
    /// its content at `from` starts.
    fn closing(&mut self, bytes: &[u8], from: usize, length: usize) -> Option<usize> {
        if length > Ticks::MAX || self.none[length] {
            return None;
        }
        let mut at = from;
        while at < bytes.len() {
            let run = run_length(&bytes[at..]);
            if bytes[at] == b'`' && run == length {
                return Some(at);
            }
            at += run;
        }
        self.none[length] = true;
        None
    }
}

impl Default for Ticks {
    fn default() -> Self {
        Ticks {
            none: [false; Ticks::MAX + 1],
        }
    }
}

/// The byte length of the address in angle brackets that `s` starts with,
/// after its `<` and up to its `>`: a URI or an e-mail address.
fn autolink(s: &str) -> Option<usize> {
    let length = s
        .bytes()
        .position(|b| b <= b' ' || matches!(b, b'<' | b'>'))?;
    let address = &s.as_bytes()[..length];
    let is_uri = address.first()?.is_ascii_alphabetic()
        && address.iter().position(|&b| b == b':').is_some_and(|n| {
            (2..=32).contains(&n)
                && address[..n]
                    .iter()
                    .all(|b| b.is_ascii_alphanumeric() || b"+-.".contains(b))
        });
    let is_email = || {
        let (user, host) = s[..length].split_once('@')?;
        let in_host = |b: u8| b.is_ascii_alphanumeric() || b == b'-' || b == b'.';
        Some(!user.is_empty() && !host.is_empty() && host.bytes().all(in_host))
    };
    let found = s.as_bytes()[length] == b'>' && (is_uri || is_email() == Some(true));
    found.then_some(length)
}

/// How many times the first of `bytes` is repeated from there.
fn run_length(bytes: &[u8]) -> usize {
    let first = bytes.first();
    bytes.iter().take_while(|&b| Some(b) == first).count()
}

/// The end of the `[label]` at `at`, if one is there.
fn label(bytes: &[u8], at: usize) -> Option<usize> {
    if bytes.get(at) != Some(&b'[') {
        return None;
    }
    // The parser takes a label of a thousand bytes.
    let limit = at + 1002;
    let mut at = at + 1;
    while at < limit {
        match bytes.get(at)? {
            b']' => return Some(at + 1),
            b'[' => return None,
            b'\\' if bytes.get(at + 1).is_some_and(u8::is_ascii_punctuation) => at += 2,
            _ => at += 1,
        }
    }
    None
}

/// The end of the `(target "title")` at `at`, if one is there.
fn target(bytes: &[u8], at: usize) -> Option<usize> {
    if bytes.get(at) != Some(&b'(') {
        return None;
    }
    let url = blanks(bytes, at + 1);
    let url_end = match bytes.get(url)? {
        b'<' => angle_url(bytes, url + 1)?,
        _ => bare_url(bytes, url)?,
    };
    let mut end = blanks(bytes, url_end);
    if end > url_end
        && let Some(title_end) = title(bytes, end)
    {
        end = blanks(bytes, title_end);
    }
    (bytes.get(end) == Some(&b')')).then_some(end + 1)
}

/// The first byte at or after `at` that is not blank: past a line ending,
/// nor the line's quote markers.
fn blanks(bytes: &[u8], mut at: usize) -> usize {
    let mut in_line = true;
    while let Some(&b) = bytes.get(at) {
        match b {
            b'\r' | b'\n' => in_line = false,
            b' ' | b'\t' | 0x0b | 0x0c | b'\0' => {}
            b'>' if !in_line => {}
            _ => break,
        }
        at += 1;
    }
    at
}

/// The end of a target in angle brackets with its text at `at`.
fn angle_url(bytes: &[u8], mut at: usize) -> Option<usize> {
    loop {
        match bytes.get(at)? {
            b'>' => return Some(at + 1),
            b'\r' | b'\n' | b'<' => return None,
            b'\\' => at += 2,
            _ => at += 1,
        }
    }
}

/// The end of the target at `at`: before a blank or the parenthesis that
/// closes the link. The parser takes 32 nested pairs.
fn bare_url(bytes: &[u8], start: usize) -> Option<usize> {
    let (mut at, mut nested) = (start, 0);
    loop {
        match *bytes.get(at)? {
            b'\\' if bytes.get(at + 1).is_some_and(u8::is_ascii_punctuation) => at += 1,
            b'(' if nested == 32 => return None,
            b'(' => nested += 1,
            b')' if nested == 0 => return Some(at),
            b')' => nested -= 1,
            b if b == b' ' || b.is_ascii_control() => {
                return (nested == 0 && at > start).then_some(at);
            }
            _ => {}
        }
        at += 1;
    }
}

/// The end of the quoted title at `at`, if one is there.
fn title(bytes: &[u8], at: usize) -> Option<usize> {
    let close = match bytes.get(at)? {
        b'(' => b')',
        &quote @ (b'"' | b'\'') => quote,
        _ => return None,
    };
    // An escaped quote is the last one when no other follows.
    let mut escaped = None;
    let mut at = at + 1;
    while let Some(&b) = bytes.get(at) {
        if b == close {
            return Some(at + 1);
        }
        if b == b'(' && close == b')' {
            break;
        }
        if b == b'\\' && bytes.get(at + 1).is_some_and(u8::is_ascii_punctuation) {
            at += 1;
            if bytes[at] == close {
                escaped = Some(at + 1);
            }
        }
        at += 1;
    }
    escaped
}
