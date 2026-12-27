//! A selection made with the keyboard is sent from the `:` prompt and
//! from the list of panes (release 5, prompt-keeps-the-selection).
//!
//! `zellij` is a stub that records every call. Each test runs again in a
//! process of its own whose environment is made from nothing, with the
//! stub's directory as the whole of `PATH`: no multiplexer of the
//! machine can be reached.

#![cfg(unix)]

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;
mod prompt_keeps_selection_common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use mouse_select_common::*;
use pathlamp_core::config_files::{ConfigSpec, load};
use pathlamp_core::{SendEnv, Session};
use pathlamp_layout::Glyphs;
use pathlamp_tui::{Client, EventLoop, Size, Viewing};
use prompt_keeps_selection_common::*;
use serde_json::json;

/// Set in the process of its own, to the scratch directory.
const SCRATCH: &str = "PATHLAMP_TEST_PROMPT_KEEPS_SELECTION";

/// Runs `body`, the test `name`, in a process of its own inside a zellij
/// that is the stub and nothing else.
fn isolated(name: &str, body: impl FnOnce(&Path)) {
    if let Some(dir) = std::env::var_os(SCRATCH) {
        body(&PathBuf::from(dir));
        return;
    }
    let temp = tempfile::Builder::new()
        .prefix("pathlamp-tui-pks-")
        .tempdir()
        .unwrap();
    let dir = fs::canonicalize(temp.path()).unwrap();
    fs::create_dir(dir.join("bin")).unwrap();
    stub(&dir);
    let output = Command::new(std::env::current_exe().unwrap())
        .args([name, "--exact", "--nocapture"])
        .env_clear()
        .env(SCRATCH, &dir)
        .env("HOME", &dir)
        .env("PATH", dir.join("bin"))
        .env("ZELLIJ", "0")
        .env("ZELLIJ_PANE_ID", "3")
        .current_dir(&dir)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success() && stdout.contains("1 passed"),
        "{name}, in its own process:\n{stdout}\n{stderr}"
    );
}

