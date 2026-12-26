//! Text that comrak reads in another way past one of its limits, or that we
//! have to look for ourselves, is still there to be shown.

use pathlamp_markdown::parse;
use pathlamp_model::{Block, BlockKind, Span};
use pathlamp_text::TextStore;

fn blocks(md: &str) -> Vec<Block> {
    parse("t.md", TextStore::from_bytes(md.as_bytes())).blocks
}

/// The text of every leaf span in `blocks`, one after the other.
fn text(blocks: &[Block]) -> String {
    fn of_spans(spans: &[Span], out: &mut String) {
        for span in spans {
            out.push_str(&span.text);
            of_spans(&span.children, out);
        }
    }
    let mut out = String::new();
    for block in blocks {
        of_spans(&block.spans, &mut out);
        for cell in block.rows.iter().flatten() {
            of_spans(cell, &mut out);
        }
        out.push_str(&text(&block.children));
    }
    out
}

#[test]
fn text_in_lists_nested_deeper_than_the_limit() {
    for marker in ["- ", "1. ", "> - "] {
        let md = format!("{}word\n", marker.repeat(300));
        assert!(text(&blocks(&md)).ends_with("word"), "{marker:?}");
    }
    let lines: String = (0..150)
        .map(|i| format!("{}- word{i}.\n", "  ".repeat(i)))
        .collect();
    let shown = text(&blocks(&lines));
    for i in 0..150 {
        assert!(shown.contains(&format!("word{i}.")), "line {i}");
    }
}

/// comrak fills half a million missing cells in, and no more.
#[test]
fn rows_after_the_limit_on_missing_cells() {
    let (columns, rows) = (5000, 110);
    let mut md = format!("|{}\n|{}\n", " h |".repeat(columns), " - |".repeat(columns));
    for i in 0..rows {
        md.push_str(&format!("| row{i}. |\n"));
    }
    let blocks = blocks(&md);
    let [table, rest] = blocks.as_slice() else {
        panic!("{} blocks", blocks.len());
    };
    assert!(matches!(table.kind, BlockKind::Table { .. }));
    assert!(matches!(rest.kind, BlockKind::Paragraph));
    let shown = text(&blocks);
    for i in 0..rows {
        assert!(shown.contains(&format!("row{i}.")), "row {i}");
    }
}

/// Only the first definition of a label is used, and one that nothing refers
/// to is not: both are in the document.
#[test]
fn footnotes_that_are_not_used() {
    let md = "x[^a]\n\n[^a]: one\n\n[^A]: two\n\n[^b]: three[^c]\n\n[^c]: four\n";
    assert_eq!(text(&blocks(md)), "x[^a]onetwothree[^c]four");
}

/// The marker of a task after a definition is one where it is one in any
/// other item.
#[test]
fn what_is_a_task_marker_after_a_definition() {
    let task = |rest: &str| {
        let blocks = blocks(&format!("- [z]: /z\n  {rest}\n"));
        let item = &blocks[0].children[0];
        let BlockKind::Item { task } = item.kind else {
            panic!("no item: {item:?}");
        };
        (task, text(&item.children))
    };
    let shown = |task, text: &str| (task, text.to_string());
    assert_eq!(task("[ ] a"), shown(Some(false), "a"));
    assert_eq!(task("[X]\ta"), shown(Some(true), "a"));
    assert_eq!(task("[x]\n  a"), shown(Some(true), "\na"));
    assert_eq!(task("[x]"), shown(Some(true), ""));
    assert_eq!(task("[x]a"), shown(None, "[x]a"));
    assert_eq!(task("[x]*a*"), shown(None, "[x]a"));
    assert_eq!(task(r"\[x] a"), shown(None, "[x] a"));
    assert_eq!(task("&#91;x] a"), shown(None, "[x] a"));
    assert_eq!(task("a [x] b"), shown(None, "a [x] b"));
}

/// The last `>` line of a quote is a line of the code also at the end of a
/// file without a line ending.
#[test]
fn an_unclosed_fence_in_a_quote_at_the_end_of_the_file() {
    for md in ["> ```\n> a\n>", "> ```\n> a\n> \n>\n", "> ```\n>"] {
        let code = &blocks(md)[0].children[0];
        let end = md.trim_end().len();
        assert_eq!((code.source.start.offset, code.source.end.offset), (2, end));
    }
}
