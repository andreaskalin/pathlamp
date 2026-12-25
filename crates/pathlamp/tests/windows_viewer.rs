//! `pathlamp FILE` in a Windows console: the viewer, on the built binary
//! in a pseudo-console. These tests only exist on Windows, and run on the
//! Windows CI job.
//!
//! What the keys do is what they do on Linux: there is no job control
//! (Ctrl-Z says so), Ctrl-C is bound to nothing in the default profile,
//! and `E` is bound to `user.open_editor` by a configuration file here.
#![cfg(windows)]

mod pseudo_console;

use std::fs;
use std::io;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use pathlamp_ptytest::{Harness, Screen, Size};
use pseudo_console::{
    DEADLINE, MARKER, PATHLAMP, SIZE, assert_ended_well, in_the_harness, mode, start, start_alone,
    type_keys, wait, wait_text,
};
use windows_sys::Win32::System::Console::{
    CONSOLE_MODE, ENABLE_ECHO_INPUT, ENABLE_LINE_INPUT, ENABLE_PROCESSED_INPUT,
};

/// Where the editor writes what it saw.
const EDITOR_OUT: &str = "VIEWER_TEST_EDITOR_OUT";

/// How many items the list of [`document`] has, one row each.
const ITEMS: usize = 200;

/// A heading, a long paragraph, a code block, then a list and a last
/// line.
fn document() -> String {
    let words: Vec<String> = (1..=30).map(|n| format!("word{n:02}")).collect();
    let mut text = format!(
        "# Title\n\n{}\n\n```rust\nfn main() {{}}\n```\n\n",
        words.join(" ")
    );
    for n in 1..=ITEMS {
        text.push_str(&format!("- item {n:03}\n"));
    }
    text.push_str("\nfind the needle here\n\nTHE-END\n");
    text
}

/// [`document`] in a directory of its own, removed on drop.
struct Document {
    path: PathBuf,
    _dir: tempfile::TempDir,
}

impl Document {
    fn new() -> Document {
        let dir = tempfile::Builder::new()
            .prefix("cl-win-")
            .tempdir()
            .unwrap();
        let path = dir.path().join("doc.md");
        fs::write(&path, document()).unwrap();
        Document { path, _dir: dir }
    }

    fn path(&self) -> &str {
        self.path.to_str().unwrap()
    }

    /// The path of `name` beside the document.
    fn beside(&self, name: &str) -> String {
        self.path.with_file_name(name).to_str().unwrap().to_owned()
    }
}

/// The row under the bar at the top: the first row of the view.
fn first_row(screen: &Screen) -> &str {
    &screen.rows()[1]
}

/// Waits until the start of the document is on the screen.
#[track_caller]
fn wait_opened(terminal: &Harness) -> Screen {
    wait(terminal, "the start of the document", |screen| {
        first_row(screen) == "# Title" && screen.contains("item 010")
    })
}

/// The shell running the viewer on `file`, once the document is there. It
/// may be drawn again at any time after that, so the screen of a later
/// moment can be empty: what is to be on it is waited for.
#[track_caller]
fn viewing(file: &Document) -> Harness {
    let terminal = start(&[file.path()], &[], None);
    wait_opened(&terminal);
    terminal
}

/// Quits with `q`; the shell has everything back.
#[track_caller]
fn quit(terminal: &Harness) {
    type_keys(terminal, "q");
    assert_ended_well(terminal, "item 0");
}

/// Down with `j`, seen: several times, since the heading held at the top
/// covers what the first lines down would change here. The last row is
/// the status line.
#[track_caller]
fn scroll_down(terminal: &Harness) {
    let view = |screen: &Screen| screen.rows()[..screen.rows().len() - 1].to_vec();
    let before = view(&wait(terminal, "a view to scroll", |screen| {
        screen.contains("item 0")
    }));
    type_keys(terminal, "jjjjj");
    wait(terminal, "the view further down", |screen| {
        view(screen) != before
    });
}

// Open, scroll, resize, quit.

#[test]
fn a_markdown_file_opens_with_its_text_and_frames() {
    let file = Document::new();
    let terminal = viewing(&file);
    let screen = wait(&terminal, "the text and the frame", |screen| {
        screen.contains("word01 word02") && screen.contains("┌ rust ─")
    });
    assert!(
        !screen.contains(MARKER),
        "the viewer is not on a screen of its own:\n{screen}"
    );
    quit(&terminal);
}

