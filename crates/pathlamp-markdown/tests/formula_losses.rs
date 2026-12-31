//! Whatever is made of the dollar signs in a text, nothing of the text is lost
//! and nothing else gets into the document (markdown 6,
//! formulas-in-the-model): the parser reads the text twice, the second time
//! with something else where the formulas are, and that must not show.
//!
//! What a document is without formulas is asked of the same text with a `%`
//! for each dollar sign, as in `formula_prices.rs`. [`faults`] looks at a
//! document by itself, with or without formulas.

mod common;
#[path = "common/formulas.rs"]
mod formulas;
#[path = "../../../test-support/formulas.rs"]
mod written;

use common::{decode, read_nul, reduce_pipes};
use formulas::{doc, found, without_formulas};
use pathlamp_markdown::{MAX_SPAN_DEPTH, outline, parse};
use pathlamp_model::{Block, BlockKind, Document, Span, SpanKind};
use pathlamp_text::TextStore;
use proptest::prelude::*;

/// What is wrong, and the bytes where.
type Fault = (&'static str, usize, usize, String);

/// What is wrong in `doc` by itself.
fn faults(doc: &Document) -> Vec<Fault> {
    let mut check = Check {
        text: doc.text.text(),
        doc,
        faults: Vec::new(),
        bars: false,
    };
    check.blocks(&doc.blocks, (0, check.text.len()));
    for heading in outline(doc) {
        let at = heading.pos.offset;
        check.controls("a heading", &heading.text, (at, at));
        check.controls("a slug", &heading.slug, (at, at));
    }
    check.faults
}

struct Check<'d> {
    text: &'d str,
    doc: &'d Document,
    faults: Vec<Fault>,
    /// Whether `\|` is a bar in the block looked at: a cell, and the paragraph
    /// right above a table.
    bars: bool,
}

