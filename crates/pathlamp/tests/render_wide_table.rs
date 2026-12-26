//! `pathlamp render` of a small file with a wide header over short rows
//! prints an amount in proportion to the file, as a black box.

mod common;

/// The file of 8 kB printed 3 MB when every missing cell was drawn. At most
/// 1 MiB, and the text of the last row is still there.
#[test]
fn a_small_file_with_a_wide_table_does_not_print_megabytes() {
    let n = 1_168;
    let text = format!(
        "{}\n{}\n{}|last.\n",
        "|h".repeat(n),
        "|-".repeat(n),
        "|x\n".repeat(n - 2)
    );
    assert!(text.len() <= 8 << 10, "{} bytes", text.len());
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-render-wide-table-")
        .tempdir()
        .unwrap();
    let file = dir.path().join("wide.md");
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
    assert!(shown.contains("last."), "the last row is not shown");
    assert!(shown.len() <= 1 << 20, "{} bytes printed", shown.len());
}
