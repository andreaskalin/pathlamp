//! A row selected as a whole is what the row draws, also in a record of two
//! long fields beside each other, each of several source lines: no row above
//! or below adds the rest of its source line.

mod further_rows_common;
mod mouse_common;
mod mouse_select_common;

use further_rows_common::*;
use mouse_select_common::*;
use serde_json::json;

/// Four words a line, `a000` on, and as many lines as `words` has fours.
fn field(name: char, words: usize) -> String {
    let word = |i: usize| {
        let end = if i % 4 == 3 { "\n" } else { " " };
        format!("{name}{i:03}{end}")
    };
    let field: String = (0..words).map(word).collect();
    field.trim_end().to_owned()
}

fn text() -> String {
    let (left, right) = (field('a', 48), field('b', 48));
    format!("k,wide\n\"{left}\",\"{right}\"\nz,last\n")
}

/// `text` with a space for each line break in the two fields.
fn one_line(text: &str) -> String {
    let line = text.replace('\n', " ");
    line.replacen("wide ", "wide\n", 1)
        .replacen(" z,last ", "\nz,last\n", 1)
}

#[test]
fn a_row_selected_is_from_its_first_word_to_its_last() {
    let text = text();
    for text in [one_line(&text), text] {
        let (mut view, _dir) = wrapped("t.csv", &text);
        down_to(&mut view, "b000");
        for _ in 0..6 {
            key(&mut view, "j");
            let at = screen_row(&mut view) + 1;
            let row = screen(&mut view)[at].clone();
            let drawn: Vec<&str> = row.split([' ', '│']).filter(|w| !w.is_empty()).collect();
            press(&mut view, "V");
            let got = selected(&mut view).unwrap();
            let got = got.trim_end();
            assert!(got.starts_with(drawn[0]), "{row}: {got}");
            assert!(got.ends_with(drawn[drawn.len() - 1]), "{row}: {got}");
            ok(&mut view, "view.column", json!({"enabled": false}));
        }
    }
}
