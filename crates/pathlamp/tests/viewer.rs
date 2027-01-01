//! `pathlamp FILE` on a terminal: the viewer, on the real binary in a
//! PTY. It shows the document as `pathlamp render` lays it out, quits
//! on `q` with the terminal restored, suspends on `ctrl-z` under a
//! job-control shell and redraws on `fg`, and never lets a file's escape
//! sequences reach the terminal.

mod common;

use std::path::{Path, PathBuf};
use std::time::Duration;

use pathlamp_ptytest::{Harness, Modes, Options, Screen, Size};
use serde_json::Value;

/// Generous, so a loaded CI machine does not fail a test; every wait
/// ends as soon as its predicate holds.
const TIMEOUT: Duration = Duration::from_secs(10);

const SIZE: Size = Size { cols: 80, rows: 24 };

/// The modes pathlamp holds the terminal in.
const ENTERED: Modes = Modes {
    raw: true,
    alternate_screen: true,
    cursor_visible: false,
    bracketed_paste: true,
};

/// The modes a shell expects to find.
const RESTORED: Modes = Modes {
    raw: false,
    alternate_screen: false,
    cursor_visible: true,
    bracketed_paste: false,
};

fn pathlamp() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_pathlamp"))
}

fn fixture(name: &str) -> PathBuf {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
        .join(name)
        .canonicalize()
        .unwrap()
}

/// Characters that are in `pathlamp render`'s text but not in the
/// modelled screen: a ratatui buffer drops zero-width characters that
/// do not join a grapheme.
const UNSEEN: [char; 3] = ['\u{200b}', '\u{2060}', '\u{feff}'];

/// The screen the viewer should show for `file` at [`SIZE`]: the first
/// rows of `pathlamp render` at its width, without [`UNSEEN`]
/// characters, the rest blank.
fn expected_screen(file: &Path) -> Vec<String> {
    let output = common::command(pathlamp())
        .args(["render", "--width", "80"])
        .arg(file)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    let text = String::from_utf8(output.stdout).unwrap();
    let mut rows: Vec<String> = text
        .lines()
        .take(usize::from(SIZE.rows) - 2)
        .map(|line| line.chars().filter(|c| !UNSEEN.contains(c)).collect())
        .collect();
    rows.resize(usize::from(SIZE.rows) - 2, String::new());
    rows
}

fn showing(expected: &[String]) -> impl Fn(&Screen) -> bool + '_ {
    move |screen| document_rows(screen) == expected
}

/// The rows of the screen between the breadcrumbs bar and the status
/// line.
fn document_rows(screen: &Screen) -> &[String] {
    let rows = screen.rows();
    &rows[1..rows.len() - 1]
}

/// pathlamp viewing `file` as the direct child of the harness, once the
/// document is on the screen.
fn viewing(file: &Path) -> Harness {
    let harness = Harness::spawn(
        pathlamp(),
        &[file.to_str().unwrap()],
        SIZE,
        Options::default(),
    )
    .unwrap();
    harness
        .wait_for(showing(&expected_screen(file)), TIMEOUT)
        .unwrap();
    harness
}

#[test]
fn pathlamp_file_shows_the_rendered_document_full_screen() {
    let harness = viewing(&fixture("fixtures/markdown/blocks.md"));
    let screen = harness.screen();
    assert_eq!(screen.rows()[1], "# ATX heading", "{screen}");
    assert!(screen.contains("┌ rust ─"), "{screen}");
    assert_eq!(harness.modes().unwrap(), ENTERED);
}

#[test]
fn q_quits_with_the_terminal_restored_and_exit_status_0() {
    let harness = viewing(&fixture("fixtures/markdown/blocks.md"));
    harness.send_keys("q").unwrap();
    let status = harness.wait_exit(TIMEOUT).unwrap();
    assert_eq!(status.exit_code(), 0, "{status:?}");
    assert_eq!(harness.modes().unwrap(), RESTORED);
}

#[test]
fn a_missing_file_is_doc_not_found_and_leaves_the_terminal_alone() {
    let harness =
        Harness::spawn(pathlamp(), &["/no/such/file.md"], SIZE, Options::default()).unwrap();
    let status = harness.wait_exit(TIMEOUT).unwrap();
    assert_eq!(status.exit_code(), 1, "{}", harness.screen());
    let text = harness.screen().rows().concat();
    let error: Value = serde_json::from_str(text.trim()).unwrap();
    assert_eq!(error["code"], 1001, "{text}");
    assert_eq!(harness.modes().unwrap(), RESTORED);
}

