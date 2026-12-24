//! Reading the Windows console's records (`tty::InputDevice`), in a
//! pseudo-console: what a pause and the end of the viewer rely on. The
//! keys, pastes and resizes themselves are in pathlamp-term's
//! `console_input`. These tests only exist on Windows, and run on the
//! Windows CI job; as in `console_modes`, a test runs one of the
//! `child_*` tests in the pseudo-console and judges what it prints.
#![cfg(windows)]

use std::fs::File;
use std::io;
use std::os::windows::io::AsRawHandle;
use std::time::{Duration, Instant};

use pathlamp_platform::console::Output;
use pathlamp_platform::tty::{self, InputDevice};
use pathlamp_ptytest::{Harness, Options, Size};
use windows_sys::Win32::System::Console::{
    INPUT_RECORD, INPUT_RECORD_0, KEY_EVENT, KEY_EVENT_RECORD, KEY_EVENT_RECORD_0,
    WriteConsoleInputW,
};

const DEADLINE: Duration = Duration::from_secs(30);

/// Runs the child test `role` in a pseudo-console and asserts that it
/// printed `line`.
#[track_caller]
fn assert_child_says(role: &str, line: &str) {
    let options = Options {
        no_query: false,
        ..Options::default()
    };
    let size = Size {
        cols: 100,
        rows: 30,
    };
    let args = [role, "--exact", "--ignored", "--nocapture"];
    let console = Harness::spawn(std::env::current_exe().unwrap(), &args, size, options).unwrap();
    // The pseudo-console asks where the cursor is, and holds the child's
    // output back until it is told (see `console_modes`).
    let asked = |output: &[u8]| output.windows(4).any(|w| w == b"\x1b[6n");
    if console
        .wait_for_output(asked, Duration::from_secs(10))
        .is_ok()
    {
        console.send_raw(b"\x1b[1;1R").unwrap();
    }
    let screen = console
        .wait_for(|screen| screen.contains("test result:"), DEADLINE)
        .unwrap_or_else(|error| panic!("{role} did not end: {error}"));
    assert!(screen.contains(line), "no `{line}`:\n{screen}");
}

/// A program that takes the terminal over during a pause gets the keys
/// typed meanwhile, although the reader waits for the device.
#[test]
fn waiting_takes_nothing_from_another_reader() {
    assert_child_says(
        "child_waits_beside_another_reader",
        "waited: true true; the other read: a",
    );
}

#[test]
fn what_is_discarded_is_never_read_and_what_comes_later_is() {
    assert_child_says("child_discards", "read: b");
}

// The children. Run only by the tests above.

/// As in `console_modes`: a child run by hand does nothing.
fn in_the_harness() -> bool {
    std::env::var("HOME").is_ok_and(|home| home.contains("pathlamp-ptytest-"))
}

/// Presses the key of the letter `letter`, for whoever reads the console.
fn press(letter: u8) {
    let console = File::options()
        .read(true)
        .write(true)
        .open("CONIN$")
        .unwrap();
    let record = INPUT_RECORD {
        EventType: KEY_EVENT as u16,
        Event: INPUT_RECORD_0 {
            KeyEvent: KEY_EVENT_RECORD {
                bKeyDown: 1,
                wRepeatCount: 1,
                wVirtualKeyCode: u16::from(letter.to_ascii_uppercase()),
                wVirtualScanCode: 0,
                uChar: KEY_EVENT_RECORD_0 {
                    UnicodeChar: u16::from(letter),
                },
                dwControlKeyState: 0,
            },
        },
    };
    let mut written = 0;
    // SAFETY: the handle is open while `console` lives, one record is
    // read and one count written through the pointers.
    let done = unsafe { WriteConsoleInputW(console.as_raw_handle(), &record, 1, &mut written) };
    assert_eq!(
        (done != 0, written),
        (true, 1),
        "{}",
        io::Error::last_os_error()
    );
}

/// The first text `device` gives, past records that give none.
fn next_text(device: &mut InputDevice) -> String {
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end {
        if !device.wait(Duration::from_millis(100)).unwrap() {
            continue;
        }
        for output in device.read().unwrap() {
            if let Output::Bytes(bytes) = output {
                return String::from_utf8(bytes).unwrap();
            }
        }
    }
    "nothing".into()
}

#[test]
#[ignore = "a child of the tests above"]
fn child_waits_beside_another_reader() {
    if !in_the_harness() {
        return;
    }
    let raw = tty::raw_mode().unwrap();
    let waiting = tty::open_input().unwrap();
    let mut other = tty::open_input().unwrap();
    press(b'a');
    let wait = Duration::from_secs(5);
    let waited = (waiting.wait(wait).unwrap(), waiting.wait(wait).unwrap());
    let text = next_text(&mut other);
    drop(raw);
    println!(
        "\nwaited: {} {}; the other read: {text}",
        waited.0, waited.1
    );
}

#[test]
#[ignore = "a child of the tests above"]
fn child_discards() {
    if !in_the_harness() {
        return;
    }
    let raw = tty::raw_mode().unwrap();
    let mut input = tty::open_input().unwrap();
    press(b'a');
    tty::discard_input().unwrap();
    press(b'b');
    let text = next_text(&mut input);
    drop(raw);
    println!("\nread: {text}");
}
