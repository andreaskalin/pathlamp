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

// Criterion 3: what `codeless render --color=never` prints (`doc.parse`,
// then `render_plain`, the one call behind it) holds no escape byte and
// shows the text of coloured input alone.

mod rendered {
    use codeless_layout::{Glyphs, LayoutOptions, render_plain};
    use codeless_model::Document;
    use codeless_text::TextStore;
    use proptest::prelude::*;

    /// A first line in colour, so that the text is coloured input
    /// whatever follows.
    pub const HEAD: &str = "\x1b[1mhead\x1b[0m";

    pub fn plain(path: &str) -> Vec<String> {
        let mut session = codeless_core::Session::new();
        let parsed = session
            .dispatch("doc.parse", serde_json::json!({ "path": path }))
            .unwrap();
        let document: Document = serde_json::from_value(parsed["document"].clone()).unwrap();
        render_plain(&document, 80, &LayoutOptions::default(), Glyphs::Unicode)
    }

    /// `text` as a plain `text` document renders.
    pub fn plain_text(text: &str) -> Vec<String> {
        let document = Document::from_text("-", TextStore::from_bytes(text.as_bytes()));
        render_plain(&document, 80, &LayoutOptions::default(), Glyphs::Unicode)
    }

    /// No character a terminal would act on: C0 (layout expands tabs),
    /// DEL, C1, bidi embeddings, overrides and isolates.
    pub fn check_inert(lines: &[String]) {
        for line in lines {
            for c in line.chars() {
                let code = u32::from(c);
                assert!(
                    !(code < 0x20 || (0x7f..=0x9f).contains(&code))
                        && !(0x202a..=0x202e).contains(&code)
                        && !(0x2066..=0x2069).contains(&code),
                    "{c:?} in {line:?}"
                );
            }
        }
    }

    fn piece() -> impl Strategy<Value = (String, String)> {
        // (bytes, what shows)
        let text = prop::sample::select(vec![
            "plain", " ", "x", "[31m", "\t", "日本", "😀", "a;b", "\u{7}",
        ])
        .prop_map(|s| (s.to_owned(), s.to_owned()));
        let sequence = prop::sample::select(vec![
            "\x1b[31m",
            "\x1b[0m",
            "\x1b[m",
            "\x1b[1;4;38;2;1;2;3m",
            "\x1b[2J",
            "\x1b[10;20H",
            "\x1b[?1049h",
            "\x1b[>4;2m",
            "\x1b]0;evil title\x07",
            "\x1b]52;c;ZXZpbA==\x1b\\",
            "\x1b]8;;http://evil.example/\x1b\\",
            "\x1bPq#0;2\x1b\\",
            "\x1b_apc\x1b\\",
            "\x1b7",
            "\x1bc",
        ])
        .prop_map(|s| (s.to_owned(), String::new()));
        prop_oneof![text, sequence]
    }

    fn cut() -> impl Strategy<Value = Option<String>> {
        proptest::option::of(
            prop::sample::select(vec!["\x1b", "\x1b[", "\x1b[1;3", "\x1b]0;title", "\x1bPq"])
                .prop_map(str::to_owned),
        )
    }

    /// Coloured lines: their bytes, and the text that shows.
    pub fn coloured() -> impl Strategy<Value = (String, String)> {
        proptest::collection::vec((proptest::collection::vec(piece(), 0..8), cut()), 0..6).prop_map(
            |lines| {
                let mut bytes = format!("{HEAD}\n");
                let mut shown = String::from("head\n");
                for (pieces, cut) in lines {
                    for (b, s) in pieces {
                        bytes.push_str(&b);
                        shown.push_str(&s);
                    }
                    bytes.extend(cut);
                    bytes.push('\n');
                    shown.push('\n');
                }
                (bytes, shown)
            },
        )
    }
}

proptest::proptest! {
    #![proptest_config(proptest::prelude::ProptestConfig::with_cases(64))]

    #[test]
    fn render_never_of_coloured_input_is_its_text_alone((bytes, shown) in rendered::coloured()) {
        let lines = rendered::plain(&temp_file("case.log", bytes.as_bytes()));
        rendered::check_inert(&lines);
        proptest::prop_assert_eq!(lines, rendered::plain_text(&shown));
    }

    #[test]
    fn render_never_of_any_bytes_after_colour_holds_no_escape(
        bytes in proptest::collection::vec(
            proptest::prop_oneof![
                proptest::prelude::any::<u8>(),
                proptest::sample::select(b"\x1b[]P\\_^X;0123m\x07\n".to_vec()),
            ],
            0..400,
        ),
    ) {
        let mut input = format!("{}\n", rendered::HEAD).into_bytes();
        input.extend(bytes);
        let lines = rendered::plain(&temp_file("case.log", &input));
        rendered::check_inert(&lines);
        proptest::prop_assert_eq!(&lines[0], "head");
    }
}
