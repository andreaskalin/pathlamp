//! What pathlamp prints in a Windows console without the viewer: the
//! console processes escape sequences only when told to, so the output
//! that has them turns that on, and gives the shell its mode back. These
//! tests only exist on Windows, and run on the Windows CI job.
#![cfg(windows)]

mod pseudo_console;

use std::fs;

use pathlamp_ptytest::{Harness, Screen};
use pseudo_console::{SIZE, after, start, wait_shell_end};

const DOCUMENT: &str = "# Title\n\nSome **bold** words.\n";

/// The directory of a document, and its path.
fn document() -> (tempfile::TempDir, String) {
    let dir = tempfile::Builder::new()
        .prefix("cl-win-")
        .tempdir()
        .unwrap();
    let path = dir.path().join("doc.md");
    fs::write(&path, DOCUMENT).unwrap();
    let path = path.to_str().unwrap().to_owned();
    (dir, path)
}

/// The shell's screen after `pathlamp` ended well, the modes as before.
#[track_caller]
fn ended_well(terminal: &Harness) -> Screen {
    let screen = wait_shell_end(terminal);
    assert_eq!(after(&screen, "status:"), "0", "{screen}");
    assert_eq!(
        after(&screen, "modes-after:"),
        after(&screen, "modes-before:"),
        "the console's modes are not as before:\n{screen}"
    );
    screen
}

/// Whether the cell that starts `line` is drawn unlike an empty one.
fn is_styled(output: &[u8], line: &str) -> bool {
    let mut terminal = vt100::Parser::new(SIZE.rows, SIZE.cols, 0);
    terminal.process(output);
    let screen = terminal.screen();
    let row = screen
        .rows(0, SIZE.cols)
        .position(|text| text.trim_end() == line);
    let cell = row.and_then(|row| screen.cell(u16::try_from(row).ok()?, 0));
    cell.is_some_and(|cell| cell.bold() || cell.fgcolor() != vt100::Color::Default)
}

/// The document is there in its styles: no sequence is text on the
/// screen, and each line starts in the first column.
#[track_caller]
fn assert_rendered(terminal: &Harness) {
    let screen = ended_well(terminal);
    for line in ["# Title", "Some bold words."] {
        assert!(
            screen.rows().iter().any(|row| row == line),
            "no line `{line}`:\n{screen}"
        );
    }
    assert!(
        is_styled(&terminal.output(), "# Title"),
        "the heading has no style:\n{screen}"
    );
}

#[test]
fn render_draws_its_styles_and_gives_the_mode_back() {
    let (_dir, path) = document();
    assert_rendered(&start(&["render", &path], &[], None));
}

#[test]
fn a_file_that_fits_is_printed_in_its_styles() {
    let (_dir, path) = document();
    assert_rendered(&start(&["-F", &path], &[], None));
}

#[test]
fn a_document_through_a_pipe_that_fits_is_printed_in_its_styles() {
    let (_dir, path) = document();
    assert_rendered(&start(&["-F"], &[], Some(&path)));
}

/// Nothing to process, so nothing is changed either.
#[test]
fn render_without_colour_writes_the_plain_lines() {
    let (_dir, path) = document();
    let terminal = start(&["--color=never", "render", &path], &[], None);
    let screen = ended_well(&terminal);
    assert!(
        screen.rows().iter().any(|row| row == "Some bold words."),
        "{screen}"
    );
    assert!(!is_styled(&terminal.output(), "# Title"), "{screen}");
}

#[test]
#[ignore = "a child of the tests above"]
fn child_shell() {
    pseudo_console::shell();
}
