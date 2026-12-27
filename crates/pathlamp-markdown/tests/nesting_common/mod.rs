//! Shared by the tests of the limits on the nesting of a line: the two limits,
//! and where in a document a piece of its text is. The rule is in
//! `nesting_limit.rs`.

#![allow(dead_code)]

use pathlamp_markdown::parse;
use pathlamp_model::{Block, BlockKind, Document, Span, SpanKind};
use pathlamp_text::TextStore;

/// The most marks of a line that open or go on with a block.
pub const MARKS: usize = 16;

/// The most levels of a line: its marks, and one for each two columns of
/// indent before them.
pub const LEVELS: usize = 48;

/// The blocks a line of [`LEVELS`] can be in, a list and its item being two: below
/// `MAX_DEPTH`, and below the 100 past which comrak takes no mark of a list.
pub const MOST_BLOCKS: usize = 2 * LEVELS;

pub fn doc(md: &str) -> Document {
    let doc = parse("t.md", TextStore::from_bytes(md.as_bytes()));
    assert!(!doc.parse_failed, "{:?}", start_of(md));
    doc
}

/// Enough of `md` to know it by.
pub fn start_of(md: &str) -> String {
    md.chars().take(60).collect()
}

/// The text of `spans`, a line ending as `\n`.
pub fn text(spans: &[Span]) -> String {
    spans
        .iter()
        .map(|span| match span.kind {
            SpanKind::Break => "\n".to_string(),
            _ => format!("{}{}", span.text, text(&span.children)),
        })
        .collect()
}

pub fn source<'d>(doc: &'d Document, block: &Block) -> &'d str {
    &doc.text.text()[block.source.start.offset..block.source.end.offset]
}

/// The names of the blocks around the byte `at` of `doc` from the outermost
/// in, a letter each (a list is left out, its items are not), and the
/// innermost block there.
#[track_caller]
pub fn around(doc: &Document, at: usize) -> (String, &Block) {
    let mut names = String::new();
    let mut blocks = &doc.blocks;
    loop {
        let has = |b: &&Block| (b.source.start.offset..b.source.end.offset).contains(&at);
        let block = blocks
            .iter()
            .find(has)
            .unwrap_or_else(|| panic!("byte {at} is in no block within {names:?}"));
        match block.kind {
            BlockKind::Quote => names.push('q'),
            BlockKind::Alert { .. } => names.push('a'),
            BlockKind::Item { .. } => names.push('i'),
            BlockKind::Footnote { .. } => names.push('f'),
            BlockKind::List { .. } => {}
            _ => return (names, block),
        }
        blocks = &block.children;
    }
}

/// [`around`] the only `word` of the text of `doc`.
#[track_caller]
pub fn around_word<'d>(doc: &'d Document, word: &str) -> (String, &'d Block) {
    let text = doc.text.text();
    assert_eq!(text.matches(word).count(), 1, "{word:?} in the text");
    around(doc, text.find(word).unwrap())
}

/// Every block below `blocks`, in document order, with how many are around it.
pub fn each<'b>(blocks: &'b [Block], depth: usize, found: &mut Vec<(usize, &'b Block)>) {
    for block in blocks {
        found.push((depth, block));
        each(&block.children, depth + 1, found);
    }
}

/// The byte of `line` at which the text starts that is past a limit, or `None`
/// if the line has no mark past one: the steps of the rule, one by one. `line`
/// has neither a byte order mark nor a line ending.
pub fn past(line: &str) -> Option<usize> {
    let line: Vec<char> = line.chars().collect();
    // The character read next, the column it is at, and the columns that are
    // left of the tab before it.
    let (mut at, mut column) = (0, 0);
    let (mut marks, mut levels) = (0, 0);
    // The end of the blanks at a place, and its column.
    let blanks = |mut at: usize, mut column: usize| {
        while let Some(c @ (' ' | '\t')) = line.get(at) {
            column = if *c == '\t' {
                (column / 4 + 1) * 4
            } else {
                column + 1
            };
            at += 1;
        }
        (at, column)
    };
    loop {
        // 1. The indent.
        let (next, next_column) = blanks(at, column);
        let indent = next_column - column;
        (at, column) = (next, next_column);
        let rest: String = line[at..].iter().collect();
        // 2. A thematic break.
        let solid: String = rest.split([' ', '\t']).collect();
        let is_break = |of: char| solid.len() >= 3 && solid.chars().all(|c| c == of);
        if ['-', '*', '_'].into_iter().any(is_break) {
            return None;
        }
        // 3. A mark.
        let len = mark(&rest)?;
        // 4. What it counts.
        marks += 1;
        levels += 1 + indent / 2;
        if marks > MARKS || levels > LEVELS {
            return Some(line[..at].iter().map(|c| c.len_utf8()).sum());
        }
        // 5. The blanks that are its own.
        at += len;
        column += len;
        let (next, next_column) = blanks(at, column);
        let space = next_column - column;
        let own = match rest.chars().next() {
            Some('>') => space.min(1),
            Some('[') => space,
            _ if next == line.len() || space > 4 => space.min(1),
            _ => space,
        };
        // A tab of which a part is its own: the rest of it is indent, which
        // starts in the column after.
        let to = column + own;
        while at < next && blanks_to(&line[at], column) <= to {
            column = blanks_to(&line[at], column);
            at += 1;
        }
        if column < to {
            // Within a tab: what is left of it is counted from here.
            column = to;
        }
    }
}

/// The column after the blank `c` at `column`.
fn blanks_to(c: &char, column: usize) -> usize {
    match c {
        '\t' => (column / 4 + 1) * 4,
        _ => column + 1,
    }
}

/// How many characters the mark has that `rest` starts with.
fn mark(rest: &str) -> Option<usize> {
    let ends = |after: &str| after.is_empty() || after.starts_with([' ', '\t']);
    if rest.starts_with('>') {
        return Some(1);
    }
    if let Some(after) = rest.strip_prefix(['-', '+', '*']) {
        return ends(after).then_some(1);
    }
    if let Some(label) = rest.strip_prefix("[^") {
        let (label, _) = label.split_once("]:")?;
        let is_label = !label.is_empty() && !label.contains([']', ' ', '\t', '\0']);
        return is_label.then_some(label.chars().count() + 4);
    }
    let after = rest.trim_start_matches(|c: char| c.is_ascii_digit());
    let digits = rest.len() - after.len();
    let after = after.strip_prefix(['.', ')'])?;
    ((1..=9).contains(&digits) && ends(after)).then_some(digits + 1)
}
