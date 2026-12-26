//! `pathlamp render` of an ordinary CSV file with short and long records, as
//! a black box: every row is drawn up to the widest.

mod common;

#[test]
fn short_and_long_records_are_drawn_up_to_the_widest() {
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-render-ragged-csv-")
        .tempdir()
        .unwrap();
    let file = dir.path().join("ragged.csv");
    let text =
        "name,age,town\nann,31,Oslo,extra\nbob\n\ncy,,\n,52,\"a, b\"\n\"two\nlines\",7,Umeå\n";
    std::fs::write(&file, text).unwrap();
    let output = common::pathlamp()
        .args(["render", "--no-query", "--width", "60", "--color", "never"])
        .arg(&file)
        .env("LANG", "C.UTF-8")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    let shown = String::from_utf8(output.stdout).unwrap();
    assert_eq!(
        shown.lines().collect::<Vec<_>>(),
        [
            " name      │ age │ town │",
            "───────────┼─────┼──────┼───────",
            " ann       │ 31  │ Oslo │ extra",
            " bob       │     │      │",
            " cy        │     │      │",
            "           │ 52  │ a, b │",
            " two lines │ 7   │ Umeå │",
        ]
    );
}