impl Check<'_> {
    fn fault(&mut self, what: &'static str, at: (usize, usize), detail: impl std::fmt::Debug) {
        self.faults.push((what, at.0, at.1, format!("{detail:?}")));
    }

    /// `text` has no control character that the file has not.
    fn controls(&mut self, what: &'static str, text: &str, at: (usize, usize)) {
        let strange = |c: char| c.is_control() && c != '\n' && !self.text.contains(c);
        if text.contains(strange) {
            self.fault(what, at, text);
        }
    }

    /// The bytes of `source`, which must be in `parent`, after `floor`, and
    /// where the text says they are.
    fn place(
        &mut self,
        source: pathlamp_text::Range,
        parent: (usize, usize),
        floor: usize,
    ) -> (usize, usize) {
        let at = (source.start.offset, source.end.offset);
        if at.0 < floor || at.0 > at.1 || at.1 > parent.1 {
            self.fault("the order", at, (parent, floor));
        }
        for pos in [source.start, source.end] {
            if self.doc.text.offset_to_pos(pos.offset).ok() != Some(pos) {
                self.fault("a position", at, pos);
            }
        }
        at
    }

    fn blocks(&mut self, blocks: &[Block], parent: (usize, usize)) {
        let mut floor = parent.0;
        for (i, block) in blocks.iter().enumerate() {
            let at = self.place(block.source, parent, floor);
            let is_table = |block: &Block| matches!(block.kind, BlockKind::Table { .. });
            let right_above = |next: &Block| {
                matches!(
                    block.kind,
                    BlockKind::Paragraph | BlockKind::Math { fence: None, .. }
                ) && block.source.end.line + 1 == next.source.start.line
            };
            let above_table = blocks
                .get(i + 1)
                .is_some_and(|next| is_table(next) && right_above(next));
            self.bars = is_table(block) || above_table;
            floor = floor.max(at.1);
            match &block.kind {
                BlockKind::Footnote { label } => self.controls("a label", label, at),
                BlockKind::Code {
                    lang: Some(lang), ..
                } => self.controls("a language", lang, at),
                BlockKind::Math { tex, fence } => {
                    self.controls("TeX", tex, at);
                    self.tex(tex, at, fence.as_deref());
                }
                _ => {}
            }
            self.spans(&block.spans, at, 0, Within::Block(block));
            let mut floor = at.0;
            for cell in block.rows.iter().flatten() {
                let (Some(first), Some(last)) = (cell.first(), cell.last()) else {
                    continue;
                };
                let cell_at = (first.source.start.offset, last.source.end.offset);
                if cell_at.0 < floor || cell_at.1 > at.1 {
                    self.fault("the order of cells", cell_at, floor);
                }
                floor = cell_at.1;
                self.spans(cell, cell_at, 0, Within::Text);
            }
            self.blocks(&block.children, at);
        }
    }

    /// The spans of a block or, with a `depth`, of a span at `parent`. A
    /// paragraph and a heading have more than spans at their ends.
    fn spans(&mut self, spans: &[Span], parent: (usize, usize), depth: usize, within: Within<'_>) {
        let in_image = matches!(within, Within::Image);
        let mut floor = parent.0;
        for (i, span) in spans.iter().enumerate() {
            let at = self.place(span.source, parent, floor);
            if i > 0 && at.0 >= floor && !in_image {
                self.gap(floor, at.0);
            }
            floor = floor.max(at.1);
            self.controls("text", &span.text, at);
            if let Some(tex) = &span.tex {
                self.controls("TeX", tex, at);
                self.tex(tex, at, None);
            }
            if let Some(link) = &span.link {
                self.controls("a target", &link.target, at);
                self.controls("a title", link.title.as_deref().unwrap_or(""), at);
                if span.kind == SpanKind::Image {
                    self.title(span, at);
                }
            }
            if span.children.is_empty() {
                self.leaf(span, at, in_image, depth >= MAX_SPAN_DEPTH);
            } else if span.kind == SpanKind::Image {
                self.spans(&span.children, at, depth + 1, Within::Image);
            } else {
                self.spans(&span.children, at, depth + 1, Within::Text);
            }
            if span.kind == SpanKind::Math {
                self.written(&span.children, at);
            }
        }
        if let Within::Block(block) = within
            && matches!(block.kind, BlockKind::Math { fence: None, .. })
        {
            self.written(spans, parent);
        }
    }

    /// Between two spans is markup only. Not asked within an image: the model
    /// has only the leaves of an alt text, so between them can be the marks of
    /// any container, and which signs are marks shows in the whole of it only.
    /// [`Check::title`] looks at that.
    fn gap(&mut self, from: usize, to: usize) {
        let Some(gap) = self.text.get(from..to) else {
            return;
        };
        let markup = |c: char| c.is_whitespace() || ">\0".contains(c);
        if !gap.chars().all(markup) {
            self.fault("a gap", (from, to), gap);
        }
    }

    /// The title of an image is its leaves together, and both are what is
    /// written without the marks of the containers in it.
    fn title(&mut self, image: &Span, at: (usize, usize)) {
        let shown: String = image
            .children
            .iter()
            .map(|leaf| leaf.text.as_str())
            .collect();
        let title = image.link.as_ref().and_then(|link| link.title.as_deref());
        let title = title.unwrap_or("");
        let own = self.text.get(at.0..at.1).unwrap_or("");
        if title != shown || !shows(own, title, self.bars, false) {
            self.fault("an alt text", at, (own, title, shown));
        }
    }

    /// A leaf shows what stands at its place. It can hold containers in an
    /// image (`in_alt`), and where the model goes no deeper (`too_deep`): then
    /// they are in it as text.
    fn leaf(&mut self, leaf: &Span, at: (usize, usize), in_alt: bool, too_deep: bool) {
        let Some(raw) = self.text.get(at.0..at.1) else {
            return;
        };
        let own = read_nul(raw);
        let shown = leaf.text.as_str();
        let holds = match leaf.kind {
            // A tag has none of the marks before its later lines.
            SpanKind::Text if leaf.class.as_deref() == Some("html.inline") => {
                within_line(&self.read(&own)) == within_line(shown)
            }
            // An address in angle brackets has entities, but no escapes.
            SpanKind::Text
                if self.text[..at.0].ends_with('<') && self.text[at.1..].starts_with('>') =>
            {
                let read = self.read(&own);
                let parts: Vec<String> = read.split('\\').map(decode).collect();
                shown == parts.join("\\")
            }
            SpanKind::Text => {
                let read = self.read(&own);
                // A fence has a NUL as it is, other text a blank for it.
                shown == raw
                    || [&own, &read, &decode(&own), &decode(&read)].contains(&&leaf.text)
                    || (in_alt || too_deep) && shows(&own, shown, self.bars, in_alt)
            }
            SpanKind::Link => shown.is_empty() || own == shown,
            SpanKind::Code => {
                let ticks = own.len() - own.trim_start_matches('`').len();
                let within = own.get(ticks..own.len() - ticks).unwrap_or("");
                within_line(&self.read(within)) == within_line(shown)
            }
            SpanKind::Break => {
                let blanks = own.trim_end_matches(['\n', '\r']);
                shown == "\n"
                    && blanks.len() < own.len()
                    && blanks.trim_matches([' ', '\t', '\\']).is_empty()
            }
            _ => true,
        };
        if !holds {
            self.fault("a leaf", at, (&own, shown));
        }
    }

    /// The leaves of a formula show all of it.
    fn written(&mut self, leaves: &[Span], at: (usize, usize)) {
        let shown: String = leaves.iter().map(|leaf| leaf.text.as_str()).collect();
        let own = &self.text[at.0..at.1];
        if within_line(&self.read(own)) != within_line(&shown) {
            self.fault("a formula", at, (own, shown));
        }
    }

    /// `own` as it is read, a bar for an escaped one where that is so.
    fn read(&self, own: &str) -> String {
        if self.bars {
            reduce_pipes(own)
        } else {
            own.to_string()
        }
    }

    /// `tex` is what is between the marks.
    fn tex(&mut self, tex: &str, at: (usize, usize), fence: Option<&str>) {
        if fence.is_some() {
            return;
        }
        // A block can have blanks after its text.
        let own = self.text[at.0..at.1].trim_end_matches([' ', '\t']);
        let ticks = own[1..].len() - own[1..].trim_start_matches('`').len();
        let marks = match own.starts_with("$$") {
            true => 2,
            false => 1 + ticks,
        };
        let within = own.get(marks..own.len() - marks).unwrap_or("");
        if within_line(&self.read(within)) != within_line(tex) {
            self.fault("the TeX", at, (own, tex));
        }
    }
}

