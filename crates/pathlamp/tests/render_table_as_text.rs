//! `pathlamp render` of a file in which a table is shown as text says so in
//! one line on standard error, and exits 0, as a black box.

mod common;

use std::process::Output;

const TOLD: &str =
    "pathlamp: a table is shown as it is written: too many of its cells are missing\n";

/// Renders a table of 1 000 columns with `rows` rows of one cell.
fn render(rows: usize, color: &str) -> Output {
    let (header, delimiter) = ("|h".repeat(1_000), "|-".repeat(1_000));
    let text = format!("{header}\n{delimiter}\n{}|last.\n", "|x\n".repeat(rows - 1));
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-render-table-as-text-")
        .tempdir()
        .unwrap();
    let file = dir.path().join("wide.md");
    std::fs::write(&file, text).unwrap();
    let output = common::pathlamp()
        .args(["render", "--no-query", "--width", "80", "--color", color])
        .arg(&file)
        .env("LANG", "C.UTF-8")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&output.stdout).contains("last."));
    output
}

#[test]
fn a_table_shown_as_text_is_told_on_standard_error() {
    for color in ["never", "always"] {
        let output = render(501, color);
        assert_eq!(String::from_utf8_lossy(&output.stderr), TOLD, "{color}");
    }
}

#[test]
fn nothing_is_told_when_every_table_is_one() {
    let output = render(100, "never");
    assert_eq!(String::from_utf8_lossy(&output.stderr), "");
}
