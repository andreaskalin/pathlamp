//! A test that names a pane itself, after the shared helpers of `common`
//! have made its environment, reaches the stand-in it put on `PATH`
//! (release 5, tests-reach-no-real-pane).
//!
//! Seen from a process of its own, this test program run again with
//! stand-ins for `zellij`, `tmux` and `kitten` first on `PATH`. No real
//! one is started here.

#![cfg(unix)]

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// Set in the process of its own, to the scratch directory.
const SCRATCH: &str = "PATHLAMP_TEST_NO_REAL_PANE";

/// The names of a pane in zellij and what a shell in it may have
/// besides, all invented.
const IN_ZELLIJ: [(&str, &str); 5] = [
    ("ZELLIJ", "0"),
    ("ZELLIJ_SESSION_NAME", "no-such-session"),
    ("ZELLIJ_PANE_ID", "3"),
    ("ZELLIJ_SOCKET_DIR", "/nonexistent/zellij"),
    ("ZELLIJ_OF_THE_FUTURE", "1"),
];

const IN_TMUX: [(&str, &str); 4] = [
    ("TMUX", "/nonexistent/tmux,1,0"),
    ("TMUX_PANE", "%1"),
    ("TMUX_TMPDIR", "/nonexistent"),
    ("TMUX_OF_THE_FUTURE", "1"),
];

const IN_KITTY: [(&str, &str); 3] = [
    ("KITTY_LISTEN_ON", "unix:/nonexistent/kitty"),
    ("KITTY_WINDOW_ID", "1"),
    ("KITTY_OF_THE_FUTURE", "1"),
];

/// Runs `body`, the test `name`, in a process of its own that has the
/// variables `names` and stand-ins for `zellij`, `tmux` and `kitten`
/// first on its `PATH`.
fn from_a_pane(name: &str, names: &[(&str, &str)], body: impl FnOnce(Scratch)) {
    if let Some(dir) = std::env::var_os(SCRATCH) {
        body(Scratch { dir: dir.into() });
        return;
    }
    let temp = tempfile::Builder::new()
        .prefix("pathlamp-nrp-")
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
        .env("PATH", scratch.search_path())
        .envs(names.iter().copied())
        .output()
        .unwrap();
    let stdout = text(&output.stdout);
    assert!(
        output.status.success() && stdout.contains("1 passed"),
        "{name}, in its own process:\n{stdout}\n{}",
        text(&output.stderr)
    );
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

struct Scratch {
    dir: PathBuf,
}

impl Scratch {
    fn search_path(&self) -> String {
        format!("{}:/usr/bin:/bin", self.dir.join("bin").display())
    }

    /// Stand-ins that write down their arguments and list no pane.
    fn stand_ins(&self) {
        fs::create_dir(self.dir.join("bin")).unwrap();
        for program in ["zellij", "tmux", "kitten"] {
            let path = self.dir.join("bin").join(program);
            let calls = self.dir.join("calls");
            fs::write(
                &path,
                format!(
                    "#!/bin/sh\necho {program} \"$1 $2\" >> '{}'\n\
                     if [ {program} = zellij ]; then echo '[]'; fi\n",
                    calls.display()
                ),
            )
            .unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        }
    }

    /// The calls of the stand-ins since the last time, one a line.
    fn calls(&self) -> String {
        let calls = self.dir.join("calls");
        let seen = fs::read_to_string(&calls).unwrap_or_default();
        let _ = fs::remove_file(calls);
        seen
    }

    /// `pathlamp run ARGS --wait` as the tests start it.
    fn run(&self, args: &[&str]) -> Command {
        let mut command = common::pathlamp();
        command
            .arg("run")
            .args(args)
            .arg("--wait")
            .current_dir(&self.dir)
            .stdin(Stdio::null());
        command
    }
}

/// A test of sending names its pane itself, after the helper; that name
/// stays. It is also a control: the stand-ins are what the program
/// calls.
#[test]
fn a_test_that_names_a_pane_itself_reaches_the_stand_in() {
    from_a_pane(
        "a_test_that_names_a_pane_itself_reaches_the_stand_in",
        &[],
        |scratch| {
            for ((name, value), args, call) in [
                (
                    IN_ZELLIJ[0],
                    &["user.send_panes"][..],
                    "zellij action list-panes\n",
                ),
                (IN_TMUX[0], &["user.send_panes"], "tmux list-panes -s\n"),
                (
                    IN_KITTY[0],
                    &["user.send_kitty", "text=hi", "pane=1"],
                    "kitten @ send-text\n",
                ),
            ] {
                let output = scratch.run(args).env(name, value).output().unwrap();
                assert_eq!(scratch.calls(), call, "{name}: {output:?}");
            }
        },
    );
}
