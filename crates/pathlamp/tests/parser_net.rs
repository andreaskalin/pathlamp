//! A markdown file that the parser panics on, as a black box: `render`,
//! `run`, `serve` and the viewer in a pseudo-terminal show it as text, and
//! nothing of the panic is printed. The parser of the program is made to
//! panic by a variable that only a debug build reads.
#![cfg(debug_assertions)]

mod common;

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

use serde_json::Value;

const VARIABLE: &str = "PATHLAMP_DEBUG_PARSER_PANICS_ON";
const MARK: &str = "parser-net-mark";
const SAID: &str = "shown as text: the markdown parser failed on this file";
const BAD: &str = "# parser-net-mark *b*\n\n- c\n";
const TIMEOUT: Duration = Duration::from_secs(20);

/// Files of its own, and what of the reader's environment is replaced.
struct Files {
    dir: PathBuf,
    _temp: tempfile::TempDir,
}

impl Files {
    fn new() -> Files {
        let temp = common::scratch("cl-pn-", "/run/pathlamp/t1.sock");
        let dir = fs::canonicalize(temp.path()).unwrap();
        fs::create_dir(dir.join("run")).unwrap();
        fs::create_dir(dir.join("docs")).unwrap();
        let files = Files { dir, _temp: temp };
        files.write("bad.md", BAD);
        files.write("good.md", "# Good *b*\n");
        files
    }

    fn path(&self, name: &str) -> String {
        self.dir
            .join("docs")
            .join(name)
            .to_str()
            .unwrap()
            .to_owned()
    }

    fn write(&self, name: &str, text: &str) {
        fs::write(self.path(name), text).unwrap();
    }

    fn pathlamp(&self, args: &[&str]) -> Command {
        let mut command = common::pathlamp();
        command
            .args(args)
            .env(VARIABLE, MARK)
            .env("XDG_RUNTIME_DIR", self.dir.join("run"))
            .env_remove("PATHLAMP_SOCKET")
            .env_remove("COLUMNS")
            .env_remove("RUST_BACKTRACE")
            .current_dir(&self.dir);
        command
    }

    fn output(&self, args: &[&str]) -> Output {
        self.pathlamp(args).output().unwrap()
    }
}

/// Standard output of a program that ended with 0.
#[track_caller]
fn stdout(output: &Output) -> String {
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stderr}");
    String::from_utf8(output.stdout.clone()).unwrap()
}

/// Standard error is the one line that says it.
#[track_caller]
fn assert_said(output: &Output) {
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(stderr.lines().count(), 1, "{stderr}");
    assert!(stderr.contains(SAID), "{stderr}");
}

#[test]
fn render_prints_the_text_says_so_on_standard_error_and_ends_with_0() {
    let files = Files::new();
    for color in ["never", "always"] {
        let output = files.output(&["--color", color, "render", &files.path("bad.md")]);
        assert_eq!(stdout(&output), BAD, "{color}");
        assert_said(&output);
    }
}

#[test]
fn render_of_another_file_says_nothing() {
    let files = Files::new();
    let output = files.output(&["render", &files.path("good.md")]);
    assert!(stdout(&output).contains("Good b"));
    assert!(output.stderr.is_empty());
}

#[test]
fn a_file_with_no_terminal_to_draw_on_is_printed_the_same_way() {
    let files = Files::new();
    let output = files.output(&[&files.path("bad.md")]);
    assert_eq!(stdout(&output), BAD);
    assert_said(&output);
}

#[test]
fn run_answers_with_the_text_document_and_prints_no_panic() {
    let files = Files::new();
    let path = format!("path={}", files.path("bad.md"));
    let output = files.output(&["run", "doc.parse", &path]);
    let answer: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(answer["document"]["kind"], "text");
    assert_eq!(answer["document"]["parse_failed"], true);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!stderr.contains("panic"), "{stderr}");
}

#[test]
fn serve_opens_it_goes_on_and_prints_nothing() {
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
            .stdin(Stdio::null())
            .stderr(common::stderr_to(&log))
            .spawn()
            .unwrap(),
    );
    let ctl = |args: &[&str]| files.output(&[&["ctl", "--session", "t1"], args].concat());
    let give_up = Instant::now() + TIMEOUT;
    while !ctl(&["rpc.ping"]).status.success() {
        assert!(Instant::now() < give_up, "timed out waiting for the server");
        std::thread::sleep(Duration::from_millis(20));
    }
    for _ in 0..2 {
        for (name, failed) in [("bad.md", true), ("good.md", false)] {
            let path = format!("path={}", files.path(name));
            let info: Value = serde_json::from_str(&stdout(&ctl(&["doc.open", &path]))).unwrap();
            assert_eq!(info.get("parse_failed").is_some(), failed, "{info}");
        }
    }
    assert_eq!(fs::read_to_string(&log).unwrap(), "");
}

#[cfg(unix)]
mod terminal {
    use std::path::Path;

    use pathlamp_ptytest::{Harness, Modes, Options, Screen, Size};

    use super::*;

    const SIZE: Size = Size {
        cols: 160,
        rows: 24,
    };

    /// The modes a shell expects to find after pathlamp has exited.
    const RESTORED: Modes = Modes {
        raw: false,
        alternate_screen: false,
        cursor_visible: true,
        bracketed_paste: false,
    };

