//! The cursor mode's keys in the three shipped profiles: `v` (`esc v`
//! in less) enters it, the motions move the column cursor, `v` or
//! `space` anchors, `y` or `enter` copies and leaves, `esc` or `q`
//! leaves; outside it the keys are the document's. What the commands do
//! is in `cursor_mode.rs`.

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;

use column_motions_common::*;
use mouse_select_common::*;
use pathlamp_tui::EventLoop;
use serde_json::{Value, json};

/// The fixture line of the story: seven words and a digit.
const LINE: &str = "one two three four five six 7 seven\nsecond line\n";

fn line() -> (EventLoop, tempfile::TempDir) {
    selecting_wide(LINE, "doc.txt")
}

fn profile(view: &mut EventLoop, name: &str) {
    ok(view, "keys.profile", json!({ "name": name }));
}

/// Types `keys`, a key at a time as a terminal sends them.
fn keys(view: &mut EventLoop, keys: &str) {
    for notation in keys.split(' ') {
        key(view, notation);
    }
}

/// Feeds `keys` and returns the command strings that ran, as the
/// profiles write them (`keys.feed` writes the parameters in its own
/// order); a sequence left pending is let time out.
fn ran(view: &mut EventLoop, keys: &str) -> Vec<String> {
    let fed = ok(view, "keys.feed", json!({ "keys": keys, "wait": true }));
    let dispatched = fed["dispatched"].as_array().unwrap();
    let written = |command: &str| {
        let wanted: Vec<&str> = command.split(' ').collect();
        MODE_KEYS
            .iter()
            .map(|(_, bound)| *bound)
            .find(|bound| {
                let mut words: Vec<&str> = bound.split(' ').collect();
                words.sort_unstable();
                let mut wanted = wanted.clone();
                wanted.sort_unstable();
                words == wanted
            })
            .unwrap_or(command)
            .to_owned()
    };
    dispatched
        .iter()
        .map(|d| written(d["command"].as_str().unwrap()))
        .collect()
}

/// The column the cursor is on once `typed` was typed.
fn at(view: &mut EventLoop, typed: &str) -> usize {
    keys(view, typed);
    here(view).1
}

fn column_is_on(view: &mut EventLoop) -> bool {
    report(view).get("col").is_some()
}

/// The keys the mode has in every profile, as `keys.effective` writes
/// them; less has them without the two till motions.
const MODE_KEYS: [(&str, &str); 22] = [
    ("$", "view.goto target=line_end"),
    ("0", "view.goto target=line_start"),
    (
        "F <char>",
        "view.goto target=find value={char} direction=prev",
    ),
    (
        "T <char>",
        "view.goto target=till value={char} direction=prev",
    ),
    ("V", "sel.start mode=line"),
    ("b", "view.goto target=word direction=prev"),
    ("down", "view.goto target=row direction=next"),
    ("e", "view.goto target=word_end direction=next"),
    ("enter", "sel.yank target=selection"),
    ("esc", "view.column enabled=false"),
    (
        "f <char>",
        "view.goto target=find value={char} direction=next",
    ),
    ("h", "view.goto target=char direction=prev"),
    ("j", "view.goto target=row direction=next"),
    ("k", "view.goto target=row direction=prev"),
    ("l", "view.goto target=char direction=next"),
    ("q", "view.column enabled=false"),
    ("space", "sel.start mode=char"),
    (
        "t <char>",
        "view.goto target=till value={char} direction=next",
    ),
    ("up", "view.goto target=row direction=prev"),
    ("v", "sel.start mode=char"),
    ("w", "view.goto target=word direction=next"),
    ("y", "sel.yank target=selection"),
];

