//! `view.record` on a delimited file: the record shown is that of the
//! table row drawn on the cursor's line, the rule under the header
//! included (it shows the header's record). A delimited file has no
//! divider line in its source, a quoted field may hold line breaks and
//! blank lines are no records, so the row cannot be told from source
//! line numbers.

mod mouse_common;

use codeless_tui::Size;
use mouse_common::*;
use proptest::prelude::*;
use serde_json::json;

/// The row `view.record` reports with the cursor on each drawn line of
/// the document, from the top down to its last line.
fn walk(csv: &str, width: u16) -> Vec<u64> {
    let (mut view, _tmp) = viewing_file("data.csv", csv, Size { width, height: 30 }, false);
    let mut rows = Vec::new();
    loop {
        let shown = ok(&mut view, "view.record", json!({"enabled": true}));
        rows.push(shown["row"].as_u64().unwrap());
        ok(&mut view, "view.record", json!({"enabled": false}));
        let before = ok(&mut view, "view.cursor", json!({}))["index"].clone();
        key(&mut view, "j");
        if ok(&mut view, "view.cursor", json!({}))["index"] == before {
            return rows;
        }
    }
}

fn deduped(mut rows: Vec<u64>) -> Vec<u64> {
    rows.dedup();
    rows
}

#[test]
fn each_drawn_row_reports_itself_and_the_rule_the_header() {
    let rows = walk("name,age\nann,31\nbob,47\ncy,52\n", 60);
    assert_eq!(rows, [0, 0, 1, 2, 3]);
}

#[test]
fn a_record_with_a_line_break_in_a_quoted_field_is_one_row() {
    let rows = walk("h1,h2\n\"a\nb\",x\nnext,y\n", 60);
    assert_eq!(rows, [0, 0, 1, 2]);
}

#[test]
fn a_blank_line_does_not_shift_the_rows_after_it() {
    let rows = walk("h1,h2\na,1\n\nb,2\nc,3\n", 60);
    assert_eq!(rows, [0, 0, 1, 2, 3]);
}

#[test]
fn a_record_of_only_empty_fields_is_its_own_row() {
    let rows = walk("h1,h2,h3\nx,y,z\n,,\nu,v,w\n", 60);
    assert_eq!(rows, [0, 0, 1, 2, 3]);
}

#[test]
fn every_line_of_a_wrapped_row_is_that_row() {
    let long = "word ".repeat(12);
    let csv = format!("alpha,beta,gamma\n{long},{long},{long}\nx,y,z\n");
    let rows = walk(&csv, 40);
    assert!(rows.len() > 4, "the long row wraps: {rows:?}");
    assert_eq!(deduped(rows), [0, 1, 2]);
}

fn field() -> impl Strategy<Value = String> {
    prop_oneof![
        "[a-z0-9]{0,6}",
        "[a-z]{1,3}".prop_map(|text| format!("\"{text}\nmore\"")),
        "[a-z]{1,3}".prop_map(|text| format!("\"{text}, \"\"q\"\"\"")),
    ]
}

fn record(columns: usize) -> impl Strategy<Value = String> {
    prop::collection::vec(field(), 2..=columns + 1).prop_map(|fields| fields.join(","))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    #[test]
    fn going_down_the_drawn_rows_reports_the_rows_in_order_each_once(
        records in prop::collection::vec((record(4), 0usize..3), 1..6),
        width in 20u16..100,
    ) {
        let mut csv = String::from("h1,h2,h3,h4\n");
        for (text, blanks) in &records {
            csv.push_str(text);
            csv.push('\n');
            csv.push_str(&"\n".repeat(*blanks));
        }
        let expected: Vec<u64> = (0..=records.len() as u64).collect();
        prop_assert_eq!(deduped(walk(&csv, width)), expected);
    }
}

#[test]
fn the_record_view_changes_nothing_but_the_record_shown() {
    let csv = "name,age\nann,31\nbob,47\n";
    let (mut view, _tmp) = viewing_file(
        "data.csv",
        csv,
        Size {
            width: 60,
            height: 12,
        },
        false,
    );
    key(&mut view, "j");
    key(&mut view, "j");
    key(&mut view, "j");
    let before = state(&mut view);
    ok(&mut view, "view.record", json!({"enabled": true}));
    let shown = screen(&mut view);
    assert!(shown.iter().any(|line| line.contains("bob")), "{shown:#?}");
    assert_eq!(
        status(&mut view),
        before["screen"]
            .as_array()
            .unwrap()
            .last()
            .unwrap()
            .as_str()
            .unwrap()
    );
    ok(&mut view, "view.record", json!({"enabled": false}));
    assert_eq!(state(&mut view), before);
}
