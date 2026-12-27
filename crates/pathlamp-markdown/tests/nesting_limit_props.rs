//! No text is lost and every place is right, however many container marks a
//! line has: the rule is in `nesting_limit.rs`.

mod common;

use common::verify_ranges;
use pathlamp_markdown::parse;
use pathlamp_model::{Block, BlockKind, Document, Span, SpanKind};
use pathlamp_text::TextStore;
use proptest::prelude::*;

/// The marks of a line that open or go on with a block.
const LIMIT: usize = 16;

/// The start of a line: marks that count one each.
#[derive(Debug, Clone)]
struct Marks(Vec<&'static str>);

impl Marks {
    /// The marks past the limit, which are text.
    fn rest(&self) -> String {
        self.0.iter().skip(LIMIT).copied().collect()
    }
}

/// Up to 120 marks, mostly of a few kinds. No footnotes: a second one of a
/// label that is text would be a reference to the first.
fn marks() -> impl Strategy<Value = Marks> {
    let mark = prop::sample::select(vec![">", "> ", "- ", "+ ", "* ", "1. ", "2) ", "-   "]);
    (
        prop::collection::vec(mark, 1..4),
        prop_oneof![0usize..20, 10usize..120],
    )
        .prop_map(|(unit, marks)| Marks(unit.into_iter().cycle().take(marks).collect()))
}

/// Lines after a first one: the same start again, no marks (a line that goes
/// on with the paragraph), an indent as deep as the start is long, or the
/// marks of another start.
#[derive(Debug, Clone)]
enum Next {
    Same,
    Lazy,
    Indent(usize),
    Other(Marks),
}

fn next() -> impl Strategy<Value = Next> {
    prop_oneof![
        Just(Next::Same),
        Just(Next::Lazy),
        (0usize..60).prop_map(Next::Indent),
        marks().prop_map(Next::Other),
    ]
}

#[derive(Debug, Clone)]
struct Part {
    first: Marks,
    next: Vec<Next>,
    blank: bool,
}

fn parts() -> impl Strategy<Value = Vec<Part>> {
    let part = (marks(), prop::collection::vec(next(), 0..4), any::<bool>());
    let part = part.prop_map(|(first, next, blank)| Part { first, next, blank });
    prop::collection::vec(part, 1..5)
}

/// The document, and the text each of its lines has to show: its word, after
/// the marks that are past the limit.
fn document(parts: &[Part], end: &str) -> (String, Vec<String>) {
    let mut lines: Vec<(String, String)> = Vec::new();
    let mut md = String::new();
    for part in parts {
        let same = (part.first.0.concat(), part.first.rest());
        lines.push(same.clone());
        lines.extend(part.next.iter().map(|next| match next {
            Next::Same => same.clone(),
            Next::Lazy => Default::default(),
            Next::Indent(columns) => (" ".repeat(*columns), String::new()),
            Next::Other(marks) => (marks.0.concat(), marks.rest()),
        }));
        let from = lines.len() - 1 - part.next.len();
        for (i, (start, _)) in lines.iter().enumerate().skip(from) {
            md += &format!("{start}{}{end}", word(i));
        }
        if part.blank {
            md += end;
        }
    }
    let shown = lines.iter().enumerate();
    let shown = shown.map(|(i, (_, rest))| format!("{rest}{}", word(i)));
    (md, shown.collect())
}

/// The word of line `i`.
fn word(i: usize) -> String {
    format!("wé{i}.")
}

fn each<'b>(blocks: &'b [Block], depth: usize, found: &mut Vec<(usize, &'b Block)>) {
    for block in blocks {
        found.push((depth, block));
        each(&block.children, depth + 1, found);
    }
}

fn text(spans: &[Span]) -> String {
    spans
        .iter()
        .map(|span| match span.kind {
            SpanKind::Break => "\n".to_string(),
            _ => format!("{}{}", span.text, text(&span.children)),
        })
        .collect()
}

/// Every line of `shown` is, once and in order, a line of the text of the
/// document or the end of one, and every place is right.
fn check(doc: &Document, shown: &[String]) -> Result<(), TestCaseError> {
    let mut blocks = Vec::new();
    each(&doc.blocks, 0, &mut blocks);
    let source = doc.text.text();
    let mut lines = Vec::new();
    for (depth, block) in blocks {
        prop_assert!(depth <= 2 * LIMIT, "a block {depth} levels deep");
        let range = (block.source.start.offset, block.source.end.offset);
        for child in &block.children {
            let within = (child.source.start.offset, child.source.end.offset);
            prop_assert!(range.0 <= within.0 && within.1 <= range.1);
        }
        match block.kind {
            BlockKind::Paragraph => {
                verify_ranges(doc, &block.spans, range).map_err(TestCaseError::fail)?;
                lines.extend(text(&block.spans).split('\n').map(str::to_string));
            }
            // An indent of four columns or more after a blank line.
            BlockKind::Code { .. } => {
                let code = &source[range.0..range.1];
                let code = code.lines().map(str::trim_start);
                lines.extend(code.filter(|line| !line.is_empty()).map(str::to_string));
            }
            _ => {}
        }
    }
    prop_assert_eq!(lines.len(), shown.len(), "{:?}", lines);
    for (line, shown) in lines.iter().zip(shown) {
        prop_assert!(line.ends_with(shown.as_str()), "{line:?} for {shown:?}");
    }
    Ok(())
}

proptest! {
    #[test]
    fn every_line_is_shown_with_the_marks_past_the_limit(
        parts in parts(),
        crlf in any::<bool>(),
    ) {
        let (md, shown) = document(&parts, if crlf { "\r\n" } else { "\n" });
        check(&parse("t.md", TextStore::from_bytes(md.as_bytes())), &shown)?;
    }
}
