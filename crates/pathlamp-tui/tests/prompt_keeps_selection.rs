//! A selection made with the keyboard is there while the `:` prompt, or
//! another prompt, is open and after it (release 5,
//! prompt-keeps-the-selection). The list of panes, which needs a
//! multiplexer, is in `prompt_keeps_selection_send.rs`; what is right
//! already is in `prompt_keeps_selection_guards.rs`.

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;
mod prompt_keeps_selection_common;

use mouse_select_common::*;
use prompt_keeps_selection_common::*;
use serde_json::{Value, json};

// ---- a command gets the selection -------------------------------------

#[test]
fn sel_yank_typed_in_the_command_prompt_copies_the_selection_and_leaves_as_y_does() {
    for profile in PROFILES {
        for (before, text) in [(line_keys(profile), LINES), (char_keys(profile), CHARS)] {
            let (mut control, _dir) = viewer(profile);
            keys(&mut control, before);
            key(&mut control, "y");
            assert_eq!(copied(), [text], "the control, {profile} {before}");
            let wanted = snapshot(&mut control);

            let (mut view, _dir) = viewer(profile);
            keys(&mut view, before);
            typed(&mut view, "sel.yank target=selection");

            assert_eq!(copied(), [text], "{profile} {before}");
            assert!(!column_is_on(&mut view), "{profile} {before}");
            assert_eq!(snapshot(&mut view), wanted, "{profile} {before}");
        }
    }
}

// ---- escape -----------------------------------------------------------

#[test]
fn escape_from_the_command_prompt_gives_back_the_mode_and_the_selection() {
    assert_every_way(nothing, |view, _| {
        key(view, ":");
        key(view, "esc");
    });
}

#[test]
fn escape_after_typing_in_the_command_prompt_gives_them_back() {
    assert_every_way(nothing, |view, _| {
        key(view, ":");
        chars(view, "jjlv Vy");
        key(view, "esc");
    });
}

#[test]
fn escape_from_the_command_prompt_opened_with_alt_x_gives_them_back() {
    let found = difference("emacs", "V j", nothing, |view, _| {
        key(view, "alt-x");
        key(view, "esc");
    });
    assert_eq!(found, None);
}

/// `prompt.open kind=<kind>` and Escape.
fn assert_escape_from(kind: &str) {
    assert_every_way(nothing, |view, _| {
        ok(view, "prompt.open", json!({ "kind": kind }));
        key(view, "esc");
    });
}

#[test]
fn escape_from_the_file_finder_gives_them_back() {
    assert_escape_from("files");
}

#[test]
fn escape_from_the_heading_finder_gives_them_back() {
    assert_escape_from("headings");
}

#[test]
fn escape_from_the_project_prompt_gives_them_back() {
    assert_escape_from("project");
}

#[test]
fn escape_from_the_prompt_for_matching_lines_gives_them_back() {
    assert_escape_from("lines");
}

/// The keys that open them fall through to the document from the mode.
#[test]
fn escape_from_a_prompt_opened_with_its_key_gives_them_back() {
    let mut different = Vec::new();
    for (profile, open) in [
        ("vi", "g f"),
        ("vi", "g t"),
        ("vi", "g /"),
        ("emacs", "g f"),
        ("less", "&"),
    ] {
        different.extend(difference(
            profile,
            line_keys(profile),
            nothing,
            |view, _| {
                keys(view, open);
                assert!(!status_is_the_documents(view), "{profile} {open}");
                key(view, "esc");
            },
        ));
    }
    assert!(different.is_empty(), "{}", different.join("\n"));
}

/// Whether the last row is the status line, with the document's name, and
/// not a prompt's.
fn status_is_the_documents(view: &mut pathlamp_tui::EventLoop) -> bool {
    status(view).contains("doc.txt")
}

// ---- a refused command ------------------------------------------------

#[test]
fn after_a_refused_command_escape_gives_back_the_selection() {
    for line in [
        "no.such",
        "sel.yank target=nonsense",
        "prompt.open kind=nonsense",
    ] {
        assert_every_way(nothing, |view, _| {
            typed(view, line);
            assert!(!status(view).contains("doc.txt"), "{line} stays open");
            key(view, "esc");
        });
    }
}

// ---- after a command that ran -----------------------------------------

#[test]
fn after_a_command_that_ran_the_selection_is_still_there() {
    assert_every_way(
        |view, _| {
            ok(
                view,
                "config.toggle",
                json!({ "name": "view.line_numbers" }),
            );
        },
        |view, _| typed(view, "config.toggle name=view.line_numbers"),
    );
}

#[test]
fn a_motion_typed_as_a_command_moves_the_free_end() {
    assert_every_way(
        |view, _| key(view, "j"),
        |view, _| typed(view, "view.goto target=row direction=next"),
    );
}

