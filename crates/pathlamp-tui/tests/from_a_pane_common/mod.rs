//! A test program run again as it would be in a pane of zellij or tmux:
//! with invented names of the pane set, and stand-ins for `zellij`,
//! `tmux`, `kitten` and `wezterm` as the whole of `PATH`, which write
//! down that they were called. The test fails when one was.
#![allow(dead_code)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use pathlamp_tui::EventLoop;
use serde_json::json;

/// Set in the process of its own.
const INSIDE: &str = "PATHLAMP_TEST_FROM_A_PANE";

/// How long a program that was started may take to end.
const TIMEOUT: Duration = Duration::from_secs(20);

/// The names of a pane in each multiplexer, one at a time: with those of
/// both set the program asks which is meant, and starts nothing.
pub const MUXES: [&[(&str, &str)]; 2] = [
    &[
        ("ZELLIJ", "0"),
        ("ZELLIJ_SESSION_NAME", "no-such-session"),
        ("ZELLIJ_PANE_ID", "3"),
        ("KITTY_LISTEN_ON", "unix:/nonexistent/kitty"),
    ],
    &[
        ("TMUX", "/nonexistent/tmux,1,0"),
        ("TMUX_PANE", "%1"),
        ("KITTY_LISTEN_ON", "unix:/nonexistent/kitty"),
    ],
];

/// Runs `body`, the test `name`, once with each of `environments`, and
/// fails when it fails or a stand-in was called.
pub fn from_a_pane(name: &str, environments: &[&[(&str, &str)]], body: impl FnOnce()) {
    if std::env::var_os(INSIDE).is_some() {
        body();
        return;
    }
    for names in environments {
        let temp = tempfile::Builder::new()
            .prefix("pathlamp-tui-fp-")
            .tempdir()
            .unwrap();
        let dir = fs::canonicalize(temp.path()).unwrap();
        stand_ins(&dir);
        let output = Command::new(std::env::current_exe().unwrap())
            .args([name, "--exact", "--nocapture"])
            .env_clear()
            .env(INSIDE, "1")
            .env("HOME", &dir)
            .env("PATH", dir.join("bin"))
            .envs(names.iter().copied())
            .current_dir(&dir)
            .output()
            .unwrap();
        let calls = fs::read_to_string(dir.join("calls")).unwrap_or_default();
        assert_eq!(calls, "", "the programs started with {names:?} set");
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success() && stdout.contains("1 passed"),
            "{name}, in its own process with {names:?}:\n{stdout}\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

/// Stand-ins in `dir/bin`, which add a line to `dir/calls`. That of
/// zellij lists one pane.
fn stand_ins(dir: &Path) {
    fs::create_dir(dir.join("bin")).unwrap();
    for program in ["zellij", "tmux", "kitten", "wezterm"] {
        let path = dir.join("bin").join(program);
        fs::write(
            &path,
            format!(
                "#!/bin/sh\necho {program} \"$@\" >> '{}'\n\
                 if [ {program} = zellij ]; then echo '[{{\"id\":7,\"is_plugin\":false,\
                 \"exited\":false,\"title\":\"t\",\"pane_command\":\"claude\",\
                 \"pane_cwd\":\"/\",\"tab_name\":\"x\"}}]'; fi\n",
                dir.join("calls").display()
            ),
        )
        .unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }
}

/// Turns the loop of `view` until no job runs.
pub fn no_job_runs(view: &mut EventLoop) {
    let give_up = Instant::now() + TIMEOUT;
    while crate::mouse_common::ok(view, "job.list", json!({}))["jobs"]
        .as_array()
        .unwrap()
        .iter()
        .any(|job| job["state"] == "running")
    {
        assert!(Instant::now() < give_up, "a job still runs");
        std::thread::sleep(Duration::from_millis(10));
    }
}