/// What the spans that [`Check::spans`] looks at are in.
#[derive(Clone, Copy)]
enum Within<'b> {
    Block(&'b Block),
    /// A cell or a container.
    Text,
    Image,
}

/// Whether `shown` is the text of `own`, markdown with containers in it, with
/// `bars` for an escaped bar that is one.
///
/// The rule: every character of `own` is shown, but for the marks of
/// emphasis, links, images, code and addresses in angle brackets, the
/// backslash of an escape, the `&…;` of an entity, what is round a line ending,
/// and the whole of a footnote reference in an alternative text: in an image in
/// `own`, or anywhere if `own` is `in_alt`. Marks come in pairs: of `*`, `_` and `~`
/// an even number, for each `[` or `![` a `]` after it with its target or its
/// label, for backticks as many, for `<` a `>`. So one sign that is lost, or
/// one that is shown twice, is no mark that was taken off. Where a sign can be
/// either, both are tried.
fn shows(own: &str, shown: &str, bars: bool, in_alt: bool) -> bool {
    #[derive(Clone, Copy, PartialEq, Eq, Hash)]
    struct State {
        /// What is read of `own` and of `shown`.
        own: usize,
        shown: usize,
        /// The links and images that are open.
        links: usize,
        /// How many were open with the outermost image among them, or 0.
        image: usize,
        /// Whether the number of `*`, `_` and `~` so far is odd.
        odd: [bool; 3],
        angle: bool,
        /// The backticks of the code this is in, or 0.
        ticks: usize,
    }
    let own = read_nul(own);
    let own = own.as_str();
    let start = State {
        own: 0,
        shown: 0,
        links: 0,
        image: 0,
        odd: [false; 3],
        angle: false,
        ticks: 0,
    };
    let mut seen = std::collections::HashSet::from([start]);
    let mut open = vec![start];
    while let Some(state) = open.pop() {
        let (rest, to_show) = (&own[state.own..], &shown[state.shown..]);
        let mut next = Vec::new();
        // Goes on after `len` bytes that are shown as `text`.
        let mut read = |len: usize, text: &str, change: &dyn Fn(&mut State)| {
            if to_show.starts_with(text) {
                let mut state = State {
                    own: state.own + len,
                    shown: state.shown + text.len(),
                    ..state
                };
                change(&mut state);
                next.push(state);
            }
        };
        let same = |_: &mut State| {};
        let Some(c) = rest.chars().next() else {
            let done = State {
                own: own.len(),
                shown: shown.len(),
                ..start
            };
            if state == done {
                return true;
            }
            continue;
        };
        let run = |c: char| rest.len() - rest.trim_start_matches(c).len();
        let ending = |rest: &str| {
            ["\r\n", "\n", "\r"]
                .into_iter()
                .find(|ending| rest.starts_with(ending))
                .map(str::len)
        };
        // A line ending with the blanks or the backslash before it, and what
        // is before the text of the next line.
        let blanks = rest.len() - rest.trim_start_matches([' ', '\t']).len();
        let hard = usize::from(rest.starts_with('\\') && state.ticks == 0);
        for before in [blanks, hard] {
            if let Some(len) = ending(&rest[before..]) {
                let after = &rest[before + len..];
                let prefix = after.len() - after.trim_start_matches([' ', '\t', '>']).len();
                let shown = if state.ticks > 0 { " " } else { "\n" };
                for prefix in 0..=prefix {
                    read(before + len + prefix, shown, &same);
                }
            }
        }
        if bars && rest.starts_with("\\|") {
            read(2, "|", &same);
        }
        if ending(rest).is_none() {
            read(c.len_utf8(), &rest[..c.len_utf8()], &same);
        }
        if state.ticks > 0 {
            let ticks = state.ticks;
            if c == '`' && run('`') == ticks {
                read(ticks, "", &|state| state.ticks = 0);
            }
            // A blank or a line ending just within the marks is none of it,
            // with what is before the text of the next line.
            let after_marks = own[..state.own].ends_with('`');
            let mut blank = |len: usize| {
                if after_marks || rest[len..].starts_with('`') {
                    read(len, "", &same);
                }
            };
            if c == ' ' {
                blank(1);
            }
            if let Some(len) = ending(rest) {
                let after = &rest[len..];
                let prefix = after.len() - after.trim_start_matches([' ', '\t', '>']).len();
                (0..=prefix).for_each(|prefix| blank(len + prefix));
            }
        } else {
            match c {
                '*' | '_' | '~' => {
                    let mark = "*_~".find(c).unwrap();
                    read(1, "", &|state| state.odd[mark] ^= true);
                }
                '`' => {
                    let ticks = run('`');
                    read(ticks, "", &|state| state.ticks = ticks);
                }
                '<' if !state.angle => read(1, "", &|state| state.angle = true),
                '>' if state.angle => read(1, "", &|state| state.angle = false),
                '!' if rest.starts_with("![") => read(2, "", &|state| {
                    state.links += 1;
                    if state.image == 0 {
                        state.image = state.links;
                    }
                }),
                '[' => {
                    read(1, "", &|state| state.links += 1);
                    if (in_alt || state.image > 0)
                        && rest.starts_with("[^")
                        && let Some(end) = label_end(&rest[1..])
                    {
                        read(1 + end, "", &same);
                    }
                }
                ']' if state.links > 0 => {
                    let after = &rest[1..];
                    let target = after.strip_prefix('(').and_then(target_end);
                    let label = after.strip_prefix('[').and_then(label_end);
                    // With a target right after it, that is the mark's.
                    let close = |state: &mut State| {
                        state.links -= 1;
                        if state.links < state.image {
                            state.image = 0;
                        }
                    };
                    if target.is_none() {
                        read(1, "", &close);
                    }
                    for end in [target, label].into_iter().flatten() {
                        read(2 + end, "", &close);
                    }
                }
                '\\' | '&' => {
                    let len = match c {
                        '&' => rest.find(';').map(|end| end + 1),
                        _ => rest[1..]
                            .starts_with(|c: char| c.is_ascii_punctuation())
                            .then_some(2),
                    };
                    if let Some(len) = len {
                        read(len, &decode(&rest[..len]), &same);
                    }
                }
                _ => {}
            }
        }
        open.extend(next.into_iter().filter(|state| seen.insert(*state)));
    }
    false
}

