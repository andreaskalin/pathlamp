//! A signal that comes while a picture of 3 MB is sent gets the terminal
//! before the next turn of sending, however slow the terminal is: what is
//! counted is not time but the bytes of the picture that still come.

use std::path::Path;
use std::time::Duration;

use pathlamp_ptytest::{Harness, Modes, Options, Screen, Size};

use crate::terminal::Terminal;

const TIMEOUT: Duration = Duration::from_secs(20);

const SIZE: Size = Size { cols: 80, rows: 24 };

/// What the fixture has written of the picture when it sends itself the
/// signal. It then waits, in the middle of that turn, until the signal
/// thread asks for the terminal.
const BEFORE_THE_SIGNAL: usize = 10_000;

/// A chunk with its keys, at most.
const CHUNK: usize = 4096 + 100;

/// The picture was cut off at the end of the chunk that was being written.
#[track_caller]
fn cut_off_at_once(output: &[u8]) {
    let terminal = Terminal::after((10, 20), output);
    assert_eq!(terminal.faults(), [] as [&str; 0]);
    assert!(terminal.is_clean(), "{:?}", terminal.shown());
    assert_eq!(terminal.transfers(), 1);
    let output = String::from_utf8_lossy(output);
    let begun = output.find("\x1b_Gq=2,a=t").expect("a picture");
    let sent = output[begun..].find("\x1b_Gq=2,m=0\x1b\\").expect("an end");
    assert!(sent >= BEFORE_THE_SIGNAL, "{sent} bytes");
    assert!(sent <= BEFORE_THE_SIGNAL + CHUNK, "{sent} bytes");
}

#[test]
fn sigterm_gets_the_terminal_before_another_turn_of_sending() {
    let fixture = Path::new(env!("CARGO_BIN_EXE_pathlamp-term-fixture"));
    let steps = ["cell=10x20", "enter", "term-in-a-turn"];
    let harness = Harness::spawn(fixture, &steps, SIZE, Options::default()).unwrap();
    let exit = harness.wait_exit(TIMEOUT).unwrap();
    assert_eq!(exit.exit_code(), 143, "{}", harness.screen());
    let restored = Modes {
        raw: false,
        alternate_screen: false,
        cursor_visible: true,
        bracketed_paste: false,
    };
    assert_eq!(harness.modes().unwrap(), restored);
    cut_off_at_once(&harness.output());
}

/// And after `fg` the session goes on.
#[test]
fn sigtstp_gets_the_terminal_before_another_turn_of_sending() {
    let options = Options {
        no_query: false,
        ..Options::default()
    };
    // Without line editing, so that it changes no mode of its own.
    let arguments = ["+o", "emacs", "+o", "vi", "-i"];
    let harness = Harness::spawn(Path::new("/bin/sh"), &arguments, SIZE, options).unwrap();
    let fixture = env!("CARGO_BIN_EXE_pathlamp-term-fixture");
    let line = format!("'{fixture}' cell=10x20 enter tstp-in-a-turn hold leave\r");
    harness.send_keys(&line).unwrap();
    harness
        .wait_for(|screen| screen.contains("Stopped"), TIMEOUT)
        .unwrap();
    cut_off_at_once(&harness.output());
    harness.send_keys("fg\r").unwrap();
    harness
        .wait_for(|screen| screen.contains("fixture holding"), TIMEOUT)
        .unwrap();
    harness.send_keys("q").unwrap();
    let ended = |screen: &Screen| screen.contains("done");
    harness.wait_for(ended, TIMEOUT).unwrap();
}
