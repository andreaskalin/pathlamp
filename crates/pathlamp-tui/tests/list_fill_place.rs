//! The reader who moves in a list that is not complete stays on the
//! same entry when it is filled in: see `list_fill_common`. `zz.rs` is
//! open, so its entry is in the partial list, and in the complete one
//! it comes after those of `other.rs`.

mod list_fill_common;

use list_fill_common::*;
use serde_json::json;

/// Asks by `ask`, goes down one line with `j`, to the entry of
/// `zz.rs`, and waits for the index: the cursor is on the same text,
/// now on line 3, and `enter` goes where it did.
#[track_caller]
fn keeps_the_entry(ask: impl FnOnce(&mut Fixture), document: &str, entry: (&str, u64)) {
    let mut f = two_open();
    let before = f.history_len();
    ask(&mut f);
    f.keys(&["j"]);
    let shown = f.later("doc.text", json!({}));
    let at = f.later("session.info", json!({}));
    f.until_indexed();
    let partial = lines_of(&answered(&shown));
    assert_eq!(place_of(&answered(&at)).1, 2, "{partial:?}");
    let text = partial[1].clone();
    assert!(
        text.starts_with(&format!("zz.rs:{}:", entry.1)),
        "{partial:?}"
    );

    assert_eq!(f.current(), document);
    let lines = f.lines();
    assert_eq!(lines.len(), 3, "{lines:?}");
    assert_eq!(f.cursor_text(), text);
    assert_eq!(f.here().1, 3);
    assert_eq!(f.history_len(), before + 1);
    f.keys(&["enter"]);
    assert_eq!(f.here(), (entry.0.to_owned(), entry.1));
}

#[test]
fn the_cursor_stays_on_its_caller() {
    if !two_open().has_extents() {
        return;
    }
    keeps_the_entry(
        |f| f.command("sym.callers name=helper"),
        &list("callers", "helper"),
        ("zz.rs", 2),
    );
}

#[test]
fn the_cursor_stays_on_its_callee() {
    if !two_open().has_extents() {
        return;
    }
    keeps_the_entry(
        |f| f.command("sym.callees name=main"),
        &list("callees", "main"),
        ("zz.rs", 6),
    );
}

#[test]
fn the_cursor_stays_on_its_reference_typed_at_the_prompt() {
    keeps_the_entry(
        |f| f.command("sym.references name=helper"),
        &list("references", "helper"),
        ("zz.rs", 2),
    );
}

#[test]
fn the_cursor_stays_on_its_reference_asked_by_the_key() {
    keeps_the_entry(
        |f| f.keys(&["g", "r"]),
        &list("references", "helper"),
        ("zz.rs", 2),
    );
}

#[test]
fn the_cursor_stays_on_its_definition() {
    keeps_the_entry(
        |f| f.command("sym.definition name=main"),
        &list("definition", "main"),
        ("zz.rs", 5),
    );
}

/// The line of the notice is no entry, and is gone in the complete
/// list: the cursor keeps the line.
#[test]
fn a_cursor_on_the_notice_keeps_its_line() {
    let mut f = fixture();
    if !f.has_extents() {
        return;
    }
    f.command("sym.callers name=helper");
    f.keys(&["j"]);
    let at = f.later("session.info", json!({}));
    f.until_indexed();
    assert_eq!(place_of(&answered(&at)).1, 2);
    assert_lines(&f.lines(), &["main.rs:4:", "other.rs:2:"]);
    assert_eq!(f.here().1, 2);
}

/// In a list longer than the screen, the entry stays on its row too.
#[test]
fn the_entry_stays_on_its_row_of_the_screen() {
    let calls = |count: usize| format!("fn many() {{\n{}}}\n", "    helper();\n".repeat(count));
    let (other, zz) = (calls(5), calls(30));
    let mut f = build(
        &[("main.rs", MAIN_RS), ("other.rs", &other), ("zz.rs", &zz)],
        &["zz.rs"],
    );
    if !f.has_extents() {
        return;
    }
    f.command("sym.callers name=helper");
    f.keys(&["j"; 20]);
    let shown = f.later("doc.text", json!({}));
    let at = f.later("session.info", json!({}));
    let drawn = f.later("view.render", json!({}));
    f.until_indexed();
    let partial = lines_of(&answered(&shown));
    let line = usize::try_from(place_of(&answered(&at)).1).unwrap();
    assert_eq!(line, 21, "{partial:?}");
    let entry = partial[line - 1].clone();
    let place = &entry[..entry.find(": ").unwrap() + 1];
    let row = |rows: &[String]| rows.iter().position(|row| row.contains(place));
    let before: Vec<String> = answered(&drawn)["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row.as_str().unwrap().to_owned())
        .collect();
    let row_before = row(&before);
    assert!(row_before.is_some(), "{place} {before:?}");

    assert_eq!(f.lines().len(), 36);
    assert_eq!(f.cursor_text(), entry);
    let after = f.screen();
    assert_eq!(row(&after), row_before, "{before:?}\n{after:?}");
}
