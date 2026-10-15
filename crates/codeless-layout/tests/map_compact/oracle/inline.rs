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
//! [`LayoutOptions::join_lines`]: crate::oracle::LayoutOptions::join_lines
//!
//! # Aligning rendered text with its source
//!
//! A span's `text` is its rendered form, which can differ from its
//! `source`: delimiters, escapes and entities in text, backticks and
//! stripped padding in code spans, the destination of a link or image.
//! [`align`] walks the rendered graphemes and the source together and
//! gives each grapheme its source range. Text equal to its source slice
//! (plain text, inline HTML, footnote references) maps grapheme by
//! grapheme; otherwise, in order:
//!
//! 1. In text (not code), an entity at the source position (`&copy;`,
//!    `&#35;`, `&#x1F600;`) is one unit for the grapheme it decodes to,
//!    unless the grapheme is a literal `&` followed by the entity's name,
//!    as for an escaped `\&amp;` or inline HTML.
//! 2. In text, an escaped punctuation character (`\*`, `\\`) is the
//!    character after the backslash; the backslash renders nothing.
//! 3. Source that starts with the grapheme is that grapheme.
//! 4. In code, a space may stand for a line ending (`\n` or `\r\n`).
//! 5. A control character rendered as another character (a NUL the
//!    parser replaced) is that character, when the source after it goes
//!    on with the rendered text after it.
//! 6. Otherwise the source is searched forward for the grapheme, and the
//!    source skipped renders nothing: the `![` of an image, a container
//!    prefix inside a code span.
//! 7. If the grapheme is not found, alignment stops: that grapheme and
//!    the rest of the span map to the source from where it stopped to
//!    the span's end or, when no source is left, to the source of the
//!    last aligned grapheme. After a line ending the rest maps to the
//!    span's end, so that no source position has cells on two lines.
//!
//! A code span first skips its opening backticks and, when the source
//! does not start with the first rendered grapheme (nor with a line
//! ending shown as a leading space), the one space or line ending
//! stripped before it.

use crate::oracle::builder::Builder;
use codeless_model::{Span, SpanKind};
use codeless_text::graphemes;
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
        let first = graphemes(rendered).next().unwrap_or("");
        let rest = &text[cur..end];
        let newline_as_space = first == " " && rest.starts_with(['\r', '\n']);
        if !rest.starts_with(first) && !newline_as_space {
            if rest.starts_with("\r\n") {
                cur += 2;
            } else if rest.starts_with([' ', '\n']) {
                cur += 1;
            }
        }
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
        let rest = &text[cur..end];
        let unit = if let Some(n) = entity(rest).filter(|&n| {
            let literal = g == "&" && rendered[at..].starts_with(&rest[1..n]);
            !code && !literal
        }) {
            Some(cur..cur + n)
        } else if !code && escaped(rest) == Some(g) {
            Some(cur + 1..cur + 1 + g.len())
        } else if rest.starts_with(g) {
            Some(cur..cur + g.len())
        } else if code && g == " " && rest.starts_with("\r\n") {
            Some(cur..cur + 2)
        } else if code && g == " " && rest.starts_with('\n') {
            Some(cur..cur + 1)
        } else if let Some(n) = substitute(rest, &rendered[at..]) {
            Some(cur..cur + n)
        } else {
            rest.find(g).map(|i| cur + i..cur + i + g.len())
        };
        match unit {
            Some(range) => {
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

/// The byte length of the non-whitespace control character at the start
/// of `rest` if the parser rendered it as another character (a NUL as
/// U+FFFD): the source after it goes on with the rendered text after it.
fn substitute(rest: &str, rendered_after: &str) -> Option<usize> {
    let c = rest
        .chars()
        .next()
        .filter(|c| c.is_control() && !c.is_ascii_whitespace())?;
    let after = &rest[c.len_utf8()..];
    let realigns = match graphemes(rendered_after).next() {
        Some(next) => after.starts_with(next),
        None => after.is_empty(),
    };
    realigns.then_some(c.len_utf8())
}

/// The character escaped by a backslash at the start of `s`, if any.
fn escaped(s: &str) -> Option<&str> {
    let c = s.strip_prefix('\\')?.chars().next()?;
    c.is_ascii_punctuation().then(|| &s[1..1 + c.len_utf8()])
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
