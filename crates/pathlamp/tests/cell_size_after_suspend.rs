//! A window resized, or a font made larger, while the viewer is stopped
//! under a shell: the terminal tells the shell of it, not the viewer,
//! which reads the size again when it is continued and so has to ask
//! for the size of a cell again as well.
#![cfg(unix)]

use std::fmt::Write;
use std::path::Path;
use std::time::Duration;

use pathlamp_ptytest::{Harness, Options, Screen, Size};

/// Generous, so a loaded CI machine does not fail a test; every wait
/// ends as soon as its condition holds.
const TIMEOUT: Duration = Duration::from_secs(10);

const SIZE: Size = Size { cols: 80, rows: 24 };

/// The query for the size of a cell in pixels.
const CELL_SIZE: &[u8] = b"\x1b[16t";

/// What a terminal that shows pictures answers, and `G`: once the end
/// of the document is on the screen, the replies have been read.
const REPLIES_AND_G: &[u8] =
    b"\x1b]11;rgb:1e1e/1e1e/2e2e\x1b\\\x1b]10;rgb:cdcd/d6d6/f4f4\x1b\\\x1b_Gi=31;OK\x1b\\\x1b[6;20;9t\x1b[?62;22cG";

fn count(haystack: &[u8], needle: &[u8]) -> usize {
    haystack
        .windows(needle.len())
        .filter(|window| *window == needle)
        .count()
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

#[test]
fn a_viewer_continued_after_a_suspend_asks_for_the_cell_size_again() {
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-cells-")
        .tempdir()
        .unwrap();
    let mut text = String::new();
    for n in 1..=60 {
        write!(text, "Paragraph {n}.\n\n").unwrap();
    }
    text.push_str("The end.\n");
    let file = dir.path().join("notes.md");
    std::fs::write(&file, text).unwrap();

    let options = Options {
        no_query: false,
        ..Options::default()
    };
    let shell = &["+o", "emacs", "+o", "vi", "-i"];
    let harness = Harness::spawn(Path::new("/bin/sh"), shell, SIZE, options).unwrap();
    harness.wait_for(prompt_last, TIMEOUT).unwrap();
    let line = format!(
        "XDG_RUNTIME_DIR='{}' '{}' --query-timeout 60000 '{}'\r",
        dir.path().display(),
        env!("CARGO_BIN_EXE_pathlamp"),
        file.display()
    );
    harness.send_keys(&line).unwrap();
    harness
        .wait_for(|s| s.contains("Paragraph 1."), TIMEOUT)
        .unwrap();
    harness.send_raw(REPLIES_AND_G).unwrap();
    harness
        .wait_for(|s| s.contains("The end."), TIMEOUT)
        .unwrap();
    assert_eq!(count(&harness.output(), CELL_SIZE), 1, "in the batch");

    harness.send_raw(b"\x1a").unwrap();
    harness
        .wait_for(|s| s.contains("Stopped") && prompt_last(s), TIMEOUT)
        .unwrap();
    harness.resize(Size { cols: 60, rows: 18 }).unwrap();
    harness.send_keys("fg\r").unwrap();
    harness
        .wait_for_output(|bytes| count(bytes, CELL_SIZE) == 2, TIMEOUT)
        .unwrap();
    harness.send_raw(b"\x1b[6;26;12tq").unwrap();
    harness
        .wait_for(|s| !s.contains("The end.") && prompt_last(s), TIMEOUT)
        .unwrap();
}
