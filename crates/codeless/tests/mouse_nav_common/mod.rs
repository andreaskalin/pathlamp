//! A viewer on a PTY that is told where the mouse is with raw SGR
//! reports (`ESC [ < b ; x ; y M` or `m`, 1-based cells), and asked what
//! it did with `codeless ctl`.
#![allow(dead_code)]

#[path = "../common/mod.rs"]
mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use codeless_ptytest::{Harness, Options, Size};
use serde_json::Value;

pub const TIMEOUT: Duration = Duration::from_secs(10);
pub const SIZE: Size = Size { cols: 80, rows: 24 };

pub fn codeless() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_codeless"))
}

/// A private directory with the documents of the tests, removed on drop.
pub struct Scratch(pub PathBuf);

impl Scratch {
    pub fn new() -> Scratch {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "cl-mouse-nav-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("start.md"),
            "# Title\n\nGo to [other doc](other.md) now.\n\nplain text here\n",
        )
        .unwrap();
        fs::write(dir.join("other.md"), "# Other\n\nbody of other\n").unwrap();
        let long: String = (1..=80).map(|n| format!("line {n}\n")).collect();
        fs::write(dir.join("long.txt"), long).unwrap();
        Scratch(dir)
    }

    pub fn ctl(&self, session: &str, args: &[&str]) -> Output {
        common::command(codeless())
            .args(["ctl", "--session", session])
            .args(args)
            .env("XDG_RUNTIME_DIR", &self.0)
            .output()
            .unwrap()
    }

    pub fn ctl_result(&self, session: &str, args: &[&str]) -> Value {
        let output = self.ctl(session, args);
        assert_eq!(output.status.code(), Some(0), "{args:?}: {output:?}");
        serde_json::from_slice(&output.stdout).unwrap()
    }

    /// The viewer on `name` in this directory, once its first frame is up.
    pub fn view(&self, session: &str, name: &str) -> Harness {
        let line = format!(
            "XDG_RUNTIME_DIR='{}' exec '{}' --no-query --session {session} '{}'",
            self.0.display(),
            codeless().display(),
            self.0.join(name).display()
        );
        let options = Options {
            no_query: false,
            ..Options::default()
        };
        let harness = Harness::spawn(Path::new("/bin/sh"), &["-c", &line], SIZE, options).unwrap();
        harness
            .wait_for(|s| s.rows().last().is_some_and(|r| !r.is_empty()), TIMEOUT)
            .unwrap();
        self.until(|| self.ctl(session, &["view.info"]).status.code() == Some(0));
        harness
    }

    /// Polls until `condition` holds, or fails after the timeout.
    pub fn until(&self, mut condition: impl FnMut() -> bool) {
        let start = Instant::now();
        while !condition() {
            assert!(start.elapsed() < TIMEOUT, "timed out");
            std::thread::sleep(Duration::from_millis(25));
        }
    }

    /// The file name of the session's current document.
    pub fn current(&self, session: &str) -> String {
        let info = self.ctl_result(session, &["doc.info"]);
        Path::new(info["path"].as_str().unwrap())
            .file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .to_owned()
    }

    pub fn cursor(&self, session: &str) -> u64 {
        self.ctl_result(session, &["view.info"])["cursor"]
            .as_u64()
            .unwrap()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A left button press and release at the 1-based cell.
pub fn click(harness: &Harness, col: u16, row: u16) {
    harness
        .send_raw(format!("\x1b[<0;{col};{row}M\x1b[<0;{col};{row}m").as_bytes())
        .unwrap();
}

/// One wheel tick: 64 up, 65 down.
pub fn wheel(harness: &Harness, down: bool, col: u16, row: u16) {
    let code = if down { 65 } else { 64 };
    harness
        .send_raw(format!("\x1b[<{code};{col};{row}M").as_bytes())
        .unwrap();
}

pub fn quit(harness: &Harness) {
    harness.send_keys("q").unwrap();
    assert_eq!(harness.wait_exit(TIMEOUT).unwrap().exit_code(), 0);
}
