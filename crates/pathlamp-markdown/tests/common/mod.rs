//! Shared helpers of the inline tests: the plain-text oracle.
//!
//! "Plain text" of a paragraph or heading is what comrak's own HTML
//! renderer (a code path independent of the span builder) says the text
//! content is: render the node with raw HTML escaped, drop the tags the
//! renderer added (`<em>`, `<strong>`, `<del>`, `<code>`, `<br />`,
//! `<p>`, `<hN>`), and decode the four escapes `&amp; &lt; &gt; &quot;`.
//! A soft break renders as a newline, a hard break as `<br />` plus a
//! newline; both are one `"\n"`. Links and images are outside the oracle.

#![allow(dead_code)]

use comrak::nodes::NodeValue;
use comrak::{Arena, Options};
use pathlamp_model::{Block, Document, Span, SpanKind};

fn options() -> Options<'static> {
    let mut o = Options::default();
    o.extension.strikethrough = true;
    o.render.escape = true;
    o
}

/// Plain text of every paragraph and heading of `md`, in tree order.
pub fn oracle_plain_text(md: &str) -> Vec<String> {
    let arena = Arena::new();
    let o = options();
    // comrak keeps the `\r` of a CRLF in a code span, where it hides the
    // space that is stripped from each end, so it is given LF.
    let md = md.replace("\r\n", "\n").replace('\0', " ");
    let root = comrak::parse_document(&arena, &md, &o);
    root.descendants()
        .filter(|n| {
            matches!(
                n.data.borrow().value,
                NodeValue::Paragraph | NodeValue::Heading(_)
            )
        })
        .map(|n| {
            let mut html = String::new();
            comrak::format_html(n, &o, &mut html).unwrap();
            strip(&html)
        })
        .collect()
}

fn strip(html: &str) -> String {
    let mut out = String::new();
    let mut rest = html;
    while let Some(i) = rest.find('<') {
        out.push_str(&rest[..i]);
        // Tags added by the renderer; literal `<` is always `&lt;`.
        let j = rest[i..].find('>').expect("renderer tags are closed") + i;
        rest = &rest[j + 1..];
    }
    out.push_str(rest);
    let out = out.trim_end_matches('\n').replace('\r', "");
    out.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&amp;", "&")
}

/// Concatenated text of the leaf spans, depth first, in order.
pub fn plain_text(spans: &[Span]) -> String {
    spans
        .iter()
        .map(|s| {
            if s.children.is_empty() {
                s.text.clone()
            } else {
                plain_text(&s.children)
            }
        })
        .collect()
}

/// Span lists of every block that has spans, in tree order (paragraphs
/// and headings).
pub fn spans_of(doc: &Document) -> Vec<Vec<Span>> {
    fn go(bs: &[Block], out: &mut Vec<Vec<Span>>) {
        for b in bs {
            if matches!(
                b.kind,
                pathlamp_model::BlockKind::Paragraph | pathlamp_model::BlockKind::Heading { .. }
            ) {
                out.push(b.spans.clone());
            }
            go(&b.children, out);
        }
    }
    let mut out = Vec::new();
    go(&doc.blocks, &mut out);
    out
}

/// A NUL is parsed as a space (see the crate docs), so it is one in a
/// span's text.
pub fn read_nul(raw: &str) -> String {
    raw.replace('\0', " ")
}

/// Decode backslash escapes and the few entities the corpora use.
pub fn decode(raw: &str) -> String {
    let mut out = String::new();
    let mut it = raw.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '\\' if it.peek().is_some_and(char::is_ascii_punctuation) => {
                out.push(it.next().unwrap());
            }
            '&' => {
                let rest: String = it.clone().take_while(|&c| c != ';').collect();
                let ent = match rest.as_str() {
                    "amp" => Some('&'),
                    "lt" => Some('<'),
                    "gt" => Some('>'),
                    "quot" => Some('"'),
                    "copy" => Some('\u{a9}'),
                    "#35" => Some('#'),
                    "#x1F600" => Some('\u{1F600}'),
                    _ => None,
                };
                match ent {
                    Some(e) => {
                        for _ in 0..=rest.chars().count() {
                            it.next();
                        }
                        out.push(e);
                    }
                    None => out.push('&'),
                }
            }
            c => out.push(c),
        }
    }
    out
}

/// Exactness of the ranges of `spans`, which sit inside `parent` (byte
/// offsets). Each span's source slice must have the shape of its kind:
/// delimiters around a container, backticks around code, a line ending
/// after a break's `\\` or spaces, and for text a slice that decodes to the
/// span's text. Siblings are ordered, do not overlap, and only whitespace
/// lies between them; before the first child of a container only its
/// delimiter characters may lie.
pub fn verify_ranges(doc: &Document, spans: &[Span], parent: (usize, usize)) -> Result<(), String> {
    // A heading's own syntax (`#`s, setext underline) lies before and
    // after its spans.
    verify_level(
        doc.text.text(),
        spans,
        parent,
        &|c| c.is_whitespace() || c == '#' || c == '>',
        false,
    )
}

