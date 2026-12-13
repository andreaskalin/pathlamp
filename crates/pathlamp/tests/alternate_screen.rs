//! In place, with no alternate screen: `-X`, `CODELESS=-X` and
//! `--set term.alternate_screen=false` leave the last frame on the
//! terminal's main screen when codeless quits, as `less -X` does; the
//! default and a terminal without an alternate screen are checked too.
//! On the real binary in a PTY.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use pathlamp_ptytest::{Harness, Modes, Options, Screen, Size};

/// Generous, so a loaded CI machine does not fail a test; every wait
/// ends as soon as its predicate holds.
const TIMEOUT: Duration = Duration::from_secs(10);

const SIZE: Size = Size { cols: 80, rows: 24 };

/// The modes a shell expects to find.
const RESTORED: Modes = Modes {
    raw: false,
    alternate_screen: false,
    cursor_visible: true,
    bracketed_paste: false,
};

/// What the shell prints once codeless has exited: it lands where
/// codeless left the cursor.
const MARK: &str = "MARK";

fn codeless() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_pathlamp"))
}

/// A document of a hundred rows, `row-001` to `row-100`, longer than
/// the screen. Each test has a file of its own, named after it, so that
/// no test truncates another's document while it is being opened.
fn document(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("alternate-screen");
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("{name}.txt"));
    let text: String = (1..=100).map(|n| format!("row-{n:03}\n")).collect();
    fs::write(&path, text).unwrap();
    path
}

fn options(term: &str) -> Options {
    Options {
        term: term.into(),
        // `--no-query` goes to codeless, not to the shell.
        no_query: false,
        ..Options::default()
    }
}

/// `env codeless --no-query ARGS FILE` under `sh -c`, which prints
/// [`MARK`] after it and exits with codeless's status; once the document
/// is on the screen.
fn viewing(name: &str, env: &str, args: &str, term: &str) -> Harness {
    let script = format!(
        "{env} '{}' --no-query {args} '{}'; status=$?; printf {MARK}; exit $status",
        codeless().display(),
        document(name).display()
    );
    let harness = Harness::spawn("/bin/sh", &["-c", &script], SIZE, options(term)).unwrap();
    harness
        .wait_for(|s| s.contains("row-001"), TIMEOUT)
        .unwrap();
    harness
}

fn written(harness: &Harness) -> String {
    String::from_utf8_lossy(&harness.output()).into_owned()
}

/// `jjj`, then `q`: the frame after them must still be on the main screen
/// after the exit, without its last row (the status line, erased), with
/// the cursor at the start of the last row (where the shell's [`MARK`]
/// lands), no `1049` mode written, the modes restored and status 0.
fn assert_in_place(harness: &Harness) {
    // The first two rows walk the cursor to the scroll margin.
    harness.send_keys("jjj").unwrap();
    let last_frame = harness
        .wait_for(|s| s.contains("row-002") && !s.contains("row-001"), TIMEOUT)
        .unwrap();
    harness.send_keys("q").unwrap();
    let status = harness.wait_exit(TIMEOUT).unwrap();
    assert_eq!(status.exit_code(), 0, "{status:?}");
    let bytes = written(harness);
    assert!(!bytes.contains("\x1b[?1049"), "{bytes:?}");
    assert_eq!(harness.modes().unwrap(), RESTORED);
    let screen = harness.screen();
    let rows = screen.rows();
    let shown = last_frame.rows();
    assert_eq!(rows[..rows.len() - 1], shown[..shown.len() - 1], "{screen}");
    assert_eq!(rows[rows.len() - 1], MARK, "{screen}");
}

#[test]
fn each_test_gets_a_document_of_its_own() {
    assert_ne!(document("first"), document("second"));
}

#[test]
fn dash_x_leaves_the_last_frame_on_the_main_screen() {
    assert_in_place(&viewing("dash-x", "", "-X", "xterm-256color"));
}

#[test]
fn pathlamp_dash_x_in_the_environment_does_the_same() {
    assert_in_place(&viewing("env", "CODELESS=-X", "", "xterm-256color"));
}

#[test]
fn the_option_set_false_does_the_same() {
    assert_in_place(&viewing(
        "option-false",
        "",
        "--set term.alternate_screen=false",
        "xterm-256color",
    ));
}

#[test]
fn a_terminal_without_an_alternate_screen_enters_none_with_the_option_true() {
    let harness = viewing("no-alternate", "", "", "vt100");
    assert!(
        !written(&harness).contains("1049"),
        "{:?}",
        written(&harness)
    );
    assert!(!harness.modes().unwrap().alternate_screen);
    assert_in_place(&harness);
}

