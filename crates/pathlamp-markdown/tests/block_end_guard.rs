//! Where blocks end that are next to those whose end comrak 0.55 got wrong,
//! and an unclosed fence in a quote, which we end ourselves.

use pathlamp_markdown::parse;
use pathlamp_model::{Block, BlockKind};
use pathlamp_text::TextStore;

/// The sources of the blocks of `md` that are of the kind `wanted`.
fn sources(md: &str, wanted: fn(&BlockKind) -> bool) -> Vec<String> {
    fn go(md: &str, bs: &[Block], wanted: fn(&BlockKind) -> bool, out: &mut Vec<String>) {
        for b in bs {
            if wanted(&b.kind) {
                out.push(md[b.source.start.offset..b.source.end.offset].to_string());
            }
            go(md, &b.children, wanted, out);
        }
    }
    let doc = parse("t.md", TextStore::from_bytes(md.as_bytes()));
    let mut out = Vec::new();
    go(md, &doc.blocks, wanted, &mut out);
    out
}

/// With LF and CRLF, the blocks of `md` of the kind `wanted` have the
/// sources `expected`, all written with `\n`.
fn check(md: &str, wanted: fn(&BlockKind) -> bool, expected: &[&str]) {
    for end in ["\n", "\r\n"] {
        let md = md.replace('\n', end);
        let expected: Vec<String> = expected.iter().map(|s| s.replace('\n', end)).collect();
        assert_eq!(sources(&md, wanted), expected, "{md:?}");
    }
}

fn code(kind: &BlockKind) -> bool {
    matches!(kind, BlockKind::Code { .. })
}

#[test]
fn closed_fences() {
    check("- ```\n  a\n  ```\n\nx", code, &["```\n  a\n  ```"]);
    check("- ```\n  ```\n\n", code, &["```\n  ```"]);
    check("> ~~~\n> a\n> ~~~\n\n", code, &["~~~\n> a\n> ~~~"]);
    check(
        "r[^n]\n\n[^n]: ```\n    a\n    ```\n\nx",
        code,
        &["```\n    a\n    ```"],
    );
}

#[test]
fn an_unclosed_fence_at_the_top_level_leaves_blank_lines_out() {
    check("```\n  a\n\n\n", code, &["```\n  a"]);
    check("```\n\n\n", code, &["```"]);
    check("```\na\n\nx\n", code, &["```\na\n\nx"]);
}

/// The empty `>` lines of a quote are lines of the code.
#[test]
fn an_unclosed_fence_directly_in_a_quote() {
    check("> ```\n> a\n\n", code, &["```\n> a"]);
    check("> ```\n> a\n\n\nx", code, &["```\n> a"]);
    check("> ```\n> a\n>\n", code, &["```\n> a\n>"]);
    check("> ```\n> a\n>\n>\n\nx", code, &["```\n> a\n>\n>"]);
    check("- > ```\n  > a\n\nx", code, &["```\n  > a"]);
    check("r[^n]\n\n[^n]: > ```\n    > a\n\n", code, &["```\n    > a"]);
}

#[test]
fn an_unclosed_fence_followed_at_once_by_the_next_item() {
    check("- ```\n  a\n- b\n", code, &["```\n  a"]);
    check("1. ```\n   a\n2. b\n", code, &["```\n   a"]);
    check("- ```\n  a\nx\n", code, &["```\n  a"]);
}

#[test]
fn indented_code() {
    check("- a\n\n      c\n\n\nx", code, &["c"]);
    check("> a\n>\n>     c\n\nx", code, &["c"]);
    check("r[^n]\n\n[^n]: a\n\n        c\n\nx", code, &["c"]);
}

#[test]
fn html_blocks_in_items() {
    let html = |k: &BlockKind| matches!(k, BlockKind::Html);
    check(
        "- <!--\n  a\n\n  b\n  -->\n\nx",
        html,
        &["<!--\n  a\n\n  b\n  -->"],
    );
    check("- <!--\n  a\n\n\n", html, &["<!--\n  a"]);
    check("- <pre>\n  a\n\n\nx", html, &["<pre>\n  a"]);
    check("> <div>\n\nx", html, &["<div>"]);
}

#[test]
fn tables_in_containers() {
    let table = |k: &BlockKind| matches!(k, BlockKind::Table { .. });
    check("- | a |\n  |---|\n\nx", table, &["| a |\n  |---|"]);
    check(
        "> | a |\n> |---|\n> | b |\n\nx",
        table,
        &["| a |\n> |---|\n> | b |"],
    );
    check(
        "r[^n]\n\n[^n]: | a |\n    |---|\n\nx",
        table,
        &["| a |\n    |---|"],
    );
}
