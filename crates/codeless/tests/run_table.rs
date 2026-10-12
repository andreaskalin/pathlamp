//! `codeless run doc.parse` on delimited files, as a black box.

use std::process::Command;

use serde_json::Value;

fn parse(name: &str, text: &str) -> Value {
    let dir =
        std::env::temp_dir().join(format!("codeless-run-table-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, text).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_codeless"))
        .arg("run")
        .arg("doc.parse")
        .arg(format!("path={}", path.display()))
        .env_remove("CODELESS")
        .output()
        .unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(output.status.code(), Some(0));
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn a_csv_file_is_a_table_document_with_one_table_block() {
    let result = parse("data.csv", "name,note\nann,\"a,b\"\nbob\n");
    let document = &result["document"];
    assert_eq!(document["kind"], "table");
    let blocks = document["blocks"].as_array().unwrap();
    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0]["kind"], "table");
    let rows = blocks[0]["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0][0][0]["text"], "name");
    assert_eq!(rows[1][1][0]["text"], "a,b");
    assert_eq!(rows[2][1], Value::Array(vec![]));
}

#[test]
fn a_tsv_file_splits_on_tabs_and_malformed_quoting_does_not_fail() {
    let result = parse("data.tsv", "a\tb\n\"x\ty\n");
    assert_eq!(result["document"]["kind"], "table");
    assert_eq!(
        result["document"]["blocks"][0]["rows"][0][1][0]["text"],
        "b"
    );
}