#[test]
fn a_file_s_escape_sequences_never_reach_the_terminal() {
    // Had any of them been executed, the screen would differ from the
    // sanitised text: a clear, a cursor jump or a colour change. A file
    // with an SGR sequence is coloured input, whose other sequences are
    // skipped (ansi-input); one without shows them as `^[`.
    for (file, shown) in [
        (
            "fixtures/hostile/escape-sequences.txt",
            &["Hostile content:", "Clear screen:  after"][..],
        ),
        (
            "fixtures/hostile/escape-sequences-no-sgr.txt",
            &["Hostile content, no SGR:", "Clear screen: ^[[2J^[[H after"],
        ),
        (
            "fixtures/hostile/c1-controls.bin",
            &["CSI: before \u{fffd}31m after"],
        ),
    ] {
        let harness = viewing(&fixture(file));
        for shown in shown {
            assert!(harness.screen().contains(shown), "{}", harness.screen());
        }
        harness.send_keys("q").unwrap();
        assert_eq!(harness.wait_exit(TIMEOUT).unwrap().exit_code(), 0);
    }
}

/// `/bin/sh` as an interactive shell with job control and without line
/// editing (as in `suspend.rs`), once it shows a prompt.
fn job_control_shell() -> Harness {
    let options = Options {
        no_query: false,
        ..Options::default()
    };
    let harness = Harness::spawn(
        Path::new("/bin/sh"),
        &["+o", "emacs", "+o", "vi", "-i"],
        SIZE,
        options,
    )
    .unwrap();
    harness.wait_for(prompt_last, TIMEOUT).unwrap();
    harness
}
/// Whether the shell's prompt (`$`, or `#` for root, as in a CI
/// container) is the last line with anything on it.
/// Whether the shell's prompt is the last line with anything on it.
fn prompt_last(screen: &Screen) -> bool {
    screen
        .rows()
        .iter()
        .rev()
        .find(|row| !row.is_empty())
        .is_some_and(|row| row.ends_with(['$', '#']))
}

#[test]
fn ctrl_z_under_a_job_control_shell_suspends_and_fg_redraws() {
    let file = fixture("fixtures/markdown/blocks.md");
    let expected = expected_screen(&file);
    let harness = job_control_shell();
    let line = format!(
        "'{}' --no-query '{}'\r",
        pathlamp().display(),
        file.display()
    );
    harness.send_keys(&line).unwrap();
    harness.wait_for(showing(&expected), TIMEOUT).unwrap();
    assert_eq!(harness.modes().unwrap(), ENTERED);

    harness.send_raw(&[0x1a]).unwrap();
    harness
        .wait_for(|s| s.contains("Stopped") && prompt_last(s), TIMEOUT)
        .unwrap();
    assert_eq!(harness.modes().unwrap(), RESTORED);

    harness.send_keys("fg\r").unwrap();
    harness.wait_for(showing(&expected), TIMEOUT).unwrap();
    assert_eq!(harness.modes().unwrap(), ENTERED);

    harness.send_keys("q").unwrap();
    harness
        .wait_for(|s| !s.contains("# ATX heading") && prompt_last(s), TIMEOUT)
        .unwrap();
    assert_eq!(harness.modes().unwrap(), RESTORED);
}

#[test]
fn view_commands_under_pathlamp_run_have_no_client() {
    for command in ["view.render", "view.info", "view.redraw"] {
        let output = common::command(pathlamp())
            .args(["run", command])
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1), "{command}");
        let error: Value = serde_json::from_slice(&output.stderr).unwrap();
        assert_eq!(error["code"], 1006, "{command}");
        assert_eq!(error["data"]["kind"], "view.no_client", "{command}");
    }
}

/// The last row of the screen: the status line.
fn status_line(screen: &Screen) -> String {
    screen.rows().last().unwrap().clone()
}

#[test]
fn the_status_line_shows_the_position_and_j_and_g_update_it() {
    let file = fixture("prompt.md");
    let text = std::fs::read_to_string(&file).unwrap();
    let lines = text.lines().count();
    let all: Vec<&str> = text.lines().collect();
    let last = all.iter().rposition(|l| !l.trim().is_empty()).unwrap() + 1;
    let harness = viewing(&file);
    let first = format!("1/{lines} 0%");
    let screen = harness
        .wait_for(|s| status_line(s).ends_with(&first), TIMEOUT)
        .unwrap();
    assert!(status_line(&screen).contains("prompt.md"), "{screen}");

    harness.send_keys("jjj").unwrap();
    let screen = harness
        .wait_for(|s| !status_line(s).ends_with(&first), TIMEOUT)
        .unwrap();
    assert!(
        status_line(&screen).contains(&format!("/{lines} ")),
        "{screen}"
    );

    harness.send_keys("G").unwrap();
    let screen = harness
        .wait_for(
            |s| status_line(s).contains(&format!("{last}/{lines} ")),
            TIMEOUT,
        )
        .unwrap();
    assert!(status_line(&screen).contains("prompt.md"), "{screen}");

    harness.send_keys("2").unwrap();
    harness
        .wait_for(|s| status_line(s).contains("prompt.md  2"), TIMEOUT)
        .unwrap();
    // A motion completes the count: nothing is pending any more.
    harness.send_keys("k").unwrap();
    harness
        .wait_for(|s| !status_line(s).contains("prompt.md  2"), TIMEOUT)
        .unwrap();
    harness.send_keys("q").unwrap();
    assert_eq!(harness.wait_exit(TIMEOUT).unwrap().exit_code(), 0);
}

