//! What a session knows of the pane it runs in (release 5,
//! tests-reach-no-real-pane): nothing, unless whoever makes it installs
//! a lookup in [`SendEnv`]. So a test, or a program that embeds this
//! crate, reaches no pane of the person who runs it by accident.
//!
//! Each test runs again in a process of its own that has the names of a
//! pane, with stand-ins that write down their calls as the whole of
//! `PATH`: no multiplexer of the machine can be reached.

#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use pathlamp_core::{SendEnv, Session};
use serde_json::{Value, json};

/// Set in the process of its own, to the scratch directory.
const SCRATCH: &str = "PATHLAMP_TEST_SEND_ENV";

const TIMEOUT: Duration = Duration::from_secs(20);

/// The multiplexers, one at a time (with both set the program asks which
/// is meant), each with the call that lists its panes.
const MUXES: [(&str, &str); 2] = [
    ("ZELLIJ", "zellij action list-panes\n"),
    ("TMUX", "tmux list-panes -s\n"),
];

/// Runs `body`, the test `name`, in a process of its own for each of
/// [`MUXES`], which it is given the call of.
fn in_a_pane(name: &str, body: impl FnOnce(Scratch, &str)) {
    if let Some(dir) = std::env::var_os(SCRATCH) {
        let (_, call) = MUXES
            .into_iter()
            .find(|(mux, _)| std::env::var_os(mux).is_some())
            .unwrap();
        body(Scratch { dir: dir.into() }, call);
        return;
    }
    for (mux, _) in MUXES {
        let temp = tempfile::Builder::new()
            .prefix("pathlamp-send-env-")
            .tempdir()
            .unwrap();
        let scratch = Scratch {
            dir: fs::canonicalize(temp.path()).unwrap(),
        };
        scratch.stand_ins();
        let output = Command::new(std::env::current_exe().unwrap())
            .args([name, "--exact", "--nocapture"])
            .env_clear()
            .env(SCRATCH, &scratch.dir)
            .env("HOME", &scratch.dir)
            .env("PATH", scratch.dir.join("bin"))
            .env(mux, "/nonexistent/no-such-pane")
            .env("KITTY_LISTEN_ON", "unix:/nonexistent/kitty")
            .current_dir(&scratch.dir)
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success() && stdout.contains("1 passed"),
            "{name}, in its own process with {mux}:\n{stdout}\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

struct Scratch {
    dir: PathBuf,
}

impl Scratch {
    /// Stand-ins that add a line to `calls`, and list no pane.
    fn stand_ins(&self) {
        fs::create_dir(self.dir.join("bin")).unwrap();
        for program in ["zellij", "tmux", "kitten"] {
            let path = self.dir.join("bin").join(program);
            fs::write(
                &path,
                format!(
                    "#!/bin/sh\necho {program} \"$1 $2\" >> '{}'\n\
                     if [ {program} = zellij ]; then echo '[]'; fi\n",
                    self.dir.join("calls").display()
                ),
            )
            .unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        }
    }

    fn calls(&self) -> String {
        fs::read_to_string(self.dir.join("calls")).unwrap_or_default()
    }
}

/// Lists the panes of the multiplexer the session is in, then sends to
/// a kitty window: the kind of the refusal, `None` where a job ran.
fn list_and_send(session: &mut Session) -> [Option<String>; 2] {
    let calls: [(&str, Value); 2] = [
        ("user.send_panes", json!({})),
        ("user.send_kitty", json!({"text": "hi", "pane": "id:1"})),
    ];
    calls.map(|(method, params)| match session.dispatch(method, params) {
        Ok(handle) => {
            let job = handle["job"].as_str().unwrap().to_owned();
            session.wait_job(&job, Some(TIMEOUT)).unwrap();
            None
        }
        Err(error) => Some(error.kind().to_owned()),
    })
}

#[test]
fn a_session_sees_no_pane_of_the_process_by_default() {
    in_a_pane(
        "a_session_sees_no_pane_of_the_process_by_default",
        |scratch, _| {
            let refused = list_and_send(&mut Session::new());
            assert_eq!(scratch.calls(), "");
            assert_eq!(
                refused.map(Option::unwrap),
                ["send.no_pane_list", "send.kitty_no_socket"]
            );
        },
    );
}

#[test]
fn a_session_given_the_environment_of_the_process_sees_its_pane() {
    in_a_pane(
        "a_session_given_the_environment_of_the_process_sees_its_pane",
        |scratch, list| {
            let mut session = Session::new();
            session
                .state_mut::<SendEnv>()
                .unwrap()
                .install(Box::new(|name| std::env::var_os(name)));
            assert_eq!(list_and_send(&mut session), [None, None]);
            assert_eq!(scratch.calls(), format!("{list}kitten @ send-text\n"));
        },
    );
}
