//! The help is a document like the others: what the mouse selects in it,
//! the profile's copy key copies and `esc` ends.

mod mouse_common;
mod mouse_select_common;

use mouse_select_common::*;
use pathlamp_tui::EventLoop;
use serde_json::{Value, json};
use tempfile::TempDir;

const PROFILES: [&str; 3] = ["vi", "less", "emacs"];

/// The profiles' keys that copy a selection.
const COPY_KEYS: [(&str, &str); 4] = [
    ("vi", "y"),
    ("less", "y"),
    ("emacs", "y"),
    ("emacs", "alt-w"),
];

/// A viewer in `profile` on the help, five lines down.
fn helped(profile: &str) -> (EventLoop, TempDir) {
    let (mut view, tmp) = selecting_wide("one\ntwo\n", "a.txt");
    ok(&mut view, "keys.profile", json!({ "name": profile }));
    ok(&mut view, "help.open", json!({}));
    ok(
        &mut view,
        "view.scroll",
        json!({ "unit": "line", "count": 5 }),
    );
    assert!(in_help(&mut view));
    (view, tmp)
}

fn in_help(view: &mut EventLoop) -> bool {
    ok(view, "doc.info", json!({}))["kind"] == "help"
}

/// Drags over the first word of four letters or more below the first two
/// rows of the document; the word.
fn drag_word(view: &mut EventLoop) -> String {
    let rows = screen(view);
    let (row, word) = rows
        .iter()
        .enumerate()
        .skip(3)
        .take(8)
        .find_map(|(row, line)| {
            let mut words = line.split(|c: char| !c.is_ascii_alphabetic());
            let word = words.find(|word| word.len() >= 4)?;
            Some((row, word.to_owned()))
        })
        .expect("a word in the help");
    let byte = rows[row].find(&word).unwrap();
    let col = u16::try_from(rows[row][..byte].chars().count() + 1).unwrap();
    let row = u16::try_from(row + 1).unwrap();
    let end = col + u16::try_from(word.len() - 1).unwrap();
    drag(view, (col, row), (end, row));
    assert_eq!(selected(view).as_deref(), Some(word.as_str()));
    word
}

/// The commands `keys` ran.
fn ran(view: &mut EventLoop, keys: &str) -> Vec<String> {
    let fed = ok(view, "keys.feed", json!({ "keys": keys }));
    fed["dispatched"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["command"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn the_copy_key_copies_a_selection_in_the_help_which_stands_still() {
    for (profile, copy) in COPY_KEYS {
        let (mut view, _tmp) = helped(profile);
        let word = drag_word(&mut view);
        let before = top(&mut view);

        key(&mut view, copy);

        assert_eq!(copied(), [word], "{profile} {copy}");
        assert_eq!(top(&mut view), before, "{profile} {copy}");
        assert!(in_help(&mut view), "{profile} {copy}");
        assert_eq!(selected(&mut view), None, "{profile} {copy}");
    }
}

#[test]
fn esc_ends_the_selection_first_and_then_does_as_without_one() {
    for profile in PROFILES {
        let (mut plain, _tmp) = helped(profile);
        let without = ran(&mut plain, "esc");

        let (mut view, _tmp) = helped(profile);
        drag_word(&mut view);
        let before = top(&mut view);
        assert_eq!(ran(&mut view, "esc"), ["sel.clear"], "{profile}");
        assert_eq!(selected(&mut view), None, "{profile}");
        assert!(in_help(&mut view), "{profile}");
        assert_eq!(top(&mut view), before, "{profile}");

        assert_eq!(ran(&mut view, "esc"), without, "{profile}");
        assert!(in_help(&mut view), "{profile}");
    }
}

#[test]
fn guard_the_keys_that_leave_the_help_leave_it_with_and_without_a_selection() {
    let keys = [
        ("vi", "q"),
        ("vi", "g ?"),
        ("vi", "f1"),
        ("less", "q"),
        ("less", "h"),
        ("less", "H"),
        ("emacs", "q"),
        ("emacs", "f1"),
    ];
    for (profile, leave) in keys {
        for select in [false, true] {
            let (mut view, _tmp) = helped(profile);
            if select {
                drag_word(&mut view);
            }
            let fed: Value = json!(ran(&mut view, leave));
            assert_eq!(fed, json!(["nav.back"]), "{profile} {leave} {select}");
            assert!(!in_help(&mut view), "{profile} {leave} {select}");
        }
    }
}

#[test]
fn guard_without_a_selection_the_copy_key_is_the_helps_own() {
    let (mut view, _tmp) = helped("less");
    let before = top(&mut view);
    key(&mut view, "y");
    assert_eq!(top(&mut view), before - 1);
    assert!(copied().is_empty());
}

/// `select` over the help falls through to the help: else `q` would close
/// the viewer, and `h` and `g ?` would open the help once more.
#[test]
fn with_a_selection_q_h_and_g_question_mark_are_the_helps_still() {
    for profile in PROFILES {
        for leave in ["q", "h", "g ?"] {
            let (mut plain, _tmp) = helped(profile);
            let without = ran(&mut plain, leave);
            let stays = in_help(&mut plain);

            let (mut view, _tmp) = helped(profile);
            let word = drag_word(&mut view);
            key(&mut view, "y");
            assert_eq!(copied(), [word], "{profile}: the selection's keys");
            let (mut view, _tmp) = helped(profile);
            drag_word(&mut view);
            let with = ran(&mut view, leave);

            assert_eq!(with, without, "{profile} {leave}");
            assert!(!with.contains(&"session.close".to_owned()), "{profile}");
            assert_eq!(in_help(&mut view), stays, "{profile} {leave}");
        }
    }
}

/// The wheel leaves the selection where it is, as in a document.
#[test]
fn a_selection_in_the_help_is_copied_after_the_wheel_scrolled_from_it() {
    for (profile, copy) in COPY_KEYS {
        let (mut view, _tmp) = helped(profile);
        let word = drag_word(&mut view);
        for _ in 0..3 {
            wheel(&mut view, true, 1, 3);
        }
        assert_eq!(selected(&mut view).as_deref(), Some(word.as_str()));

        key(&mut view, copy);

        assert_eq!(copied(), [word], "{profile} {copy}");
        assert!(in_help(&mut view), "{profile} {copy}");
        assert_eq!(selected(&mut view), None, "{profile} {copy}");
    }
}
