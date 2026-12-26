//! A search run by a script while a prompt other than the search prompt is
//! open moves the column cursor and the selection as it does without the
//! prompt (release 5, prompt-keeps-the-selection).

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;
mod prompt_keeps_selection_common;

use mouse_select_common::*;
use pathlamp_tui::EventLoop;
use prompt_keeps_selection_common::*;
use serde_json::{Value, json};

/// `x` begins the first and the fourth line.
const MATCHES: &str = "x one\n\nno\nx two\nno\n";

/// What a script runs, after `/ x enter` when the flag says so.
const SCRIPTS: [(bool, &[&str]); 3] = [
    (true, &["search.next"]),
    (false, &["search.start"]),
    (false, &["search.start", "search.accept"]),
];

/// In the mode with a selection from the first character of [`MATCHES`].
fn selecting_matches(profile: &str, searched: bool) -> (EventLoop, tempfile::TempDir) {
    let (mut view, dir) = selecting(MATCHES, "doc.txt", 100, 20);
    ok(&mut view, "keys.profile", json!({ "name": profile }));
    if searched {
        keys(&mut view, "/ x enter");
    }
    keys(
        &mut view,
        if profile == "less" {
            "esc v v l"
        } else {
            "v v l"
        },
    );
    (view, dir)
}

fn run(view: &mut EventLoop, script: &[&str]) {
    for method in script {
        let params = if *method == "search.start" {
            json!({ "pattern": "x" })
        } else {
            json!({})
        };
        ok(view, method, params);
    }
}

/// Opens each prompt of `kinds`, runs each of [`SCRIPTS`] under it, then
/// `leave`: the cursor and the selection are as without the prompt.
fn assert_as_without_a_prompt(kinds: &[&str], leave: impl Fn(&mut EventLoop)) {
    let mut different = Vec::new();
    for profile in PROFILES {
        for (searched, script) in SCRIPTS {
            let (mut control, _dir) = selecting_matches(profile, searched);
            run(&mut control, script);
            let wanted: Value = snapshot(&mut control);
            assert_eq!(wanted["cursor"]["line"], 4, "the control, {script:?}");
            for kind in kinds {
                let (mut view, _dir) = selecting_matches(profile, searched);
                ok(&mut view, "prompt.open", json!({ "kind": kind }));
                run(&mut view, script);
                leave(&mut view);
                let got = snapshot(&mut view);
                if got != wanted {
                    different.push(format!("{profile} {kind} {script:?}: {got} for {wanted}"));
                }
            }
        }
    }
    assert!(different.is_empty(), "{}", different.join("\n"));
}

#[test]
fn a_scripts_search_under_a_prompt_takes_the_column_and_the_selection_along() {
    assert_as_without_a_prompt(
        &["command", "files", "headings", "project", "lines"],
        |_| {},
    );
}

#[test]
fn they_stay_together_when_the_prompt_is_accepted_empty() {
    assert_as_without_a_prompt(&["command", "lines"], |view| key(view, "enter"));
}

#[test]
fn they_stay_together_after_a_command_typed_in_the_prompt() {
    assert_as_without_a_prompt(&["command"], |view| {
        chars(view, "sel.get");
        key(view, "enter");
    });
}