/// Like [`verify_ranges`] for a paragraph right above a table, where
/// comrak reads `\|` as `|`, as in a cell.
pub fn verify_ranges_above_table(
    doc: &Document,
    spans: &[Span],
    parent: (usize, usize),
) -> Result<(), String> {
    verify_level(
        doc.text.text(),
        spans,
        parent,
        &|c| c.is_whitespace() || c == '>',
        true,
    )
}

/// `raw` as comrak reads it where it reduces `\|` to `|`: a backslash
/// that is escaped itself escapes nothing.
pub fn reduce_pipes(raw: &str) -> String {
    let mut out = String::new();
    let mut escaping = false;
    for c in raw.chars() {
        if escaping && c == '|' {
            out.pop();
        }
        escaping = c == '\\' && !escaping;
        out.push(c);
    }
    out
}

/// Like [`verify_ranges`] for the spans of one table cell. `parent` runs
/// from the cell's first source byte to the start of the next cell (or the
/// end of the row), so only whitespace and pipes may lie around the spans,
/// and an escaped pipe in code or in a tag (`\|`) is a pipe in its text.
pub fn verify_cell_ranges(
    doc: &Document,
    spans: &[Span],
    parent: (usize, usize),
) -> Result<(), String> {
    verify_level(
        doc.text.text(),
        spans,
        parent,
        &|c| c.is_whitespace() || c == '|' || c == '>',
        true,
    )
}

fn verify_level(
    text: &str,
    spans: &[Span],
    parent: (usize, usize),
    edge: &dyn Fn(char) -> bool,
    cell: bool,
) -> Result<(), String> {
    let mut prev = parent.0;
    for (i, s) in spans.iter().enumerate() {
        let (a, e) = (s.source.start.offset, s.source.end.offset);
        if !(prev <= a && a <= e && e <= parent.1) {
            return Err(format!(
                "order or nesting: {prev} {a}..{e} {}: {s:?}",
                parent.1
            ));
        }
        let gap = &text[prev..a];
        let ok = if i == 0 {
            gap.chars().all(edge)
        } else {
            gap.chars().all(|c| c.is_whitespace() || c == '>')
        };
        if !ok {
            return Err(format!("gap {gap:?} before {s:?}"));
        }
        let own = &text[a..e];
        match s.kind {
            SpanKind::Emphasis | SpanKind::Strong | SpanKind::Strike => {
                let d = own.chars().next().ok_or("empty container")?;
                let n = own.len() - own.trim_start_matches(d).len();
                if !matches!(d, '*' | '_' | '~') || !own.ends_with(d) {
                    return Err(format!("delimiters of {own:?}"));
                }
                if !s.text.is_empty() || s.children.is_empty() || n == 0 || own.len() < 2 {
                    return Err(format!("container shape {s:?}"));
                }
                verify_level(
                    text,
                    &s.children,
                    (a + 1, e - 1),
                    &|c| "*_~>".contains(c) || c.is_whitespace(),
                    cell,
                )?;
                let l = s.children.last().unwrap().source.end.offset;
                if !text[l..e].chars().all(|c| "*_~".contains(c)) {
                    return Err(format!("closing delimiters {:?}", &text[l..e]));
                }
            }
            SpanKind::Code => {
                if !(own.starts_with('`') && own.ends_with('`') && s.children.is_empty()) {
                    return Err(format!("code source {own:?}"));
                }
                // comrak turns a line ending into a space (a `\r` may stay) and drops
                // the indent of continuation lines: compare modulo whitespace.
                let norm = |t: &str| t.split_whitespace().collect::<Vec<_>>().join(" ");
                // Quote prefixes inside a multi-line span are part of its source.
                let unquote = |t: &str| t.replace('>', "");
                let own = if cell {
                    reduce_pipes(own)
                } else {
                    own.to_string()
                };
                let own_read = read_nul(own.trim_matches('`'));
                if norm(&unquote(&s.text)) != norm(&unquote(&own_read)) {
                    return Err(format!("code text {:?} vs {own:?}", s.text));
                }
            }
            SpanKind::Link if s.class.as_deref() == Some("footnote.ref") => {
                if !(own.starts_with("[^") && own.ends_with(']') && s.text == own)
                    || !s.children.is_empty()
                    || s.link.is_none()
                {
                    return Err(format!("footnote reference {own:?}"));
                }
            }
            SpanKind::Link => {
                if s.link.is_none() || !s.text.is_empty() {
                    return Err(format!("link shape {s:?}"));
                }
                let last = s.children.last().map(|c| c.source.end.offset);
                if own.starts_with('[') {
                    // `[text](..)`, `[text][..]`, `[text]`: the text, then `]`.
                    let l = last.unwrap_or(a + 1);
                    verify_level(text, &s.children, (a + 1, l), &|c| c.is_whitespace(), cell)?;
                    // A line ending in the link text can be followed by
                    // the indent of the line that closes it.
                    let broken = s.children.last().is_some_and(|c| c.kind == SpanKind::Break);
                    let close = if broken {
                        text[l..e].trim_start_matches([' ', '\t'])
                    } else {
                        &text[l..e]
                    };
                    if !close.starts_with(']') || !(own.ends_with(')') || own.ends_with(']')) {
                        return Err(format!("link syntax {own:?}"));
                    }
                } else if own.starts_with('<') {
                    if !own.ends_with('>') {
                        return Err(format!("angle autolink {own:?}"));
                    }
                    verify_level(
                        text,
                        &s.children,
                        (a + 1, e - 1),
                        &|c| c.is_whitespace(),
                        cell,
                    )?;
                } else {
                    verify_level(text, &s.children, (a, e), &|c| c.is_whitespace(), cell)?;
                }
            }
            SpanKind::Image => {
                if !(own.starts_with("![") && s.text.is_empty() && s.link.is_some()) {
                    return Err(format!("image {own:?}"));
                }
                // Between the pieces of the alt text can be any markup.
                let mut from = a + 2;
                for c in &s.children {
                    let (start, end) = (c.source.start.offset, c.source.end.offset);
                    let leaf = matches!(c.kind, SpanKind::Text | SpanKind::Code | SpanKind::Break);
                    if !leaf || start < from || end >= e {
                        return Err(format!("alt text {c:?} of {own:?}"));
                    }
                    let one = std::slice::from_ref(c);
                    verify_level(text, one, (start, end), &|_| false, cell)?;
                    from = end;
                }
            }
            SpanKind::Break => {
                let lead = own.trim_end_matches(['\n', '\r']);
                let ending = &own[lead.len()..];
                if s.text != "\n"
                    || !matches!(ending, "\n" | "\r\n" | "\r")
                    || !(lead.is_empty() || lead == "\\" || lead.chars().all(|c| c == ' '))
                {
                    return Err(format!("break {own:?}"));
                }
            }
            SpanKind::Text if s.class.as_deref() == Some("html.inline") => {
                let read = if cell {
                    reduce_pipes(own)
                } else {
                    own.to_string()
                };
                if !is_tag_source(&read, &s.text) {
                    return Err(format!("html {own:?} vs {:?}", s.text));
                }
            }
            SpanKind::Text => {
                if read_nul(&decode(own)) != s.text {
                    return Err(format!(
                        "text {own:?} decodes to {:?}, span {:?}",
                        decode(own),
                        s.text
                    ));
                }
            }
            _ => return Err(format!("unexpected kind {s:?}")),
        }
        prev = e;
    }
    if spans.is_empty() {
        return Ok(());
    }
    // Trailing gap: the caller checks delimiters for containers.
    let gap = &text[prev..parent.1];
    if parent.1 - prev > 0
        && !gap
            .chars()
            .all(|c| c.is_whitespace() || "*_~#-=>".contains(c) || (cell && c == '|'))
    {
        return Err(format!("trailing gap {gap:?}"));
    }
    Ok(())
}