#[test]
fn by_default_the_alternate_screen_is_entered_and_left() {
    let harness = viewing("default", "", "", "xterm-256color");
    assert!(harness.modes().unwrap().alternate_screen);
    harness.send_keys("q").unwrap();
    assert_eq!(harness.wait_exit(TIMEOUT).unwrap().exit_code(), 0);
    let bytes = written(&harness);
    assert_eq!(bytes.matches("\x1b[?1049h").count(), 1, "{bytes:?}");
    assert_eq!(bytes.matches("\x1b[?1049l").count(), 1, "{bytes:?}");
    assert_eq!(harness.modes().unwrap(), RESTORED);
    assert!(!harness.screen().contains("row-001"));
}

/// Whether the shell's prompt (`$`, or `#` for root, as in a CI
/// container) is the last line with anything on it.
fn prompt_last(screen: &Screen) -> bool {
    screen
        .rows()
        .iter()
        .rev()
        .find(|row| !row.is_empty())
        .is_some_and(|row| row.ends_with(['$', '#']))
}

/// Runs a command line in the shell.
fn type_line(harness: &Harness, line: &str) {
    harness.send_keys(&format!("{line}\r")).unwrap();
}

#[test]
fn ctrl_z_with_dash_x_gives_the_terminal_back_in_place_and_fg_redraws_in_place() {
    // An interactive shell with job control and without line editing,
    // so that it changes no terminal mode of its own.
    let harness = Harness::spawn(
        Path::new("/bin/sh"),
        &["+o", "emacs", "+o", "vi", "-i"],
        SIZE,
        options("xterm-256color"),
    )
    .unwrap();
    harness.wait_for(prompt_last, TIMEOUT).unwrap();
    type_line(
        &harness,
        &format!(
            "'{}' --no-query -X '{}'",
            codeless().display(),
            document("ctrl-z").display()
        ),
    );
    let viewing = harness
        .wait_for(
            |s| s.contains("row-001") && s.rows().last().is_some_and(|row| !row.is_empty()),
            TIMEOUT,
        )
        .unwrap();
    let status_line = viewing.rows().last().unwrap().clone();
    assert!(!status_line.is_empty(), "{viewing}");
    harness.send_raw(&[0x1a]).unwrap();
    harness
        .wait_for(|s| s.contains("Stopped") && prompt_last(s), TIMEOUT)
        .unwrap();
    assert!(
        !written(&harness).contains("1049"),
        "{:?}",
        written(&harness)
    );
    assert_eq!(harness.modes().unwrap(), RESTORED);
    // The status line is erased, so the prompt does not sit under it.
    let stopped = harness.screen();
    assert!(!stopped.rows().contains(&status_line), "{stopped}");
    type_line(&harness, "fg");
    harness
        .wait_for(
            |s| {
                s.contains("row-001")
                    && !s.contains("Stopped")
                    && !s.contains("fg")
                    && s.rows().last() == Some(&status_line)
            },
            TIMEOUT,
        )
        .unwrap();
    assert_eq!(
        harness.modes().unwrap(),
        Modes {
            raw: true,
            alternate_screen: false,
            cursor_visible: false,
            bracketed_paste: true,
        }
    );
    assert!(
        !written(&harness).contains("1049"),
        "{:?}",
        written(&harness)
    );
    harness.send_keys("q").unwrap();
    harness.wait_for(prompt_last, TIMEOUT).unwrap();
    assert_eq!(harness.modes().unwrap(), RESTORED);
}

/// `codeless ARGS` with a home of its own and no `CODELESS`, without a
/// terminal; its standard output, after a 0 exit.
fn run(name: &str, args: &[&str]) -> String {
    let home = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("alternate-screen-{name}"));
    fs::create_dir_all(&home).unwrap();
    let output = common::command(codeless())
        .args(args)
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", home.join("xdg"))
        .env_remove("CODELESS_CONFIG")
        .env_remove("CODELESS")
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn the_option_is_true_by_default_and_false_with_dash_x() {
    let get = ["run", "config.get", "name=term.alternate_screen"];
    assert_eq!(run("default", &get).trim(), "true");
    let with_x: Vec<&str> = ["-X"].iter().chain(&get).copied().collect();
    assert_eq!(run("dash-x", &with_x).trim(), "false");
}

#[test]
fn the_option_and_the_flag_are_no_longer_marked_not_in_effect() {
    let list: serde_json::Value =
        serde_json::from_str(&run("describe", &["run", "config.list"])).unwrap();
    let description = list["options"]
        .as_array()
        .unwrap()
        .iter()
        .find(|option| option["name"] == "term.alternate_screen")
        .unwrap()["description"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(
        !description.to_lowercase().contains("not yet in effect"),
        "{description}"
    );
    let help = run("help", &["--help"]);
    let flag = help
        .lines()
        .find(|line| line.trim_start().starts_with("-X"))
        .unwrap_or_else(|| panic!("{help}"));
    assert!(!flag.contains("not in effect"), "{flag}");
}
