//! `pathlamp FILE` in a Windows console: the viewer, on the built binary
//! in a pseudo-console. These tests only exist on Windows, and run on the
//! Windows CI job.
#![cfg(windows)]

mod pseudo_console;

use std::fs;
use std::path::PathBuf;

use pathlamp_ptytest::{Harness, Screen, Size};
use pseudo_console::{MARKER, assert_ended_well, start, type_keys, wait, wait_text};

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

/// The shell running the viewer on `file`, once the document is there.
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
    let before = view(&terminal.screen());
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
    let screen = terminal.screen();
    assert!(screen.contains("word01 word02"), "{screen}");
    assert!(screen.contains("┌ rust ─"), "{screen}");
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
    assert!(beside(&terminal.screen()), "{}", terminal.screen());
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

#[test]
#[ignore = "a child of the tests above"]
fn child_shell() {
    pseudo_console::shell();
}
