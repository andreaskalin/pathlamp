//! A file of more than 256 KiB that is not plain text opens at once, in a
//! session with a change poster, as the text it is, while a job parses it
//! (release 5, large-file-parsed-beside-the-loop, P128). The job is held, so
//! nothing here depends on how fast it is.

mod large_file_common;

use large_file_common::*;
use pathlamp_core::Document;
use serde_json::{Value, json};

/// `open` of the file answers with the document of its text, and `doc.info`
/// and `doc.list` say the same of it.
#[track_caller]
fn opens_as_text(name: &str, text: &str, open: impl Fn(&mut Reader, &str) -> Value) {
    let project = Project::new();
    let path = project.file(name, text);
    let mut reader = Reader::held();
    open(&mut reader, &path);
    let info = reader.info(&path);
    assert_reading(&info);
    let list = reader.call("doc.list", json!({}));
    assert_eq!(list["documents"], json!([info]));
    let job = info["job"].as_str().unwrap().to_owned();
    assert_eq!(reader.jobs(READ), [(job, "running".to_owned())]);
    let shown = reader.document();
    let mut as_text = Document::from_text(&*path, shown.text.clone());
    as_text.tab_width = Some(3);
    as_text.revision = 0;
    assert_eq!(shown.text.text(), text);
    assert!(shown == as_text, "not the plain document of the text");
    assert_eq!(info["blocks"], json!(as_text.blocks.len()), "{info}");
}

fn by_doc_open(reader: &mut Reader, path: &str) -> Value {
    let opened = reader.open(path);
    assert_reading(&opened);
    assert_eq!(opened, reader.info(path));
    opened
}

fn by_nav_goto(reader: &mut Reader, path: &str) -> Value {
    let location = reader.call("nav.goto", json!({"path": path, "line": 31, "col": 2}));
    assert_eq!(location["path"], path, "{location}");
    assert_eq!(location["pos"]["line"], 31, "{location}");
    assert_eq!(location["pos"]["col"], 2, "{location}");
    location
}

macro_rules! of_each_kind {
    ($($by_open:ident, $by_goto:ident: $name:expr, $text:expr;)*) => {$(
        #[test]
        fn $by_open() {
            opens_as_text($name, &$text, by_doc_open);
        }

        #[test]
        fn $by_goto() {
            opens_as_text($name, &$text, by_nav_goto);
        }
    )*};
}

of_each_kind! {
    a_table_opens_as_text, nav_goto_opens_a_table_as_text: "big.csv", csv();
    markdown_opens_as_text, nav_goto_opens_markdown_as_text: "big.md", markdown();
    source_opens_as_text, nav_goto_opens_source_as_text: "big.rs", source();
    json_opens_as_text, nav_goto_opens_json_as_text: "big.json", data();
    coloured_output_opens_as_text, nav_goto_opens_coloured_output_as_text: "big.log", coloured();
    markdown_known_by_its_first_line_opens_as_text,
        nav_goto_opens_markdown_known_by_its_first_line_as_text: "NOTES", markdown();
}

#[test]
fn a_file_of_one_byte_over_the_size_opens_as_text() {
    let project = Project::new();
    let mut text = csv();
    text.truncate(LIMIT + 1);
    let path = project.file("edge.csv", &text);
    let mut reader = Reader::held();
    assert_reading(&reader.open(&path));
}

/// By either command and by another way to write the path: the same
/// document and the same job.
#[test]
fn opened_again_while_it_is_parsed_it_has_the_same_job() {
    let project = Project::new();
    let path = project.file("big.md", &markdown());
    let mut reader = Reader::held();
    let opened = reader.open(&path);
    assert_reading(&opened);
    assert_eq!(reader.open(&path), opened);
    assert_eq!(reader.open(&project.path("./big.md")), opened);
    reader.call("nav.goto", json!({"path": path, "line": 100}));
    assert_eq!(reader.info(&path), opened);
    reader.open(&project.path("other.md"));
    assert_eq!(reader.open(&path), opened);
    assert_eq!(reader.states(READ), ["running"]);
}

/// Two files have a job each.
#[test]
fn two_files_are_parsed_side_by_side() {
    let project = Project::new();
    let first = project.file("first.csv", &csv());
    let second = project.file("second.md", &markdown());
    let mut reader = Reader::held();
    let opened = [reader.open(&first), reader.open(&second)];
    opened.iter().for_each(assert_reading);
    assert_ne!(opened[0]["job"], opened[1]["job"]);
    reader.release();
    assert_whole(&reader.info(&first), "table", 2);
    assert_whole(&reader.info(&second), "markdown", 2);
}