#[test]
fn pathlamp_dir_shows_the_listing_and_enter_and_back_walk_it() {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-viewer-dir-")
        .tempdir()
        .unwrap();
    let dir = tmp.path();
    std::fs::write(dir.join("a.md"), "# Alpha\n").unwrap();
    std::fs::write(dir.join("b.txt"), "bravo text\n").unwrap();
    let argument = format!("{}/", dir.display());
    let harness =
        Harness::spawn(pathlamp(), &[argument.as_str()], SIZE, Options::default()).unwrap();
    // The status line is drawn after the rows: wait for both.
    harness
        .wait_for(
            |s| {
                s.rows()[1] == "a.md"
                    && s.rows()[2] == "b.txt"
                    && status_line(s).ends_with("1/2 0%")
            },
            TIMEOUT,
        )
        .unwrap();

    harness.send_keys("j").unwrap();
    harness
        .wait_for(|s| status_line(s).contains("2/2"), TIMEOUT)
        .unwrap();
    harness.send_keys("\r").unwrap();
    harness
        .wait_for(|s| s.contains("bravo text") && !s.contains("a.md"), TIMEOUT)
        .unwrap();
    harness.send_keys("H").unwrap();
    harness
        .wait_for(
            |s| s.rows()[1] == "a.md" && s.rows()[2] == "b.txt" && status_line(s).contains("2/2"),
            TIMEOUT,
        )
        .unwrap();
    harness.send_keys("q").unwrap();
    assert_eq!(harness.wait_exit(TIMEOUT).unwrap().exit_code(), 0);
}

#[test]
fn a_missing_directory_is_doc_not_found_in_the_viewer_too() {
    let harness = Harness::spawn(pathlamp(), &["/no/such/dir/"], SIZE, Options::default()).unwrap();
    let status = harness.wait_exit(TIMEOUT).unwrap();
    assert_eq!(status.exit_code(), 1, "{}", harness.screen());
    let text = harness.screen().rows().concat();
    let error: Value = serde_json::from_str(text.trim()).unwrap();
    assert_eq!(error["code"], 1001, "{text}");
}

/// `name.*zzz|` matches no character at any place of the line, and reads to
/// its end at each: that takes hours. A viewer that waited for it would not
/// draw the prompt again, nor leave.
#[test]
fn a_search_that_takes_hours_does_not_hold_the_viewer() {
    a_pattern_that_takes_hours_does_not_hold_the_viewer("vi", "/");
}

#[test]
fn a_filter_that_takes_hours_does_not_hold_the_viewer() {
    a_pattern_that_takes_hours_does_not_hold_the_viewer("less", "&");
}

/// `key` asks for the pattern in `profile`.
fn a_pattern_that_takes_hours_does_not_hold_the_viewer(profile: &str, key: &str) {
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-viewer-search-")
        .tempdir()
        .unwrap();
    let file = dir.path().join("line.txt");
    std::fs::write(&file, "name v ".repeat(150_000)).unwrap();
    let harness = Harness::spawn(
        pathlamp(),
        &["--keys", profile, file.to_str().unwrap()],
        SIZE,
        Options::default(),
    )
    .unwrap();
    let has = |text: &str| {
        let text = text.to_owned();
        move |screen: &Screen| screen.contains(&text)
    };
    let typed = format!("{key}name.*zzz|");
    harness.wait_for(has("name v name v"), TIMEOUT).unwrap();
    harness.send_keys(&typed).unwrap();
    harness.wait_for(has(&typed), TIMEOUT).unwrap();
    harness.send_keys("\r").unwrap();
    harness.wait_for(has("searching…"), TIMEOUT).unwrap();
    harness.send_keys("\x1b").unwrap();
    harness
        .wait_for(|screen| !screen.contains(&typed), TIMEOUT)
        .unwrap();
    harness.send_keys("q").unwrap();
    assert!(harness.wait_exit(TIMEOUT).unwrap().success());
}
