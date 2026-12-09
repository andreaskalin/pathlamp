//! Lazy highlighting of a `source` document: the same job as for a
//! markdown document's code blocks, the whole file one run of code in
//! the document's language. Results arrive as `doc.progressed` events.

use std::sync::mpsc::Receiver;

use codeless_command::Event;
use codeless_core::Session;
use serde_json::{Value, json};

fn write(name: &str, content: &str) -> (tempfile::TempDir, String) {
    let temp = tempfile::Builder::new()
        .prefix("codeless-highlight-source-")
        .tempdir()
        .unwrap();
    let path = temp.path().join(name);
    std::fs::write(&path, content).unwrap();
    let path = std::fs::canonicalize(path)
        .unwrap()
        .to_string_lossy()
        .into_owned();
    (temp, path)
}

fn open(session: &mut Session, path: &str) {
    session
        .dispatch("doc.open", json!({ "path": path }))
        .unwrap();
}

fn progressed(events: &Receiver<Event>) -> Vec<Value> {
    events
        .try_iter()
        .filter(|e| e.name == "doc.progressed")
        .map(|e| e.data["progress"].clone())
        .collect()
}

/// Opens `path`, highlights it (from `viewport`) and waits: the job's
/// result and the chunks it published.
fn highlight(
    path: &str,
    viewport: Option<std::ops::Range<usize>>,
) -> Result<(Value, Vec<Value>), codeless_command::Error> {
    let mut session = Session::new();
    open(&mut session, path);
    let events = session.registry().bus().subscribe("doc.progressed");
    let handle = session.highlight(None, viewport)?;
    let result = session.wait_job(&handle.job, None)?;
    Ok((result, progressed(&events)))
}

fn tokens(chunk: &Value) -> Vec<(usize, usize, String)> {
    chunk["tokens"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| {
            (
                t["start"].as_u64().unwrap() as usize,
                t["end"].as_u64().unwrap() as usize,
                t["class"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

#[test]
fn a_rust_file_publishes_keyword_string_and_comment_tokens_at_their_offsets() {
    let text = "// hi\nfn main() {\n    let s = \"x\";\n}\n";
    let (_dir, path) = write("a.rs", text);
    let (result, chunks) = highlight(&path, None).unwrap();
    assert_eq!(chunks.len(), 1);
    let chunk = &chunks[0];
    assert_eq!(chunk["path"], path);
    assert_eq!(chunk["revision"], 1);
    assert_eq!(chunk["first_line"], 1);
    assert_eq!(chunk["last_line"], 4);
    let tokens = tokens(chunk);
    let at = |needle: &str| text.find(needle).unwrap();
    let has = |start: usize, end: usize, class: &str| {
        assert!(
            tokens.contains(&(start, end, class.to_owned())),
            "{class} at {start}..{end} in {tokens:?}"
        );
    };
    has(at("// hi"), at("// hi") + 5, "token.comment");
    has(at("fn"), at("fn") + 2, "token.keyword");
    has(at("let"), at("let") + 3, "token.keyword");
    has(at("\"x\""), at("\"x\"") + 3, "token.string");
    assert_eq!(result["lines"], 4);
    assert_eq!(result["path"], path);
}

/// 1 500 lines: three chunks, the lines `i` 1-based in the document.
fn long() -> String {
    (1..=1500).map(|i| format!("let x{i} = {i};\n")).collect()
}

#[test]
fn the_chunks_nearest_the_viewport_come_first_and_cover_the_file() {
    let (_dir, path) = write("long.rs", &long());
    let (result, chunks) = highlight(&path, Some(1400..1410)).unwrap();
    let ranges: Vec<(u64, u64)> = chunks
        .iter()
        .map(|c| {
            (
                c["first_line"].as_u64().unwrap(),
                c["last_line"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(ranges, [(1001, 1500), (501, 1000), (1, 500)]);
    assert_eq!(result["lines"], 1500);
}

#[test]
fn without_a_viewport_the_chunks_come_in_file_order() {
    let (_dir, path) = write("order.rs", &long());
    let (_, chunks) = highlight(&path, None).unwrap();
    let firsts: Vec<u64> = chunks
        .iter()
        .map(|c| c["first_line"].as_u64().unwrap())
        .collect();
    assert_eq!(firsts, [1, 501, 1001]);
}

#[test]
fn a_file_with_no_language_finishes_at_once_with_no_tokens() {
    let (_dir, path) = write("data.frobnicate", "fn main() { let s = \"x\"; }\n");
    let (result, chunks) = highlight(&path, None).unwrap();
    assert!(chunks.is_empty(), "{chunks:?}");
    assert_eq!(result["lines"], 0);
}

#[test]
fn a_language_the_highlighter_does_not_know_finishes_at_once_with_no_tokens() {
    let (_dir, path) = write("a.ps1", "function F { \"x\" }\n");
    let (result, chunks) = highlight(&path, None).unwrap();
    assert!(chunks.is_empty(), "{chunks:?}");
    assert_eq!(result["lines"], 0);
}

/// Every token lies inside one line of `text`, on character boundaries.
fn assert_inside_lines(text: &str, chunks: &[Value]) {
    for chunk in chunks {
        for (start, end, class) in tokens(chunk) {
            assert!(start < end, "{class} {start}..{end}");
            assert!(text.is_char_boundary(start), "{class} start {start}");
            assert!(text.is_char_boundary(end), "{class} end {end}");
            let token = &text[start..end];
            assert!(!token.contains(['\n', '\r']), "{class} {token:?}");
        }
    }
}

#[test]
fn crlf_endings_keep_tokens_off_the_terminators() {
    let text = "// hi\r\nfn main() {}\r\n";
    let (_dir, path) = write("crlf.rs", text);
    let (result, chunks) = highlight(&path, None).unwrap();
    assert_eq!(result["lines"], 2);
    assert_inside_lines(text, &chunks);
    let tokens = tokens(&chunks[0]);
    assert!(
        tokens.contains(&(0, 5, "token.comment".to_owned())),
        "{tokens:?}"
    );
    let fn_at = text.find("fn").unwrap();
    assert!(tokens.contains(&(fn_at, fn_at + 2, "token.keyword".to_owned())));
}

#[test]
fn a_missing_final_newline_still_highlights_the_last_line() {
    let text = "fn main() {}";
    let (_dir, path) = write("nonl.rs", text);
    let (result, chunks) = highlight(&path, None).unwrap();
    assert_eq!(result["lines"], 1);
    assert_inside_lines(text, &chunks);
    assert!(tokens(&chunks[0]).contains(&(0, 2, "token.keyword".to_owned())));
}

#[test]
fn an_empty_file_has_nothing_to_colour_and_no_error() {
    let (_dir, path) = write("empty.rs", "");
    let (_, chunks) = highlight(&path, None).unwrap();
    assert!(chunks.iter().all(|c| tokens(c).is_empty()), "{chunks:?}");
}

#[test]
fn multi_byte_text_gives_ranges_on_character_boundaries() {
    let text = "// h\u{e9}llo \u{1f980}\nlet s = \"\u{e5}\u{e4}\u{f6}\";\n";
    let (_dir, path) = write("utf8.rs", text);
    let (_, chunks) = highlight(&path, None).unwrap();
    assert_inside_lines(text, &chunks);
    let tokens = tokens(&chunks[0]);
    let string_at = text.find('"').unwrap();
    assert!(
        tokens
            .iter()
            .any(|(s, _, c)| *s == string_at && c == "token.string"),
        "{tokens:?}"
    );
}
