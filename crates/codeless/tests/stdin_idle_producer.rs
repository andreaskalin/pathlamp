//! A pipe whose producer has written nothing yet and stays open: the
//! served session must not wait for it. The real binary serving
//! headless, a pipe the test holds, every wait bounded, every child
//! killed and reaped on drop.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use codeless_platform::ipc::Stream;
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);
/// Well under a second: the open waits for the first chunk only for the
/// debounce window.
const OPEN_WITHIN: Duration = Duration::from_millis(900);

fn repo_root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

struct Rig {
    base: PathBuf,
    child: Child,
    producer: Option<ChildStdin>,
}

impl Rig {
    fn runtime(&self) -> PathBuf {
        self.base.join("run")
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_codeless"));
        command
            .args(args)
            .env("XDG_RUNTIME_DIR", self.runtime())
            .env_remove("CODELESS_SOCKET")
            .current_dir(repo_root());
        command
    }

    /// A `ctl` call and how long it took; it must finish within `limit`.
    fn ctl(&self, limit: Duration, args: &[&str]) -> (Value, Duration) {
        let started = Instant::now();
        let mut child = self
            .command(&["ctl", "--session", "t1"])
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        loop {
            if child.try_wait().unwrap().is_some() {
                let took = started.elapsed();
                let output = child.wait_with_output().unwrap();
                assert_eq!(output.status.code(), Some(0), "{args:?}");
                return (serde_json::from_slice(&output.stdout).unwrap(), took);
            }
            if started.elapsed() >= limit {
                let _ = child.kill();
                let _ = child.wait();
                panic!("{args:?} did not answer within {limit:?}");
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn rig() -> Rig {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let base = fs::canonicalize(std::env::temp_dir())
        .unwrap()
        .join(format!(
            "cl-idle-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
    fs::create_dir_all(base.join("run")).unwrap();
    let mut rig = Rig {
        base,
        child: Command::new("true").spawn().unwrap(),
        producer: None,
    };
    let _ = rig.child.wait();
    rig.child = rig
        .command(&["serve", "--headless", "--session", "t1", "--size", "100x30"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    rig.producer = rig.child.stdin.take();
    let socket = rig.runtime().join("codeless").join("t1.sock");
    let give_up = Instant::now() + TIMEOUT;
    while Stream::connect(&socket).is_err() {
        assert!(Instant::now() < give_up, "the socket never accepted");
        std::thread::sleep(Duration::from_millis(10));
    }
    rig
}

#[test]
fn an_open_pipe_with_nothing_written_opens_an_empty_document_at_once() {
    let mut rig = rig();
    let (opened, took) = rig.ctl(Duration::from_secs(10), &["doc.open", "path=-"]);
    assert!(took < OPEN_WITHIN, "doc.open took {took:?}");
    assert_eq!(opened["path"], "-", "{opened}");

    // The producer writes at last: it shows by doc.reloaded.
    let mut events = rig
        .command(&[
            "ctl",
            "--session",
            "t1",
            "--stream",
            "events.subscribe",
            r#"patterns=["doc.reloaded"]"#,
        ])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut reader = BufReader::new(events.stdout.take().unwrap());
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    assert_eq!(serde_json::from_str::<Value>(&line).unwrap(), json!({}));
    let producer = rig.producer.as_mut().unwrap();
    producer.write_all(b"# Late\n\nfinally\n").unwrap();
    producer.flush().unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut line = String::new();
        let _ = reader.read_line(&mut line);
        let _ = tx.send(line);
    });
    let event = rx.recv_timeout(Duration::from_secs(10));
    let _ = events.kill();
    let _ = events.wait();
    let event: Value = serde_json::from_str(&event.expect("a doc.reloaded event")).unwrap();
    assert_eq!(event["params"]["data"]["path"], "-", "{event}");
    let (blocks, _) = rig.ctl(Duration::from_secs(10), &["doc.blocks", "path=-"]);
    assert!(blocks.to_string().contains("finally"), "{blocks}");

    // The producer is still open, and closing the session returns.
    let (closed, _) = rig.ctl(Duration::from_secs(10), &["session.close"]);
    assert!(closed.is_object(), "{closed}");
    let give_up = Instant::now() + TIMEOUT;
    let status = loop {
        if let Some(status) = rig.child.try_wait().unwrap() {
            break status;
        }
        assert!(Instant::now() < give_up, "the server did not exit");
        std::thread::sleep(Duration::from_millis(10));
    };
    assert_eq!(status.code(), Some(0));
    assert!(rig.producer.is_some());
}