#[test]
fn j_a_page_down_and_g_scroll() {
    let file = Document::new();
    let terminal = viewing(&file);
    scroll_down(&terminal);
    // The page down key, as a terminal sends it.
    assert!(!terminal.screen().contains("item 035"));
    type_keys(&terminal, "\x1b[6~");
    wait(&terminal, "the next page", |screen| {
        screen.contains("item 035") && !screen.contains("word01")
    });
    type_keys(&terminal, "G");
    wait_text(&terminal, "THE-END");
    quit(&terminal);
}

#[test]
fn a_resize_lays_the_document_out_again() {
    let file = Document::new();
    let terminal = viewing(&file);
    let beside = |screen: &Screen| {
        screen
            .rows()
            .iter()
            .any(|row| row.contains("word01") && row.contains("word12"))
    };
    wait(&terminal, "the paragraph in one row", beside);
    terminal
        .resize(Size { cols: 60, rows: 20 })
        .unwrap_or_else(|error| panic!("could not resize: {error}"));
    wait(&terminal, "the paragraph wrapped at 60", |screen| {
        !beside(screen) && screen.contains("word01") && screen.contains("word30")
    });
    scroll_down(&terminal);
    quit(&terminal);
}

#[test]
fn q_ends_it_and_the_shell_has_its_modes_and_screen_back() {
    let file = Document::new();
    let terminal = viewing(&file);
    quit(&terminal);
}

// Search, an editor, the keys of the shell, other ways in and out.

/// Whether the `needle` of the line that holds it is drawn unlike the
/// text before it, in the screen that `output` draws.
fn needle_is_marked(output: &[u8]) -> bool {
    let mut terminal = vt100::Parser::new(SIZE.rows, SIZE.cols, 0);
    terminal.process(output);
    let screen = terminal.screen();
    let found = screen
        .rows(0, SIZE.cols)
        .zip(0u16..)
        .find_map(|(text, row)| {
            let start = text.find("find the needle here")?;
            Some((row, u16::try_from(text[..start].chars().count()).ok()?))
        });
    let Some((row, start)) = found else {
        return false;
    };
    let look = |column: u16| {
        screen.cell(row, column).map(|cell| {
            (
                cell.fgcolor(),
                cell.bgcolor(),
                cell.inverse(),
                cell.bold(),
                cell.underline(),
            )
        })
    };
    // "find the " is nine columns.
    look(start + 9) != look(start)
}

#[test]
fn a_search_finds_and_marks_the_word() {
    let file = Document::new();
    let terminal = viewing(&file);
    assert!(!terminal.screen().contains("needle"));
    type_keys(&terminal, "/needle\r");
    wait_text(&terminal, "find the needle here");
    terminal
        .wait_for_output(needle_is_marked, DEADLINE)
        .unwrap_or_else(|error| panic!("the word found is not marked: {error}"));
    quit(&terminal);
}

#[test]
fn an_editor_gets_every_key_and_the_viewer_comes_back() {
    let file = Document::new();
    let config = file.beside("config.toml");
    fs::write(&config, "[keys.document]\n\"E\" = \"user.open_editor\"\n").unwrap();
    let seen = file.beside("editor.txt");
    // The editor is this executable, running `child_editor`; what the
    // viewer adds (`+LINE FILE`) names no test.
    let executable = std::env::current_exe().unwrap();
    let executable = executable.to_str().unwrap();
    assert!(
        !executable.contains(char::is_whitespace),
        "`VISUAL` is cut at spaces: {executable}"
    );
    let editor = format!("{executable} child_editor --exact --ignored --nocapture");
    let terminal = start(
        &["--config", &config, file.path()],
        &[("VISUAL", &editor), (EDITOR_OUT, &seen)],
        None,
    );
    wait_opened(&terminal);
    type_keys(&terminal, "E");
    wait_text(&terminal, "editor-ready");
    // Keys that mean something to the viewer.
    type_keys(&terminal, "jq\r");
    wait(&terminal, "the viewer drawn again", |screen| {
        !screen.contains("editor-ready")
            && first_row(screen) == "# Title"
            && screen.contains("item 010")
    });
    let seen = fs::read_to_string(&seen).expect("what the editor saw");
    let (input_mode, line) = seen.split_once('\n').expect("two lines");
    assert_eq!(line, "jq", "the keys the editor got");
    let input_mode = CONSOLE_MODE::from_str_radix(input_mode, 16).unwrap();
    let cooked = ENABLE_LINE_INPUT | ENABLE_ECHO_INPUT | ENABLE_PROCESSED_INPUT;
    assert_eq!(
        input_mode & cooked,
        cooked,
        "the editor's console is not as a shell has it: {input_mode:x}"
    );
    scroll_down(&terminal);
    quit(&terminal);
}

