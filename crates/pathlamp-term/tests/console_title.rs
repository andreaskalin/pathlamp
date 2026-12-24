//! The title of a Windows console is the shell's again when pathlamp
//! leaves: there is no title stack there, so the title is read before the
//! first one is set and put back. These tests only exist on Windows, and
//! run on the Windows CI job; as in `console_input`, the program is run
//! in a pseudo-console, here a child test that is the shell too.
#![cfg(windows)]

use std::time::Duration;

use pathlamp_platform::tty;
use pathlamp_ptytest::{Harness, Options, Size};
use pathlamp_term::{lifecycle, title};

/// How long the child may take, a first start on a busy runner included.
const DEADLINE: Duration = Duration::from_secs(30);

#[test]
fn leaving_puts_the_title_back_each_time() {
    let options = Options {
        no_query: false,
        ..Options::default()
    };
    let size = Size {
        cols: 100,
        rows: 30,
    };
    let args = ["child_title", "--exact", "--ignored", "--nocapture"];
    let console = Harness::spawn(std::env::current_exe().unwrap(), &args, size, options).unwrap();
    // The pseudo-console asks where the cursor is, and holds the child's
    // output back until it is told (see `console_input`).
    let asked = |output: &[u8]| output.windows(4).any(|w| w == b"\x1b[6n");
    if console
        .wait_for_output(asked, Duration::from_secs(10))
        .is_ok()
    {
        console.send_raw(b"\x1b[1;1R").unwrap();
    }
    let screen = console
        .wait_for(|screen| screen.contains("test result:"), DEADLINE)
        .unwrap_or_else(|error| panic!("the child did not end: {error}"));
    for line in [
        "first: [the shell å] then [pathlamp: doc.md] then [the shell å]",
        "second: [another] then [pathlamp: doc.md] then [another]",
    ] {
        assert!(screen.contains(line), "no `{line}`:\n{screen}");
    }
}

/// The console's title, as text.
fn shown() -> String {
    tty::console_title().map_or_else(
        || "none".to_owned(),
        |title| String::from_utf16_lossy(&title),
    )
}

/// The titles before, while and after pathlamp has the terminal, where
/// the shell's is `shells`.
fn titles(shells: &str) -> String {
    let units: Vec<u16> = shells.encode_utf16().collect();
    tty::set_console_title(&units).unwrap();
    let before = shown();
    lifecycle::enter().unwrap();
    title::set("pathlamp: doc.md").unwrap();
    let during = shown();
    lifecycle::leave().unwrap();
    format!("[{before}] then [{during}] then [{}]", shown())
}

#[test]
#[ignore = "a child of the test above"]
fn child_title() {
    // The harness gives its child a home of its own: run by hand, this
    // does nothing to the terminal it is in.
    if !std::env::var("HOME").is_ok_and(|home| home.contains("pathlamp-ptytest-")) {
        return;
    }
    title::allow(true);
    let first = titles("the shell å");
    let second = titles("another");
    println!("\nfirst: {first}\nsecond: {second}");
}
