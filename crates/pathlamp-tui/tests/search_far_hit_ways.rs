//! What else holds of a view that a search has scrolled sideways to its hit
//! (release 5, search-shows-a-far-hit): the way back to it, a document that
//! wraps and is chopped only while it is scrolled, and the row of the hit.

mod far_hit_common;
mod mouse_common;
mod mouse_select_common;

use far_hit_common::*;
use proptest::prelude::*;
use serde_json::json;

/// [`long_lines`] in a document that wraps.
fn wrapping() -> Doc {
    Doc {
        wraps: None,
        ..chopped(&long_lines())
    }
}

/// The session is told how the view is scrolled, so a jump leaves that.
#[test]
fn the_way_back_to_a_hit_shows_it_again() {
    for doc in documents() {
        for column in [false, true] {
            let mut reader = doc.clone().open();
            reader.ok("view.column", json!({ "enabled": column }));
            reader.type_in("/", "HIT1");
            reader.key("enter");
            reader.assert_shows(HITS[0], "entered");
            let sideways = reader.sideways();
            let path = reader.ok("doc.info", json!({}))["path"].clone();
            reader.ok("nav.goto", json!({ "path": path, "line": 50 }));
            reader.ok("nav.back", json!({}));
            reader.assert_shows(HITS[0], &format!("back, column {column}"));
            assert_eq!(reader.sideways(), sideways);
        }
    }
}

/// The lines wrap again at the left edge, and the hit is in other rows then.
#[test]
fn a_hit_at_the_left_edge_is_on_the_screen_once_the_lines_wrap_again() {
    for column in [false, true] {
        for typed in [false, true] {
            let mut reader = wrapping().open();
            reader.go_to(40);
            reader.ok("view.column", json!({ "enabled": column }));
            reader.scroll_to(100);
            if typed {
                reader.type_in("/", "HIT3");
            } else {
                reader.search("HIT3");
            }
            assert_eq!(reader.sideways(), 0);
            reader.assert_shows(HITS[2], &format!("column {column}, typed {typed}"));
        }
    }
}

/// The first letters have their hit at the left edge, where the lines wrap
/// again; one more is typed as if they had not been.
#[test]
fn a_letter_typed_after_the_lines_wrapped_starts_from_the_view_before_the_prompt() {
    let mut lines = vec!["abcdefghi ".repeat(30); 60];
    lines[20].replace_range(3..7, "HITx");
    lines[23].replace_range(110..114, "HITy");
    for column in [false, true] {
        let shown = |typed: &[&str]| {
            let mut reader = Doc {
                wraps: None,
                ..chopped(&(lines.join("\n") + "\n"))
            }
            .open();
            reader.go_to(19);
            reader.ok("view.column", json!({ "enabled": column }));
            reader.scroll_to(98);
            reader.key("/");
            typed.iter().for_each(|text| reader.type_more(text));
            reader.assert_shows("HITy", &format!("column {column}, {typed:?}"));
            reader.shown()
        };
        assert_eq!(shown(&["HIT", "y"]), shown(&["HITy"]), "column {column}");
    }
}

/// The pane fits each name in its row, whatever it is scrolled to.
#[test]
fn a_hit_in_the_directory_pane_does_not_scroll_it() {
    let mut reader = wrapping().open();
    let path = reader.ok("doc.info", json!({}))["path"].clone();
    let dir = std::path::Path::new(path.as_str().unwrap())
        .parent()
        .unwrap()
        .to_owned();
    let name = format!("{}{}.txt", "n".repeat(60), HITS[0]);
    std::fs::write(dir.join(name), "").unwrap();
    reader.ok("pane.toggle", json!({ "name": "dir" }));
    reader.ok("dir.open", json!({ "path": dir }));
    reader.search(HITS[0]);
    let kind = reader.ok("doc.info", json!({}))["kind"].clone();
    assert_eq!(kind, json!("directory"), "the premise");
    assert_eq!(reader.sideways(), 0);
}

/// Before the view has followed a step to a result, another command goes
/// elsewhere: that is no jump from the results.
#[test]
fn a_goto_after_a_step_to_a_result_does_not_scroll_sideways() {
    let mut reader = csv("wide.csv", &cells()).open();
    let path = reader.ok("doc.info", json!({}))["path"].clone();
    let dir = std::path::Path::new(path.as_str().unwrap())
        .parent()
        .unwrap()
        .to_owned();
    let bus = reader.view.session_mut().registry().bus();
    let finished = bus.subscribe_in_process("search.finished");
    let params = json!({ "pattern": PATTERN, "mode": "regex", "path": dir });
    reader.ok("search.tree", params);
    while finished.try_recv().is_err() {
        reader.view.turn().unwrap();
    }
    reader.ok("doc.open", json!({ "path": path }));
    let session = reader.view.session_mut();
    let next = json!({ "target": "result", "direction": "next" });
    session.dispatch("view.goto", next).unwrap();
    let far = json!({ "path": path, "line": 20, "col": 1500 });
    session.dispatch("nav.goto", far).unwrap();
    // The view follows after a command.
    reader.ok("view.info", json!({}));
    assert_eq!(reader.sideways(), 0);
}

/// The search is at `hit` and all of it is seen, at an edge too: the reader may
/// have scrolled there.
#[track_caller]
fn assert_whole(reader: &mut Reader, hit: &str, what: &str) {
    assert_eq!(Some(reader.at()), reader.doc.text.find(hit), "{what}");
    let (shown, sideways) = (reader.column_of(hit), reader.sideways());
    let rows = reader.body();
    assert!(shown.is_some(), "{what}: no {hit} at {sideways}: {rows:#?}");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(60))]

    /// Whatever was typed, searched for and scrolled before.
    #[test]
    fn every_hit_of_a_walk_is_shown(
        which in 0..5usize,
        steps in prop::collection::vec((0..8u8, 0..260usize), 1..14),
    ) {
        let doc = documents().into_iter().chain([wrapping()]).nth(which).unwrap();
        let name = doc.name;
        let mut reader = doc.open();
        // Accepted, so `n` has a pattern after an escape.
        reader.type_in("/", PATTERN);
        reader.key("enter");
        for (i, (step, n)) in steps.iter().enumerate() {
            let mut hit = None;
            match step {
                0 => { reader.ok("view.hscroll", json!({ "offset": n })); }
                1 => reader.go_to(n % 60 + 1),
                2 => { reader.ok("view.column", json!({ "enabled": n % 2 == 0 })); }
                3 | 4 => {
                    reader.key(if *step == 3 { "n" } else { "N" });
                    let at = reader.at();
                    hit = HITS.into_iter().find(|hit| reader.doc.text.find(hit) == Some(at));
                    prop_assert!(hit.is_some(), "{name}, step {i}");
                }
                5 | 6 => {
                    let before = reader.shown();
                    for typed in [n % 3, n / 3 % 3] {
                        reader.type_in("/", HITS[typed]);
                        let what = format!("{name}, step {i}, typed");
                        assert_whole(&mut reader, HITS[typed], &what);
                        reader.key("esc");
                        prop_assert_eq!(&reader.shown(), &before, "{}, escaped", what);
                    }
                    if *step == 6 {
                        reader.type_in("/", HITS[n % 3]);
                        reader.key("enter");
                        hit = Some(HITS[n % 3]);
                    }
                }
                _ => { reader.ok("view.scroll", json!({ "unit": "line", "count": n % 9 })); }
            }
            if let Some(hit) = hit {
                assert_whole(&mut reader, hit, &format!("{name}, step {i}"));
            }
        }
    }
}
