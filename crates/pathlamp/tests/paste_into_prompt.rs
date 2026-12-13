//! A terminal paste into the prompt on the real binary (release 2,
//! paste-into-prompt): the terminal sends a bracketed paste
//! (`ESC [ 200 ~` text `ESC [ 201 ~`) while the `/` prompt is open, and
//! the text lands in the prompt as if typed; Enter searches for it. An
//! escape sequence inside a paste reaches neither the prompt nor the
//! terminal.

use std::path::Path;
use std::time::Duration;

use pathlamp_ptytest::{Harness, Options, Screen, Size};

const TIMEOUT: Duration = Duration::from_secs(10);
const SIZE: Size = Size { cols: 80, rows: 24 };
const FIRST: &str = "The first paragraph of the document.";
const TARGET: &str = "Here is the hello world line.";

fn pathlamp() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_pathlamp"))
}

/// A document whose first screen shows [`FIRST`] and not [`TARGET`],
/// which is 40 paragraphs further down.
fn document() -> (tempfile::TempDir, String) {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-paste-into-prompt-")
        .tempdir()
        .unwrap();
    let mut text = format!("{FIRST}\n\n");
    for n in 2..=40 {
        text.push_str(&format!("Paragraph number {n}.\n\n"));
    }
    text.push_str(&format!("{TARGET}\n\nThe end.\n"));
    let path = tmp.path().join("paste.md");
    std::fs::write(&path, text).unwrap();
    let path = path.to_str().unwrap().to_owned();
    (tmp, path)
}

/// The last row: the prompt while one is open, else the status line,
/// which starts with the document's path, in the temp directory.
fn last_row(screen: &Screen) -> String {
    screen.rows().last().unwrap().trim().to_owned()
}

/// The viewer on [`document`] with the `/` prompt open and empty.
fn searching(path: &str) -> Harness {
    let harness = Harness::spawn(pathlamp(), &[path], SIZE, Options::default()).unwrap();
    harness.wait_for(|s| s.contains(FIRST), TIMEOUT).unwrap();
    assert!(!harness.screen().contains(TARGET));
    harness.send_keys("/").unwrap();
    harness.wait_for(|s| last_row(s) == "/", TIMEOUT).unwrap();
    harness
}

fn paste(harness: &Harness, text: &str) {
    let mut bytes = b"\x1b[200~".to_vec();
    bytes.extend_from_slice(text.as_bytes());
    bytes.extend_from_slice(b"\x1b[201~");
    harness.send_raw(&bytes).unwrap();
}

#[test]
fn a_bracketed_paste_into_the_search_prompt_is_searched_for_on_enter() {
    let (_tmp, path) = document();
    let harness = searching(&path);
    paste(&harness, "hello world");
    harness
        .wait_for(|s| last_row(s).starts_with("/hello world"), TIMEOUT)
        .unwrap();
    harness.send_keys("\r").unwrap();
    let screen = harness
        .wait_for(
            |s| !last_row(s).starts_with("/hello") && s.contains(TARGET),
            TIMEOUT,
        )
        .unwrap();
    assert!(!screen.contains(FIRST), "{screen}");
    harness.send_keys("q").unwrap();
    assert_eq!(harness.wait_exit(TIMEOUT).unwrap().exit_code(), 0);
}

#[test]
fn an_escape_sequence_in_a_paste_neither_clears_the_screen_nor_reaches_the_prompt() {
    let (_tmp, path) = document();
    let harness = searching(&path);
    paste(&harness, "hello\x1b[2J\x07\r\nworld");
    let screen = harness
        .wait_for(|s| last_row(s).starts_with("/hello[2J world"), TIMEOUT)
        .unwrap();
    // Nothing matches, so the view stays where it was, and it was not
    // cleared.
    assert!(screen.contains(FIRST), "{screen}");
    assert!(!screen.contains("^["), "{screen}");
    assert!(!screen.contains("\u{fffd}"), "{screen}");
    harness.send_keys("\x1b").unwrap();
    harness
        .wait_for(|s| !last_row(s).starts_with("/hello"), TIMEOUT)
        .unwrap();
    harness.send_keys("q").unwrap();
    assert_eq!(harness.wait_exit(TIMEOUT).unwrap().exit_code(), 0);
}

/// Release 2, paste-too-long-said: a paste of 17 MiB, which the
/// decoder once dropped without a word (it gave up on a paste once it
/// held 16 MiB without the end marker), puts its first 64 KiB into the
/// prompt and the status line says it was cut.
#[test]
fn a_paste_over_16_mib_puts_its_first_64_kib_in_the_prompt_and_says_it_was_cut() {
    let (_tmp, path) = document();
    let harness = searching(&path);
    // The letters a to z over and over: `cut` is nowhere in it, and
    // its first 64 KiB end in `mnop`.
    let text: String = (0..17 * 1024 * 1024)
        .map(|i| char::from(b'a' + (i % 26) as u8))
        .collect();
    paste(&harness, &text);
    let screen = harness
        .wait_for(
            |s| s.contains("paste cut to 64 KiB") && last_row(s).ends_with("klmnop"),
            Duration::from_secs(60),
        )
        .unwrap();
    assert!(screen.contains(FIRST), "{screen}");
    harness.send_keys("\x1b").unwrap();
    harness
        .wait_for(|s| !last_row(s).ends_with("klmnop"), TIMEOUT)
        .unwrap();
    harness.send_keys("q").unwrap();
    assert_eq!(harness.wait_exit(TIMEOUT).unwrap().exit_code(), 0);
}
