//! A formula that a library panics on, as a black box (markdown 6,
//! formula-bitmaps): `run`, `serve` and the viewer in a pseudo-terminal show
//! or tell it as one that cannot be drawn, and nothing of the panic is
//! printed, at the end neither. The library is made to panic by a variable
//! that only a debug build reads.
#![cfg(all(debug_assertions, feature = "pictures"))]

mod common;

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

use serde_json::Value;

const VARIABLE: &str = "PATHLAMP_DEBUG_FORMULA_PANICS_ON";
const MARK: &str = "formula-net-mark";
/// `b1` to `b4`: a formula, one that is panicked on, another, and text.
const TEXT: &str = "$$\na + b\n$$\n\n$$\nc^2 % formula-net-mark\n$$\n\n$$\nd\n$$\n\nThe end.\n";
const TIMEOUT: Duration = Duration::from_secs(20);

/// Files of its own, and what of the reader's environment is replaced.
struct Files {
    dir: PathBuf,
    _temp: tempfile::TempDir,
}

impl Files {
    fn new() -> Files {
        let temp = common::scratch("cl-fn-", "/run/pathlamp/t1.sock");
        let dir = fs::canonicalize(temp.path()).unwrap();
        fs::create_dir(dir.join("run")).unwrap();
        fs::write(dir.join("a.md"), TEXT).unwrap();
        Files { dir, _temp: temp }
    }

    fn pathlamp(&self, args: &[&str]) -> Command {
        let mut command = common::pathlamp();
        command
            .args(args)
            .env(VARIABLE, MARK)
            .env("XDG_RUNTIME_DIR", self.dir.join("run"))
            .env_remove("PATHLAMP_SOCKET")
            .env_remove("RUST_BACKTRACE")
            .stdin(Stdio::null())
            .current_dir(&self.dir);
        command
    }

    fn output(&self, args: &[&str]) -> Output {
        self.pathlamp(args).output().unwrap()
    }

    /// Has the session `t1` draw each formula of [`TEXT`] in a job.
    #[track_caller]
    fn draw_all(&self) {
        for (block, drawn) in [("b1", true), ("b2", false), ("b3", true)] {
            let block = format!("block={block}");
            let args = ["ctl", "--session", "t1", "--wait", "doc.draw", &block];
            assert_told(&self.output(&args), drawn);
        }
    }
}

/// The result of `doc.draw`, and nothing else is printed.
#[track_caller]
fn assert_told(output: &Output, drawn: bool) {
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stderr}");
    let told: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(told.get("svg").is_some(), drawn, "{told}");
    if !drawn {
        assert_eq!(told["reason"], "invalid", "{told}");
    }
    assert_eq!(stderr, "");
}

#[test]
fn run_tells_the_reason_and_prints_no_panic() {
    let files = Files::new();
    for (block, drawn) in [("block=b1", true), ("block=b2", false)] {
        let args = ["run", "--wait", "doc.draw", "path=a.md", block];
        assert_told(&files.output(&args), drawn);
    }
}

#[test]
fn serve_goes_on_and_prints_nothing() {
    struct Killed(std::process::Child);
    impl Drop for Killed {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    let files = Files::new();
    let log = files.dir.join("stderr");
    let _server = Killed(
        files
            .pathlamp(&["serve", "--headless", "--session", "t1", "--size", "100x30"])
            .stderr(common::stderr_to(&log))
            .spawn()
            .unwrap(),
    );
    let give_up = Instant::now() + TIMEOUT;
    let ctl = |args: &[&str]| files.output(&[&["ctl", "--session", "t1"], args].concat());
    while !ctl(&["rpc.ping"]).status.success() {
        assert!(Instant::now() < give_up, "timed out waiting for the server");
        std::thread::sleep(Duration::from_millis(20));
    }
    let path = format!("path={}", files.dir.join("a.md").display());
    assert!(ctl(&["doc.open", &path]).status.success());
    files.draw_all();
    files.draw_all();
    assert_eq!(fs::read_to_string(&log).unwrap(), "");
}

#[cfg(unix)]
mod terminal {
    use std::path::Path;

    use pathlamp_ptytest::{Harness, Modes, Options, Size};

    use super::*;

    const SIZE: Size = Size {
        cols: 100,
        rows: 24,
    };

    /// The modes a shell expects to find after pathlamp has exited.
    const RESTORED: Modes = Modes {
        raw: false,
        alternate_screen: false,
        cursor_visible: true,
        bracketed_paste: false,
    };

    #[test]
    fn the_viewer_shows_its_source_and_prints_nothing_when_it_ends() {
        let files = Files::new();
        let home = common::fresh_home();
        let line = format!(
            "unset RUST_BACKTRACE XDG_CONFIG_HOME XDG_STATE_HOME XDG_CACHE_HOME; \
             export {VARIABLE}='{MARK}' HOME='{}' XDG_RUNTIME_DIR='{}'; \
             exec '{}' --no-query --session t1 '{}'",
            home.display(),
            files.dir.join("run").display(),
            env!("CARGO_BIN_EXE_pathlamp"),
            files.dir.join("a.md").display(),
        );
        // It is for the shell.
        let options = Options {
            no_query: false,
            ..Options::default()
        };
        let harness = Harness::spawn(Path::new("/bin/sh"), &["-c", &line], SIZE, options).unwrap();
        let shown = |s: &pathlamp_ptytest::Screen| s.contains("The end.") && s.contains(MARK);
        harness.wait_for(shown, TIMEOUT).unwrap();
        files.draw_all();
        // It goes on: a turn after the panic shows the source still.
        let args = ["ctl", "--session", "t1", "view.render"];
        let rendered: Value = serde_json::from_slice(&files.output(&args).stdout).unwrap();
        assert!(rendered.to_string().contains(MARK), "{rendered}");
        harness.wait_for(shown, TIMEOUT).unwrap();

        harness.send_keys("q").unwrap();
        let status = harness.wait_exit(TIMEOUT).unwrap();
        assert_eq!(status.exit_code(), 0, "{}", harness.screen());
        assert_eq!(harness.modes().unwrap(), RESTORED);
        let output = String::from_utf8_lossy(&harness.output()).into_owned();
        assert!(!output.contains("panic"), "{output}");
        let left = harness.screen();
        let empty = left.rows().iter().all(|row| row.trim().is_empty());
        assert!(empty, "{left}");
    }
}