    /// `line` in a shell that has the variables of `files`.
    fn shell(files: &Files, line: &str) -> Harness {
        let home = common::fresh_home();
        let line = format!(
            "unset RUST_BACKTRACE XDG_CONFIG_HOME XDG_STATE_HOME XDG_CACHE_HOME; \
             export {VARIABLE}='{MARK}' HOME='{}' XDG_RUNTIME_DIR='{}'; {line}",
            home.display(),
            files.dir.join("run").display(),
        );
        let options = Options {
            no_query: false,
            ..Options::default()
        };
        Harness::spawn(Path::new("/bin/sh"), &["-c", &line], SIZE, options).unwrap()
    }

    /// The viewer on the file `name`, once `shown` is on the screen.
    fn viewer(files: &Files, name: &str, shown: &str) -> Harness {
        let line = format!(
            "exec '{}' --no-query --session t1 '{}'",
            env!("CARGO_BIN_EXE_pathlamp"),
            files.path(name)
        );
        let harness = shell(files, &line);
        harness.wait_for(|s| s.contains(shown), TIMEOUT).unwrap();
        harness
    }

    fn said(screen: &Screen) -> bool {
        screen.rows().last().unwrap().contains(SAID)
    }

    /// Quits: the terminal is in order, and nothing of the panic was
    /// written, on the screen of the viewer or after it.
    #[track_caller]
    fn assert_quits_in_order(harness: &Harness) {
        harness.send_keys("q").unwrap();
        let status = harness.wait_exit(TIMEOUT).unwrap();
        assert_eq!(status.exit_code(), 0, "{}", harness.screen());
        assert_eq!(harness.modes().unwrap(), RESTORED);
        let output = String::from_utf8_lossy(&harness.output()).into_owned();
        assert!(!output.contains("panic"), "{output}");
        let left = harness.screen();
        assert!(
            left.rows().iter().all(|row| row.trim().is_empty()),
            "{left}"
        );
    }

    #[test]
    fn the_viewer_opens_such_a_file_goes_on_and_quits_in_order() {
        let files = Files::new();
        let harness = viewer(&files, "bad.md", "# parser-net-mark *b*");
        harness.wait_for(said, TIMEOUT).unwrap();
        let modes = harness.modes().unwrap();
        assert!(modes.raw && modes.alternate_screen, "{modes:?}");
        // The socket is there still.
        let info = files.output(&["ctl", "--session", "t1", "doc.info"]);
        let info: Value = serde_json::from_str(&stdout(&info)).unwrap();
        assert_eq!(info["parse_failed"], true);
        assert_quits_in_order(&harness);
    }

    /// The real watcher.
    #[test]
    fn a_file_changed_to_such_a_text_and_back_does_not_end_the_viewer() {
        let files = Files::new();
        let harness = viewer(&files, "good.md", "Good b");
        for word in ["first", "second"] {
            files.write("good.md", BAD);
            harness
                .wait_for(|s| s.contains("# parser-net-mark *b*") && said(s), TIMEOUT)
                .unwrap();
            files.write("good.md", &format!("# {word} *b*\n"));
            harness
                .wait_for(|s| s.contains(&format!("{word} b")) && !said(s), TIMEOUT)
                .unwrap();
        }
        assert_quits_in_order(&harness);
    }

    /// What comes on standard input is parsed again as more of it arrives.
    #[test]
    fn standard_input_that_the_parser_failed_on_says_so_as_more_arrives() {
        let files = Files::new();
        let go = files.path("go");
        let line = format!(
            "{{ printf '# parser-net-mark *b*\\n'; \
             while [ ! -e '{go}' ]; do sleep 0.05; done; printf 'more\\n'; }} \
             | '{}' --no-query --session t1 -",
            env!("CARGO_BIN_EXE_pathlamp"),
        );
        let harness = shell(&files, &line);
        harness
            .wait_for(|s| s.contains("# parser-net-mark *b*"), TIMEOUT)
            .unwrap();
        let info = || -> Value {
            let answer = files.output(&["ctl", "--session", "t1", "doc.info", "path=-"]);
            serde_json::from_str(&stdout(&answer)).unwrap()
        };
        assert_eq!(info()["parse_failed"], true);
        files.write("go", "");
        harness.wait_for(|s| s.contains("more"), TIMEOUT).unwrap();
        let after = info();
        assert_eq!(after["parse_failed"], true, "{after}");
        assert_eq!(after["kind"], "text", "{after}");
        assert_quits_in_order(&harness);
    }

    /// `--debug-parse-panic THEN`, ended: its exit status and output.
    fn then_panics(then: &str) -> (u32, String) {
        let files = Files::new();
        let line = format!(
            "exec '{}' --no-query --debug-parse-panic {then}",
            env!("CARGO_BIN_EXE_pathlamp")
        );
        let harness = shell(&files, &line);
        let status = harness.wait_exit(TIMEOUT).unwrap();
        assert_eq!(harness.modes().unwrap(), RESTORED);
        let output = String::from_utf8_lossy(&harness.output()).into_owned();
        (status.exit_code(), output)
    }

    #[test]
    fn a_real_panic_of_another_thread_right_after_is_kept_and_printed_at_the_end() {
        let (status, output) = then_panics("worker");
        assert_eq!(status, 0, "{output}");
        assert_eq!(output.matches("panicked at").count(), 1, "{output}");
        assert!(output.contains("a worker panics for real"), "{output}");
        let back = output.find("\u{1b}[?1049l").unwrap();
        assert!(back < output.find("panicked at").unwrap(), "{output}");
    }

    #[test]
    fn a_real_panic_of_the_main_thread_right_after_ends_the_program_with_its_message() {
        let (status, output) = then_panics("main");
        assert_eq!(status, 101, "{output}");
        assert_eq!(output.matches("panicked at").count(), 1, "{output}");
        assert!(
            output.contains("the main thread panics for real"),
            "{output}"
        );
    }
}
