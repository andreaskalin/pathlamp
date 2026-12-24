//! The commands a hook prints (`[hooks."<event>"]`, `stdout =
//! "commands"`) run each on what the one before it left, the view
//! included, as the lines of a user command do (release 2,
//! reload-then-command).
#![cfg(unix)]

mod one_request_common;

use std::os::unix::fs::PermissionsExt;

use one_request_common::*;
use pathlamp_core::Session;
use pathlamp_core::config_files::{ConfigSpec, load};
use serde_json::{Value, json};

#[test]
fn a_hook_that_prints_several_commands_runs_each_on_what_the_last_left() {
    let commands = [
        ("doc.reload", json!({})),
        ("view.goto", json!({"target": "line", "value": 40})),
        scroll_page(),
        ("mark.set", json!({"name": "a"})),
        ("search.start", json!({"pattern": "para"})),
    ];
    let documents = documents();
    let mut alone = Viewer::new(&documents, &text());
    ok(
        &mut alone.view,
        "doc.open",
        json!({"path": alone.dir.join("o.json")}),
    );
    ok(&mut alone.view, "doc.close", json!({}));
    alone.write(&changed());
    alone.run(&commands, &[1; 5]);
    let wanted = alone.state();
    let lines: String = commands
        .iter()
        .enumerate()
        .map(|(id, command)| format!("echo '{}'\n", alone.request(id, command)))
        .collect();
    drop(alone);

    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-one-request-hook-")
        .tempdir()
        .unwrap();
    let program = tmp.path().join("x");
    std::fs::write(&program, format!("#!/bin/sh\n{lines}")).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    let config = tmp.path().join("config.toml");
    let hook = format!(
        "[hooks.\"doc.closed\"]\nrun = \"{}\"\nstdout = \"commands\"\ntimeout = \"60s\"\n",
        program.display()
    );
    std::fs::write(&config, hook).unwrap();
    let session = Session::with_config(
        &[pathlamp_tui::register],
        load(ConfigSpec {
            file: Some(config),
            ..ConfigSpec::default()
        }),
    );
    assert_eq!(session.config_issues(), []);
    let finished = session.registry().bus().subscribe("user.finished");
    let mut viewer = Viewer::with(&documents, &text(), session);
    let path = viewer.dir.join("o.json");
    ok(&mut viewer.view, "doc.open", json!({ "path": path }));
    viewer.write(&changed());
    ok(&mut viewer.view, "doc.close", json!({}));
    let event = loop {
        if let Ok(event) = finished.try_recv() {
            break event;
        }
        viewer.view.turn().unwrap();
    };
    assert_eq!(event.data["result"]["commands"]["ran"], 5, "{event:?}");
    assert_eq!(event.data["result"]["commands"]["failed"], json!([]));
    let got: Value = viewer.state();
    for name in ["screen", "view", "cursor", "session", "marks"] {
        assert_eq!(got[name], wanted[name], "{name}");
    }
}
