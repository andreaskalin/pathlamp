//! A server a test starts ends when the test process ends, also when the
//! test is killed with SIGKILL and runs no `Drop`: a mutants run that
//! kills a test on timeout must leave no `pathlamp serve` behind.
//!
//! The test runs this test binary again as a helper, which starts a
//! server the way the tests do (`common::pathlamp`), writes the server's
//! process id to a file and waits. The test kills the helper with
//! SIGKILL and expects the server gone soon after. Linux only: there the
//! kernel kills the child when its parent goes (`PR_SET_PDEATHSIG`).

#![cfg(target_os = "linux")]

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use pathlamp_platform::ipc::Stream;

/// The variable that makes [`helper_starts_a_server_and_waits`] the
/// helper: the scratch directory it works in.
const HELPER: &str = "PATHLAMP_TEST_SERVER_HELPER";

/// How long the helper waits before it ends by itself, should the test
/// that started it be gone.
const HELPER_LIFETIME: Duration = Duration::from_secs(60);

const TIMEOUT: Duration = Duration::from_secs(20);

/// How long the server may take to end after the helper is killed.
const GRACE: Duration = Duration::from_secs(5);

fn until<T>(what: &str, mut condition: impl FnMut() -> Option<T>) -> T {
    let give_up = Instant::now() + TIMEOUT;
    loop {
        if let Some(found) = condition() {
            return found;
        }
        assert!(Instant::now() < give_up, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Whether process `pid` exists and is not a zombie waiting to be reaped.
fn alive(pid: u32) -> bool {
    let Ok(stat) = fs::read_to_string(format!("/proc/{pid}/stat")) else {
        return false;
    };
    // The state follows the command name, which is in parentheses.
    let state = stat
        .rsplit_once(')')
        .and_then(|(_, rest)| rest.split_whitespace().next());
    !matches!(state, Some("Z" | "X") | None)
}

fn runtime(scratch: &Path) -> PathBuf {
    scratch.join("run")
}

fn pid_file(scratch: &Path) -> PathBuf {
    scratch.join("server.pid")
}

/// Not a test of its own: with [`HELPER`] set it is the helper process
/// that starts the server; without it, it does nothing.
#[test]
fn helper_starts_a_server_and_waits() {
    let Some(scratch) = std::env::var_os(HELPER) else {
        return;
    };
    let scratch = PathBuf::from(scratch);
    let server = common::pathlamp()
        .args(["serve", "--headless", "--session", "t1", "--size", "100x30"])
        .env("XDG_RUNTIME_DIR", runtime(&scratch))
        .env_remove("PATHLAMP_SOCKET")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let written = pid_file(&scratch).with_extension("tmp");
    fs::write(&written, server.id().to_string()).unwrap();
    fs::rename(&written, pid_file(&scratch)).unwrap();
    // The server is never waited for or killed here: the helper is meant
    // to be killed while it sleeps, and the thread that started the
    // server still runs then.
    std::thread::sleep(HELPER_LIFETIME);
    drop(server);
}

/// The helper process, killed on drop if the test ends early.
struct Helper(Child);

impl Drop for Helper {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn a_server_ends_when_the_test_that_started_it_is_killed() {
    let dir = common::scratch("cl-sd-", "/run/pathlamp/t1.sock");
    let scratch = fs::canonicalize(dir.path()).unwrap();
    fs::create_dir_all(runtime(&scratch)).unwrap();
    let mut helper = Helper(
        Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "helper_starts_a_server_and_waits",
                "--nocapture",
                "--test-threads=1",
            ])
            .env(HELPER, &scratch)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let pid: u32 = until("the server's process id", || {
        fs::read_to_string(pid_file(&scratch))
            .ok()
            .and_then(|text| text.trim().parse().ok())
    });
    let socket = runtime(&scratch).join("pathlamp").join("t1.sock");
    until("the server to accept connections", || {
        Stream::connect(&socket).ok()
    });

    // SIGKILL: the helper runs no `Drop` and no exit handler.
    helper.0.kill().unwrap();
    helper.0.wait().unwrap();

    let give_up = Instant::now() + GRACE;
    while alive(pid) && Instant::now() < give_up {
        std::thread::sleep(Duration::from_millis(20));
    }
    let left = alive(pid);
    if left {
        // Leave nothing running when the test fails.
        let _ = Command::new("kill")
            .args(["-KILL", &pid.to_string()])
            .status();
    }
    assert!(
        !left,
        "the server {pid} still runs {GRACE:?} after the test that started it was killed"
    );
}