/// The length of the label that `rest` starts with, up to the `]` that ends
/// it and with it.
fn label_end(rest: &str) -> Option<usize> {
    let mut chars = rest.char_indices();
    while let Some((at, c)) = chars.next() {
        match c {
            '\\' => _ = chars.next(),
            '[' => return None,
            ']' => return Some(at + 1),
            _ => {}
        }
    }
    None
}

/// The length of the address and the title that `rest` starts with, up to the
/// `)` that ends them and with it.
fn target_end(rest: &str) -> Option<usize> {
    // Blanks and line endings, with the marks of quotes after those.
    let blanks = |at: usize| {
        let mut end = at;
        let mut in_prefix = false;
        for c in rest[at..].chars() {
            match c {
                '\n' | '\r' => in_prefix = true,
                '>' if in_prefix => {}
                c if c.is_ascii_whitespace() || c == '\u{b}' => {}
                _ => break,
            }
            end += c.len_utf8();
        }
        end
    };
    // The first of `ends` that is not escaped, and after it.
    let until = |at: usize, end: char| {
        let mut chars = rest[at..].char_indices();
        while let Some((i, c)) = chars.next() {
            if c == '\\' {
                chars.next();
            } else if c == end {
                return Some(at + i + 1);
            }
        }
        None
    };
    let start = blanks(0);
    let after_address = if rest[start..].starts_with('<') {
        until(start + 1, '>')?
    } else {
        let mut depth = 0;
        let mut chars = rest[start..].char_indices();
        loop {
            let Some((i, c)) = chars.next() else {
                break rest.len();
            };
            let end = start + i;
            match c {
                // Only a mark can be escaped, no blank and no line ending.
                '\\' if rest[end + 1..].starts_with(|c: char| c.is_ascii_punctuation()) => {
                    chars.next();
                }
                '(' => depth += 1,
                ')' if depth == 0 => break end,
                ')' => depth -= 1,
                c if c.is_ascii_whitespace() || c.is_ascii_control() => break end,
                _ => {}
            }
        }
    };
    let at = blanks(after_address);
    let after_title = match rest[at..].chars().next()? {
        quote @ ('"' | '\'') => blanks(until(at + 1, quote)?),
        '(' => blanks(until(at + 1, ')')?),
        _ => at,
    };
    rest[after_title..]
        .starts_with(')')
        .then_some(after_title + 1)
}