#[test]
fn sel_clear_typed_as_a_command_clears_and_the_mode_stays() {
    for profile in PROFILES {
        let (mut view, _dir) = viewer(profile);
        keys(&mut view, char_keys(profile));
        let before = snapshot(&mut view);

        typed(&mut view, "sel.clear");

        assert_eq!(sel_range(&mut view), None, "{profile}");
        assert_eq!(snapshot(&mut view)["cursor"], before["cursor"], "{profile}");
        assert!(column_is_on(&mut view), "{profile}");
    }
}

#[test]
fn sel_start_typed_as_a_command_changes_the_mode_of_the_selection() {
    for profile in PROFILES {
        let (mut view, _dir) = viewer(profile);
        keys(&mut view, char_keys(profile));

        typed(&mut view, "sel.start mode=line");

        assert_eq!(
            selected(&mut view).as_deref(),
            Some("alpha one\n"),
            "{profile}"
        );
    }
}

#[test]
fn the_column_cursor_without_a_selection_stays_after_a_command_that_needs_one() {
    for profile in PROFILES {
        let (mut view, _dir) = viewer(profile);
        let enter = if profile == "less" { "esc v" } else { "v" };
        keys(&mut view, &format!("{enter} l l"));
        let before = snapshot(&mut view);

        typed(&mut view, "sel.yank target=selection");
        key(&mut view, "esc");

        assert_eq!(snapshot(&mut view), before, "{profile}");
        assert!(column_is_on(&mut view), "{profile}");
    }
}

// ---- what happens while the prompt is open ----------------------------

#[test]
fn a_script_that_clears_the_selection_under_the_prompt_leaves_the_mode_on() {
    assert_every_way(
        |view, _| drop(ok(view, "sel.clear", json!({}))),
        |view, _| {
            key(view, ":");
            ok(view, "sel.clear", json!({}));
            key(view, "esc");
        },
    );
}

#[test]
fn a_resize_under_the_command_prompt_keeps_the_selection() {
    assert_every_way(
        |view, _| resize(view, 60, 8),
        |view, _| {
            key(view, ":");
            resize(view, 60, 8);
            key(view, "esc");
        },
    );
}

/// A reload that changed the text ends the selection, without a prompt
/// too; the mode stays.
#[test]
fn a_reload_under_the_command_prompt_leaves_what_it_leaves_without_one() {
    let changed = format!("{TEXT}foxtrot six\n");
    let reload = |view: &mut pathlamp_tui::EventLoop, dir: &std::path::Path| {
        std::fs::write(dir.join("doc.txt"), &changed).unwrap();
        ok(view, "doc.reload", json!({}));
    };
    assert_every_way(reload, |view, dir| {
        key(view, ":");
        reload(view, dir);
        key(view, "esc");
    });
}

#[test]
fn a_reload_of_the_same_text_under_the_command_prompt_keeps_the_selection() {
    let reload = |view: &mut pathlamp_tui::EventLoop, _: &std::path::Path| {
        ok(view, "doc.reload", json!({}));
    };
    assert_every_way(reload, |view, dir| {
        key(view, ":");
        reload(view, dir);
        key(view, "esc");
    });
}

// ---- the prompt's keys, and the screen --------------------------------

#[test]
fn keys_typed_in_the_command_prompt_go_to_the_prompt() {
    for profile in PROFILES {
        let (mut view, _dir) = viewer(profile);
        keys(&mut view, line_keys(profile));
        let before = snapshot(&mut view);

        key(&mut view, ":");
        chars(&mut view, "jklhvVyq");

        assert!(
            status(&mut view).trim_start().starts_with(":jklhvVyq"),
            "{profile} {:?}",
            status(&mut view)
        );
        assert_eq!(snapshot(&mut view), before, "{profile}");
        assert!(copied().is_empty(), "{profile}");
    }
}

/// The cells drawn in the selection's style, the column cursor's among
/// them, in the rows above any list.
fn marked(view: &pathlamp_tui::EventLoop) -> Vec<Cell> {
    highlight(view, 100, 10)
}

#[test]
fn the_selection_is_drawn_while_a_prompt_is_open() {
    let mut different = Vec::new();
    for profile in PROFILES {
        for before in ways(profile) {
            for kind in ["command", "files", "headings", "project", "lines"] {
                let (mut view, _dir) = viewer(profile);
                keys(&mut view, &before);
                view.draw().unwrap();
                let wanted = marked(&view);
                assert!(!wanted.is_empty(), "{profile} {before}");

                ok(&mut view, "prompt.open", json!({ "kind": kind }));
                view.draw().unwrap();

                let got = marked(&view);
                if got != wanted {
                    different.push(format!("{profile} `{before}` {kind}: {got:?}"));
                }
            }
        }
    }
    assert!(different.is_empty(), "{}", different.join("\n"));
}

#[test]
fn sel_get_gives_the_selection_while_the_command_prompt_is_open() {
    let (mut view, _dir) = viewer("vi");
    keys(&mut view, "V j");
    ok(&mut view, "prompt.open", json!({ "kind": "command" }));
    let got: Option<String> = selected(&mut view);
    assert_eq!(got.as_deref(), Some(LINES));
    let _: Value = ok(&mut view, "view.info", json!({}));
}
