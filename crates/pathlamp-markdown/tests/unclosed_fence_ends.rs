//! An unclosed fence in a list item or a footnote keeps all its code when
//! blank lines follow it: it has the source it has without them, and so
//! have the blocks around it.

use pathlamp_markdown::parse;
use pathlamp_model::{Block, BlockKind};
use pathlamp_text::TextStore;

fn name(kind: &BlockKind) -> &'static str {
    match kind {
        BlockKind::List { .. } => "list",
        BlockKind::Item { .. } => "item",
        BlockKind::Quote => "quote",
        BlockKind::Code { .. } => "code",
        BlockKind::Footnote { .. } => "footnote",
        BlockKind::Paragraph => "paragraph",
        BlockKind::Heading { .. } => "heading",
        _ => "other",
    }
}

/// Every block of `md`, depth first: its depth, its kind and its source.
fn outline(md: &str) -> Vec<(usize, &'static str, String)> {
    fn go(md: &str, bs: &[Block], depth: usize, out: &mut Vec<(usize, &'static str, String)>) {
        for b in bs {
            let source = &md[b.source.start.offset..b.source.end.offset];
            out.push((depth, name(&b.kind), source.to_string()));
            go(md, &b.children, depth + 1, out);
        }
    }
    let doc = parse("t.md", TextStore::from_bytes(md.as_bytes()));
    let mut out = Vec::new();
    go(md, &doc.blocks, 0, &mut out);
    out
}

/// What follows the last line of code: nothing, blank lines, and blocks
/// that end what holds the fence.
const TAILS: [&str; 9] = [
    "",
    "\n",
    "\n\n",
    "\n\n\n\n",
    "\nx\n",
    "\n\n\nx\n",
    "\n# h\n",
    "\n\n# h\n",
    "# h\n",
];

/// `md` with every tail, with LF and CRLF, begins with the blocks
/// `expected`: depth, kind and source, written with `\n`.
fn keeps(md: &str, expected: &[(usize, &'static str, &str)]) {
    let mut wrong = Vec::new();
    for end in ["\n", "\r\n"] {
        let expected: Vec<_> = expected
            .iter()
            .map(|&(d, k, s)| (d, k, s.replace('\n', end)))
            .collect();
        for tail in TAILS {
            let md = format!("{md}{tail}").replace('\n', end);
            let mut found = outline(&md);
            found.truncate(expected.len());
            if found != expected {
                wrong.push(format!("{md:?}\n  {found:?}"));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} of {} wrong, expected {expected:?}, the first:\n{}",
        wrong.len(),
        2 * TAILS.len(),
        wrong[..wrong.len().min(3)].join("\n")
    );
}

/// A list of one item that holds one code block.
fn keeps_in_an_item(md: &str, item: &str, code: &str) {
    keeps(
        md,
        &[(0, "list", item), (1, "item", item), (2, "code", code)],
    );
}

#[test]
fn in_a_bullet_item() {
    keeps_in_an_item("- ```\n  a\n  b\n", "- ```\n  a\n  b", "```\n  a\n  b");
}

#[test]
fn in_a_bullet_item_with_tildes_and_an_info_string() {
    keeps_in_an_item(
        "* ~~~ rs x\n  é日\n",
        "* ~~~ rs x\n  é日",
        "~~~ rs x\n  é日",
    );
}

#[test]
fn in_a_numbered_item() {
    keeps_in_an_item(
        "1. ```\n   a\n   b\n",
        "1. ```\n   a\n   b",
        "```\n   a\n   b",
    );
    keeps_in_an_item(
        "10) ````md\n    ```\n",
        "10) ````md\n    ```",
        "````md\n    ```",
    );
}

#[test]
fn in_a_task_item() {
    let item = "- [ ] t\n\n  ```sh\n  a";
    keeps(
        "- [ ] t\n\n  ```sh\n  a\n",
        &[
            (0, "list", item),
            (1, "item", item),
            (2, "paragraph", "t"),
            (2, "code", "```sh\n  a"),
        ],
    );
}

#[test]
fn after_a_paragraph_of_its_item() {
    let item = "- p\n  ```\n  a";
    keeps(
        "- p\n  ```\n  a\n",
        &[
            (0, "list", item),
            (1, "item", item),
            (2, "paragraph", "p"),
            (2, "code", "```\n  a"),
        ],
    );
}

#[test]
fn with_blank_lines_inside_the_code() {
    keeps_in_an_item(
        "- ```\n\n  a\n\n\n  b\n",
        "- ```\n\n  a\n\n\n  b",
        "```\n\n  a\n\n\n  b",
    );
}

#[test]
fn with_spaces_at_the_end_of_the_last_line() {
    keeps_in_an_item("- ```\n  a  \n", "- ```\n  a  ", "```\n  a  ");
}

#[test]
fn a_fence_without_any_code() {
    keeps_in_an_item("- ```\n", "- ```", "```");
    keeps_in_an_item("- ~~~py\n", "- ~~~py", "~~~py");
}

#[test]
fn in_nested_items() {
    keeps(
        "- - ```\n    a\n",
        &[
            (0, "list", "- - ```\n    a"),
            (1, "item", "- - ```\n    a"),
            (2, "list", "- ```\n    a"),
            (3, "item", "- ```\n    a"),
            (4, "code", "```\n    a"),
        ],
    );
    keeps(
        "1. o\n   - ```\n     a\n",
        &[
            (0, "list", "1. o\n   - ```\n     a"),
            (1, "item", "1. o\n   - ```\n     a"),
            (2, "paragraph", "o"),
            (2, "list", "- ```\n     a"),
            (3, "item", "- ```\n     a"),
            (4, "code", "```\n     a"),
        ],
    );
}

#[test]
fn in_an_item_in_a_quote() {
    keeps(
        "> - ```\n>   a\n",
        &[
            (0, "quote", "> - ```\n>   a"),
            (1, "list", "- ```\n>   a"),
            (2, "item", "- ```\n>   a"),
            (3, "code", "```\n>   a"),
        ],
    );
}

#[test]
fn in_an_item_in_a_quote_in_an_item() {
    keeps(
        "- > - ```\n  >   a\n",
        &[
            (0, "list", "- > - ```\n  >   a"),
            (1, "item", "- > - ```\n  >   a"),
            (2, "quote", "> - ```\n  >   a"),
            (3, "list", "- ```\n  >   a"),
            (4, "item", "- ```\n  >   a"),
            (5, "code", "```\n  >   a"),
        ],
    );
}

#[test]
fn in_a_footnote() {
    keeps(
        "r[^n]\n\n[^n]: ```\n    b\n",
        &[
            (0, "paragraph", "r[^n]"),
            (0, "footnote", "[^n]: ```\n    b"),
            (1, "code", "```\n    b"),
        ],
    );
    keeps(
        "r[^n]\n\n[^n]: p\n\n    ~~~\n    b\n",
        &[
            (0, "paragraph", "r[^n]"),
            (0, "footnote", "[^n]: p\n\n    ~~~\n    b"),
            (1, "paragraph", "p"),
            (1, "code", "~~~\n    b"),
        ],
    );
}

#[test]
fn in_an_item_in_a_footnote() {
    keeps(
        "r[^n]\n\n[^n]: - ```\n      b\n",
        &[
            (0, "paragraph", "r[^n]"),
            (0, "footnote", "[^n]: - ```\n      b"),
            (1, "list", "- ```\n      b"),
            (2, "item", "- ```\n      b"),
            (3, "code", "```\n      b"),
        ],
    );
}

#[test]
fn before_the_next_item_after_a_blank_line() {
    for end in ["\n", "\r\n"] {
        let md = "- ```\n  a\n\n- b\n".replace('\n', end);
        let item = "- ```\n  a".replace('\n', end);
        let found = outline(&md);
        let expected = [
            (0, "list", format!("{item}{end}{end}- b")),
            (1, "item", item.clone()),
            (2, "code", "```\n  a".replace('\n', end)),
            (1, "item", "- b".to_string()),
            (2, "paragraph", "b".to_string()),
        ];
        assert_eq!(found, expected, "{md:?}");
    }
}