/// `text` without the characters that a line can begin or end with, which a
/// span over many lines lacks: blanks and the mark of a quote.
fn within_line(text: &str) -> String {
    let own = |c: &char| !" \t\n\r>\0".contains(*c);
    text.chars().filter(own).collect()
}

/// `md` without formulas: with nothing of what a dollar sign can mean.
fn before(md: &str) -> Document {
    doc(&md.replace('$', "%"))
}

/// The blocks, by what they are and where; nothing of what is in them.
fn skeleton(blocks: Vec<Block>) -> Vec<Block> {
    let strip = |mut block: Block| {
        block.spans.clear();
        block.rows.clear();
        block.children = skeleton(block.children);
        match &mut block.kind {
            BlockKind::Footnote { label } => *label = label.replace('$', "%"),
            BlockKind::Code {
                lang: Some(lang), ..
            } => *lang = lang.replace('$', "%"),
            BlockKind::Table { widths, .. } => widths.clear(),
            _ => {}
        }
        block
    };
    without_formulas(blocks).into_iter().map(strip).collect()
}

/// Where the text of each paragraph, heading and cell starts and ends.
fn ends(blocks: &[Block], out: &mut Vec<Option<(usize, usize)>>) {
    let of = |spans: &[Span]| {
        let (first, last) = (spans.first()?, spans.last()?);
        Some((first.source.start.offset, last.source.end.offset))
    };
    for block in blocks {
        out.push(of(&block.spans));
        out.extend(block.rows.iter().flatten().map(|cell| of(cell)));
        ends(&block.children, out);
    }
}

/// Nothing of `md` is lost, and nothing else is in its document.
fn check(md: &[u8]) -> Result<Document, String> {
    let parsed = parse("t.md", TextStore::from_bytes(md));
    let md = parsed.text.text().to_string();
    let before = before(&md);
    if parsed.parse_failed || before.parse_failed {
        return Err(format!("{md:?}: the parser failed"));
    }
    let faults = faults(&parsed);
    if !faults.is_empty() {
        return Err(format!("{md:?}: {faults:#?}"));
    }
    let of = |doc: &Document| {
        let mut places = Vec::new();
        // The leaves of a fence are none of the text of a paragraph.
        let blocks = without_formulas(doc.blocks.clone());
        ends(&blocks, &mut places);
        (skeleton(doc.blocks.clone()), places)
    };
    let (now, then) = (of(&parsed), of(&before));
    if now.0 != then.0 {
        return Err(format!("{md:?}: blocks {:#?}\nwere {:#?}", now.0, then.0));
    }
    if now.1 != then.1 {
        return Err(format!("{md:?}: texts at {:?}, were {:?}", now.1, then.1));
    }
    Ok(parsed)
}

#[track_caller]
fn kept(md: &str) -> Document {
    check(md.as_bytes()).unwrap_or_else(|lost| panic!("{lost}"))
}

