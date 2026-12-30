//! What is asked of a large file while it is parsed is answered for the
//! text there is, and starts no job that would be thrown away (release 5,
//! large-file-parsed-beside-the-loop).

mod large_file_common;

use large_file_common::*;
use serde_json::json;

/// `command` while the job is held: no error, not complete, and no job but
/// that one; right after the exchange the answer is the parsed document's.
#[track_caller]
fn asked_meanwhile(name: &str, text: &str, command: &str) {
    let project = Project::new();
    let path = project.file(name, text);
    let mut reader = Reader::held();
    reader.open(&path);
    for params in [json!({}), json!({ "path": path })] {
        let answer = reader.call(command, params.clone());
        assert_eq!(answer["complete"], json!(false), "{params}: {answer}");
    }
    for job in ["doc.highlight", "doc.data_outline", "doc.format"] {
        assert_eq!(reader.jobs(job), [], "for a text that is thrown away");
    }
    reader.release();
    let after = reader.outline(command);
    assert_eq!(after["complete"], json!(true), "{after}");
    let mut at_once = Reader::at_once();
    at_once.open(&path);
    assert!(after == at_once.outline(command), "{name}: {command}");
}

#[test]
fn doc_outline_of_markdown_is_not_complete_until_it_is_parsed() {
    asked_meanwhile("big.md", &markdown(), "doc.outline");
}

#[test]
fn doc_outline_of_source_is_not_complete_until_it_is_parsed() {
    asked_meanwhile("big.rs", &source(), "doc.outline");
}

#[test]
fn sym_outline_of_source_is_not_complete_until_it_is_parsed() {
    asked_meanwhile("big.rs", &source(), "sym.outline");
}

#[test]
fn doc_outline_of_json_is_not_complete_until_it_is_parsed() {
    asked_meanwhile("big.json", &data(), "doc.outline");
}

/// The other commands that read the document are answered for the text; the
/// links that are not written as such are looked for in the parsed one.
#[test]
fn text_blocks_and_links_are_answered_for_the_text() {
    let project = Project::new();
    let text = markdown();
    let path = project.file("big.md", &text);
    let mut reader = Reader::held();
    assert_reading(&reader.open(&path));
    let range = json!({"start": {"line": 1}, "end": {"line": 2}});
    let shown = reader.call("doc.text", json!({ "range": range }));
    assert_eq!(shown["text"], "## Part 0\n");
    let blocks = reader.call("doc.blocks", json!({}));
    assert_eq!(blocks["blocks"][0]["kind"], "line");
    let links = reader.call("doc.links", json!({}));
    assert_eq!(links["complete"], json!(false), "{links}");
    assert_eq!(reader.jobs("doc.implicit_links"), []);
}
