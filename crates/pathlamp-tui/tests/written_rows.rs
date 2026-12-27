//! Markdown shown as it is written has the rows of the same text opened
//! as a text file (markdown 6, markdown-as-written): whatever the text,
//! the width, `view.wrap` and `view.line_numbers`.
//!
//! The one text this is not said of has colour sequences (`ESC [ 31 m`):
//! a text file shows their colours, and what a markdown file does is
//! pinned only so far that no escape byte is drawn.

mod written_common;

use pathlamp_tui::Size;
use proptest::prelude::*;
use serde_json::{Value, json};
use written_common::*;

fn options(wrap: bool, numbers: bool) -> [(&'static str, Value); 2] {
    [
        ("view.wrap", json!(wrap)),
        ("view.line_numbers", json!(numbers)),
    ]
}

/// The screens of the document from its first to its last, each with the
/// source line the cursor is on. `None` for a text with no line.
fn screens(v: &mut Viewer) -> Vec<(Value, Vec<String>)> {
    let mut out = Vec::new();
    v.ok("view.goto", json!({"target": "top"}));
    for _ in 0..200 {
        let cursor = v.ok("view.cursor", json!({}));
        let shown = (cursor, v.body());
        if out.last() == Some(&shown) {
            return out;
        }
        out.push(shown);
        v.ok("view.scroll", json!({"unit": "page"}));
    }
    panic!("the end of the document was never reached");
}

/// `text` as `doc.md`, switched, has the screens of `text` as `doc.txt`;
/// with the options set before it is opened, and after the switch.
fn same_rows(text: &str, size: Size, wrap: bool, numbers: bool) -> Result<(), TestCaseError> {
    let options = options(wrap, numbers);
    let expected = screens(&mut text_viewer(text, size, &options));

    let mut v = viewer_with(&[("doc.md", text)], size, &options);
    v.write_out();
    prop_assert_eq!(screens(&mut v), expected.clone(), "options first");

    let mut v = viewer_with(&[("doc.md", text)], size, &[]);
    v.write_out();
    for (name, value) in options {
        v.set(name, value);
    }
    prop_assert_eq!(screens(&mut v), expected, "options after");
    prop_assert_eq!(v.format(), as_written());
    Ok(())
}

#[track_caller]
fn assert_same(text: &str, width: u16) {
    for (wrap, numbers) in [(true, false), (true, true), (false, false), (false, true)] {
        let size = Size { width, height: 14 };
        if let Err(error) = same_rows(text, size, wrap, numbers) {
            panic!("width {width}, wrap {wrap}, numbers {numbers}: {error}\n{text:?}");
        }
    }
}

const EVERYTHING: &str = "\
---
title: Front matter
tags: [a, b]
---

Setext heading
==============

A paragraph of several
lines with a [link](other.md \"title\"), an ![image](img.png)
and a hard break\\
after it, `code`, **strong** &amp; an entity.

[ref]: https://example.org/a/long/path/to/something 'title'
[^note]: A footnote,
    continued.

<!-- a comment
of two lines -->

| left | right |
|:-----|------:|
| a \\| b | `c` |
| only |

> - quoted
>   lazy
continued
>   1. deeper
>
> > [!NOTE]
> > alert

- [ ] task
- [x] done

***

    indented code

~~~text
a fence
~~~

```mermaid
flowchart TD
    a[Alpha] --> b[Beta]
```

# Closed heading #

```rust
fn left_open() {
";

#[test]
fn every_kind_of_block_is_shown_as_it_is_written() {
    for width in [24, 60, 100] {
        assert_same(EVERYTHING, width);
    }
}

#[test]
fn a_file_with_nothing_or_next_to_nothing_in_it() {
    for text in [
        "", "\n", "\n\n\n", " ", "\t", "x", "\r\n", "\u{feff}", "---",
    ] {
        assert_same(text, 40);
    }
}

/// These start as JSON and XML do; a text file is formatted for that
/// only when it is asked for.
#[test]
fn a_file_that_starts_as_data_does() {
    for text in [
        "{\"a\":1}\n",
        "[{\"a\":[1,2]},\n{\"b\":2}]\n",
        "{\"a\":1}\n{\"b\":2}\n",
        "<a><b>c</b></a>\n",
        "<?xml version=\"1.0\"?>\n<a/>\n",
        "<div align=\"center\">\n\n# Title\n\n</div>\n",
        "[ref]: a.md\n",
    ] {
        assert_same(text, 30);
    }
}

#[test]
fn control_wide_and_combining_characters_tabs_and_line_endings() {
    for text in [
        "a\u{7}b\u{1b}c\u{0}d\u{7f}e\u{85}f\n",
        "\ta\tb\n\t\tc\n- \tx\n",
        "\u{6f22}\u{5b57}\u{6f22}\u{5b57}\u{6f22}\u{5b57}\u{6f22}\u{5b57} **\u{6f22}**\n",
        "e\u{301}e\u{301} *\u{301}* \u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\n",
        "\u{202e}right to left\u{202c} \u{200b}zero\u{feff}width\n",
        "# a\r\n\r\nb\r\nc\r\n",
        "a\rb\n\rc\r",
        "a  \nb\\\nc   ",
        "a\u{b}b\u{c}c\u{2028}d\u{2029}e\n",
    ] {
        assert_same(text, 20);
    }
}

/// Longer than a line is laid out in one piece, and than the option
/// `source.long_line_threshold`.
#[test]
fn a_very_long_line() {
    let line = format!("[a](b.md) {}\u{6f22}\u{301} end", "word \t".repeat(4_000));
    let size = Size {
        width: 100,
        height: 30,
    };
    for wrap in [true, false] {
        let text = format!("# T\n\n{line}\n\nafter\n");
        let mut expected = text_viewer(&text, size, &options(wrap, true));
        let mut v = viewer_with(&[("doc.md", &text)], size, &options(wrap, true));
        v.write_out();
        for target in ["top", "bottom"] {
            v.ok("view.goto", json!({"target": target}));
            expected.ok("view.goto", json!({"target": target}));
            assert_eq!(v.body(), expected.body(), "wrap {wrap}, {target}");
        }
        for percent in [20, 50, 80] {
            let to = json!({"target": "percent", "value": percent});
            v.ok("view.goto", to.clone());
            expected.ok("view.goto", to);
            assert_eq!(v.body(), expected.body(), "wrap {wrap}, {percent} %");
        }
    }
}

#[test]
fn no_escape_byte_of_the_file_is_drawn() {
    let text = "a \u{1b}[31mred\u{1b}[0m \u{1b}]0;title\u{7} \u{9b}2J\n";
    let mut v = written(text);
    v.assert_written("red");
    for row in v.screen() {
        let raw = |c: char| c.is_control();
        assert!(!row.contains(raw), "a control character in {row:?}");
    }
}

/// Pieces of markdown, and the characters that are hard to lay out.
fn atom() -> impl Strategy<Value = String> {
    let pieces = [
        "word",
        " ",
        "  ",
        "    ",
        "\t",
        "\n",
        "\n",
        "\n\n",
        "\r\n",
        "\r",
        "# ",
        "## ",
        "- ",
        "1. ",
        "> ",
        "> - ",
        "- [ ] ",
        "```",
        "```rust\n",
        "~~~\n",
        "```mermaid\n",
        "`",
        "``",
        "*",
        "**",
        "_",
        "~~",
        "[",
        "](a.md)",
        "![",
        "[x][ref]",
        "\n[ref]: a.md 'T'\n",
        "[^1]",
        "\n[^1]: note\n",
        "<!--",
        "-->",
        "<b>",
        "</b>",
        "<div>\n",
        "<https://a.example/b>",
        "https://a.example/c",
        "\n---\n",
        "---\n",
        "===\n",
        "***\n",
        "|",
        "| a | b |\n",
        "|---|:-:|\n",
        "\\",
        "\\\n",
        "&amp;",
        "{",
        "}",
        "{\"a\":1}",
        "\"",
        "other.md",
        "$x^2$",
        "$$\n",
        "\u{1b}x",
        "\u{7}",
        "\u{0}",
        "\u{7f}",
        "\u{9b}",
        "\u{202e}",
        "\u{6f22}\u{5b57}",
        "\u{1f600}",
        "\u{1f468}\u{200d}\u{1f469}",
        "e\u{301}",
        "\u{301}",
        "\u{200b}",
        "\u{feff}",
        "\u{e9}",
        "\u{b1}",
        "a rather long run of words that wraps at any width there is here",
    ];
    prop_oneof![
        9 => prop::sample::select(pieces.to_vec()).prop_map(str::to_owned),
        1 => any::<char>()
            // A colour sequence needs the escape and its `[`.
            .prop_filter("an escape", |c| *c != '\u{1b}')
            .prop_map(String::from),
    ]
}

/// A text that may begin as a file with front matter, or as data, does.
fn text() -> impl Strategy<Value = String> {
    let start = prop::sample::select(vec![
        "",
        "",
        "",
        "---\ntitle: T\n---\n",
        "---\n",
        "{",
        "<",
        "[",
        "\u{feff}",
        "#!/bin/sh\n",
    ]);
    (start, prop::collection::vec(atom(), 0..60))
        .prop_map(|(start, atoms)| format!("{start}{}", atoms.concat()))
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 64, ..ProptestConfig::default() })]

    #[test]
    fn the_rows_are_those_of_the_same_text_as_a_text_file(
        text in text(),
        width in 8u16..100,
        height in 5u16..24,
        wrap in any::<bool>(),
        numbers in any::<bool>(),
    ) {
        same_rows(&text, Size { width, height }, wrap, numbers)?;
    }
}
