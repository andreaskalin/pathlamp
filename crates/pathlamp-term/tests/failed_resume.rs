//! A resume that cannot have the terminal, through the
//! `pathlamp-term-fixture` binary.
#![cfg(unix)]

use std::path::Path;
use std::time::Duration;

use pathlamp_ptytest::{Harness, Modes, Options, Size};

const TIMEOUT: Duration = Duration::from_secs(20);

const SIZE: Size = Size { cols: 80, rows: 24 };

/// The process is still suspended then, and the next `SIGCONT` tries again.
#[test]
fn a_resume_that_fails_before_it_has_the_terminal_leaves_it_to_the_next_one() {
    let fixture = env!("CARGO_BIN_EXE_pathlamp-term-fixture");
    // Few descriptors, which the fixture uses up; and raw mode needs one,
    // since standard input is not the terminal.
    let command = format!("ulimit -n 64; exec '{fixture}' enter failed-resume leave </dev/null");
    let options = Options {
        no_query: false,
        ..Options::default()
    };
    let harness = Harness::spawn(Path::new("/bin/sh"), &["-c", &command], SIZE, options).unwrap();
    let status = harness.wait_exit(TIMEOUT).unwrap();
    let output = String::from_utf8_lossy(&harness.output()).into_owned();
    assert_eq!(status.exit_code(), 0, "{output:?}");
    let (_, after) = output.split_once("the first resume failed").unwrap();
    assert!(after.contains("\x1b[?1049h"), "{after:?}");
    assert!(after.contains("entered: true"), "{after:?}");
    let restored = Modes {
        raw: false,
        alternate_screen: false,
        cursor_visible: true,
        bracketed_paste: false,
    };
    assert_eq!(harness.modes().unwrap(), restored, "{output:?}");
}
