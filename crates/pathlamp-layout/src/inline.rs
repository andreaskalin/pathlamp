//! Inline spans to units.
//!
//! # Runs and classes
//!
//! A leaf span's text becomes units in the [`Builder`], which groups them
//! into runs by class and link. A leaf's class is
//!
//! * its own `class` if it has one (`code.inline`, `html.inline`,
//!   `footnote.ref`, `token.*`), passed through unchanged;
//! * otherwise, for a `code`, `image` or `link` leaf, `code.inline`,
//!   `image` or `link`;
//! * otherwise the class of the innermost enclosing container: the
//!   container's own `class` if set, else `emphasis`, `strong`, `strike`
//!   or `link` by kind, except that a link directly inside emphasis,
//!   strong or strike keeps that class (the run's link id says it is a
//!   link, and the theme draws it as one);
//! * otherwise `text`.
//!
//! A leaf inside a link, or a link or image leaf itself, carries the
//! link's id. A hard `break` span ends the line. A soft one is one
//! space unit whose source is the line ending, so wrapping joins the
//! lines around it; with [`LayoutOptions::join_lines`] off it ends the
//! line as a hard one does.
//!
//! [`LayoutOptions::join_lines`]: crate::LayoutOptions::join_lines
//!
//! # Aligning rendered text with its source
//!
//! A span's `text` is its rendered form, which can differ from its
//! `source`: delimiters, escapes and entities in text, backticks and
//! stripped padding in code spans, the destination of a link or image.
//! [`align`] walks the rendered characters and the source together and
//! gives each grapheme the source of its characters, from the start of
//! the first one's piece to the end of the last one's: a mark can join
//! another character as shown than in the source (a prepended mark before
//! an escape or an entity, a spacing mark after a newline shown as a
//! space), so the grapheme need not be in the source as it stands. Text
//! equal to its source slice (plain text, inline HTML, footnote
//! references) maps grapheme by grapheme; otherwise, for each character,
//! in order:
//!
//! 1. The second character of an entity of two is from the whole entity
//!    too, whether it joins the first (`&nGt;`) or is a grapheme of its
//!    own (`&fjlig;`, `&ThickSpace;`).
//! 2. In text (not code), an entity at the source position (`&copy;`,
//!    `&#35;`, `&#x1F600;`) is the character it decodes to, unless the
//!    character is a literal `&` followed by the entity's name, as for
//!    `&foo;`, which is none, or inline HTML.
//! 3. In text, an escaped punctuation character (`\*`, `\\`) is the
//!    character after the backslash; the backslash renders nothing.
//! 4. In text, a newline is a break's line ending; the spaces or the
//!    backslash before it render nothing.
//! 5. Source that starts with the character is that character.
//! 6. In code, a space may stand for a line ending (`\n`, `\r\n` or
//!    `\r`), and anywhere for a NUL, which the parser reads as a space.
//! 7. Otherwise the source is searched forward for the character, and the
//!    source skipped renders nothing. Source skipped inside a grapheme is
//!    in its range, unless the grapheme is whole after it.
//! 8. If a character is not found, alignment stops: its grapheme and
//!    the rest of the span map to the source from where it stopped to
//!    the span's end or, when no source is left, to the source of the
//!    last aligned grapheme. After a line ending the rest maps to the
//!    span's end, so that no source position has cells on two lines.
//!
//! After a line ending in a span, the indent and the quote markers of the
//! next line render nothing and are skipped, but for those that the
//! rendered text goes on with.
//!
//! A code span shows what is between its backticks, without the blank the
//! parser strips from each end when both have one ([`shown_code`]).
//!
//! An image's alt text holds markup, which must be read and not searched:
//! a link's target or an escape's backslash can hold the character looked
//! for. [`Alt`] reads it, with the rules above for its text and code but
//! no search. Only if that does not give the rendered text is the image
//! searched like other text.

use crate::alt::{Alt, OPENING};
use crate::builder::Builder;
use pathlamp_model::{Span, SpanKind};
use pathlamp_text::graphemes;
use std::ops::Range;

