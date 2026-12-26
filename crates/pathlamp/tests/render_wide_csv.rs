//! `pathlamp render` of a small CSV file with a wide header over short
//! records prints an amount in proportion to the file, as a black box.

mod common;

/// The file of 4 kB printed 6 MB when every record was filled up. At most
/// 256 KiB, and every field is still shown.
#[test]
fn a_small_csv_file_with_a_wide_record_does_not_print_megabytes() {
    let n = 1_000;
    let text = format!("{}\n{}", vec!["h"; n].join(","), "x\n".repeat(n));
    assert_eq!(text.len(), 4_000);
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-render-wide-csv-")
        .tempdir()
        .unwrap();
    let file = dir.path().join("wide.csv");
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
    for field in ["h", "x"] {
        let found = shown.split_whitespace().filter(|&w| w == field).count();
        assert_eq!(found, n, "fields `{field}` shown");
    }
    assert!(shown.len() <= 256 << 10, "{} bytes printed", shown.len());
}
