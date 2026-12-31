//! The choice of a link by the keys of the three profiles.

mod less_links_common;
mod no_watch;

use less_links_common::*;
use serde_json::json;

const TAB: &str = "view.goto direction=next target=link";
const CLEAR: &str = "view.clear_link";

#[test]
fn in_less_esc_ends_the_choice_at_once() {
    let (mut view, _tmp) = less(THREE);
    assert_eq!(key(&mut view, "tab esc"), [TAB, CLEAR]);
    assert_eq!(key(&mut view, "enter"), [LINE_DOWN]);
}

#[test]
fn in_less_the_esc_sequences_run_after_it() {
    for (keys, ran) in [
        (
            "tab esc n",
            "view.goto direction=next target=result !view.no_result",
        ),
        ("tab esc u", "search.clear"),
        ("tab esc v", "view.column enabled=true"),
    ] {
        let (mut view, _tmp) = less(THREE);
        assert_eq!(key(&mut view, keys), [TAB, CLEAR, ran], "{keys}");
    }
}

/// Nothing is bound to `esc` and then these: each acts as itself.
#[test]
fn in_less_a_key_that_goes_on_with_no_sequence_acts_as_itself() {
    for (keys, ran) in [
        ("tab esc tab", vec![TAB, CLEAR, TAB]),
        ("tab esc enter", vec![TAB, CLEAR, LINE_DOWN]),
        ("esc j", vec![CLEAR, LINE_DOWN]),
        ("esc 5 j", vec![CLEAR, "view.scroll count=5 unit=line"]),
    ] {
        let (mut view, _tmp) = less(THREE);
        assert_eq!(key(&mut view, keys), ran, "{keys}");
    }
}

#[test]
fn in_less_tab_after_esc_chooses_a_link_at_the_first_press() {
    let (mut view, _tmp) = less(THREE);
    key(&mut view, "tab esc tab");
    follows(&mut view, "enter", "a.md");
}

/// The same, a key to a call.
#[test]
fn in_less_the_keys_may_come_one_at_a_time() {
    let (mut view, _tmp) = less(THREE);
    for k in ["tab", "esc", "tab"] {
        key(&mut view, k);
    }
    follows(&mut view, "enter", "a.md");
}

/// As before: `esc` takes back a count or a half-typed sequence, and two of
/// them take each other back.
#[test]
fn in_less_an_esc_that_takes_something_back_runs_nothing() {
    for keys in ["tab 5 esc", "tab m esc", "tab esc esc"] {
        let (mut view, _tmp) = less(THREE);
        let ran = key(&mut view, keys);
        let cleared = ran.iter().filter(|ran| *ran == CLEAR).count();
        assert_eq!(
            cleared,
            usize::from(keys == "tab esc esc"),
            "{keys}: {ran:?}"
        );
    }
}

/// `esc` is `search.clear` there: one press ends both.
#[test]
fn in_vi_and_emacs_esc_clears_the_highlight_and_the_choice() {
    for profile in ["vi", "emacs"] {
        let (mut view, _tmp) = opened("start.md", THREE, profile);
        ok(&mut view, "search.start", json!({"pattern": "p1"}));
        ok(&mut view, "search.accept", json!({}));
        assert_eq!(
            key(&mut view, "tab esc"),
            [TAB, "search.clear"],
            "{profile}"
        );
        let matches = ok(&mut view, "search.matches", json!({}));
        assert_eq!(matches["matches"], json!([]), "{profile}");
        dispatch(&mut view, "view.follow", json!({})).expect_err(profile);
    }
}
