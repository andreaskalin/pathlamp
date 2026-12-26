//! `view.format` on a markdown document (markdown 6,
//! markdown-as-written): it goes between the document rendered and the
//! file's text as it is written, says which with the kind `markdown`, and
//! the status line says `source`. It stays the same document.

mod written_common;

use pathlamp_tui::Size;
use serde_json::{Value, json};
use written_common::*;

const TEXT: &str = "\
---
title: Front
---

# Heading

A [link](a.md) and *emphasis*.

- one
- two

| a | b |
|---|---|
| 1 | 2 |

[ref]: other.md

## Second

<!-- a comment -->

last
";

/// Lines of [`TEXT`] that a rendered view does not show.
const HIDDEN: [&str; 5] = [
    "title: Front",
    "A [link](a.md) and *emphasis*.",
    "|---|---|",
    "[ref]: other.md",
    "- one",
];

const TALL: Size = Size {
    width: 60,
    height: 30,
};

fn tall(text: &str) -> Viewer {
    viewer_with(&[("doc.md", text), ("a.md", "# A\n")], TALL, &[])
}

#[test]
fn view_format_goes_between_the_rendered_view_and_the_text_as_written() {
    let mut v = tall(TEXT);
    assert_eq!(v.format(), as_rendered());
    let rendered = v.body();
    for line in HIDDEN {
        assert!(!rendered.iter().any(|row| row == line), "{line:?}");
    }
    assert_eq!(v.ok("view.format", json!({})), as_written());
    assert_eq!(v.format(), as_written());
    // The front matter is above what was at the top.
    v.ok("view.goto", json!({"target": "top"}));
    let source = v.body();
    let lines: Vec<&str> = TEXT.lines().collect();
    assert_eq!(source[..lines.len()], lines, "one source line to a line");
    assert_eq!(v.ok("view.format", json!({})), as_rendered());
    assert_eq!(v.format(), as_rendered());
    assert_eq!(v.body(), rendered);
}

#[test]
fn view_format_sets_what_it_is_told_and_does_not_flip() {
    let mut v = tall(TEXT);
    let rendered = v.body();
    v.render();
    assert_eq!(v.body(), rendered);
    v.write_out();
    let source = v.body();
    v.write_out();
    assert_eq!(v.body(), source);
    assert_ne!(source, rendered);
}

#[test]
fn the_key_switches_and_says_nothing_on_the_message_line() {
    let mut v = tall(TEXT);
    v.press(&["="]);
    v.assert_written("[ref]: other.md");
    assert!(!v.status().contains("not "), "{}", v.status());
    v.press(&["="]);
    assert_eq!(v.format(), as_rendered());
    v.press(&["=", "=", "="]);
    v.assert_written("[ref]: other.md");
}

/// Markdown by its first line, in a file with no extension.
#[test]
fn markdown_without_an_extension_is_switched_too() {
    let mut v = viewer_with(&[("README", "# Title\n\na **b** c\n")], SIZE, &[]);
    assert!(!v.shows("a **b** c"));
    v.write_out();
    v.assert_written("a **b** c");
}

/// What the session says of the document is of the markdown document,
/// whichever way it is shown, and nothing is told of another one.
#[test]
fn it_is_the_same_document_when_shown_as_written() {
    let mut v = tall(TEXT);
    v.settle();
    v.ok("mark.set", json!({"name": "m", "line": 18}));
    let about = |v: &mut Viewer| -> Vec<Value> {
        [
            ("doc.info", json!({})),
            ("doc.outline", json!({})),
            ("doc.links", json!({})),
            ("doc.blocks", json!({"path": v.path("doc.md")})),
            ("doc.list", json!({})),
            ("mark.list", json!({})),
        ]
        .into_iter()
        .map(|(method, params)| v.ok(method, params))
        .collect()
    };
    let before = about(&mut v);
    let entries = |v: &mut Viewer| {
        let history = v.ok("nav.history", json!({}));
        (
            history["entries"].as_array().unwrap().len(),
            history["index"].clone(),
        )
    };
    let history = entries(&mut v);
    let events = v
        .view
        .session_mut()
        .registry()
        .bus()
        .subscribe_in_process("*");
    v.write_out();
    v.settle();
    assert_eq!(about(&mut v), before);
    assert_eq!(entries(&mut v), history, "no history entry");
    v.render();
    v.settle();
    assert_eq!(about(&mut v), before);
    // The symbols of a source file are not looked for in markdown, and no
    // document was opened, closed or reloaded.
    let told: Vec<String> = events.try_iter().map(|event| event.name).collect();
    for name in ["sym.upgraded", "doc.opened", "doc.closed", "doc.reloaded"] {
        assert!(!told.iter().any(|t| t == name), "{name} in {told:?}");
    }
}