/// All that `spans` show.
fn shown(spans: &[Span]) -> String {
    let of = |span: &Span| span.text.clone() + &shown(&span.children);
    spans.iter().map(of).collect()
}

/// The checks themselves: they find nothing in a text without formulas, and
/// they find one sign that is lost.
#[test]
fn an_alt_text_is_what_is_written_without_the_marks_in_it() {
    let deep = "*a _b ".repeat(MAX_SPAN_DEPTH / 2 + 2);
    let deep_end = " b_ a*".repeat(MAX_SPAN_DEPTH / 2 + 2);
    for md in [
        "![*a _b c_ a*](u)".to_string(),
        "![_$[$_[]]()".into(),
        format!("![{deep}$x$ [c *d*](u \"t)\") `e *f` <http://a.b> \\* &amp;{deep_end}](v)"),
        format!("{deep}![c *d*](u) [e][r] `` ` `` f\\\ng{deep_end}\n\n[r]: /r"),
        format!("> {deep}``\nc\n> d\n> ``{deep_end}"),
        "> ![](\\\n\">](\")".into(),
        "<http://a\\&amp;\\*> ![<http://a&amp;\\*>](u)".into(),
        "| <http://a\\|&amp;\\*> <b c=\"\\|\"> `\\|` |\n|---|\n".into(),
        "![a [b](u (t)) ![c](<v)>) [d][r] [r] [^n]](w)\n\n[r]: /r\n\n[^n]: n".into(),
    ] {
        for md in [md.replace('$', "%"), md] {
            assert_eq!(faults(&doc(&md)), [], "{md:?}");
        }
    }
    for (own, shown, is_so) in [
        ("![*a _b c_ a*](u)", "a b c a", true),
        ("![*a _b c_ a*](u)", "*a b c a*", true),
        ("![*a _b c_ a*](u)", "a b c a*", false),
        ("![a * b](u)", "a  b", false),
        ("![a b](u)", "a b](u)", false),
        ("![a [b](u) c](v)", "a b c", true),
        ("![a [b](u) c](v)", "a b(u) c", false),
        ("![a `*` b](v)", "a  b", false),
        ("![a `b\nc` d](v)", "a bc d", false),
        ("![a `\nb\n` d](v)", "a b d", true),
        ("![a \\* b](v)", "a * b", true),
        ("![a $x$ b](v)", "a $\u{1}$ b", false),
        ("*a[^n]*", "a[^n]", true),
        ("*a[^n]*", "a", false),
        ("![a[^n]](u)", "a", true),
        ("![a ![b](u)[^n]](u) [^n]", "a b [^n]", true),
        ("![a](u) [^n]", "a ", false),
    ] {
        assert_eq!(
            shows(own, shown, false, false),
            is_so,
            "{own:?} as {shown:?}"
        );
    }
    assert!(shows("a[^n]", "a", false, true));
}

/// The second parse must not find a definition where the first found none.
#[test]
fn a_formula_makes_no_link_definition() {
    for md in [
        "[$[$]: c",
        "[$[0,1]$]: interval",
        "[$x_[i]$]: http://a.b \"t\"",
        "[$]$]: x",
        "a\n\n[$[$]: c\n\nb $x$",
    ] {
        let doc = kept(md);
        let all: Vec<String> = doc.blocks.iter().map(|b| shown(&b.spans)).collect();
        assert_eq!(all.join("\n\n"), md);
    }
    let doc = kept("- [$[$]: c\n");
    assert_eq!(
        shown(&doc.blocks[0].children[0].children[0].spans),
        "[$[$]: c"
    );
    let doc = kept("> [$[$]: c\n");
    assert_eq!(shown(&doc.blocks[0].children[0].spans), "[$[$]: c");
    let doc = kept("[$[$]: c\n===\n");
    assert_eq!(shown(&doc.blocks[0].spans), "[$[$]: c");
}

#[test]
fn a_formula_makes_no_footnote() {
    for md in ["[^$]$]: x", "a[^$]$]\n\n[^$]$]: x"] {
        let doc = kept(md);
        let all: Vec<String> = doc.blocks.iter().map(|b| shown(&b.spans)).collect();
        assert_eq!(all.join("\n\n"), md);
        assert_eq!(doc.links().count(), 0, "{md:?}");
    }
}

