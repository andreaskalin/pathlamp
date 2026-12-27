//! Two `SIGTSTP` in a row, through the `pathlamp-term-fixture` binary.
#![cfg(unix)]

use std::path::Path;
use std::time::Duration;

use pathlamp_ptytest::{Harness, Options, Screen, Size};

const TIMEOUT: Duration = Duration::from_secs(20);

const SIZE: Size = Size { cols: 80, rows: 24 };

/// What the fixture's `hold` step shows.
const HOLDING: &str = "fixture holding, q to quit";

/// Whether the shell's prompt (`$`, or `#` for root) is the last line with
/// anything on it.
fn prompt_last(screen: &Screen) -> bool {
    let mut rows = screen.rows().iter().rev();
    rows.find(|row| !row.is_empty())
        .is_some_and(|row| row.trim_end().ends_with(['$', '#']))
}

/// The second is received before the process stops for the first, so it is
/// for that stop, whenever it is handled: one `fg` is enough.
#[test]
fn a_sigtstp_received_before_the_stop_for_another_does_not_stop_the_process_again() {
    let options = Options {
        no_query: false,
        ..Options::default()
    };
    let arguments = ["+o", "emacs", "+o", "vi", "-i"];
    let harness = Harness::spawn(Path::new("/bin/sh"), &arguments, SIZE, options).unwrap();
    harness.wait_for(prompt_last, TIMEOUT).unwrap();
    let fixture = env!("CARGO_BIN_EXE_pathlamp-term-fixture");
    let line = format!("'{fixture}' enter two-stops hold leave\n");
    harness.send_keys(&line).unwrap();
    let stopped = |screen: &Screen| screen.contains("Stopped") && prompt_last(screen);
    harness.wait_for(stopped, TIMEOUT).unwrap();
    harness.send_keys("fg\n").unwrap();
    // Each of the two is written before anything after it can happen.
    let stops = |output: &[u8]| String::from_utf8_lossy(output).matches("Stopped").count();
    let holds = |output: &[u8]| String::from_utf8_lossy(output).contains(HOLDING);
    let settled = |output: &[u8]| holds(output) || stops(output) > 1;
    harness.wait_for_output(settled, TIMEOUT).unwrap();
    assert_eq!(stops(&harness.output()), 1, "{}", harness.screen());
    harness.send_keys("q").unwrap();
    let ended = |screen: &Screen| screen.contains("done") && prompt_last(screen);
    harness.wait_for(ended, TIMEOUT).unwrap();
}
