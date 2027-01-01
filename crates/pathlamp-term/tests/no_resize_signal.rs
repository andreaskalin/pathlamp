//! A reader that cannot listen for resizes says so, rather than start and
//! never hear of one. The `pathlamp-term-fixture` binary is given no more
//! files than it needs to open the terminal. Linux only, where it was tried.
#![cfg(target_os = "linux")]

use std::path::Path;
use std::time::Duration;

use pathlamp_ptytest::{Harness, Options, Size};

const TIMEOUT: Duration = Duration::from_secs(20);

/// `EMFILE`: glibc and musl word it differently.
const TOO_MANY_OPEN_FILES: &str = "(os error 24)";

#[test]
fn a_reader_that_cannot_listen_for_resizes_is_an_error() {
    let fixture = env!("CARGO_BIN_EXE_pathlamp-term-fixture");
    // The three standard streams and the terminal; none for the signal.
    let arguments = ["-c", "ulimit -n 4; exec \"$0\" keys", fixture];
    let size = Size { cols: 80, rows: 24 };
    let shell = Path::new("/bin/sh");
    let options = Options {
        no_query: false,
        ..Options::default()
    };
    let harness = Harness::spawn(shell, &arguments, size, options).unwrap();
    let screen = harness
        .wait_for(
            |s| s.contains(TOO_MANY_OPEN_FILES) || s.contains("ready"),
            TIMEOUT,
        )
        .unwrap();
    assert!(screen.contains(TOO_MANY_OPEN_FILES), "{screen}");
}
