//! The record view of a table on the last screen of a long markdown
//! document shows the row under the cursor as today's view shows it (the
//! oracle, which lays out the whole document), and the window stays
//! within the bound.

use serde_json::json;

use super::property::{oracle_dispatch, oracle_viewing};
use super::{SIZE, assert_bounded, ok, rows, temp_file, viewing};

/// The screen of the oracle's client as text, one string per row.
fn oracle_rows(view: &mut super::oracle::EventLoop) -> Vec<String> {
    oracle_dispatch(view, "view.render", json!({})).unwrap()["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row.as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn the_record_view_on_the_last_screen_of_a_long_document_shows_the_row_as_before() {
    let mut text = String::new();
    for i in 1..=3_000 {
        text.push_str(&format!(
            "## Section {i}\n\nParagraph {i} of the document.\n\n"
        ));
    }
    text.push_str("| name | value | note |\n|---|---|---|\n");
    for (name, value) in [("alpha", "one"), ("beta", "two"), ("gamma", "three")] {
        text.push_str(&format!("| {name} | {value} | the {name} row |\n"));
    }
    let lines = text.lines().count();
    let (_tmp, path) = temp_file("record.md", &text);
    let (mut view, _) = viewing(&path, SIZE, false);
    let mut whole = oracle_viewing(&path, SIZE);
    // The cursor on the `beta` row, the last but one line.
    for (method, params) in [
        ("view.cursor", json!({"line": lines - 1})),
        ("view.record", json!({"enabled": true})),
    ] {
        let what = format!("{method} {params}");
        let got = ok(&mut view, method, params.clone());
        let want = oracle_dispatch(&mut whole, method, params).unwrap();
        assert_eq!(got, want, "{what}: the result");
        assert_bounded(&mut view, SIZE.height, &what);
        assert_eq!(
            rows(&mut view),
            oracle_rows(&mut whole),
            "{what}: the screen"
        );
    }
    let shown = rows(&mut view);
    assert!(
        shown.iter().any(|row| row.contains("beta"))
            && !shown.iter().any(|row| row.contains("alpha")),
        "the record view shows the beta row: {shown:#?}"
    );
}