/// The class and link inherited from enclosing containers.
#[derive(Clone, Copy)]
struct Style<'s> {
    class: &'s str,
    link: Option<&'s str>,
}

/// Lay out `spans` into the builder's open line, breaking lines at hard
/// `break` spans and joining at soft ones (see the module docs). `text`
/// is the document text the spans' ranges index.
pub(crate) fn spans(b: &mut Builder<'_>, text: &str, spans: &[Span]) {
    walk(
        b,
        text,
        spans,
        Style {
            class: "text",
            link: None,
        },
    );
}

fn walk(b: &mut Builder<'_>, text: &str, spans: &[Span], style: Style<'_>) {
    for s in spans {
        let link = s.link.as_ref().map(|l| l.id.as_str()).or(style.link);
        if s.is_soft_break() && b.joins_lines() {
            let source = s.source.start.offset..s.source.end.offset;
            b.push(" ", source, style.class, link);
        } else if s.kind == SpanKind::Break {
            b.break_line(s.source.start.offset, s.source.end.offset);
        } else if !s.children.is_empty() {
            let class = s.class.as_deref().unwrap_or(match s.kind {
                SpanKind::Emphasis => "emphasis",
                SpanKind::Strong => "strong",
                SpanKind::Strike => "strike",
                SpanKind::Link => link_class(style.class),
                _ => style.class,
            });
            walk(b, text, &s.children, Style { class, link });
        } else {
            let class = s.class.as_deref().unwrap_or(match s.kind {
                SpanKind::Code => "code.inline",
                SpanKind::Image => "image",
                SpanKind::Link => link_class(style.class),
                SpanKind::Emphasis => "emphasis",
                SpanKind::Strong => "strong",
                SpanKind::Strike => "strike",
                _ => style.class,
            });
            let source = s.source.start.offset..s.source.end.offset;
            for (g, range) in align(&s.text, text, source, s.kind) {
                b.push(g, range, class, link);
            }
        }
    }
}

/// The class of a link inside a span of class `enclosing`: that class
/// when it is emphasis, strong or strike, else `link`.
fn link_class(enclosing: &str) -> &str {
    match enclosing {
        "emphasis" | "strong" | "strike" => enclosing,
        _ => "link",
    }
}

/// Each grapheme of `rendered` with the range of `text` it came from,
/// within `source`; see the module docs.
fn align<'r>(
    rendered: &'r str,
    text: &str,
    source: Range<usize>,
    kind: SpanKind,
) -> Vec<(&'r str, Range<usize>)> {
    if text.get(source.clone()) == Some(rendered) {
        let mut at = source.start;
        return graphemes(rendered)
            .map(|g| {
                at += g.len();
                (g, at - g.len()..at)
            })
            .collect();
    }
    let base = source.start;
    let source = &text[source];
    let mut units = if kind == SpanKind::Image {
        read_alt(rendered, source).unwrap_or_else(|| search(rendered, source, kind))
    } else {
        search(rendered, source, kind)
    };
    for (_, range) in &mut units {
        *range = base + range.start..base + range.end;
    }
    units
}

/// Each grapheme of `rendered`, the plain text of an image's alt text,
/// with the range of the image's `source` it came from; `None` if the alt
/// text as [`Alt`] reads it is not `rendered`.
fn read_alt<'r>(rendered: &'r str, source: &str) -> Option<Vec<(&'r str, Range<usize>)>> {
    let mut alt = Alt::new(source)?;
    let mut at = 0;
    graphemes(rendered)
        .map(|g| {
            let from = at;
            at += g.len();
            let range = grapheme(g, &rendered[from..], |c, rendered| alt.next(c, rendered))?;
            Some((g, range))
        })
        .collect()
}