/// The bindings the `cursor` context holds itself, as `(keys, command)`.
fn own_keys(view: &mut EventLoop) -> Vec<(String, String)> {
    let listed = ok(view, "keys.effective", json!({ "context": "cursor" }));
    listed["bindings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|b| b["context"] == "cursor")
        .map(|b| {
            (
                b["keys"].as_str().unwrap().to_owned(),
                b["command"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

fn sorted(mut keys: Vec<(String, String)>) -> Vec<(String, String)> {
    keys.sort();
    keys
}

fn mode_keys(more: &[(&str, &str)]) -> Vec<(String, String)> {
    sorted(
        MODE_KEYS
            .iter()
            .chain(more)
            .map(|(keys, command)| ((*keys).to_owned(), (*command).to_owned()))
            .collect(),
    )
}

// ---- entering, and the keys -------------------------------------------

#[test]
fn v_turns_the_column_on_in_vi_and_emacs_and_esc_v_in_less() {
    for (name, entry) in [("vi", "v"), ("emacs", "v"), ("less", "esc v")] {
        let (mut view, _tmp) = line();
        profile(&mut view, name);
        assert!(!column_is_on(&mut view));

        let fed = ok(&mut view, "keys.feed", json!({ "keys": entry }));

        // In less the lone `esc` has run too, before the sequence.
        let dispatched = fed["dispatched"].as_array().unwrap();
        let before = usize::from(name == "less");
        assert_eq!(dispatched.len(), before + 1, "{name}: {fed}");
        let entered = &dispatched[before];
        assert_eq!(entered["command"], "view.column enabled=true");
        assert_eq!(entered["result"]["enabled"], true, "{name}");
        assert_eq!(here(&mut view), (1, 1), "{name}");
    }
}

#[test]
fn shift_v_in_the_document_enters_the_mode_with_the_cursor_s_row_selected() {
    for name in ["vi", "emacs"] {
        let (mut view, _tmp) = line();
        profile(&mut view, name);
        assert_eq!(ran(&mut view, "V"), ["sel.start mode=line"]);
        // `sel.start` turns the column cursor on (P48).
        assert!(column_is_on(&mut view));
        assert_eq!(here(&mut view), (1, 1), "{name}");
        assert_eq!(selected(&mut view).as_deref(), Some(&LINE[..36]));
        // The context is `cursor`: `w` is the mode's motion, `j` its row.
        assert_eq!(
            ran(&mut view, "w"),
            ["view.goto target=word direction=next"]
        );
        assert_eq!(ran(&mut view, "j"), ["view.goto target=row direction=next"]);
        assert_eq!(selected(&mut view).as_deref(), Some(LINE), "{name}");
        assert_eq!(ran(&mut view, "esc"), ["view.column enabled=false"]);
        assert!(!column_is_on(&mut view), "{name}");
        assert_eq!(selected(&mut view), None, "{name}");
    }
}

#[test]
fn the_cursor_context_lists_the_modes_keys_in_every_profile() {
    let (mut view, _tmp) = line();
    assert_eq!(sorted(own_keys(&mut view)), mode_keys(&[]));

    // less has no till motion: `t` and `T` are its tag keys.
    profile(&mut view, "less");
    let without_till: Vec<_> = mode_keys(&[
        ("ctrl-e", "view.goto target=row direction=next"),
        ("ctrl-y", "view.goto target=row direction=prev"),
    ])
    .into_iter()
    .filter(|(_, command)| !command.contains("target=till"))
    .collect();
    assert_eq!(sorted(own_keys(&mut view)), without_till);

    profile(&mut view, "emacs");
    assert_eq!(
        sorted(own_keys(&mut view)),
        mode_keys(&[
            ("alt-b", "view.goto target=word direction=prev"),
            ("alt-f", "view.goto target=word direction=next"),
            ("alt-w", "sel.yank target=selection"),
            ("ctrl-a", "view.goto target=line_start"),
            ("ctrl-b", "view.goto target=char direction=prev"),
            ("ctrl-e", "view.goto target=line_end"),
            ("ctrl-f", "view.goto target=char direction=next"),
            ("ctrl-n", "view.goto target=row direction=next"),
            ("ctrl-p", "view.goto target=row direction=prev"),
            ("ctrl-space", "sel.start mode=char"),
        ])
    );
}

#[test]
fn w_moves_the_cursor_in_the_mode_and_is_the_next_pane_again_after_esc() {
    for (name, entry) in [("vi", "v"), ("emacs", "v"), ("less", "esc v")] {
        let (mut view, _tmp) = line();
        profile(&mut view, name);
        let outside = ran(&mut view, "w");
        ran(&mut view, entry);

        assert_eq!(
            ran(&mut view, "w"),
            ["view.goto target=word direction=next"],
            "{name}"
        );
        assert_eq!(here(&mut view), (1, 5), "{name}");

        assert_eq!(ran(&mut view, "esc"), ["view.column enabled=false"]);
        assert!(!column_is_on(&mut view), "{name}");
        assert_eq!(ran(&mut view, "w"), outside, "{name}");
    }
    let (mut view, _tmp) = line();
    assert_eq!(ran(&mut view, "w"), ["pane.focus direction=next"]);
}

#[test]
fn the_motion_keys_move_the_column_cursor() {
    let (mut view, _tmp) = line();
    keys(&mut view, "v");
    assert_eq!(at(&mut view, "l"), 2);
    assert_eq!(at(&mut view, "h"), 1);
    assert_eq!(at(&mut view, "w"), 5);
    assert_eq!(at(&mut view, "e"), 7);
    assert_eq!(at(&mut view, "b"), 5);
    assert_eq!(at(&mut view, "$"), 35);
    assert_eq!(at(&mut view, "0"), 1);
    assert_eq!(at(&mut view, "f r"), 11);
    assert_eq!(at(&mut view, "t r"), 17);
    assert_eq!(at(&mut view, "F t"), 9);
    assert_eq!(at(&mut view, "T o"), 8);
    assert_eq!(at(&mut view, "3 w"), 20);
    assert_eq!(at(&mut view, "2 f e"), 32);
    keys(&mut view, "j");
    assert_eq!(here(&mut view), (2, 11), "the document's line motion");
    keys(&mut view, "k");
    assert_eq!(here(&mut view), (1, 32), "and back to the column it had");
}

#[test]
fn zero_is_the_line_start_unless_a_count_is_being_typed() {
    let (mut view, _tmp) = line();
    keys(&mut view, "v w w");
    assert_eq!(here(&mut view), (1, 9));

    keys(&mut view, "0");
    assert_eq!(here(&mut view), (1, 1));

    keys(&mut view, "1 0 l");
    assert_eq!(here(&mut view), (1, 11), "ten characters on");
}

#[test]
fn a_digit_typed_after_f_is_found_and_starts_no_count() {
    let (mut view, _tmp) = line();
    keys(&mut view, "v f 7");
    assert_eq!(here(&mut view), (1, 29));
    keys(&mut view, "h");
    assert_eq!(
        here(&mut view),
        (1, 28),
        "one step: no count of 7 is pending"
    );
}

// ---- anchor, extend, copy ---------------------------------------------

#[test]
fn v_w_w_v_e_e_e_y_copies_three_words_from_the_third_and_leaves_the_mode() {
    for (name, entry) in [("vi", "v"), ("emacs", "v"), ("less", "esc v")] {
        let (mut view, _tmp) = line();
        profile(&mut view, name);
        keys(&mut view, entry);

        keys(&mut view, "w w v e e e");
        assert_eq!(
            selected(&mut view).as_deref(),
            Some("three four five"),
            "{name}"
        );
        assert!(copied().is_empty(), "{name}: nothing is copied yet");
        keys(&mut view, "y");

        assert_eq!(copied(), ["three four five"], "{name}");
        assert_eq!(selected(&mut view), None, "{name}");
        assert!(!column_is_on(&mut view), "{name}");
        assert!(
            status(&mut view).contains("copied 15 bytes"),
            "{name}: {}",
            status(&mut view)
        );
    }
}

#[test]
fn enter_copies_as_y_does() {
    let (mut view, _tmp) = line();
    keys(&mut view, "v w v e enter");
    assert_eq!(copied(), ["two"]);
    assert!(!column_is_on(&mut view));
}

#[test]
fn extending_backwards_over_the_anchor_keeps_the_anchors_character() {
    let (mut view, _tmp) = line();
    keys(&mut view, "v w w v e");
    assert_eq!(selected(&mut view).as_deref(), Some("three"));

    keys(&mut view, "b b");
    assert_eq!(selected(&mut view).as_deref(), Some("two t"));
    keys(&mut view, "0");
    assert_eq!(selected(&mut view).as_deref(), Some("one two t"));
    keys(&mut view, "y");
    assert_eq!(copied(), ["one two t"]);
}

#[test]
fn shift_v_in_the_mode_selects_whole_lines() {
    let (mut view, _tmp) = line();
    keys(&mut view, "v w w V");
    assert_eq!(selected(&mut view).as_deref(), Some(&LINE[..36]));
    keys(&mut view, "j");
    assert_eq!(selected(&mut view).as_deref(), Some(LINE));
    keys(&mut view, "y");
    assert_eq!(copied(), [LINE]);
    assert!(!column_is_on(&mut view));
}

#[test]
fn esc_and_q_leave_with_nothing_copied_and_no_selection() {
    for leave in ["esc", "q"] {
        let (mut view, _tmp) = line();
        keys(&mut view, "v w v e e");
        assert_eq!(selected(&mut view).as_deref(), Some("two three"));

        keys(&mut view, leave);

        assert!(copied().is_empty(), "{leave}");
        assert_eq!(selected(&mut view), None, "{leave}");
        assert!(!column_is_on(&mut view), "{leave}");
        assert_eq!(current(&mut view), "doc.txt", "{leave}: nothing is quit");
    }
}

#[test]
fn y_with_nothing_anchored_says_so_and_stays_in_the_mode() {
    let (mut view, _tmp) = line();
    keys(&mut view, "v w y");
    assert!(copied().is_empty());
    assert!(column_is_on(&mut view));
    assert!(
        status(&mut view).contains("nothing is selected"),
        "{}",
        status(&mut view)
    );
}

// ---- emacs ------------------------------------------------------------

#[test]
fn in_emacs_space_anchors_and_alt_w_copies() {
    let (mut view, _tmp) = line();
    profile(&mut view, "emacs");
    keys(&mut view, "v w w space e e e alt-w");
    assert_eq!(copied(), ["three four five"]);
    assert_eq!(selected(&mut view), None);
    assert!(!column_is_on(&mut view));
}

#[test]
fn the_emacs_chords_are_the_motions_the_anchor_and_the_copy() {
    let (mut view, _tmp) = line();
    profile(&mut view, "emacs");
    keys(&mut view, "v");
    assert_eq!(at(&mut view, "ctrl-f"), 2);
    assert_eq!(at(&mut view, "ctrl-b"), 1);
    assert_eq!(at(&mut view, "alt-f"), 5);
    assert_eq!(at(&mut view, "alt-f"), 9);
    assert_eq!(at(&mut view, "alt-b"), 5);
    assert_eq!(at(&mut view, "ctrl-e"), 35);
    assert_eq!(at(&mut view, "ctrl-a"), 1);
    keys(&mut view, "ctrl-space e alt-w");
    assert_eq!(copied(), ["one"]);
}

#[test]
fn keys_lint_is_clean_in_the_three_profiles() {
    let (mut view, _tmp) = line();
    for name in ["vi", "emacs", "less"] {
        let report: Value = ok(&mut view, "keys.lint", json!({ "profiles": [name] }));
        assert_eq!(report["errors"], json!([]), "{name}");
    }
    assert_eq!(ok(&mut view, "keys.lint", json!({}))["errors"], json!([]));
}

// ---- the keys typed so far --------------------------------------------

#[test]
fn a_sequence_typed_key_by_key_in_a_focused_pane_is_not_dropped_between_its_keys() {
    let (mut view, _tmp) = selecting("# One\n\ntext\n\n# Two\n\nmore\n", "doc.md", 60, 14);
    ok(&mut view, "pane.open", json!({ "name": "toc" }));
    keys(&mut view, "G");
    assert_eq!(cursor(&mut view), 7);

    keys(&mut view, "g g");
    assert_eq!(cursor(&mut view), 1, "`g` was still pending for the second");
}

// ---- the innermost context wins -----------------------------------------

#[test]
fn a_find_key_alone_waits_for_its_character_and_the_documents_binding_never_runs() {
    for (name, find_keys) in [
        ("vi", &["f", "F", "t", "T"][..]),
        ("emacs", &["F", "t", "T"][..]),
        ("less", &["f"][..]),
    ] {
        let (mut view, _tmp) = line();
        profile(&mut view, name);
        ran(&mut view, if name == "less" { "esc v" } else { "v" });
        for find in find_keys {
            // `ran` lets the pending sequence time out.
            assert_eq!(ran(&mut view, find), Vec::<String>::new(), "{name} {find}");
            assert!(column_is_on(&mut view), "{name} {find}");
        }
    }
}

#[test]
fn in_less_esc_leaves_the_mode_without_waiting_for_esc_v() {
    let (mut view, _tmp) = line();
    profile(&mut view, "less");
    ran(&mut view, "esc v");
    let fed = ok(&mut view, "keys.feed", json!({ "keys": "esc" }));
    assert_eq!(fed["dispatched"].as_array().unwrap().len(), 1);
    assert!(!column_is_on(&mut view));
}
