//! What [`pathlamp_term::input::Reader`] gets in a terminal: keys, a
//! paste and a resize. Written for the Windows console, where the test
//! is a pseudo-console; the same test runs in a PTY elsewhere, so that
//! "as on Linux" is what Linux does, not what the test's writer thought.
//! The program in the terminal is the fixture's `keys` step.

use std::time::Duration;

use pathlamp_ptytest::{Harness, Options, Screen, Size};

/// How long to wait for one thing, a first start on a busy runner
/// included.
const DEADLINE: Duration = Duration::from_secs(30);

fn start(step: &str) -> Harness {
    let options = Options {
        no_query: false,
        ..Options::default()
    };
    let size = Size {
        cols: 100,
        rows: 30,
    };
    let terminal = Harness::spawn(
        env!("CARGO_BIN_EXE_pathlamp-term-fixture"),
        &[step],
        size,
        options,
    )
    .unwrap();
    if cfg!(windows) {
        answer_the_pseudo_console(&terminal);
    }
    terminal
}

/// `portable-pty` makes the pseudo-console with
/// `PSEUDOCONSOLE_INHERIT_CURSOR`: it asks its terminal where the cursor
/// is (`ESC [ 6 n`) and holds the child's output back until it is told.
/// A newer console host asks what the terminal is (`ESC [ c`) as well.
/// Not to be asked is not a failure here: what follows says what is.
fn answer_the_pseudo_console(terminal: &Harness) {
    let has = |output: &[u8], query: &[u8]| output.windows(query.len()).any(|w| w == query);
    let asked = terminal.wait_for_output(|output| has(output, b"\x1b[6n"), Duration::from_secs(10));
    let Ok(output) = asked else {
        return;
    };
    terminal.send_raw(b"\x1b[1;1R").unwrap();
    if has(&output, b"\x1b[c") || has(&output, b"\x1b[0c") {
        terminal.send_raw(b"\x1b[?61c").unwrap();
    }
}

/// Waits for `line` on the screen, or for the fixture to say that it
/// failed, and returns the screen.
#[track_caller]
fn wait_line(terminal: &Harness, line: &str) -> Screen {
    let failed =
        |screen: &Screen| screen.contains("pathlamp-term-fixture:") || screen.contains("panicked");
    let screen = terminal
        .wait_for(|screen| screen.contains(line) || failed(screen), DEADLINE)
        .unwrap_or_else(|error| panic!("no `{line}`: {error}"));
    assert!(screen.contains(line), "no `{line}`; screen:\n{screen}");
    screen
}

/// Types `bytes` as a terminal sends them and waits for the line they
/// are reported as.
#[track_caller]
fn send(terminal: &Harness, bytes: &str, line: &str) {
    terminal
        .send_keys(bytes)
        .unwrap_or_else(|error| panic!("could not send {bytes:?}: {error}"));
    wait_line(terminal, line);
}

/// Everything the story asks for, one at a time, each seen before the
/// next is sent; then `q`.
#[track_caller]
fn everything_arrives(terminal: &Harness) {
    send(terminal, "a", "key Char('a')");
    send(terminal, "å", r"key Char('\u{e5}')");
    send(terminal, "😀", r"key Char('\u{1f600}')");
    send(terminal, "\x1b[A", "key Up");
    send(terminal, "\x1b", "key Esc");
    send(
        terminal,
        "\x1b[200~two words å\x1b[201~",
        r#"paste "two words \u{e5}""#,
    );
    terminal
        .resize(Size { cols: 90, rows: 25 })
        .unwrap_or_else(|error| panic!("could not resize: {error}"));
    wait_line(terminal, "resize 90x25");
    send(terminal, "z", "key Char('z')");
    terminal.send_keys("q").unwrap();
}

#[test]
fn keys_an_arrow_escape_a_paste_and_a_resize_arrive() {
    let terminal = start("keys");
    wait_line(&terminal, "ready");
    everything_arrives(&terminal);
    wait_line(&terminal, "done");
}

/// Windows only: elsewhere the fixture's raw mode is that of standard
/// input, which here is the pipe.
#[cfg(windows)]
#[test]
fn a_document_on_standard_input_does_not_disturb_the_keys() {
    let terminal = start("keys-beside-a-document");
    wait_line(&terminal, "ready");
    wait_line(&terminal, "standard input is not a terminal");
    everything_arrives(&terminal);
    wait_line(&terminal, "document \"the document\\n\"");
    wait_line(&terminal, "done");
}