/// Each grapheme of `rendered` with the range of `source` it came from,
/// searched for where it is not next.
fn search<'r>(rendered: &'r str, source: &str, kind: SpanKind) -> Vec<(&'r str, Range<usize>)> {
    let from = if kind == SpanKind::Image && source.starts_with(OPENING) {
        OPENING.len()
    } else {
        0
    };
    let mut reader = Reader::new(source, from, kind == SpanKind::Code);
    if reader.code {
        let content = source.bytes().take_while(|&b| b == b'`').count();
        let (ticks, rest) = source.split_at(content);
        let stripped = match rest.strip_suffix(ticks) {
            Some(content) => shown_code(content).start,
            // The parser's range can end too early, before a table.
            None if rendered.starts_with(' ') => 0,
            None => blank(rest).unwrap_or(0),
        };
        reader.open_code(content + stripped);
    }
    let end = source.len();
    let mut out: Vec<(&str, Range<usize>)> = Vec::new();
    let mut at = 0;
    let mut lost: Option<Range<usize>> = None;
    for g in graphemes(rendered) {
        let from = at;
        at += g.len();
        let newline = g == "\n" || g == "\r\n";
        if let Some(range) = &mut lost {
            if newline {
                *range = end..end;
            }
            out.push((g, range.clone()));
            continue;
        }
        let cur = reader.at;
        match reader.grapheme(g, &rendered[from..]) {
            Some(range) => out.push((g, range)),
            None => {
                let range = match out.last() {
                    _ if newline => end..end,
                    Some((_, last)) if cur == end => last.clone(),
                    _ => cur..end,
                };
                out.push((g, range.clone()));
                lost = Some(range);
            }
        }
    }
    out
}

/// Where the characters of the grapheme `g` are, each found by `next`:
/// from the start of the first one's piece to the end of the last one's.
/// `rendered` is the rendered text from `g` on.
fn grapheme(
    g: &str,
    rendered: &str,
    mut next: impl FnMut(char, &str) -> Option<Range<usize>>,
) -> Option<Range<usize>> {
    let mut chars = g.char_indices();
    let mut whole = next(chars.next()?.1, rendered)?;
    for (i, c) in chars {
        whole.end = whole.end.max(next(c, &rendered[i..])?.end);
    }
    Some(whole)
}

/// What a code span shows of `content`, its source between the
/// backticks. The parser strips a blank from each end when both have one
/// and something else is between them; a CRLF at the start is none, as it
/// still has its CR then.
pub(crate) fn shown_code(content: &str) -> Range<usize> {
    let all = 0..content.len();
    let Some(first) = blank(content).filter(|&n| n == 1) else {
        return all;
    };
    // After the last line ending there can be only the line's prefix.
    let line = content.rfind(['\r', '\n']).map_or(0, |at| at + 1);
    let last = if line > 0 && line + line_prefix(&content[line..]) == content.len() {
        line - 1 - usize::from(content[..line].ends_with("\r\n"))
    } else if content.ends_with([' ', '\0']) {
        content.len() - 1
    } else {
        return all;
    };
    let mut text = 0;
    while let Some(n) = blank(&content[text..]) {
        text += n;
        if content[..text].ends_with(['\r', '\n']) {
            text += line_prefix(&content[text..]);
        }
    }
    if text < content.len() {
        first..last
    } else {
        all
    }
}

/// The byte length of what a code span shows as a space at the start of
/// `s`, if one is there: a space, a line ending, or a NUL, which the
/// parser reads as a space in text too.
fn blank(s: &str) -> Option<usize> {
    match s.as_bytes() {
        [b'\r', b'\n', ..] => Some(2),
        [b' ' | b'\r' | b'\n' | b'\0', ..] => Some(1),
        _ => None,
    }
}

/// The byte length of the indent and the quote markers at the start of
/// `line`, a line of a span after its first. They render nothing.
fn line_prefix(line: &str) -> usize {
    line.bytes().take_while(in_prefix).count()
}

fn in_prefix(b: &u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\0' | b'>')
}