/// `zellij` with one other pane, `terminal_2`. What is pasted is written
/// to `pasted`: the arguments, each ended by a NUL.
fn stub(dir: &Path) {
    let panes = json!([
        {"id": 2, "is_plugin": false, "exited": false, "title": "agent",
         "tab_name": "a", "pane_command": "claude", "pane_cwd": "/srv/proj"},
        {"id": 3, "is_plugin": false, "exited": false, "title": "pathlamp",
         "tab_name": "a", "pane_command": "pathlamp", "pane_cwd": "/srv/own"},
    ]);
    fs::write(dir.join("panes.json"), panes.to_string()).unwrap();
    let script = format!(
        "#!/bin/sh\n\
         PATH=/usr/bin:/bin\n\
         if [ \"$2\" = list-panes ]; then cat '{panes}'; exit 0; fi\n\
         for a in \"$@\"; do printf '%s\\0' \"$a\"; done >> '{pasted}'\n\
         exit 0\n",
        panes = dir.join("panes.json").display(),
        pasted = dir.join("pasted").display(),
    );
    let path = dir.join("bin").join("zellij");
    fs::write(&path, script).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// A viewer on [`TEXT`] with a template that is the selection between
/// angle brackets.
fn sender(dir: &Path, profile: &str) -> EventLoop {
    let config = dir.join("config.toml");
    fs::write(&config, "[send.templates.bare]\ntext = \"<{selection}>\"\n").unwrap();
    let document = dir.join("doc.txt");
    fs::write(&document, TEXT).unwrap();
    let _ = fs::remove_file(dir.join("pasted"));
    let mut session = Session::with_config(
        &[pathlamp_tui::register],
        load(ConfigSpec {
            file: Some(config),
            ..ConfigSpec::default()
        }),
    );
    session.set_cache_dir(None);
    session
        .state_mut::<SendEnv>()
        .unwrap()
        .install(Box::new(|name| std::env::var_os(name)));
    assert_eq!(session.config_issues(), []);
    no_watch::unwatched(&mut session);
    let size = Size {
        width: 200,
        height: 30,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(caps(true)), size);
    view.open(document.to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    view.draw().unwrap();
    ok(&mut view, "keys.profile", json!({ "name": profile }));
    view
}

/// Turns the loop until `done` holds.
fn until(view: &mut EventLoop, what: &str, done: impl Fn(&str) -> bool) {
    let give_up = Instant::now() + Duration::from_secs(20);
    loop {
        let all = screen(view).join("\n");
        if done(&all) {
            return;
        }
        assert!(Instant::now() < give_up, "{what}:\n{all}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn wait_sent(view: &mut EventLoop) {
    until(view, "sent", |all| all.contains("sent to terminal_2"));
}

fn wait_listed(view: &mut EventLoop) {
    until(view, "the list", |all| {
        all.contains("send to:") && all.contains("/srv/proj") && !all.contains("listing panes")
    });
}

/// The arguments of the pastes so far.
fn pasted(dir: &Path) -> Vec<String> {
    fs::read_to_string(dir.join("pasted"))
        .unwrap_or_default()
        .split_terminator('\0')
        .map(str::to_owned)
        .collect()
}

/// The arguments of one paste of `text` to `terminal_2`.
fn paste(text: &str) -> Vec<String> {
    ["action", "paste", "--pane-id", "terminal_2", "--", text]
        .into_iter()
        .map(str::to_owned)
        .collect()
}

const SEND: &str = "user.send target=zellij pane=terminal_2 template=bare";
const OPEN: &str = "prompt.open kind=panes template=bare";

/// In every profile, for the lines and the characters: `send` delivers
/// the selection, which is still there afterwards and goes on from where
/// it was.
fn assert_sends(dir: &Path, send: impl Fn(&mut EventLoop)) {
    for profile in PROFILES {
        for (before, text) in [(line_keys(profile), LINES), (char_keys(profile), CHARS)] {
            let mut control = sender(dir, profile);
            keys(&mut control, before);
            let wanted = then(&mut control);

            let mut view = sender(dir, profile);
            keys(&mut view, before);
            send(&mut view);

            assert_eq!(
                pasted(dir),
                paste(&format!("<{text}>")),
                "{profile} {before}"
            );
            assert_eq!(then(&mut view), wanted, "{profile} {before}");
        }
    }
}

#[test]
fn user_send_typed_in_the_command_prompt_sends_the_selection() {
    isolated(
        "user_send_typed_in_the_command_prompt_sends_the_selection",
        |dir| {
            assert_sends(dir, |view| {
                typed(view, SEND);
                wait_sent(view);
            });
        },
    );
}

#[test]
fn the_list_of_panes_opened_from_the_command_prompt_sends_the_selection() {
    isolated(
        "the_list_of_panes_opened_from_the_command_prompt_sends_the_selection",
        |dir| {
            assert_sends(dir, |view| {
                typed(view, OPEN);
                wait_listed(view);
                key(view, "enter");
                wait_sent(view);
            });
        },
    );
}

#[test]
fn the_list_of_panes_opened_by_a_command_sends_the_selection() {
    isolated(
        "the_list_of_panes_opened_by_a_command_sends_the_selection",
        |dir| {
            assert_sends(dir, |view| {
                ok(
                    view,
                    "prompt.open",
                    json!({ "kind": "panes", "template": "bare" }),
                );
                wait_listed(view);
                key(view, "enter");
                wait_sent(view);
            });
        },
    );
}

#[test]
fn escape_from_the_list_of_panes_gives_back_the_mode_and_the_selection() {
    isolated(
        "escape_from_the_list_of_panes_gives_back_the_mode_and_the_selection",
        |dir| {
            let mut different = Vec::new();
            for profile in PROFILES {
                for before in ways(profile).into_iter().take(4) {
                    for from_the_prompt in [false, true] {
                        let mut control = sender(dir, profile);
                        keys(&mut control, &before);
                        let wanted = then(&mut control);

                        let mut view = sender(dir, profile);
                        keys(&mut view, &before);
                        if from_the_prompt {
                            typed(&mut view, OPEN);
                        } else {
                            ok(&mut view, "prompt.open", json!({ "kind": "panes" }));
                        }
                        wait_listed(&mut view);
                        key(&mut view, "j");
                        key(&mut view, "esc");

                        let got = then(&mut view);
                        if got != wanted {
                            different.push(format!(
                                "{profile} `{before}`, from the prompt {from_the_prompt}: {} for {}",
                                got[0], wanted[0]
                            ));
                        }
                        assert!(pasted(dir).is_empty());
                    }
                }
            }
            assert!(different.is_empty(), "{}", different.join("\n"));
        },
    );
}

#[test]
fn the_selection_is_drawn_while_the_list_of_panes_is_open() {
    isolated(
        "the_selection_is_drawn_while_the_list_of_panes_is_open",
        |dir| {
            for profile in PROFILES {
                for before in [line_keys(profile), char_keys(profile)] {
                    let mut view = sender(dir, profile);
                    keys(&mut view, before);
                    view.draw().unwrap();
                    let wanted = highlight(&view, 200, 10);
                    assert!(!wanted.is_empty(), "{profile} {before}");

                    ok(&mut view, "prompt.open", json!({ "kind": "panes" }));
                    wait_listed(&mut view);
                    view.draw().unwrap();

                    assert_eq!(highlight(&view, 200, 10), wanted, "{profile} {before}");
                }
            }
        },
    );
}

// What is right already: the text a selection made without the keyboard
// is sent as, which the tests above expect of one made with them.

#[test]
fn a_selection_set_by_a_command_is_sent_from_the_command_prompt() {
    isolated(
        "a_selection_set_by_a_command_is_sent_from_the_command_prompt",
        |dir| {
            for (end, text) in [(20, LINES), (3, CHARS)] {
                let mut view = sender(dir, "vi");
                set(&mut view, 0, end);

                typed(&mut view, SEND);
                wait_sent(&mut view);

                assert_eq!(pasted(dir), paste(&format!("<{text}>")));
                assert_eq!(sel_range(&mut view), Some((0, end)));
            }
        },
    );
}