/// Definitions and footnotes that there are, stay, with their labels.
#[test]
fn a_definition_and_a_footnote_stay_beside_formulas() {
    let doc = kept("$y$ [a][r] [^n]\n\n[r]: /u$x$ \"t $z$\"\n\n[^n]: $x$ b\n");
    let links: Vec<_> = doc.links().map(|link| link.target.as_str()).collect();
    assert_eq!(links, ["/u$x$", "n"]);
    assert_eq!(found(&doc.blocks).len(), 2);
    let doc = kept("$y$ [$x$]\n\n[$x$]: /u\n");
    let links: Vec<_> = doc.links().map(|link| link.target.as_str()).collect();
    assert_eq!(links, ["/u"]);
}

#[test]
fn an_escape_beside_a_formula_in_an_alt_text_is_read_as_before() {
    for (md, title) in [
        ("![\\\\,$y$](i)", "\\,$y$"),
        ("![\\\\($x$)](j.png)", "\\($x$)"),
        ("![\\,$y$](i)", ",$y$"),
        ("![\\*$y$\\*](i)", "*$y$*"),
        ("![\\\\\\\\$y_1$ &amp; $z$](i)", "\\\\$y_1$ & $z$"),
        ("![*a \\\\$y$*\n$z$](i)", "a \\$y$\n$z$"),
    ] {
        for (before, after) in [("", ""), ("$a$ ", " $b$")] {
            let doc = kept(&format!("{before}{md}{after}"));
            let titles: Vec<_> = doc.links().map(|link| link.title.as_deref()).collect();
            assert_eq!(titles, [Some(title)], "{md:?}");
        }
    }
}

#[test]
fn an_escape_beside_a_formula_in_a_heading_is_in_the_outline_as_before() {
    for (md, text, slug) in [
        ("## ![\\\\($x$)](j.png)", "\\($x$)", "x"),
        ("# \\\\($x$) b", "\\($x$) b", "x-b"),
        ("# \\*$x$ ![\\\\$y$](i)", "*$x$ \\$y$", "x-y"),
    ] {
        let doc = kept(md);
        let headings = outline(&doc);
        assert_eq!(headings[0].text, text, "{md:?}");
        assert_eq!(headings[0].slug, slug, "{md:?}");
    }
}

/// What is nested deeper than the model goes is one text.
#[test]
fn a_formula_nested_too_deep_is_as_it_is_written() {
    let depth = MAX_SPAN_DEPTH + 3;
    let open: String = (0..depth).map(|i| ["*a ", "_b "][i % 2]).collect();
    let close: String = (0..depth).rev().map(|i| [" a*", " b_"][i % 2]).collect();
    for (md, text) in [
        ("$x_1$", "$x_1$"),
        ("\\\\,$x$", "\\,$x$"),
        ("\\\\($x$) &amp; $y$", "\\($x$) & $y$"),
        ("![\\\\,$y$](i)", ""),
        ("$x\ny$ \\\\,$z$", "$x\ny$ \\,$z$"),
    ] {
        let doc = kept(&format!("{open}{md}{close}"));
        let all = shown(&doc.blocks[0].spans);
        assert!(all.contains(&format!("{text} ")), "{md:?}: {all:?}");
    }
}

/// The parser takes neither for a blank everywhere, nor does it take them for
/// text everywhere.
#[test]
fn a_form_feed_and_a_vertical_tab_are_kept() {
    for c in ['\u{b}', '\u{c}'] {
        for md in [
            "$q¤\nr$",
            "a $q¤\nr$ b",
            "$$¤\n$$",
            "$$\nx¤\n$$",
            "$$¤\nx\n$$",
            "a $x$¤\nb",
            "$q\n¤r$",
            "$q ¤ \nr$",
            "$`x¤\ny`$",
            "$¤x$",
            "$x¤$",
            "> $q¤\n> r$",
            "http://a¤$x$",
            "http://a¤$a\nb$",
            "www.a.b¤$x$ c",
            "a@b.co¤$x$",
            "| $x¤$ |\n|---|\n| ¤$x$ |\n",
        ] {
            let md = md.replace('¤', &c.to_string());
            let doc = kept(&md);
            // Text by text: a blank at the end of a line is none of these.
            fn count(blocks: &[Block], c: char) -> usize {
                let cells = |block: &Block| -> String {
                    block
                        .rows
                        .iter()
                        .flatten()
                        .map(|cell| shown(cell))
                        .collect()
                };
                let of = |block: &Block| {
                    let text = shown(&block.spans) + &cells(block);
                    text.matches(c).count() + count(&block.children, c)
                };
                blocks.iter().map(of).sum()
            }
            let without = before(&md);
            assert_eq!(count(&doc.blocks, c), count(&without.blocks, c), "{md:?}");
        }
    }
}

