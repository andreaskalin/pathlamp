//! Delimited files through the commands: `doc.parse` and `doc.open` give
//! a `table` document, and `fs.classify` agrees.

use std::path::PathBuf;

use codeless_core::Session;
use serde_json::{Value, json};

fn temp_file(name: &str, bytes: &[u8]) -> PathBuf {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "codeless-tables-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

fn remove_temp(path: &std::path::Path) {
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

fn parse(name: &str, bytes: &[u8]) -> Value {
    let path = temp_file(name, bytes);
    let result = Session::new()
        .dispatch("doc.parse", json!({"path": path.to_str().unwrap()}))
        .unwrap();
    remove_temp(&path);
    result["document"].clone()
}

/// The text of each cell of the document's one table.
fn grid(document: &Value) -> Vec<Vec<String>> {
    document["blocks"][0]["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            row.as_array()
                .unwrap()
                .iter()
                .map(|cell| {
                    cell.as_array()
                        .unwrap()
                        .iter()
                        .map(|span| span["text"].as_str().unwrap())
                        .collect()
                })
                .collect()
        })
        .collect()
}

#[test]
fn a_csv_file_parses_to_a_table_document_with_exactly_one_table_block() {
    let document = parse("data.csv", b"name,age\nann,31\nbob,47\n");
    assert_eq!(document["kind"], "table");
    let blocks = document["blocks"].as_array().unwrap();
    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0]["kind"], "table");
    assert_eq!(blocks[0]["alignments"], json!(["none", "none"]));
    assert_eq!(blocks[0]["widths"], json!([4, 3]));
    assert_eq!(
        grid(&document),
        [["name", "age"], ["ann", "31"], ["bob", "47"]]
    );
}

#[test]
fn the_extension_is_matched_in_any_case() {
    for name in ["A.CSV", "a.Csv", "b.TSV"] {
        assert_eq!(parse(name, b"a,b\n1,2\n")["kind"], "table", "{name}");
    }
}

#[test]
fn a_tsv_file_splits_on_tabs() {
    let document = parse("data.tsv", b"a,b\tc\n1\t2\n");
    assert_eq!(document["kind"], "table");
    assert_eq!(grid(&document), [["a,b", "c"], ["1", "2"]]);
}

#[test]
fn the_first_row_is_the_header_row() {
    let document = parse("data.csv", b"h1,h2\nb1,b2\n");
    assert_eq!(document["blocks"][0]["rows"][0][0][0]["text"], "h1");
}

#[test]
fn a_quoted_field_with_a_comma_is_one_field() {
    let document = parse("data.csv", b"k,v\n\"a,b\",c\n");
    assert_eq!(grid(&document), [["k", "v"], ["a,b", "c"]]);
}

#[test]
fn malformed_quoting_still_gives_a_table_block() {
    for bytes in [&b"a,b\n1,\"oops\n2,3\n"[..], b"\"", b"a,\"b\"c\"d,e\n\"\n"] {
        let document = parse("bad.csv", bytes);
        assert_eq!(document["kind"], "table");
        assert_eq!(document["blocks"].as_array().unwrap().len(), 1);
        assert_eq!(document["blocks"][0]["kind"], "table");
    }
}

#[test]
fn an_empty_csv_file_is_a_table_without_blocks() {
    let document = parse("empty.csv", b"");
    assert_eq!(document["kind"], "table");
    assert_eq!(document["blocks"], json!([]));
}

#[test]
fn arbitrary_bytes_in_a_csv_file_never_panic() {
    let document = parse("bin.csv", b"\xff\xfe,\"\x00\r\n\"\x80\t,\r");
    assert_eq!(document["kind"], "table");
}

#[test]
fn a_csv_file_opens_as_a_table_document_with_one_block() {
    let path = temp_file("a.csv", b"a,b\n1,2\n");
    let path = path.to_str().unwrap();
    let mut session = Session::new();
    session.dispatch("doc.open", json!({"path": path})).unwrap();
    let info = session.dispatch("doc.info", json!({})).unwrap();
    assert_eq!(info["kind"], "table");
    assert_eq!(info["blocks"], 1);
    let blocks = session.dispatch("doc.blocks", json!({})).unwrap();
    assert_eq!(blocks["blocks"][0]["kind"], "table");
    let text = session.dispatch("doc.text", json!({})).unwrap();
    assert_eq!(text["text"], "a,b\n1,2\n");
    remove_temp(std::path::Path::new(path));
}

#[test]
fn fs_classify_says_table_for_csv_and_tsv_in_any_case() {
    for name in ["a.csv", "a.tsv", "A.CSV", "b.Tsv"] {
        let path = temp_file(name, b"a,b\n");
        let result = Session::new()
            .dispatch("fs.classify", json!({"path": path.to_str().unwrap()}))
            .unwrap();
        assert_eq!(
            result,
            json!({"text": true, "document_kind": "table"}),
            "{name}"
        );
        remove_temp(&path);
    }
}
