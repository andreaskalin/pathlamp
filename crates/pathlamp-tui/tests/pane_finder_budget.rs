//! Typing in the list of panes costs time in proportion to the number of
//! panes (release 5, send-picks-the-pane): four times as many take at
//! most eight times as long.
//!
//! A timing test, so its file name ends in `_budget` and it runs alone
//! in `cargo xtask ci` (`docs/execution-guide.md`, "Budgets"). `zellij`
//! is a stub, and the test runs again in a process of its own whose
//! environment is made from nothing, as those of `pane_finder.rs` do.

#![cfg(unix)]

#[path = "../../../test-support/in_turns.rs"]
mod in_turns;
mod no_watch;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use in_turns::in_turns;
use pathlamp_core::{SendEnv, Session};
use pathlamp_layout::Glyphs;
use pathlamp_term::{Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

/// Set in the process of its own, to the scratch directory.
const SCRATCH: &str = "PATHLAMP_TEST_PANE_FINDER_BUDGET";

const NAME: &str = "typing_in_a_list_of_very_many_panes_costs_in_proportion_to_them";

fn dispatch(view: &mut EventLoop, method: &str, params: Value) -> Value {
    let (reply, answer) = mpsc::channel();
    view.sender()
        .send(Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
    loop {
        view.turn().unwrap();
        if let Ok(result) = answer.try_recv() {
            return result.unwrap_or_else(|e| panic!("{method}: {e}"));
        }
    }
}

/// A viewer with the list of `count` panes open and read. Each pane is
/// as short in the list as one can be, and each matches `c`.
fn listing(dir: &Path, count: u64) -> EventLoop {
    let panes: Vec<Value> = (10..count + 10)
        .map(|id| json!({"id": id, "pane_command": "c"}))
        .collect();
    fs::write(dir.join("panes.json"), json!(panes).to_string()).unwrap();
    let document = dir.join("doc.md");
    fs::write(&document, "line 1\n").unwrap();
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    session.set_cache_dir(None);
    session
        .state_mut::<SendEnv>()
        .unwrap()
        .install(Box::new(|name| std::env::var_os(name)));
    no_watch::unwatched(&mut session);
    let caps = detect(
        &|_| None,
        &Overrides {
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps;
    let size = Size {
        width: 100,
        height: 30,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(caps), size);
    view.open(document.to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    view.draw().unwrap();
    dispatch(
        &mut view,
        "sel.set",
        json!({"range": {"start": {"offset": 0}, "end": {"offset": 4}}}),
    );
    dispatch(&mut view, "prompt.open", json!({"kind": "panes"}));
    let give_up = Instant::now() + Duration::from_secs(60);
    loop {
        let shown = dispatch(&mut view, "view.render", json!({})).to_string();
        if shown.contains("terminal_10") {
            return view;
        }
        assert!(Instant::now() < give_up, "no list: {shown}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// The time it takes to type one letter; the line is emptied after it.
fn time(view: &mut EventLoop) -> Duration {
    let started = Instant::now();
    dispatch(
        view,
        "prompt.edit",
        json!({"action": "insert", "text": "c"}),
    );
    let took = started.elapsed();
    dispatch(view, "prompt.edit", json!({"action": "kill_to_start"}));
    took
}

fn measure(dir: &Path) {
    let mut short = listing(dir, 5_000);
    let mut long = listing(dir, 20_000);
    let round = || [time(&mut short), time(&mut long)];
    in_turns(3, round, |&[short, long]| long <= short * 8).unwrap_or_else(|[short, long]| {
        panic!("5000 panes took {short:?}, four times as many {long:?}")
    });
}

#[test]
fn typing_in_a_list_of_very_many_panes_costs_in_proportion_to_them() {
    if let Some(dir) = std::env::var_os(SCRATCH) {
        measure(&PathBuf::from(dir));
        return;
    }
    let temp = tempfile::Builder::new()
        .prefix("pathlamp-tui-pfb-")
        .tempdir()
        .unwrap();
    let dir = fs::canonicalize(temp.path()).unwrap();
    fs::create_dir(dir.join("bin")).unwrap();
    let stub = dir.join("bin").join("zellij");
    fs::write(
        &stub,
        format!(
            "#!/bin/sh\nexec /bin/cat '{}'\n",
            dir.join("panes.json").display()
        ),
    )
    .unwrap();
    fs::set_permissions(&stub, fs::Permissions::from_mode(0o755)).unwrap();
    let output = Command::new(std::env::current_exe().unwrap())
        .args([NAME, "--exact", "--nocapture"])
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
        "in its own process:\n{stdout}\n{stderr}"
    );
}