/// Whether `own` is the source of the tag `tag`: the same lines, each
/// later one perhaps behind a quote marker or an indent. What comrak
/// leaves of a tab that a list splits is spaces in the tag, not compared.
fn is_tag_source(own: &str, tag: &str) -> bool {
    let lines = |t: &str| t.replace("\r\n", "\n").replace('\r', "\n");
    let (own, tag) = (lines(own), lines(tag));
    let mut pairs = own.split('\n').zip(tag.split('\n'));
    let first = pairs.next().is_some_and(|(own, tag)| own == tag);
    own.split('\n').count() == tag.split('\n').count()
        && first
        && pairs.all(|(own, tag)| {
            own.strip_suffix(tag.trim_start())
                .is_some_and(|prefix| prefix.chars().all(|c| "> \t".contains(c)))
        })
}

/// Exactness of the cell spans of a table block: every cell's spans are
/// exact and ordered, and only whitespace, pipes and quote markers lie
/// between them and the row's line. The block covers one line per row,
/// plus the delimiter row.
pub fn verify_table(doc: &Document, table: &Block) -> Result<(), String> {
    use pathlamp_text::PosSpec;
    let first = table.source.start.line;
    let lines = table.source.end.line - first + 1;
    if lines != table.rows.len() + 1 {
        return Err(format!("{lines} lines for {} rows", table.rows.len()));
    }
    for (i, row) in table.rows.iter().enumerate() {
        let line = first + if i == 0 { 0 } else { i + 1 };
        let start = doc
            .text
            .resolve(&PosSpec::at_line_col(line, 1))
            .map_err(|e| format!("{e:?}"))?
            .offset;
        let end = start + doc.text.line_text(line).map_or(0, str::len);
        let mut floor = start.max(table.source.start.offset);
        let end = end.min(table.source.end.offset);
        for (c, cell) in row.iter().enumerate() {
            let Some(last) = cell.last() else { continue };
            let next = row[c + 1..]
                .iter()
                .find_map(|x| x.first())
                .map_or(end, |s| s.source.start.offset);
            verify_cell_ranges(doc, cell, (floor, next))?;
            floor = last.source.end.offset;
        }
    }
    Ok(())
}