/// `format.*` is of formatted data: markdown that begins as JSON or XML
/// does is shown as it is written, whatever the options say.
#[test]
fn the_format_options_do_not_apply_to_markdown() {
    let long = "x".repeat(300);
    for text in [
        format!("{{\"a\":1,\"b\":[1,2,3],\"c\":\"{long}\"}}\n"),
        format!("[{{\"a\":1}},{{\"b\":\"{long}\"}}]\n"),
        format!("<a><b>{long}</b><c>two</c></a>\n"),
        "{\"a\": not valid\n".to_owned(),
    ] {
        let expected = text_rows(&text, SIZE, &[]);
        for (option, value) in [
            ("format.auto", json!("always")),
            ("format.auto", json!("minified")),
            ("format.max_line", json!(1024)),
        ] {
            // Set before the switch, and after it.
            let mut v = viewer_with(&[("doc.md", &text)], SIZE, &[(option, value.clone())]);
            v.write_out();
            assert_eq!(v.body(), expected, "{option} {value}, {text}");
            assert_eq!(v.format(), as_written());
            assert!(!v.status().contains("not formatted"), "{}", v.status());

            let mut v = viewer(&text);
            v.write_out();
            v.set(option, value.clone());
            assert_eq!(v.body(), expected, "{option} {value} after, {text}");
            assert_eq!(v.format(), as_written());
            v.set("format.auto", "never");
            assert_eq!(v.body(), expected, "never, {text}");
        }
    }
}

/// The record view is of a table that is drawn.
#[test]
fn the_record_view_ends_when_the_document_is_shown_as_written() {
    let mut v = tall(TEXT);
    v.go_to(14);
    let table = v.body();
    v.ok("view.record", json!({"enabled": true}));
    let record = v.body();
    assert_ne!(record, table, "the premise: a record is shown");
    v.write_out();
    v.assert_written("| 1 | 2 |");
    v.assert_shows("[ref]: other.md");
    v.render();
    assert_ne!(v.body(), record, "it does not come back");
}

/// `view.wrap` is of the lines there, not of the table the cursor's line
/// is of when it is rendered.
#[test]
fn view_wrap_is_of_the_whole_document_when_it_is_shown_as_written() {
    let mut v = tall(&TEXT.replace("| 1 | 2 |", &format!("| 1 | {} |", "word ".repeat(30))));
    v.write_out();
    v.go_to(14);
    let wrapped = v.body();
    let answer = v.ok("view.wrap", json!({}));
    assert_eq!(answer["kind"], "document", "{answer}");
    assert_eq!(answer["enabled"], false, "{answer}");
    assert_ne!(v.body(), wrapped);
    assert_eq!(v.format(), as_written());
}

/// The word is there while the text is shown as it is written, and no
/// word is there when it is not.
#[test]
fn the_status_line_says_source_only_when_the_text_is_shown_as_written() {
    // Wide, so that nothing makes room by leaving the word out.
    let size = Size {
        width: 200,
        height: 20,
    };
    let mut v = viewer_with(
        &[("doc.md", TEXT), ("main.rs", "fn main() {}\n")],
        size,
        &[],
    );
    let says = |v: &mut Viewer| {
        let status = v.status();
        assert!(!status.contains("formatted"), "{status}");
        status.split_whitespace().any(|word| word == "source")
    };
    assert!(!says(&mut v), "{}", v.status());
    v.write_out();
    assert!(says(&mut v), "{}", v.status());
    v.go_to(5);
    assert!(says(&mut v), "{}", v.status());
    v.render();
    assert!(!says(&mut v), "{}", v.status());
    // A source file has one view, and nothing to tell apart.
    let code = v.path("main.rs");
    v.ok("doc.open", json!({"path": code}));
    assert!(!says(&mut v), "{}", v.status());
}