#[test]
fn ctrl_z_says_there_is_no_job_control_and_the_viewer_goes_on() {
    let file = Document::new();
    let terminal = viewing(&file);
    type_keys(&terminal, "\x1a");
    wait_text(&terminal, "no job control");
    scroll_down(&terminal);
    quit(&terminal);
}

#[test]
fn ctrl_c_does_not_end_the_viewer() {
    let file = Document::new();
    let terminal = viewing(&file);
    type_keys(&terminal, "\x03");
    scroll_down(&terminal);
    quit(&terminal);
}

#[test]
fn a_document_through_a_pipe_is_viewed_and_the_keys_still_work() {
    let file = Document::new();
    let terminal = start(&[], &[], Some(file.path()));
    let screen = wait_opened(&terminal);
    assert!(screen.contains("┌ rust ─"), "{screen}");
    scroll_down(&terminal);
    type_keys(&terminal, "G");
    wait_text(&terminal, "THE-END");
    quit(&terminal);
}

#[test]
fn a_path_with_a_drive_letter_and_a_line_opens_at_the_line() {
    let file = Document::new();
    let path = file.path();
    assert!(
        path.chars().nth(1) == Some(':') && path.contains('\\'),
        "not a path with a drive letter: {path}"
    );
    let line = 1 + document()
        .lines()
        .position(|line| line == "- item 150")
        .unwrap();
    let terminal = start(&[&format!("{path}:{line}")], &[], None);
    wait_text(&terminal, "item 150");
    quit(&terminal);
}

#[test]
fn closing_the_pseudo_console_ends_the_viewer() {
    let file = Document::new();
    let terminal = start_alone(&[file.path()]);
    wait_opened(&terminal);
    terminal
        .close_console(DEADLINE)
        .unwrap_or_else(|error| panic!("pathlamp did not end with its console: {error}"));
}

/// `command`'s output, within the deadline.
fn output_of(mut command: Command) -> Output {
    let child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || sender.send(child.wait_with_output()));
    receiver
        .recv_timeout(DEADLINE)
        .expect("the command did not end in time")
        .unwrap()
}

/// `term.caps` of the running viewer, over its control pipe.
/// The console answers `CSI c` itself and does not pass it on, so it is
/// not in the output. The attributes in the report are that answer: they
/// are there only when the question was sent.
#[test]
fn the_viewer_asks_the_terminal_what_it_can_do() {
    let file = Document::new();
    let session = format!("cl-win-{}", std::process::id());
    let terminal = start(&["--session", &session, file.path()], &[], None);
    wait_opened(&terminal);
    let deadline = Instant::now() + DEADLINE;
    let report = loop {
        let mut ctl = Command::new(PATHLAMP);
        ctl.args(["ctl", "--session", &session, "term.caps"]);
        let output = output_of(ctl);
        assert!(output.status.success(), "{output:?}");
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        if report["query"]["primary_attributes"].is_array() {
            break report;
        }
        assert!(Instant::now() < deadline, "nothing was asked: {report}");
        thread::sleep(Duration::from_millis(50));
    };
    assert_eq!(report["caps"]["color"], "rgb", "{report}");
    quit(&terminal);
}

// The children.

/// The editor: reads one line, and writes down the input mode it found
/// and the line.
#[test]
#[ignore = "a child of the tests above"]
fn child_editor() {
    let Some(out) = std::env::var_os(EDITOR_OUT) else {
        return;
    };
    if !in_the_harness() {
        return;
    }
    let found = mode("CONIN$");
    println!("\neditor-ready");
    let mut line = String::new();
    io::stdin().read_line(&mut line).unwrap();
    fs::write(out, format!("{found:x}\n{}", line.trim_end())).unwrap();
}

#[test]
#[ignore = "a child of the tests above"]
fn child_shell() {
    pseudo_console::shell();
}
