//! `pathlamp render` of a small file with one very wide cell over short rows
//! prints an amount in proportion to the file, as a black box.

mod common;

/// The size of the files, in bytes, or a few less.
const FILE: usize = 16 << 10;

/// Renders `text` as the file `name` and asserts that at most 128 bytes are
/// printed for each byte of it, 2 MiB for 16 kB, with the last words of the
/// wide cell and of the last row among them. Padding the cell in every row
/// prints over 400 bytes for each byte; a column wrapped or bounded at up to
/// about a thousand columns stays below.
#[track_caller]
fn assert_prints_in_proportion(name: &str, text: &str) {
    assert!(text.len() <= FILE, "{} bytes", text.len());
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-render-padded-table-")
        .tempdir()
        .unwrap();
    let file = dir.path().join(name);
    std::fs::write(&file, text).unwrap();
    let output = common::pathlamp()
        .args(["render", "--no-query", "--width", "80", "--color", "never"])
        .arg(&file)
        .env("LANG", "C.UTF-8")
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let shown = String::from_utf8(output.stdout).unwrap();
    for word in ["wide-end.", "last."] {
        assert!(shown.contains(word), "`{word}` is not shown");
    }
    assert!(
        shown.len() <= 128 * text.len(),
        "{} bytes printed for a file of {} bytes",
        shown.len(),
        text.len()
    );
}

/// `head`, then `row` as often as there is room for, then `last`.
fn filled(head: String, row: &str, last: &str) -> String {
    let rows = row.repeat((FILE - head.len() - last.len()) / row.len());
    head + &rows + last
}

/// Some 8 kB of words, `wide-end.` the last.
fn wide() -> String {
    "word ".repeat(FILE / 2 / 5) + "wide-end."
}

#[test]
fn a_markdown_table_with_a_wide_header_cell() {
    let head = format!("|{}|b|\n|-|-|\n", wide());
    assert_prints_in_proportion("wide.md", &filled(head, "|x|y\n", "|x|last.\n"));
}

#[test]
fn a_csv_file_with_a_wide_header_field() {
    let head = format!("{},b\n", wide());
    assert_prints_in_proportion("wide.csv", &filled(head, "x,y\n", "x,last.\n"));
}
