//! A rule in a quote, a list item or a footnote ends with its line when
//! blank lines or other blocks follow, and so do the blocks that end
//! with it.

use pathlamp_markdown::parse;
use pathlamp_model::{Block, BlockKind};
use pathlamp_text::TextStore;

fn name(kind: &BlockKind) -> &'static str {
    match kind {
        BlockKind::List { .. } => "list",
        BlockKind::Item { .. } => "item",
        BlockKind::Quote => "quote",
        BlockKind::Alert { .. } => "alert",
        BlockKind::Rule => "rule",
        BlockKind::Footnote { .. } => "footnote",
        BlockKind::Paragraph => "paragraph",
        BlockKind::Heading { .. } => "heading",
        _ => "other",
    }
}

/// Every block of `md`, depth first: its depth, its kind and its bytes.
fn outline(md: &str) -> Vec<(usize, &'static str, usize, usize)> {
    fn go(bs: &[Block], depth: usize, out: &mut Vec<(usize, &'static str, usize, usize)>) {
        for b in bs {
            let (s, e) = (b.source.start.offset, b.source.end.offset);
            out.push((depth, name(&b.kind), s, e));
            go(&b.children, depth + 1, out);
        }
    }
    let doc = parse("t.md", TextStore::from_bytes(md.as_bytes()));
    let mut out = Vec::new();
    go(&doc.blocks, 0, &mut out);
    out
}

/// With LF and CRLF the blocks of `md` are `expected`: depth, kind and
/// source, written with `\n`.
fn check(md: &str, expected: &[(usize, &str, &str)]) {
    for end in ["\n", "\r\n"] {
        let md = md.replace('\n', end);
        let doc = outline(&md);
        let found: Vec<_> = doc.iter().map(|&(d, k, s, e)| (d, k, &md[s..e])).collect();
        let expected: Vec<_> = expected
            .iter()
            .map(|&(d, k, s)| (d, k, s.replace('\n', end)))
            .collect();
        let expected: Vec<_> = expected.iter().map(|(d, k, s)| (*d, *k, &s[..])).collect();
        assert_eq!(found, expected, "{md:?}");
    }
}

#[test]
fn in_a_quote_the_rule_has_its_three_bytes() {
    assert_eq!(
        outline("> ---\n\nx"),
        [
            (0, "quote", 0, 5),
            (1, "rule", 2, 5),
            (0, "paragraph", 7, 8),
        ]
    );
}

#[test]
fn in_an_item_the_rule_item_and_list_reach_the_end_of_the_line() {
    assert_eq!(
        outline("- a\n\n  ---\n\nx"),
        [
            (0, "list", 0, 10),
            (1, "item", 0, 10),
            (2, "paragraph", 2, 3),
            (2, "rule", 7, 10),
            (0, "paragraph", 12, 13),
        ]
    );
}

#[test]
fn in_a_footnote_the_rule_and_footnote_reach_the_end_of_the_line() {
    assert_eq!(
        outline("a[^n]\n\n[^n]: ***\n\nx"),
        [
            (0, "paragraph", 0, 5),
            (0, "footnote", 7, 16),
            (1, "rule", 13, 16),
            (0, "paragraph", 18, 19),
        ]
    );
}

#[test]
fn at_the_end_of_the_file_after_blank_lines() {
    check("> ---\n\n", &[(0, "quote", "> ---"), (1, "rule", "---")]);
    check(
        "> ___\n\n\n\n",
        &[(0, "quote", "> ___"), (1, "rule", "___")],
    );
    check(
        "1. ___\n\n",
        &[
            (0, "list", "1. ___"),
            (1, "item", "1. ___"),
            (2, "rule", "___"),
        ],
    );
}

#[test]
fn of_stars_underscores_and_with_spaces_between() {
    for rule in ["***", "___", "* * *", "- - -", "_  _  _", "----------"] {
        check(
            &format!("> {rule}\n\nx"),
            &[
                (0, "quote", &format!("> {rule}")),
                (1, "rule", rule),
                (0, "paragraph", "x"),
            ],
        );
    }
}

/// The spaces after a rule are of its line, as at the top level.
#[test]
fn with_spaces_and_tabs_after_it() {
    for rule in ["***   ", "* * *  ", "___\t"] {
        check(
            &format!("> {rule}\n\nx"),
            &[
                (0, "quote", &format!("> {rule}")),
                (1, "rule", rule),
                (0, "paragraph", "x"),
            ],
        );
    }
}

#[test]
fn with_spaces_after_it_before_a_paragraph_or_an_item() {
    check(
        "> ***   \n> a\n",
        &[
            (0, "quote", "> ***   \n> a"),
            (1, "rule", "***   "),
            (1, "paragraph", "a"),
        ],
    );
    check(
        "- ***  \n- b\n",
        &[
            (0, "list", "- ***  \n- b"),
            (1, "item", "- ***  "),
            (2, "rule", "***  "),
            (1, "item", "- b"),
            (2, "paragraph", "b"),
        ],
    );
}

#[test]
fn indented_in_a_quote() {
    check(
        ">    ---\n\nx",
        &[
            (0, "quote", ">    ---"),
            (1, "rule", "---"),
            (0, "paragraph", "x"),
        ],
    );
}

#[test]
fn before_a_heading_in_its_quote() {
    check(
        "> ---\n> # h\n\n",
        &[
            (0, "quote", "> ---\n> # h"),
            (1, "rule", "---"),
            (1, "heading", "# h"),
        ],
    );
}

#[test]
fn after_a_paragraph_of_its_quote() {
    check(
        "> a\n>\n> ---\n\n",
        &[
            (0, "quote", "> a\n>\n> ---"),
            (1, "paragraph", "a"),
            (1, "rule", "---"),
        ],
    );
}

#[test]
fn before_an_empty_line_of_its_quote_and_a_blank_line() {
    check(
        "> ---\n>\n\nx",
        &[
            (0, "quote", "> ---\n>"),
            (1, "rule", "---"),
            (0, "paragraph", "x"),
        ],
    );
}

#[test]
fn in_nested_quotes() {
    check(
        "> > ---\n\nx",
        &[
            (0, "quote", "> > ---"),
            (1, "quote", "> ---"),
            (2, "rule", "---"),
            (0, "paragraph", "x"),
        ],
    );
}

#[test]
fn in_a_quote_in_an_item_and_an_item_in_a_quote() {
    check(
        "- > ---\n\nx",
        &[
            (0, "list", "- > ---"),
            (1, "item", "- > ---"),
            (2, "quote", "> ---"),
            (3, "rule", "---"),
            (0, "paragraph", "x"),
        ],
    );
    check(
        "> - a\n>\n>   ---\n\nx",
        &[
            (0, "quote", "> - a\n>\n>   ---"),
            (1, "list", "- a\n>\n>   ---"),
            (2, "item", "- a\n>\n>   ---"),
            (3, "paragraph", "a"),
            (3, "rule", "---"),
            (0, "paragraph", "x"),
        ],
    );
}

#[test]
fn in_nested_items() {
    check(
        "- - a\n\n    ---\n\nx",
        &[
            (0, "list", "- - a\n\n    ---"),
            (1, "item", "- - a\n\n    ---"),
            (2, "list", "- a\n\n    ---"),
            (3, "item", "- a\n\n    ---"),
            (4, "paragraph", "a"),
            (4, "rule", "---"),
            (0, "paragraph", "x"),
        ],
    );
}

#[test]
fn in_a_task_item() {
    check(
        "- [ ] a\n\n  ---\n\nx",
        &[
            (0, "list", "- [ ] a\n\n  ---"),
            (1, "item", "- [ ] a\n\n  ---"),
            (2, "paragraph", "a"),
            (2, "rule", "---"),
            (0, "paragraph", "x"),
        ],
    );
}

#[test]
fn in_an_alert() {
    check(
        "> [!NOTE]\n> ---\n\nx",
        &[
            (0, "alert", "> [!NOTE]\n> ---"),
            (1, "rule", "---"),
            (0, "paragraph", "x"),
        ],
    );
}

#[test]
fn after_a_paragraph_of_its_footnote() {
    check(
        "a[^n]\n\n[^n]: a\n\n    ---\n\nx",
        &[
            (0, "paragraph", "a[^n]"),
            (0, "footnote", "[^n]: a\n\n    ---"),
            (1, "paragraph", "a"),
            (1, "rule", "---"),
            (0, "paragraph", "x"),
        ],
    );
}