/// Like [`line_prefix`], for a line rendered as `rendered`: without what
/// is the line's own text, as an indent is where the line leaves out the
/// markers of its quote, and a `>` after a deep indent.
fn hidden_prefix(line: &str, rendered: &str) -> usize {
    /// The longest text of its own that is looked for.
    const OWN: usize = 64;
    let prefix = &line.as_bytes()[..line_prefix(line)];
    let shown = |own: &[u8]| {
        own.len() <= rendered.len()
            && own
                .iter()
                .zip(rendered.bytes())
                .all(|(&b, c)| b == c || b == b'\0' && c == b' ')
    };
    // With nothing before it, a `>` is a marker.
    let from = usize::from(rendered.starts_with('>')).max(prefix.len().saturating_sub(OWN));
    (from..prefix.len())
        .find(|&hidden| shown(&prefix[hidden..]))
        .unwrap_or(prefix.len())
}

/// The characters that are the second one of an HTML entity of two
/// characters (`&nGt;`, `&bne;`, `&caps;`) and join the first. No named
/// entity is one of them alone.
const ENTITY_SECONDS: [char; 6] = [
    '\u{331}', '\u{333}', '\u{338}', '\u{20d2}', '\u{20e5}', '\u{fe00}',
];

/// Whether `c` is the second character of `entity`, one of the two
/// entities shown as two graphemes.
fn second_grapheme(entity: &str, c: char) -> bool {
    matches!((entity, c), ("&fjlig;", 'j') | ("&ThickSpace;", '\u{200a}'))
}

/// Reads a span's source along with its rendered text: each character's
/// piece of the source, in order.
pub(crate) struct Reader<'s> {
    pub(crate) source: &'s str,
    /// Where the source not read yet starts.
    pub(crate) at: usize,
    pub(crate) code: bool,
    /// Whether that is the start of a line after the first, before the
    /// line's indent and quote markers.
    line_start: bool,
    /// The entity that the character before was read from, while its
    /// second character can follow.
    entity: Option<Range<usize>>,
}

impl<'s> Reader<'s> {
    pub(crate) fn new(source: &'s str, at: usize, code: bool) -> Self {
        Reader {
            source,
            at,
            code,
            line_start: false,
            entity: None,
        }
    }

    /// Go into a code span, whose shown content starts at `content`.
    pub(crate) fn open_code(&mut self, content: usize) {
        self.at = content;
        self.code = true;
        self.line_start = self.source[..content].ends_with(['\r', '\n']);
    }

    /// Where the characters of the grapheme `g` are; `rendered` is the
    /// rendered text from `g` on. What is not next is searched for.
    fn grapheme(&mut self, g: &str, rendered: &str) -> Option<Range<usize>> {
        let mut searched = false;
        let range = grapheme(g, rendered, |c, rendered| {
            self.second(c)
                .or_else(|| self.known(c, rendered))
                .or_else(|| {
                    searched = true;
                    let from = self.at + self.source[self.at..].find(c)?;
                    Some(self.take(c, from..from + c.len_utf8()))
                })
        })?;
        // Skipped source can hold the first character too: the grapheme
        // starts where it is whole.
        if searched && self.source[..range.end].ends_with(g) {
            return Some(range.end - g.len()..range.end);
        }
        Some(range)
    }

    /// The source of `c`, the first character of `rendered`, if the source
    /// goes on with it.
    pub(crate) fn known(&mut self, c: char, rendered: &str) -> Option<Range<usize>> {
        self.start_line(rendered);
        let after = &rendered[c.len_utf8()..];
        let piece = piece(&self.source[self.at..], c, after, self.code)?;
        Some(self.take(c, self.at + piece.start..self.at + piece.end))
    }

    /// At the start of a line, go past what is before its text, which is
    /// rendered as `rendered`.
    pub(crate) fn start_line(&mut self, rendered: &str) {
        if std::mem::take(&mut self.line_start) {
            self.at += hidden_prefix(&self.source[self.at..], rendered);
        }
    }

