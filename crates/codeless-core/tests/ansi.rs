//! Coloured input through `Session::dispatch` (P58): `doc.parse` routes
//! a text with SGR sequences to the ANSI parser, whose spans carry the
//! colours; `doc.text` gives the sequences sanitised, never raw.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use codeless_core::Session;
use serde_json::{Value, json};

fn fixture(name: &str) -> String {
    format!("{}/../../fixtures/{name}", env!("CARGO_MANIFEST_DIR"))
}

/// A file named `name` holding `bytes`, in a directory of its own.
fn temp_file(name: &str, bytes: &[u8]) -> String {
    static RUNS: AtomicUsize = AtomicUsize::new(0);
    let dir: PathBuf = std::env::temp_dir().join(format!(
        "codeless-core-ansi-{}-{}",
        std::process::id(),
        RUNS.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    path.to_str().unwrap().to_owned()
}

fn parse(path: &str) -> Value {
    Session::new()
        .dispatch("doc.parse", json!({ "path": path }))
        .unwrap()["document"]
        .clone()
}

/// The spans of block `n` (1-based): text, `style.fg`, `style.bold`.
fn spans(document: &Value, n: usize) -> Vec<(String, Option<String>, bool)> {
    document["blocks"][n - 1]["spans"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|span| {
            (
                span["text"].as_str().unwrap().to_owned(),
                span["style"]["fg"].as_str().map(str::to_owned),
                span["style"]["bold"] == json!(true),
            )
        })
        .collect()
}

fn span(text: &str, fg: Option<&str>, bold: bool) -> (String, Option<String>, bool) {
    (text.to_owned(), fg.map(str::to_owned), bold)
}

const COLOURED: &[u8] = b"\x1b[1mbuild\x1b[0m: \x1b[31merror\x1b[0m in main\n";

// Criterion 1.

#[test]
fn doc_parse_of_the_git_diff_fixture_gives_spans_in_gits_colours() {
    let document = parse(&fixture("ansi/git-diff.txt"));
    assert_eq!(document["kind"], "text");
    assert_eq!(
        spans(&document, 1),
        [span("diff --git a/greet.rs b/greet.rs", None, true)]
    );
    assert_eq!(
        spans(&document, 5),
        [span("@@ -1,7 +1,7 @@", Some("cyan"), false)]
    );
    assert_eq!(
        spans(&document, 6),
        [span("-fn greet() {", Some("red"), false)]
    );
    assert_eq!(
        spans(&document, 8),
        [
            span("+", Some("green"), false),
            span("fn greet(name: &str) {", Some("green"), false)
        ]
    );
    assert_eq!(spans(&document, 10), [span(" }", None, false)]);
}

#[test]
fn doc_text_gives_the_sequences_sanitised_never_raw() {
    let path = fixture("ansi/git-diff.txt");
    let text = Session::new()
        .dispatch("doc.text", json!({ "path": path }))
        .unwrap()["text"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(!text.contains('\x1b'), "{text:?}");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[5], "^[[31m-fn greet() {^[[m");
    assert_eq!(lines[7], "^[[32m+^[[m^[[32mfn greet(name: &str) {^[[m");
}

#[test]
fn doc_text_of_a_span_range_is_the_visible_text() {
    let path = fixture("ansi/git-diff.txt");
    let mut session = Session::new();
    let document = session
        .dispatch("doc.parse", json!({ "path": path }))
        .unwrap()["document"]
        .clone();
    let source = document["blocks"][5]["spans"][0]["source"].clone();
    assert!(source.is_object(), "line 6 has a span: {document}");
    let range = json!({
        "start": { "offset": source["start"]["offset"] },
        "end": { "offset": source["end"]["offset"] },
    });
    let text = session
        .dispatch("doc.text", json!({ "path": path, "range": range }))
        .unwrap();
    assert_eq!(text["text"], "-fn greet() {");
}

#[test]
fn a_log_file_with_colour_is_parsed_for_its_colours() {
    let document = parse(&temp_file("build.log", COLOURED));
    assert_eq!(document["kind"], "text");
    assert_eq!(
        spans(&document, 1),
        [
            span("build", None, true),
            span(": ", None, false),
            span("error", Some("red"), false),
            span(" in main", None, false),
        ]
    );
}

#[test]
fn a_source_file_with_colour_is_coloured_text_not_source() {
    let document = parse(&temp_file("main.rs", COLOURED));
    assert_eq!(document["kind"], "text");
    assert_eq!(spans(&document, 1)[2], span("error", Some("red"), false));
}

#[test]
fn a_file_without_colour_is_parsed_as_before() {
    let document = parse(&temp_file("plain.log", b"no colour here\n"));
    assert_eq!(document["kind"], "text");
    assert!(document["blocks"][0].get("spans").is_none(), "{document}");
    let document = parse(&temp_file("plain.rs", b"fn main() {}\n"));
    assert_eq!(document["kind"], "source");
}

#[test]
fn markdown_and_tables_are_decided_before_colour() {
    let document = parse(&temp_file("notes.md", b"# Title\n\n\x1b[31mred\x1b[0m\n"));
    assert_eq!(document["kind"], "markdown");
    let document = parse(&temp_file("data.csv", b"a,b\n\x1b[31m1\x1b[0m,2\n"));
    assert_eq!(document["kind"], "table");
}

// Criterion 2.

#[test]
fn doc_parse_skips_the_sequences_that_are_not_sgr() {
    let bytes: &[u8] = b"\x1b[32mok\x1b[0m \x1b[2K\x1b]0;evil title\x07done\x1b[1G\n";
    let document = parse(&temp_file("progress.log", bytes));
    assert_eq!(document["kind"], "text");
    assert_eq!(
        spans(&document, 1),
        [
            span("ok", Some("green"), false),
            span(" ", None, false),
            span("done", None, false)
        ]
    );
}
