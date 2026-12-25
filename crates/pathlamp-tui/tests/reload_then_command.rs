//! A command after another in one request works on what that one left
//! (release 2, reload-then-command): `doc.reload` then a view command, a
//! jump then a view command, prompt or search, a motion of the view then
//! a command that keeps the place, and a user command that runs several.
//! The reference is always the same commands, one request each:
//! answers, screen, view, the session's place, marks and bookmarks.

mod one_request_common;

#[cfg(unix)]
use std::{rc::Rc, sync::mpsc::Receiver};

use one_request_common::*;
#[cfg(unix)]
use pathlamp_core::{
    Session,
    command::Event as Published,
    config_files::{ConfigSpec, load},
};
#[cfg(unix)]
use serde_json::Value;
use serde_json::json;

/// `first` and then each of the view commands.
fn then_each(first: &[Command]) -> Vec<Vec<Command>> {
    view_commands()
        .into_iter()
        .map(|view| first.iter().cloned().chain([view]).collect())
        .collect()
}

#[test]
fn a_view_command_after_a_reload_works_on_the_new_text() {
    assert_all_as_one_by_one(
        &reading(),
        Some(&changed()),
        then_each(&[("doc.reload", json!({}))]),
    );
}

/// The story's own case: with lines inserted above, line 40 is the
/// line 40 of the file as it is now.
#[test]
fn a_line_gone_to_after_a_reload_is_counted_in_the_new_text() {
    let mut viewer = Viewer::new(&documents(), &text());
    viewer.write(&changed());
    let answers = viewer.run(
        &[
            ("doc.reload", json!({})),
            ("view.goto", json!({"target": "line", "value": 40})),
            ("view.cursor", json!({})),
        ],
        &[3],
    );
    assert_eq!(answers[2]["result"]["line"], 40, "{answers:#?}");
    let state = viewer.state();
    assert_eq!(state["session"]["location"]["pos"]["line"], 40, "{state:#}");
}

#[test]
fn a_view_command_after_a_jump_works_at_the_place_jumped_to() {
    let mut cases = then_each(&[goto(30)]);
    // In the code block, where `view.wrap` and `view.hscroll` have the
    // block to work on.
    let code = text().lines().count() - 1;
    for view in [
        ("view.wrap", json!({})),
        ("view.hscroll", json!({"count": 5})),
    ] {
        cases.push(vec![goto(code), view]);
    }
    assert_all_as_one_by_one(&[], None, cases);
}

#[test]
fn a_prompt_or_a_search_after_a_jump_begins_at_the_place_jumped_to() {
    let prompt = ("prompt.open", json!({"kind": "search"}));
    let typed = ("prompt.edit", json!({"action": "insert", "text": "para"}));
    assert_all_as_one_by_one(
        &[],
        None,
        [
            vec![goto(30), prompt.clone()],
            vec![goto(30), prompt.clone(), typed.clone()],
            vec![goto(30), prompt, ("prompt.abort", json!({}))],
            vec![goto(30), ("search.start", json!({"pattern": "para"}))],
            vec![
                goto(30),
                ("search.start", json!({"pattern": "para"})),
                ("search.abort", json!({})),
            ],
        ],
    );
}

#[test]
fn what_the_view_scrolled_to_is_what_the_session_keeps() {
    let search = ("search.start", json!({"pattern": "para"}));
    let back = ("nav.back", json!({}));
    let after: [Vec<Command>; 7] = [
        vec![search.clone()],
        vec![search, ("search.accept", json!({}))],
        vec![goto(2), back.clone()],
        vec![("doc.open", json!({"path": "$D/o.json"})), back],
        vec![
            ("mark.set", json!({"name": "a"})),
            goto(2),
            ("mark.jump", json!({"name": "a"})),
        ],
        vec![
            ("bookmark.set", json!({"name": "a"})),
            goto(2),
            ("bookmark.jump", json!({"name": "a"})),
        ],
        vec![("doc.reload", json!({}))],
    ];
    assert_all_as_one_by_one(
        &[],
        Some(&changed()),
        after.map(|then| [vec![scroll_page()], then].concat()),
    );
}