    /// `c` was rendered from `range`: go on after it.
    fn take(&mut self, c: char, range: Range<usize>) -> Range<usize> {
        self.at = range.end;
        let bytes = &self.source.as_bytes()[range.clone()];
        self.line_start = matches!(c, ' ' | '\n') && matches!(bytes, [.., b'\r' | b'\n']);
        if !self.code && matches!(bytes, [b'&', _, ..]) {
            self.entity = Some(range.clone());
        } else if self.entity.is_some() && !ENTITY_SECONDS.contains(&c) {
            self.entity = None;
        }
        range
    }

    /// The entity before, if `c` is its second character.
    pub(crate) fn second(&mut self, c: char) -> Option<Range<usize>> {
        let entity = self.entity.clone()?;
        if second_grapheme(&self.source[entity.clone()], c) {
            return self.entity.take();
        }
        let rest = &self.source[self.at..];
        let own = rest.starts_with(c) || numeric(rest) == Some(c);
        (ENTITY_SECONDS.contains(&c) && !own).then_some(entity)
    }
}

/// The piece at the start of `rest` that is rendered as `c`, if one is;
/// `rendered_after` is the rendered text after `c`.
fn piece(rest: &str, c: char, rendered_after: &str, code: bool) -> Option<Range<usize>> {
    if !code {
        // The entity as it stands: `&foo;`, which is none, or in a tag. But
        // `&amp;` followed by `amp;` is an entity, shown as `&amp;`.
        let literal = |n: usize| {
            let (name, after) = (&rest[1..n], &rest[n..]);
            c == '&'
                && rendered_after.starts_with(name)
                && !(after.starts_with(name) && is_ampersand(&rest[..n]))
        };
        if let Some(n) = entity(rest).filter(|&n| !literal(n)) {
            return Some(0..n);
        }
        if escaped(rest) == Some(c) {
            return Some(1..1 + c.len_utf8());
        }
    }
    if c == '\n' && !code {
        // A break: the backslash or the spaces before it render nothing.
        let spaces = rest
            .bytes()
            .take_while(|b| matches!(b, b' ' | b'\t' | b'\0'));
        let at = spaces.count();
        let at = at + usize::from(rest[at..].starts_with('\\'));
        let ending = &rest[at..];
        let length = blank(ending).filter(|_| ending.starts_with(['\r', '\n']))?;
        Some(at..at + length)
    } else if rest.starts_with(c) {
        Some(0..c.len_utf8())
    } else if c == ' ' && (code || rest.starts_with('\0')) {
        blank(rest).map(|n| 0..n)
    } else {
        None
    }
}

/// The character escaped by a backslash at the start of `s`, if any.
fn escaped(s: &str) -> Option<char> {
    let c = s.strip_prefix('\\')?.chars().next()?;
    c.is_ascii_punctuation().then_some(c)
}

/// The byte length of the entity at the start of `s`, if one is there:
/// `&name;`, `&#digits;` or `&#xhex;`.
fn entity(s: &str) -> Option<usize> {
    let body = s.strip_prefix('&')?;
    // The longest name, `#` plus seven digits or 32 letters, is 32 bytes.
    let semi = body.bytes().take(33).position(|b| b == b';')?;
    let name = &body[..semi];
    let valid = if let Some(hex) = name.strip_prefix("#x").or_else(|| name.strip_prefix("#X")) {
        (1..=6).contains(&hex.len()) && hex.bytes().all(|b| b.is_ascii_hexdigit())
    } else if let Some(dec) = name.strip_prefix('#') {
        (1..=7).contains(&dec.len()) && dec.bytes().all(|b| b.is_ascii_digit())
    } else {
        (2..=32).contains(&name.len())
            && name.starts_with(|c: char| c.is_ascii_alphabetic())
            && name.bytes().all(|b| b.is_ascii_alphanumeric())
    };
    valid.then_some(semi + 2)
}

/// Whether `entity` is one for `&` itself.
fn is_ampersand(entity: &str) -> bool {
    matches!(entity, "&amp;" | "&AMP;") || numeric(entity) == Some('&')
}

