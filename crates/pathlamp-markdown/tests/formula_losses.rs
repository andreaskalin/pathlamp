//! Whatever is made of the dollar signs in a text, nothing of the text is lost
//! and nothing else gets into the document (markdown 6,
//! formulas-in-the-model): the parser reads the text twice, the second time
//! with something else where the formulas are, and that must not show.
//!
//! What a document is without formulas is asked of the same text with a `%`
//! for each dollar sign, as in `formula_prices.rs`. [`faults`] looks at a
//! document by itself; what it finds at the same place without formulas too is
//! not a matter of formulas.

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
            self.spans(&block.spans, at, 0, Some(block));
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
                self.spans(cell, cell_at, 0, None);
            }
            self.blocks(&block.children, at);
        }
    }

    /// The spans of a block or, with a `depth`, of a span at `parent`. A
    /// paragraph and a heading have more than spans at their ends.
    fn spans(
        &mut self,
        spans: &[Span],
        parent: (usize, usize),
        depth: usize,
        block: Option<&Block>,
    ) {
        let mut floor = parent.0;
        for (i, span) in spans.iter().enumerate() {
            let at = self.place(span.source, parent, floor);
            if i > 0 && at.0 >= floor {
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
                self.leaf(span, at, depth);
            } else {
                self.spans(&span.children, at, depth + 1, None);
            }
            if span.kind == SpanKind::Math {
                self.written(&span.children, at);
            }
        }
        if let Some(block) = block
            && matches!(block.kind, BlockKind::Math { fence: None, .. })
        {
            self.written(spans, parent);
        }
    }

    /// Between two spans is markup only.
    fn gap(&mut self, from: usize, to: usize) {
        let Some(gap) = self.text.get(from..to) else {
            return;
        };
        let markup = |c: char| c.is_whitespace() || ">\0".contains(c);
        if !gap.chars().all(markup) {
            self.fault("a gap", (from, to), gap);
        }
    }

    fn title(&mut self, image: &Span, at: (usize, usize)) {
        let shown: String = image
            .children
            .iter()
            .map(|leaf| leaf.text.as_str())
            .collect();
        let title = image.link.as_ref().and_then(|link| link.title.as_deref());
        if title.unwrap_or("") != shown {
            self.fault("an alt text", at, (title, shown));
        }
    }

    /// A leaf shows what stands at its place.
    fn leaf(&mut self, leaf: &Span, at: (usize, usize), depth: usize) {
        let Some(own) = self.text.get(at.0..at.1) else {
            return;
        };
        let own = read_nul(own);
        let shown = leaf.text.as_str();
        let holds = match leaf.kind {
            SpanKind::Text | SpanKind::Link if depth >= MAX_SPAN_DEPTH => true,
            // A tag has none of the marks before its later lines.
            SpanKind::Text if leaf.class.as_deref() == Some("html.inline") => {
                within_line(&own) == within_line(shown)
            }
            SpanKind::Text => {
                let read = self.read(&own);
                [&own, &read, &decode(&own), &decode(&read)].contains(&&leaf.text)
            }
            SpanKind::Link => shown.is_empty() || own == shown,
            SpanKind::Code => {
                let own = reduce_pipes(own.trim_matches('`'));
                within_line(&own) == within_line(&reduce_pipes(shown.trim_matches('`')))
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
    let known = faults(&before);
    let is_new = |fault: &Fault| {
        !known
            .iter()
            .any(|known| (known.0, known.1, known.2) == (fault.0, fault.1, fault.2))
    };
    let new: Vec<Fault> = faults(&parsed).into_iter().filter(is_new).collect();
    if !new.is_empty() {
        return Err(format!("{md:?}: {new:#?}"));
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
    ]
}

/// Bytes at random, those of markdown more often.
fn bytes() -> impl Strategy<Value = Vec<u8>> {
    let byte = prop_oneof![
        4 => prop::sample::select(&b"$$$$[]()!:^\\*_`<>|\n\r \"-a1\x0b\x0c"[..]),
        1 => any::<u8>(),
    ];
    prop::collection::vec(byte, 0..40)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(4096))]

    #[test]
    fn nothing_is_lost_and_nothing_gets_in_whatever_the_text(
        pieces in prop::collection::vec(piece(), 0..24),
    ) {
        let checked = check(pieces.concat().as_bytes());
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