#[test]
fn a_view_command_after_a_generated_document_opens_works_on_it() {
    let mut cases = Vec::new();
    for open in [
        ("dir.open", json!({"path": "$D"})),
        ("search.filter_lines", json!({"pattern": "para 2"})),
        ("help.open", json!({})),
        ("doc.open", json!({"path": "$D/o.json"})),
    ] {
        cases.extend(then_each(&[open]));
    }
    assert_all_as_one_by_one(&reading(), None, cases);
}

/// The keys of the request are read one by one already; what comes after
/// the last of them in the same request must see what it did.
#[test]
fn a_command_after_fed_keys_in_one_request_sees_what_they_did() {
    assert_all_as_one_by_one(
        &[],
        None,
        [
            vec![
                ("keys.feed", json!({"keys": "space"})),
                ("search.start", json!({"pattern": "para"})),
            ],
            vec![
                ("keys.feed", json!({"keys": "space"})),
                ("bookmark.set", json!({"name": "a"})),
                goto(2),
                ("bookmark.jump", json!({"name": "a"})),
            ],
        ],
    );
}

/// A viewer whose `user.x` prints `commands`, one a line.
#[cfg(unix)]
fn with_user_command(
    documents: &Rc<tempfile::TempDir>,
    commands: &[Value],
) -> (Viewer, Receiver<Published>, tempfile::TempDir) {
    use std::os::unix::fs::PermissionsExt;

    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-one-request-user-")
        .tempdir()
        .unwrap();
    let program = tmp.path().join("x");
    let lines: String = commands
        .iter()
        .map(|request| format!("echo '{request}'\n"))
        .collect();
    std::fs::write(&program, format!("#!/bin/sh\n{lines}")).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    let config = tmp.path().join("config.toml");
    std::fs::write(
        &config,
        format!(
            "[commands.x]\nrun = \"{}\"\nmode = \"filter\"\nstdout = \"commands\"\ntimeout = \"60s\"\n",
            program.display()
        ),
    )
    .unwrap();
    let session = Session::with_config(
        &[pathlamp_tui::register],
        load(ConfigSpec {
            file: Some(config),
            ..ConfigSpec::default()
        }),
    );
    assert_eq!(session.config_issues(), []);
    let finished = session.registry().bus().subscribe("user.finished");
    (Viewer::with(documents, &text(), session), finished, tmp)
}

#[cfg(unix)]
#[test]
fn a_user_command_that_runs_several_commands_runs_each_on_what_the_last_left() {
    let cases: [Vec<Command>; 3] = [
        vec![scroll_page(), ("search.start", json!({"pattern": "para"}))],
        vec![
            goto(30),
            ("view.goto", json!({"target": "block", "direction": "next"})),
        ],
        vec![
            ("doc.reload", json!({})),
            ("view.goto", json!({"target": "line", "value": 40})),
        ],
    ];
    let mut different = Vec::new();
    for commands in cases {
        let documents = documents();
        let mut alone = Viewer::new(&documents, &text());
        alone.write(&changed());
        alone.run(&commands, &vec![1; commands.len()]);
        let wanted = alone.state();

        // The requests the program prints are those of the viewer that
        // ran them one by one, on the same directory.
        let lines: Vec<Value> = commands
            .iter()
            .enumerate()
            .map(|(id, command)| alone.request(id, command))
            .collect();
        drop(alone);
        let (mut viewer, finished, _tmp) = with_user_command(&documents, &lines);
        viewer.write(&changed());
        ok(&mut viewer.view, "user.x", json!({}));
        while finished.try_recv().is_err() {
            viewer.view.turn().unwrap();
        }
        let got = viewer.state();
        if got != wanted {
            let parts: Vec<&str> = ["screen", "view", "cursor", "session"]
                .into_iter()
                .filter(|name| got[name] != wanted[name])
                .collect();
            let named: Vec<&str> = commands.iter().map(|(method, _)| *method).collect();
            different.push(format!("{}: {parts:?}", named.join(", ")));
        }
    }
    assert!(
        different.is_empty(),
        "from a user command and one by one differ in:\n{}",
        different.join("\n")
    );
}
