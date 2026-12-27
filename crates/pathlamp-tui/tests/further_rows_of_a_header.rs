//! The further rows of a header with one wide cell before many short columns
//! are rows of the header, not the rule under it: the viewer tells the rule by
//! the class of its last run (release 5, wide-cell-beside-many-columns).
//!
//! A row selected as a whole is what it draws, also the header's last one,
//! whose text is in the middle of the header's source line.

mod mouse_common;
mod mouse_select_common;

use mouse_select_common::*;
use serde_json::json;

/// 600 words, `w000` to `w599`, before 40 short names over 250 records.
fn text() -> String {
    let words: Vec<String> = (0..600).map(|i| format!("w{i:03}")).collect();
    let names: String = (0..40).map(|i| format!(",n{i}")).collect();
    format!("{}{names}\n{}", words.join(" "), "x\n".repeat(250))
}

#[test]
fn guard_a_further_row_of_a_header_is_selected_from_its_first_word_to_its_last() {
    let text = text();
    let (mut view, _dir) = selecting(&text, "t.csv", 100, 30);
    let path = ok(&mut view, "doc.info", json!({}))["path"].clone();
    for word in ["w300", "w599"] {
        let col = text.find(word).unwrap() + 1;
        ok(
            &mut view,
            "nav.goto",
            json!({"path": path, "line": 1, "col": col}),
        );
        key(&mut view, "V");
        let got = selected(&mut view).unwrap();
        // Neither the first row nor the names, which are drawn on it.
        assert!(got.contains(word), "{word}: {got}");
        assert!(!got.contains("w000") && !got.contains(','), "{word}: {got}");
        ok(&mut view, "view.column", json!({"enabled": false}));
    }
}