const PIECES: [&str; 72] = [
    "$",
    "$",
    "$",
    "$",
    "$",
    "$",
    "$$",
    "$$",
    "$x$",
    "$x$",
    "$a\nb$",
    "$`x`$",
    "a",
    "b",
    "1",
    " ",
    " ",
    "*",
    "_",
    "**",
    "~~",
    "`",
    "``",
    "\\",
    "\\\\",
    "\\\\",
    "\\|",
    "\\\\|",
    "&amp;",
    "&copy;",
    "&",
    "<b>",
    "<a b=\"",
    "\">",
    "<!-- ",
    " -->",
    "<http://a",
    "http://a",
    "www.a.b",
    "a@b.co",
    ">",
    "[",
    "[",
    "]",
    "]",
    "](u)",
    "](",
    ")",
    "![",
    "]:",
    "]: x",
    "[^",
    "[^n]",
    "][r]",
    "\n[r]: /r\n\n",
    "\n\n",
    "\n",
    "\n",
    "\r\n",
    "  \n",
    "\\\n",
    "\n# ",
    "\n- ",
    "\n> ",
    "- [ ] ",
    "\n| a | b |\n|---|---|\n| ",
    " | ",
    "\"",
    "\t",
    "\u{b}",
    "\u{c}",
    "é",
];

fn piece() -> impl Strategy<Value = String> {
    prop_oneof![
        30 => prop::sample::select(&PIECES[..]).prop_map(str::to_string),
        1 => (0u8..32).prop_map(|c| char::from(c).to_string()),
        1 => Just("*a _b ".repeat(MAX_SPAN_DEPTH / 2 + 2)),
        1 => Just(" b_ a*".repeat(MAX_SPAN_DEPTH / 2 + 2)),
        1 => Just("```math\n".to_string()),
        1 => Just(deep_footnote()),
    ]
}

/// A footnote and a reference to it that is deeper than the model goes.
fn deep_footnote() -> String {
    let open = "*a _b ".repeat(MAX_SPAN_DEPTH / 2 + 2);
    let close = " b_ a*".repeat(MAX_SPAN_DEPTH / 2 + 2);
    format!("\n\n{open}[^n]{close}\n\n[^n]: n\n\n")
}

/// Bytes at random, those of markdown more often.
fn bytes() -> impl Strategy<Value = Vec<u8>> {
    let byte = prop_oneof![
        4 => prop::sample::select(&b"$$$$[]()!:^\\*_`<>|\n\r \"-a1\x0b\x0c"[..]),
        1 => any::<u8>(),
    ];
    prop::collection::vec(byte, 0..40)
}

/// The label's white space and the formulas each have characters that stand
/// for them while the parser reads.
#[test]
fn a_formula_beside_a_label_with_odd_white_space_is_a_formula() {
    for space in ['\u{b}', '\u{c}', '\u{a0}', '\u{3000}'] {
        let md = format!("[^{space}k]: $a{space}b$ and [^{space}k]\n\n$c$ [^{space}k]\n");
        let doc = kept(&md);
        let shown: String = doc.blocks.iter().map(|b| shown(&b.spans)).collect();
        assert!(shown.contains("$c$"), "{shown:?}");
        let blocks = format!("{:?}", doc.blocks);
        for tex in [format!("a{space}b"), "c".to_string()] {
            let tex = format!("tex: Some({tex:?})");
            assert!(blocks.contains(&tex), "{tex} in {blocks}");
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(4096))]

    #[test]
    fn nothing_is_lost_and_nothing_gets_in_whatever_the_text(
        pieces in prop::collection::vec(piece(), 0..24),
    ) {
        let md = pieces.concat();
        let checked = check(md.as_bytes());
        prop_assert!(checked.is_ok(), "{}", checked.unwrap_err());
    }

    #[test]
    fn nothing_is_lost_and_nothing_gets_in_whatever_the_bytes(bytes in bytes()) {
        let checked = check(&bytes);
        prop_assert!(checked.is_ok(), "{}", checked.unwrap_err());
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn nothing_is_lost_of_a_document_with_formulas(written in written::documents()) {
        let checked = check(written.md.as_bytes());
        prop_assert!(checked.is_ok(), "{}", checked.unwrap_err());
    }
}
