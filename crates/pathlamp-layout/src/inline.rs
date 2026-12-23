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
//! 1. In text (not code), an entity at the source position (`&copy;`,
//!    `&#35;`, `&#x1F600;`) is the character it decodes to, unless the
//!    character is a literal `&` followed by the entity's name, as for an
//!    escaped `\&amp;` or inline HTML. The second character of an entity
//!    of two that join (`&nGt;`) has no piece of its own.
//! 2. In text, an escaped punctuation character (`\*`, `\\`) is the
//!    character after the backslash; the backslash renders nothing.
//! 3. Source that starts with the character is that character.
//! 4. In code, a space may stand for a line ending (`\n` or `\r\n`).
//! 5. A control character rendered as another character (a NUL the
//!    parser replaced) is that character, when the source after it goes
//!    on with the rendered text after it.
//! 6. Otherwise the source is searched forward for the character, and the
//!    source skipped renders nothing: the `![` of an image, a container
//!    prefix inside a code span. Source skipped inside a grapheme is in
//!    its range, unless the grapheme is whole after it; what follows a
//!    newline shown as a space always is.
//! 7. If a character is not found, alignment stops: its grapheme and
//!    the rest of the span map to the source from where it stopped to
//!    the span's end or, when no source is left, to the source of the
//!    last aligned grapheme. After a line ending the rest maps to the
//!    span's end, so that no source position has cells on two lines.
//!
//! A code span first skips its opening backticks and, when the source
//! does not start with the first rendered grapheme (nor with a line
//! ending shown as a leading space), the one space or line ending
//! stripped before it. Where a mark joins the last of the leading spaces,
//! one was stripped when the source has more of them than are shown.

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
            let code = s.kind == SpanKind::Code;
            for (g, range) in align(&s.text, text, source, code) {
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
    code: bool,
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
    let end = source.end;
    let mut cur = source.start;
    if code {
        cur += text[cur..end].bytes().take_while(|&b| b == b'`').count();
        cur += stripped(&text[cur..end], rendered);
    }
    let mut out: Vec<(&str, Range<usize>)> = Vec::new();
    let mut at = 0;
    let mut lost: Option<Range<usize>> = None;
    for g in graphemes(rendered) {
        at += g.len();
        let newline = g == "\n" || g == "\r\n";
        if let Some(range) = &mut lost {
            if newline {
                *range = end..end;
            }
            out.push((g, range.clone()));
            continue;
        }
        let from = at - g.len();
        let unit = cluster(&text[cur..end], g, &rendered[from..], code);
        match unit {
            Some(range) => {
                let range = cur + range.start..cur + range.end;
                cur = range.end;
                out.push((g, range));
            }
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

/// The byte length of the space or line ending the parser stripped from
/// the start of `content`, a code span's source after its backticks, if
/// it stripped one.
fn stripped(content: &str, rendered: &str) -> usize {
    let spaces = |s: &str| s.bytes().take_while(|&b| b == b' ').count();
    let shown = spaces(rendered);
    let first = graphemes(rendered).next().unwrap_or("");
    let kept = if shown > 0 && graphemes(&rendered[shown - 1..]).next() != Some(" ") {
        // A mark joins the last space, and its source is found only when
        // every space before it has its own.
        let blank = spaces(content);
        blank + usize::from(content[blank..].starts_with(['\r', '\n'])) <= shown
    } else {
        content.starts_with(first) || first == " " && content.starts_with(['\r', '\n'])
    };
    if kept {
        0
    } else if content.starts_with("\r\n") {
        2
    } else {
        usize::from(content.starts_with([' ', '\n']))
    }
}

/// The characters that are the second one of an HTML entity of two
/// characters (`&nGt;`, `&bne;`, `&caps;`) and join the first. No named
/// entity is one of them alone.
const ENTITY_SECONDS: [char; 6] = [
    '\u{331}', '\u{333}', '\u{338}', '\u{20d2}', '\u{20e5}', '\u{fe00}',
];

/// Where the characters of the grapheme `g` are in `rest`, the source not
/// aligned yet: from the start of the first one's piece to the end of the
/// last one's. `rendered` is the rendered text from `g` on.
fn cluster(rest: &str, g: &str, rendered: &str, code: bool) -> Option<Range<usize>> {
    // The piece of the character `c`, `i` bytes into `g`, at `from` or after.
    let next = |from: usize, i: usize, c: char| {
        let (ahead, len) = (&rest[from..], c.len_utf8());
        piece(ahead, c, &rendered[i + len..], code)
            .or_else(|| ahead.find(c).map(|at| at..at + len))
            .map(|p| from + p.start..from + p.end)
    };
    let mut chars = g.char_indices();
    let (i, c) = chars.next()?;
    let first = next(0, i, c)?;
    if chars.as_str().is_empty() {
        return Some(first);
    }
    let mut last = first.clone();
    let mut after_entity = false;
    for (i, c) in chars {
        after_entity |= entity(&rest[last.clone()]).is_some();
        let ahead = &rest[last.end..];
        let own = ahead.starts_with(c) || numeric(ahead) == Some(c);
        if after_entity && ENTITY_SECONDS.contains(&c) && !own {
            continue;
        }
        last = next(last.end, i, c)?;
    }
    // Skipped source can hold the first character too: the grapheme starts
    // where it is whole, but for a newline shown as a space, which is
    // never skipped.
    let newline = rest[first.clone()].ends_with('\n');
    if !newline && rest[..last.end].ends_with(g) {
        return Some(last.end - g.len()..last.end);
    }
    Some(first.start..last.end)
}

/// The piece at the start of `rest` that is rendered as `c`, if one is;
/// `rendered_after` is the rendered text after `c`.
fn piece(rest: &str, c: char, rendered_after: &str, code: bool) -> Option<Range<usize>> {
    if !code {
        let literal = |n: usize| c == '&' && rendered_after.starts_with(&rest[1..n]);
        if let Some(n) = entity(rest).filter(|&n| !literal(n)) {
            return Some(0..n);
        }
        if escaped(rest) == Some(c) {
            return Some(1..1 + c.len_utf8());
        }
    }
    if rest.starts_with(c) {
        Some(0..c.len_utf8())
    } else if code && c == ' ' && rest.starts_with("\r\n") {
        Some(0..2)
    } else if code && c == ' ' && rest.starts_with('\n') {
        Some(0..1)
    } else {
        substitute(rest, rendered_after).map(|n| 0..n)
    }
}

/// The byte length of the non-whitespace control character at the start
/// of `rest` if the parser rendered it as another character (a NUL as
/// U+FFFD): the source after it goes on with the rendered text after it.
fn substitute(rest: &str, rendered_after: &str) -> Option<usize> {
    let c = rest
        .chars()
        .next()
        .filter(|c| c.is_control() && !c.is_ascii_whitespace())?;
    let after = &rest[c.len_utf8()..];
    let realigns = match rendered_after.chars().next() {
        Some(next) => after.starts_with(next),
        None => after.is_empty(),
    };
    realigns.then_some(c.len_utf8())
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
        align(rendered, source, 0..source.len(), code)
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
            let ranges: Vec<_> = align("  \u{9cb}b", source, 0..source.len(), true)
                .into_iter()
                .map(|(_, range)| range)
                .collect();
            let end = 3 + joined.len();
            assert_eq!(ranges, [2..3, 3..end, end..end + 1], "{source:?}");
        }
        assert_eq!(
            aligned("\u{20}\u{9cb}b", "` \n\t\u{9cb}b `", true),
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
}
