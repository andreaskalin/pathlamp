//! The outline of a markdown document: its headings, flat, in document
//! order, each with a GitHub-style slug.
//!
//! # Slugs
//!
//! The algorithm is github-slugger's, which is what GitHub renders as
//! heading anchors:
//!
//! 1. the heading's plain text is lowercased;
//! 2. every character that is not a letter, number, mark, connector
//!    punctuation (`_`), `-` or a space is removed (Unicode-aware:
//!    non-ASCII letters stay, emoji and punctuation go);
//! 3. each space becomes `-`;
//! 4. a slug already handed out gets the suffix `-1`, `-2`, … (the first
//!    free one, counted per base slug). The generated slug is checked
//!    against the slugs seen so far too, so a generated `foo-1` never
//!    equals a literal heading `foo-1`, whichever comes first.
//!
//! Known limit: std has no Unicode general category, so "mark" is
//! approximated by the alphabetic property (which already covers most
//! vowel signs) plus the common combining blocks.
//!
//! # Text
//!
//! A heading's `text` is the plain text of its spans in order (code
//! spans by their content, emphasis and the like by their children); a
//! line break inside a setext heading becomes a space.

use std::collections::HashMap;

use pathlamp_model::{Block, BlockKind, Document, Span, SpanKind};
use pathlamp_text::Pos;

/// A heading of the outline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heading {
    /// 1 to 6.
    pub level: u8,
    /// The heading's unique GitHub-style anchor.
    pub slug: String,
    /// The heading's plain text.
    pub text: String,
    /// Where the heading block starts in the source.
    pub pos: Pos,
}

/// The headings of `doc`, in document order, including those nested in
/// quotes and lists.
pub fn outline(doc: &Document) -> Vec<Heading> {
    let mut slugger = Slugger::default();
    let mut out = Vec::new();
    collect(&doc.blocks, &mut slugger, &mut out);
    out
}

fn collect(blocks: &[Block], slugger: &mut Slugger, out: &mut Vec<Heading>) {
    for block in blocks {
        if let BlockKind::Heading { level } = block.kind {
            let mut text = String::new();
            plain_text(&block.spans, &mut text);
            out.push(Heading {
                level,
                slug: slugger.slug(&text),
                text,
                pos: block.source.start,
            });
        }
        collect(&block.children, slugger, out);
    }
}

fn plain_text(spans: &[Span], out: &mut String) {
    for span in spans {
        match (span.kind, &span.link) {
            (SpanKind::Break, _) => out.push(' '),
            // The whole alt text, its line endings as they are.
            (SpanKind::Image, Some(link)) => out.push_str(link.title.as_deref().unwrap_or("")),
            _ => {
                out.push_str(&span.text);
                plain_text(&span.children, out);
            }
        }
    }
}

/// github-slugger's occurrence table: hands out each slug once, a
/// repeat getting the first free `-1`, `-2`, … suffix.
#[derive(Default)]
pub struct Slugger {
    occurrences: HashMap<String, usize>,
}

impl Slugger {
    /// The unique slug of a heading with this `text`.
    pub fn slug(&mut self, text: &str) -> String {
        let base = slugify(text);
        let mut result = base.clone();
        while self.occurrences.contains_key(&result) {
            let n = self.occurrences.entry(base.clone()).or_insert(0);
            *n += 1;
            result = format!("{base}-{n}");
        }
        self.occurrences.insert(result.clone(), 0);
        result
    }
}

fn slugify(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .filter(|&c| c == ' ' || c == '-' || keeps(c))
        .map(|c| if c == ' ' { '-' } else { c })
        .collect()
}

fn keeps(c: char) -> bool {
    c.is_alphanumeric()
        || matches!(
            c,
            '_' | '\u{203F}' | '\u{2040}' | '\u{2054}' | '\u{FE33}' | '\u{FE34}'
                | '\u{FE4D}'..='\u{FE4F}' | '\u{FF3F}'
                | '\u{0300}'..='\u{036F}' | '\u{0483}'..='\u{0489}'
                | '\u{0591}'..='\u{05BD}' | '\u{064B}'..='\u{065F}'
                | '\u{1AB0}'..='\u{1AFF}' | '\u{1DC0}'..='\u{1DFF}'
                | '\u{20D0}'..='\u{20FF}' | '\u{FE20}'..='\u{FE2F}'
        )
}