/// The character of the numeric entity at the start of `s`, if one is
/// there.
fn numeric(s: &str) -> Option<char> {
    let number = s[..entity(s)? - 1].strip_prefix("&#")?;
    let code = match number.strip_prefix(['x', 'X']) {
        Some(hex) => u32::from_str_radix(hex, 16),
        None => number.parse(),
    };
    char::from_u32(code.ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each grapheme of `rendered` with the slice of `source` it is
    /// aligned with.
    fn aligned<'a>(rendered: &'a str, source: &'a str, code: bool) -> Vec<(&'a str, &'a str)> {
        let kind = if code { SpanKind::Code } else { SpanKind::Text };
        align(rendered, source, 0..source.len(), kind)
            .into_iter()
            .map(|(g, range)| (g, &source[range]))
            .collect()
    }

    #[test]
    fn an_entity_of_two_characters_is_the_source_of_both() {
        assert_eq!(
            aligned("\u{226b}\u{20d2}&b", "&nGt;&amp;b", false),
            [("\u{226b}\u{20d2}", "&nGt;"), ("&", "&amp;"), ("b", "b")]
        );
        assert_eq!(
            aligned("\u{600}\u{226b}\u{20d2}b", "\u{600}&nGt;b", false),
            [("\u{600}\u{226b}\u{20d2}", "\u{600}&nGt;"), ("b", "b")]
        );
    }

    #[test]
    fn a_grapheme_whole_in_the_source_is_not_joined_from_skipped_source() {
        assert_eq!(
            aligned("te\u{301}b", "![[t](eurl)e\u{301}b](x)", false),
            [("t", "t"), ("e\u{301}", "e\u{301}"), ("b", "b")]
        );
        assert_eq!(
            aligned("a>\u{338}b", "![<a>>\u{338}b](x)", false),
            [("a", "a"), (">\u{338}", ">\u{338}"), ("b", "b")]
        );
    }

    #[test]
    fn a_newline_joined_by_a_mark_starts_the_grapheme_past_a_space_in_the_prefix() {
        for source in ["`a\n> \u{9cb}b`", "`a\r\n  \u{9cb}b`"] {
            let joined = &source[2..source.len() - 2];
            assert_eq!(
                aligned("a \u{9cb}b", source, true),
                [("a", "a"), (" \u{9cb}", joined), ("b", "b")]
            );
        }
    }

    #[test]
    fn a_space_stripped_before_spaces_the_last_of_which_a_mark_joins() {
        for (source, joined) in [
            ("`  \n\u{9cb}b `", "\n\u{9cb}"),
            ("`  \r\n\t\u{9cb}b `", "\r\n\t\u{9cb}"),
            ("`   \u{9cb}b `", " \u{9cb}"),
        ] {
            let ranges: Vec<_> = align("  \u{9cb}b", source, 0..source.len(), SpanKind::Code)
                .into_iter()
                .map(|(_, range)| range)
                .collect();
            let end = 3 + joined.len();
            assert_eq!(ranges, [2..3, 3..end, end..end + 1], "{source:?}");
        }
        assert_eq!(
            aligned(" \u{9cb}b", "` \n\t\u{9cb}b `", true),
            [(" \u{9cb}", "\n\t\u{9cb}"), ("b", "b")]
        );
    }

    #[test]
    fn a_numeric_entity_that_joins_an_entity_is_a_piece_of_its_own() {
        for joined in ["&lt;&#824;", "&lt;&#x338;", "&lt;&#X338;", "&lt;\u{338}"] {
            assert_eq!(
                aligned("<\u{338}=b", &format!("{joined}=b"), false),
                [("<\u{338}", joined), ("=", "="), ("b", "b")]
            );
        }
        assert_eq!(
            aligned("\u{226b}\u{20d2}&b", "&nGt;&#38;b", false),
            [("\u{226b}\u{20d2}", "&nGt;"), ("&", "&#38;"), ("b", "b")]
        );
    }

    #[test]
    fn a_nul_in_text_is_the_source_of_its_space() {
        for (rendered, source, last) in [
            ("a &amp;b", "a\0\\&amp;b", "b"),
            ("a ©", "a\0&copy;", "&copy;"),
            ("a  \\*", "a\0\0\\\\\\*", "*"),
        ] {
            let units = aligned(rendered, source, false);
            assert_eq!(units[..2], [("a", "a"), (" ", "\0")], "{source:?}");
            assert_eq!(units.last().unwrap().1, last, "{source:?}");
        }
    }

    #[test]
    fn a_shown_ampersand_followed_by_its_own_name_is_the_entity() {
        for entity in ["&amp;", "&AMP;", "&#38;", "&#x26;"] {
            let name = &entity[1..];
            let units = align(
                &format!("&{name}b"),
                &format!("{entity}{name}b"),
                0..entity.len() + name.len() + 1,
                SpanKind::Text,
            )
            .into_iter()
            .map(|(_, range)| range)
            .collect::<Vec<_>>();
            assert_eq!(units[0], 0..entity.len(), "{entity}");
            let last = entity.len() + name.len();
            assert_eq!(units.last(), Some(&(last..last + 1)), "{entity}");
        }
        assert_eq!(
            aligned("&foo;foo;", "&foo;foo;\\", false)[..2],
            [("&", "&"), ("f", "f")]
        );
    }

    #[test]
    fn a_shown_quote_marker_is_not_the_marker_before_its_line() {
        let starts: Vec<usize> = align("a > b", "`a\n>     > b`", 0..13, SpanKind::Code)
            .into_iter()
            .map(|(_, range)| range.start)
            .collect();
        assert_eq!(starts, [1, 2, 9, 10, 11]);
    }

    /// Checks where the graphemes of the alt text `rendered` start in the
    /// image `source`: under the marks of `starts`.
    fn alt_starts(rendered: &str, source: &str, starts: &str) {
        let units = align(rendered, source, 0..source.len(), SpanKind::Image);
        let mut marked = vec![b' '; source.len()];
        for (_, range) in &units {
            marked[range.start] = b'^';
        }
        let marked = String::from_utf8(marked).unwrap();
        assert_eq!(marked.trim_end(), starts, "{source:?}");
        assert_eq!(
            units.len(),
            starts.matches('^').count(),
            "{source:?}: every grapheme has a source of its own"
        );
    }

    #[test]
    fn a_code_span_in_alt_text() {
        alt_starts(
            "a b c d](y)e",
            "![a `b\nc` d``](y)``e](y)",
            "  ^^ ^^^ ^^  ^^^^  ^",
        );
        alt_starts("x a b", "![x`  a ` b](y)", "  ^  ^^  ^^");
    }

    #[test]
    fn an_image_in_alt_text() {
        alt_starts("xx", "![![x](x)x](y)", "    ^    ^");
        alt_starts("ab c", "![[a![b](c) c](u)](y)", "   ^  ^    ^^");
        alt_starts("ab", "![[a![](b)](u)b](y)", "   ^          ^");
    }

    #[test]
    fn a_reference_in_alt_text() {
        // Defined, so a link: its brackets and label are not shown.
        alt_starts("rr r", "![r[r][r] r](y)", "  ^ ^    ^^");
        alt_starts(
            "rr rrrr<",
            "![r[r][] r![r][r]r[r]&lt;](y)",
            "  ^ ^   ^^  ^    ^ ^ ^",
        );
        alt_starts("ar", "![a[^r]r](y)", "  ^    ^");
        // Not defined, so text.
        alt_starts("[a][r]<", "![[a][r]&lt;](y)", "  ^^^^^^^");
        alt_starts("[a] b<", "![[[a] b](u)&lt;](y)", "   ^^^^^    ^");
    }

    #[test]
    fn an_autolink_in_alt_text() {
        alt_starts("xy:b>", "![<xy:b>>](y)", "   ^^^^ ^");
        let uri = "x-y://[a](b)`_&[c`";
        alt_starts(
            &format!("{uri}>"),
            &format!("![<{}>>](y)", uri.replace('&', "&amp;")),
            "   ^^^^^^^^^^^^^^^    ^^^ ^",
        );
        alt_starts("a.b@c.d>", "![<a.b@c.d>>](y)", "   ^^^^^^^ ^");
        // Not one.
        alt_starts("<a: b>©", "![<a: [b](u)>&copy;](y)", "  ^^^^ ^    ^^");
    }

    #[test]
    fn the_lines_of_an_alt_text() {
        let source = "![a \r\n> \\>&copy;\\\n> > [b](u)*  \n\t*c*\r`d\n> `](y)";
        let starts: Vec<usize> = align("a\n>©\nb\nc\nd ", source, 0..source.len(), SpanKind::Image)
            .into_iter()
            .map(|(_, range)| range.start)
            .collect();
        assert_eq!(starts, [2, 4, 9, 10, 17, 23, 31, 34, 36, 38, 39]);
    }

    #[test]
    fn the_indent_that_a_lazy_line_of_a_code_span_keeps() {
        // Under a quote, whose marker the second line leaves out.
        assert_eq!(
            aligned("a   b", "`a\n  b`", true)[1..],
            [(" ", "\n"), (" ", " "), (" ", " "), ("b", "b")]
        );
        assert_eq!(
            align("  b", "`\n  b `", 0..7, SpanKind::Code)
                .into_iter()
                .map(|(_, range)| range.start)
                .collect::<Vec<_>>(),
            [2, 3, 4]
        );
        assert_eq!(
            aligned("a  b", "`a\n\0b`", true)[1..],
            [(" ", "\n"), (" ", "\0"), ("b", "b")]
        );
    }

    #[test]
    fn a_crlf_that_opens_a_code_span_is_not_stripped() {
        // The parser strips a blank that is a space by then, and of a CRLF
        // it has kept the CR.
        assert_eq!(
            aligned(" b ", "`\r\nb `", true),
            [(" ", "\r\n"), ("b", "b"), (" ", " ")]
        );
        assert_eq!(aligned("b", "`\nb\r\n`", true), [("b", "b")]);
    }

    #[test]
    fn emphasis_in_alt_text() {
        alt_starts(
            "a b c **d*e",
            "![*a* _b_ ~~c~~ **d*e](y)",
            "   ^ ^ ^ ^  ^  ^^^^^^",
        );
        // The delimiter shown is the escaped one.
        alt_starts("*©b c", "![**\\*&copy;b** c](y)", "     ^^     ^  ^^");
        alt_starts("**a", "![***\\*a**](y)", "  ^   ^^");
    }

    #[test]
    fn an_alt_text_that_is_read_otherwise_is_searched() {
        // The parser reads no markup in a tag.
        alt_starts(
            "©<a b=\"[x](y)\">c",
            "![&copy;<a b=\"[x](y)\">c](z)",
            "  ^     ^^^^^^^^^^^^^^^",
        );
    }

    #[test]
    fn a_line_that_shows_only_a_quote_marker() {
        // Indented so deep that the markers are the text's own.
        assert_eq!(
            aligned("a > > b", "`a\n     >\n     > b`", true)[1..],
            [
                (" ", "\n"),
                (">", ">"),
                (" ", "\n"),
                (">", ">"),
                (" ", " "),
                ("b", "b")
            ]
        );
    }

    #[test]
    fn a_code_span_whose_range_ends_before_its_backticks() {
        // As the parser gives it in a paragraph before a table.
        assert_eq!(
            aligned(" b``a bc", "`\nb``a\n ", true)[..7],
            [
                (" ", "\n"),
                ("b", "b"),
                ("`", "`"),
                ("`", "`"),
                ("a", "a"),
                (" ", "\n"),
                ("b", " ")
            ]
        );
    }

    #[test]
    fn a_code_span_of_blanks_only_is_not_stripped() {
        assert_eq!(aligned(" ", "`\n\t`", true), [(" ", "\n")]);
        assert_eq!(aligned("  ", "` \n> `", true), [(" ", " "), (" ", "\n")]);
    }
}
