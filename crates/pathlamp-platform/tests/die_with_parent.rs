//! `spawn::die_with_parent`: a program started with it ends when the
//! process that started it is killed with SIGKILL. The test runs this
//! test binary again as a helper, which starts `sleep`, writes its
//! process id to a file and waits; the test kills the helper.

#![cfg(target_os = "linux")]

use std::fs;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use pathlamp_platform::spawn::die_with_parent;

/// The variable that makes [`helper_starts_a_program_and_waits`] the
/// helper: the file it writes the program's process id to.
const HELPER: &str = "PATHLAMP_TEST_PARENT_HELPER";

const TIMEOUT: Duration = Duration::from_secs(20);

/// Whether process `pid` exists and is not a zombie waiting to be reaped.
fn alive(pid: u32) -> bool {
    let Ok(stat) = fs::read_to_string(format!("/proc/{pid}/stat")) else {
        return false;
    };
    let state = stat
        .rsplit_once(')')
        .and_then(|(_, rest)| rest.split_whitespace().next());
    !matches!(state, Some("Z" | "X") | None)
}

/// Not a test of its own: with [`HELPER`] set it is the helper process;
/// without it, it does nothing.
#[test]
fn helper_starts_a_program_and_waits() {
    let Some(file) = std::env::var_os(HELPER) else {
        return;
    };
    let file = PathBuf::from(file);
    let child = die_with_parent(Command::new("sleep").arg("60"))
        .stdin(Stdio::null())
        .spawn()
        .unwrap();
    let written = file.with_extension("tmp");
    fs::write(&written, child.id().to_string()).unwrap();
    fs::rename(&written, &file).unwrap();
    std::thread::sleep(Duration::from_secs(60));
    drop(child);
}

struct Helper(Child);

impl Drop for Helper {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn a_program_ends_when_its_starter_is_killed() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("child.pid");
    let mut helper = Helper(
        Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "helper_starts_a_program_and_waits",
                "--test-threads=1",
            ])
            .env(HELPER, &file)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let give_up = Instant::now() + TIMEOUT;
    let pid: u32 = loop {
        if let Some(pid) = fs::read_to_string(&file)
            .ok()
            .and_then(|text| text.trim().parse().ok())
        {
            break pid;
        }
        assert!(Instant::now() < give_up, "timed out waiting for the pid");
        std::thread::sleep(Duration::from_millis(10));
    };
    // A program that ends at once (it should not) has done so by now.
    std::thread::sleep(Duration::from_millis(200));
    assert!(alive(pid), "the program {pid} ended before its starter");

    helper.0.kill().unwrap();
    helper.0.wait().unwrap();

    let give_up = Instant::now() + Duration::from_secs(5);
    while alive(pid) && Instant::now() < give_up {
        std::thread::sleep(Duration::from_millis(20));
    }
    let left = alive(pid);
    if left {
        let _ = Command::new("kill")
            .args(["-KILL", &pid.to_string()])
            .status();
    }
    assert!(!left, "the program {pid} outlived its killed starter");
}
