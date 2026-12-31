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

/// A viewer in `profile` with `esc b` bound by the reader in `context`, and
/// with something selected in the context `select`.
fn with_own_sequence(profile: &str, context: &str) -> (pathlamp_tui::EventLoop, tempfile::TempDir) {
    let config = format!("[keys.{context}]\n\"esc b\" = \"view.redraw\"\n");
    let (mut view, tmp) = configured(THREE, profile, &config);
    if context == "select" {
        select_text(&mut view, 7);
    }
    (view, tmp)
}

/// Where no built-in binding begins a sequence with `esc`, a reader's own
/// does as before: it waits the key timeout, and `esc` does not run first
/// and change what the next key finds.
#[test]
fn a_readers_own_esc_sequence_works_where_esc_changes_the_context() {
    for (profile, context, before) in [
        ("vi", "select", ""),
        ("less", "select", ""),
        ("vi", "cursor", "v"),
        ("vi", "toc", "t"),
    ] {
        let (mut view, _tmp) = with_own_sequence(profile, context);
        let ran = key(&mut view, &format!("{before} esc b"));
        assert_eq!(
            ran.last().map(String::as_str),
            Some("view.redraw"),
            "{profile}, {context}: {ran:?}"
        );
    }
}

/// In a prompt and in the hints a sequence of the reader's own is dropped
/// between its keys, whatever it begins with; `esc` does not run for that.
#[test]
fn in_a_prompt_and_the_hints_esc_waits_too() {
    for (context, before) in [("prompt", ": a b"), ("hints", "f")] {
        let (mut view, _tmp) = with_own_sequence("vi", context);
        let ran = key(&mut view, &format!("{before} esc b"));
        let gave_up = |ran: &&String| ran.ends_with(".abort") || ran.ends_with(".cancel");
        assert_eq!(ran.iter().find(gave_up), None, "{context}: {ran:?}");
    }
}

/// Alone there it still runs, when the timeout is over.
#[test]
fn beside_a_readers_own_sequence_a_lone_esc_waits_for_the_timeout() {
    let (mut view, _tmp) = with_own_sequence("vi", "select");
    let fed = ok(&mut view, "keys.feed", json!({"keys": "esc"}));
    assert_eq!(fed["dispatched"], json!([]));
    let (mut view, _tmp) = with_own_sequence("vi", "select");
    assert_eq!(key(&mut view, "esc"), ["sel.clear"]);
}

/// In less's document built-in bindings begin sequences with it.
#[test]
fn in_less_a_readers_own_sequence_leaves_esc_running_at_once() {
    let config = "[keys.document]\n\"esc x\" = \"view.redraw\"\n";
    let (mut view, _tmp) = configured(THREE, "less", config);
    let fed = ok(&mut view, "keys.feed", json!({"keys": "esc"}));
    assert_eq!(fed["dispatched"][0]["command"], CLEAR);
    assert_eq!(key(&mut view, "x"), ["view.redraw"]);
}

/// Off the screen the link chosen is none to follow, as in a list; the
/// choice stays, and is followed when the wheel has brought it back.
#[test]
fn a_chosen_link_off_the_screen_is_not_followed_in_any_profile() {
    for profile in ["vi", "emacs", "less"] {
        let (mut view, _tmp) = opened("start.md", AT_THE_TOP, profile);
        key(&mut view, "tab");
        wheel_to_top(&mut view, 6);
        assert!(!body(&mut view).contains('a'), "premise: off the screen");
        let error = dispatch(&mut view, "view.follow", json!({})).expect_err(profile);
        assert_eq!(error["data"]["kind"], "view.no_link", "{profile}: {error}");
        assert_eq!(current(&mut view), "start.md", "{profile}");
        wheel_to_top(&mut view, 0);
        follows(&mut view, "enter", "a.md");
    }
}
