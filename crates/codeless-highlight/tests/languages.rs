//! The languages beyond the alias table: C#, Julia, Kotlin and awk are
//! highlighted, at ranges checked by hand against the fixtures in
//! `fixtures/code/`.

use std::ops::Range;

use codeless_highlight::{Highlighter, SyntectHighlighter, TokenSpan, resolve_language};

fn fixture(name: &str) -> String {
    let path = format!("{}/../../fixtures/code/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(path).unwrap()
}

fn spans(language: &str, text: &str) -> Vec<TokenSpan> {
    let language =
        resolve_language(language).unwrap_or_else(|| panic!("{language} resolves to no language"));
    SyntectHighlighter::new()
        .highlight(language, text, None)
        .spans
}

fn has(spans: &[TokenSpan], class: &str, range: Range<usize>) -> bool {
    spans.iter().any(|s| s.class == class && s.range == range)
}

/// Whether a `class` span covers all of `range`.
fn covers(spans: &[TokenSpan], class: &str, range: Range<usize>) -> bool {
    spans
        .iter()
        .any(|s| s.class == class && s.range.start <= range.start && range.end <= s.range.end)
}

#[test]
fn csharp_has_keyword_and_comment_spans() {
    let text = fixture("hello.cs");
    assert_eq!(&text[9..14], "class");
    assert_eq!(&text[27..33], "static");
    assert_eq!(&text[34..38], "void");
    let spans = spans("csharp", &text);
    assert!(covers(&spans, "token.comment", 0..8), "{spans:?}");
    for keyword in [9..14, 27..33, 34..38] {
        assert!(
            has(&spans, "token.keyword", keyword.clone()),
            "{keyword:?} {spans:?}"
        );
    }
}

#[test]
fn julia_has_keyword_and_comment_spans() {
    let text = fixture("hello.jl");
    assert_eq!(&text[8..16], "function");
    assert_eq!(&text[30..36], "return");
    assert_eq!(&text[39..42], "end");
    let spans = spans("julia", &text);
    assert!(covers(&spans, "token.comment", 0..7), "{spans:?}");
    for keyword in [8..16, 30..36, 39..42] {
        assert!(
            has(&spans, "token.keyword", keyword.clone()),
            "{keyword:?} {spans:?}"
        );
    }
}

#[test]
fn kotlin_has_keyword_and_comment_spans() {
    let text = fixture("hello.kt");
    assert_eq!(&text[9..12], "fun");
    assert_eq!(&text[26..32], "return");
    let spans = spans("kotlin", &text);
    assert!(covers(&spans, "token.comment", 0..8), "{spans:?}");
    for keyword in [9..12, 26..32] {
        assert!(
            has(&spans, "token.keyword", keyword.clone()),
            "{keyword:?} {spans:?}"
        );
    }
}

#[test]
fn awk_has_keyword_and_comment_spans() {
    let text = fixture("hello.awk");
    assert_eq!(&text[16..21], "print");
    assert_eq!(&text[22..26], "\"hi\"");
    let spans = spans("awk", &text);
    assert!(covers(&spans, "token.comment", 0..7), "{spans:?}");
    assert!(has(&spans, "token.constant", 8..13), "BEGIN {spans:?}");
    assert!(has(&spans, "token.keyword", 16..21), "{spans:?}");
    assert!(covers(&spans, "token.string", 22..26), "{spans:?}");
}
