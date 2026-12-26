//! A list that was asked for while the project is indexed, and that
//! the reader has left before the index is ready, is not brought to the
//! front, and the history gets no entry: see `list_fill_common`.

mod list_fill_common;

use list_fill_common::*;
use serde_json::{Value, json};

/// The four commands, each with a name that lists something of the
/// open documents, and the document of its list.
const ASKS: [(&str, &str); 4] = [
    ("sym.callers name=helper", "results:sym.callers:helper"),
    ("sym.callees name=main", "results:sym.callees:main"),
    (
        "sym.references name=helper",
        "results:sym.references:helper",
    ),
    ("sym.definition name=main", "results:sym.definition:main"),
];

/// Where a history answer stands: how many entries, and at which.
fn stands(history: &Value) -> (usize, u64) {
    (
        history["entries"].as_array().unwrap().len(),
        history["index"].as_u64().unwrap(),
    )
}

/// Asks each of the four at the `:` prompt, leaves the list by `leave`,
/// and waits for the index: the document current before the index was
/// ready is current still, at the same line, and the history is as it
/// was.
#[track_caller]
fn stays_left(leave: impl Fn(&mut Fixture)) {
    for (ask, list) in ASKS {
        let mut f = two_open();
        f.command(ask);
        let asked = f.later("doc.info", json!({}));
        leave(&mut f);
        let info = f.later("doc.info", json!({}));
        let at = f.later("session.info", json!({}));
        let history = f.later("nav.history", json!({}));
        f.until_indexed();
        assert_eq!(answered(&asked)["path"], list, "{ask}");
        let left_for = answered(&info)["path"].clone();
        assert_ne!(left_for, list, "{ask}");
        assert_eq!(json!(f.current()), left_for, "{ask}");
        assert_eq!(f.here(), place_of(&answered(&at)), "{ask}");
        let after = ok(&mut f.view, "nav.history", json!({}));
        assert_eq!(stands(&after), stands(&answered(&history)), "{ask}");
    }
}

#[test]
fn a_document_the_reader_opened_stays_in_front() {
    stays_left(|f| {
        let path = f.dir.join("other.rs");
        f.command(&format!("doc.open path={}", path.display()));
    });
}

#[test]
fn a_document_a_script_opened_stays_in_front() {
    stays_left(|f| {
        let path = f.dir.join("other.rs");
        f.later("doc.open", json!({"path": path.to_str().unwrap()}));
    });
}

#[test]
fn going_back_is_not_undone() {
    stays_left(|f| f.command("nav.back"));
}

#[test]
fn going_back_after_moving_in_the_list_is_not_undone() {
    stays_left(|f| {
        f.keys(&["j"]);
        f.command("nav.back");
    });
}

#[test]
fn a_project_search_stays_in_front() {
    stays_left(|f| f.command("search.tree pattern=leaf"));
}

#[test]
fn a_list_of_another_name_a_script_asked_for_stays_in_front() {
    stays_left(|f| {
        f.later("sym.references", json!({"name": "leaf"}));
    });
}

/// A prompt the reader has open when the index is ready stays open,
/// with what was typed, on the list it was opened on.
#[test]
fn an_open_prompt_is_left_alone() {
    for opens in [":", "/"] {
        for (ask, list) in ASKS {
            let mut f = two_open();
            let before = f.history_len();
            f.command(ask);
            f.keys(&[opens]);
            f.typed("ab");
            f.until_indexed();
            let typed = format!("{opens}ab");
            let screen = f.screen();
            assert!(
                screen
                    .iter()
                    .any(|row| row.trim_start().starts_with(&typed)),
                "{ask} {typed}: {screen:?}"
            );
            assert_eq!(f.current(), list, "{ask} {typed}");
            assert_eq!(f.history_len(), before + 1, "{ask} {typed}");
        }
    }
}

#[test]
fn a_list_asked_by_a_bound_key_and_left_stays_left() {
    let mut f = two_open();
    f.bind("sym.callers name=helper");
    f.keys(&["z"]);
    f.command("nav.back");
    let history = f.later("nav.history", json!({}));
    f.until_indexed();
    assert_eq!(f.here(), ("main.rs".to_owned(), 4));
    let after = ok(&mut f.view, "nav.history", json!({}));
    assert_eq!(stands(&after), stands(&answered(&history)));
}

#[test]
fn an_entry_followed_from_the_partial_list_keeps_the_reader() {
    let mut f = two_open();
    f.command("sym.references name=helper");
    f.keys(&["j", "enter"]);
    let at = f.later("session.info", json!({}));
    let history = f.later("nav.history", json!({}));
    f.until_indexed();
    assert_eq!(place_of(&answered(&at)), ("zz.rs".to_owned(), 2));
    assert_eq!(f.here(), ("zz.rs".to_owned(), 2));
    let after = ok(&mut f.view, "nav.history", json!({}));
    assert_eq!(stands(&after), stands(&answered(&history)));
}
