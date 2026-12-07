//! `user.follow` as a black box: `codeless serve --headless` in a
//! throwaway project, driven by `codeless ctl`, with the system's tree
//! watcher. Nothing sleeps past a fixed time: each step waits on a
//! predicate, the timeout only bounds a failure.

mod common;

use std::fs;
use std::path::PathBuf;
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use codeless_platform::ipc::Stream;
use serde_json::Value;

const TIMEOUT: Duration = Duration::from_secs(20);
const SESSION: &str = "follow-mode";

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

/// A private directory with `run` (the runtime directory) and
/// `project` (a project root, with a `.git` directory and two files);
/// removed on drop.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Scratch {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "cl-follow-ctl-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("run")).unwrap();
        fs::create_dir_all(dir.join("project/.git")).unwrap();
        let scratch = Scratch(fs::canonicalize(dir).unwrap());
        scratch.write("b.txt", "b\n");
        scratch.write("c.txt", "c\n");
        scratch
    }

    fn runtime(&self) -> PathBuf {
        self.0.join("run")
    }

    fn project(&self) -> PathBuf {
        self.0.join("project")
    }

    fn write(&self, file: &str, text: &str) {
        fs::write(self.project().join(file), text).unwrap();
    }

    fn path(&self, file: &str) -> String {
        self.project().join(file).to_string_lossy().into_owned()
    }

    /// `codeless ctl ARGS` against this runtime directory; the result.
    fn ctl(&self, args: &[&str]) -> Value {
        let output = common::codeless()
            .arg("ctl")
            .args(["--session", SESSION])
            .args(args)
            .env("XDG_RUNTIME_DIR", self.runtime())
            .env_remove("CODELESS_SOCKET")
            .current_dir(self.project())
            .output()
            .unwrap();
        assert_eq!(
            output.status.code(),
            Some(0),
            "{args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice(&output.stdout)
            .unwrap_or_else(|e| panic!("{args:?}: {e}: {:?}", output.stdout))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// `serve --headless` in the project, killed on drop.
struct Server(Child);

impl Server {
    fn start(scratch: &Scratch) -> Server {
        let child = common::codeless()
            .args([
                "serve",
                "--headless",
                "--session",
                SESSION,
                "--size",
                "100x30",
            ])
            .env("XDG_RUNTIME_DIR", scratch.runtime())
            .current_dir(scratch.project())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut server = Server(child);
        let socket = socket(scratch);
        until("the socket to accept connections", || {
            assert!(
                server.0.try_wait().unwrap().is_none(),
                "the server exited early"
            );
            Stream::connect(&socket).ok()
        });
        server
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn socket(scratch: &Scratch) -> PathBuf {
    scratch
        .runtime()
        .join("codeless")
        .join(format!("{SESSION}.sock"))
}

/// The location the session is at: its path and line, from 1; `None`
/// while the history is empty.
fn here(scratch: &Scratch) -> Option<(String, u64)> {
    let history = scratch.ctl(&["nav.history"]);
    let at = history["entries"]
        .as_array()?
        .get(usize::try_from(history["index"].as_u64()?).ok()?)?;
    Some((
        at["location"]["path"].as_str()?.to_owned(),
        at["location"]["pos"]["line"].as_u64()?,
    ))
}

#[test]
fn follow_jumps_to_a_changed_file_at_line_1_and_then_to_the_changed_line() {
    let scratch = Scratch::new();
    let _server = Server::start(&scratch);
    let started = scratch.ctl(&["user.follow", "state=start"]);
    assert_eq!(started["following"], true, "{started}");
    until("the walk to end", || {
        (scratch.ctl(&["user.changes", "state=start"])["scanning"] == false).then_some(())
    });
    let before = scratch.ctl(&["nav.history"])["entries"]
        .as_array()
        .unwrap()
        .len();
    let b = scratch.path("b.txt");
    scratch.write("b.txt", "b changed\nsecond\nthird\n");
    until("the jump to b.txt", || {
        (here(&scratch) == Some((b.clone(), 1))).then_some(())
    });
    assert_eq!(
        scratch.ctl(&["nav.history"])["entries"]
            .as_array()
            .unwrap()
            .len(),
        before + 1,
        "a new history entry"
    );
    scratch.write("b.txt", "b changed\nsecond\ninserted\nthird\n");
    until("the jump to line 3", || {
        (here(&scratch) == Some((b.clone(), 3))).then_some(())
    });
}
