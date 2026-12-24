//! The Windows console's size and modes (`pathlamp_platform::tty`), in a
//! pseudo-console. These tests only exist on Windows, and run on the
//! Windows CI job.
//!
//! A test starts this test executable again in a pseudo-console, to run
//! one of the `child_*` tests there. The child prints what it sees, and
//! the test judges it, so that a failure shows the child's screen.
#![cfg(windows)]

use std::fs::{File, OpenOptions};
use std::io::{self, Read};
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use pathlamp_platform::tty;
use pathlamp_ptytest::{Harness, Options, Screen, Size};
use windows_sys::Win32::System::Console::{
    CONSOLE_MODE, ENABLE_ECHO_INPUT, ENABLE_LINE_INPUT, ENABLE_PROCESSED_INPUT,
    ENABLE_PROCESSED_OUTPUT, ENABLE_VIRTUAL_TERMINAL_INPUT, ENABLE_VIRTUAL_TERMINAL_PROCESSING,
    ENABLE_WINDOW_INPUT, ENABLE_WRAP_AT_EOL_OUTPUT, GetConsoleMode, SetConsoleMode,
};
use windows_sys::Win32::System::Threading::DETACHED_PROCESS;

/// How long a child may take, a first start on a busy runner included.
const DEADLINE: Duration = Duration::from_secs(30);

const SIZE: Size = Size { cols: 97, rows: 31 };

// The pseudo-console.

/// Starts the child test `role` in a pseudo-console and returns the
/// screen once it has ended, passed or not.
fn run_in_console(role: &str) -> Screen {
    let executable = std::env::current_exe().unwrap();
    let options = Options {
        no_query: false,
        ..Options::default()
    };
    let args = [role, "--exact", "--ignored", "--nocapture"];
    let console = Harness::spawn(executable, &args, SIZE, options).unwrap();
    answer_the_pseudo_console(&console);
    // The test runner's last line. A pseudo-console does not end its
    // output when the child ends, so there is no exit to wait for.
    console
        .wait_for(|screen| screen.contains("test result:"), DEADLINE)
        .unwrap_or_else(|error| panic!("{role} did not end: {error}"))
}

/// `portable-pty` makes the pseudo-console with
/// `PSEUDOCONSOLE_INHERIT_CURSOR`: it asks its terminal where the cursor
/// is (`ESC [ 6 n`) and holds the child's output back until it is told.
/// A newer console host asks what the terminal is (`ESC [ c`) as well.
/// Not to be asked is not a failure here: what follows says what is.
fn answer_the_pseudo_console(console: &Harness) {
    let has = |output: &[u8], query: &[u8]| output.windows(query.len()).any(|w| w == query);
    let asked = console.wait_for_output(|output| has(output, b"\x1b[6n"), Duration::from_secs(10));
    let Ok(output) = asked else {
        return;
    };
    console.send_raw(b"\x1b[1;1R").unwrap();
    if has(&output, b"\x1b[c") || has(&output, b"\x1b[0c") {
        console.send_raw(b"\x1b[?61c").unwrap();
    }
}

/// The rest of the screen's row that holds `label`.
#[track_caller]
fn after<'a>(screen: &'a Screen, label: &str) -> &'a str {
    screen
        .rows()
        .iter()
        .find_map(|row| row.split_once(label))
        .unwrap_or_else(|| panic!("no `{label}` on the child's screen:\n{screen}"))
        .1
        .trim()
}

/// The input and output modes the child printed after `label`.
#[track_caller]
fn modes_after(screen: &Screen, label: &str) -> (CONSOLE_MODE, CONSOLE_MODE) {
    let text = after(screen, label);
    let mut numbers = text
        .split_whitespace()
        .map(|n| CONSOLE_MODE::from_str_radix(n, 16));
    match (numbers.next(), numbers.next()) {
        (Some(Ok(input)), Some(Ok(output))) => (input, output),
        _ => panic!("no modes after `{label}`: {text:?}\n{screen}"),
    }
}

/// The modes were those of a shell before, raw while raw mode was held,
/// and afterwards exactly as before.
#[track_caller]
fn assert_raw_and_back(screen: &Screen) {
    let (before_in, before_out) = modes_after(screen, "modes-before:");
    let (raw_in, raw_out) = modes_after(screen, "modes-raw:");
    let cooked = ENABLE_LINE_INPUT | ENABLE_ECHO_INPUT | ENABLE_PROCESSED_INPUT;
    assert_eq!(before_in & cooked, cooked, "the start:\n{screen}");
    assert_eq!(
        before_out & ENABLE_VIRTUAL_TERMINAL_PROCESSING,
        0,
        "{screen}"
    );
    assert_eq!(
        raw_in & cooked,
        0,
        "line, echo and processed input are off in raw mode:\n{screen}"
    );
    let events = ENABLE_VIRTUAL_TERMINAL_INPUT | ENABLE_WINDOW_INPUT;
    assert_eq!(
        raw_in & events,
        events,
        "virtual terminal input and window input are on in raw mode:\n{screen}"
    );
    let processing = ENABLE_PROCESSED_OUTPUT | ENABLE_VIRTUAL_TERMINAL_PROCESSING;
    assert_eq!(
        raw_out & processing,
        processing,
        "output processes virtual terminal sequences in raw mode:\n{screen}"
    );
    assert_eq!(
        modes_after(screen, "modes-after:"),
        (before_in, before_out),
        "the modes are not as before:\n{screen}"
    );
}

// The tests.

#[test]
fn the_size_is_the_one_the_console_was_made_with() {
    let screen = run_in_console("child_size");
    assert_eq!(after(&screen, "size:"), "97x31", "{screen}");
}

#[test]
fn dropping_raw_mode_gives_both_modes_back() {
    let screen = run_in_console("child_raw_mode_dropped");
    assert_raw_and_back(&screen);
}

#[test]
fn a_panic_while_raw_mode_is_held_gives_both_modes_back() {
    let screen = run_in_console("child_raw_mode_panic");
    assert_eq!(after(&screen, "caught:"), "true", "{screen}");
    assert_raw_and_back(&screen);
}

#[test]
fn a_console_that_processes_sequences_is_said_to_and_its_modes_stay() {
    let screen = run_in_console("child_vt_console");
    let before = modes_after(&screen, "modes-before:");
    assert_eq!(before.1 & ENABLE_VIRTUAL_TERMINAL_PROCESSING, 0, "{screen}");
    assert_eq!(modes_after(&screen, "modes-after:"), before, "{screen}");
    assert_eq!(after(&screen, "vt_console:"), "true", "{screen}");
}

/// A detached process has no console, so there is nothing for a call to
/// change either: each must say so with an error, and return.
#[test]
fn without_a_console_each_function_says_so_with_an_error() {
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args([
            "child_without_console",
            "--exact",
            "--ignored",
            "--nocapture",
        ])
        .env("PATHLAMP_TEST_DETACHED", "1")
        .creation_flags(DETACHED_PROCESS)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut stdout = child.stdout.take().unwrap();
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let mut text = String::new();
        let read = stdout.read_to_string(&mut text);
        let _ = sender.send(read.map(|_| text));
    });
    let text = receiver.recv_timeout(DEADLINE);
    // Ends a child that hangs; one that has ended is only reaped.
    let _ = child.kill();
    let _ = child.wait();
    let text = text
        .expect("the detached child did not end in time")
        .unwrap();
    for function in [
        "console: ",
        "size: ",
        "raw_mode: ",
        "open_input: ",
        "discard_input: ",
    ] {
        assert!(
            text.contains(&format!("{function}error")),
            "`{function}error` is not in the child's output:\n{text}"
        );
    }
    assert!(
        text.contains("vt_console: false"),
        "there is no console:\n{text}"
    );
}

// The children. Run only by the tests above.

#[test]
#[ignore = "a child of the tests above"]
fn child_vt_console() {
    if !in_the_harness() {
        return;
    }
    let consoles = Consoles::cooked();
    let before = consoles.modes();
    let processes = tty::vt_console();
    let after = consoles.modes();
    print_modes("modes-before:", before);
    print_modes("modes-after:", after);
    println!("\nvt_console: {processes}");
}

/// Whether this process is a child a test above started: the harness
/// gives it a home of its own. Run by hand (`--ignored`), a child does
/// nothing to the terminal it is in.
fn in_the_harness() -> bool {
    std::env::var("HOME").is_ok_and(|home| home.contains("pathlamp-ptytest-"))
}

fn console(name: &str) -> File {
    OpenOptions::new()
        .read(true)
        .write(true)
        .open(name)
        .unwrap_or_else(|error| panic!("open {name}: {error}"))
}

fn mode(console: &File) -> CONSOLE_MODE {
    let mut mode = 0;
    // SAFETY: the handle is open while `console` lives, and one mode is
    // written through the pointer.
    let done = unsafe { GetConsoleMode(console.as_raw_handle(), &mut mode) };
    assert_ne!(done, 0, "GetConsoleMode: {}", io::Error::last_os_error());
    mode
}

fn set_mode(console: &File, mode: CONSOLE_MODE) {
    // SAFETY: the handle is open while `console` lives.
    let done = unsafe { SetConsoleMode(console.as_raw_handle(), mode) };
    assert_ne!(done, 0, "SetConsoleMode: {}", io::Error::last_os_error());
}

/// The console's modes, after putting them as a shell has them, so that
/// every mode raw mode is to change is the other way round first.
struct Consoles {
    input: File,
    output: File,
}

impl Consoles {
    fn cooked() -> Consoles {
        let input = console("CONIN$");
        let output = console("CONOUT$");
        set_mode(
            &input,
            ENABLE_PROCESSED_INPUT | ENABLE_LINE_INPUT | ENABLE_ECHO_INPUT,
        );
        set_mode(&output, ENABLE_PROCESSED_OUTPUT | ENABLE_WRAP_AT_EOL_OUTPUT);
        Consoles { input, output }
    }

    fn modes(&self) -> (CONSOLE_MODE, CONSOLE_MODE) {
        (mode(&self.input), mode(&self.output))
    }
}

fn print_modes(label: &str, (input, output): (CONSOLE_MODE, CONSOLE_MODE)) {
    println!("\n{label} {input:x} {output:x}");
}

#[test]
#[ignore = "a child of the tests above"]
fn child_size() {
    if !in_the_harness() {
        return;
    }
    match tty::size() {
        Ok(size) => println!("\nsize: {}x{}", size.cols, size.rows),
        Err(error) => println!("\nsize: {error}"),
    }
}

#[test]
#[ignore = "a child of the tests above"]
fn child_raw_mode_dropped() {
    if !in_the_harness() {
        return;
    }
    let consoles = Consoles::cooked();
    let before = consoles.modes();
    let during = {
        let _raw = tty::raw_mode().unwrap_or_else(|error| panic!("raw_mode: {error}"));
        consoles.modes()
    };
    let after = consoles.modes();
    print_modes("modes-before:", before);
    print_modes("modes-raw:", during);
    print_modes("modes-after:", after);
}

#[test]
#[ignore = "a child of the tests above"]
fn child_raw_mode_panic() {
    if !in_the_harness() {
        return;
    }
    let consoles = Consoles::cooked();
    print_modes("modes-before:", consoles.modes());
    let caught = std::panic::catch_unwind(|| {
        let _raw = tty::raw_mode().unwrap_or_else(|error| panic!("raw_mode: {error}"));
        print_modes("modes-raw:", consoles.modes());
        panic!("a panic while raw mode is held");
    });
    print_modes("modes-after:", consoles.modes());
    println!("\ncaught: {}", caught.is_err());
}

fn print_outcome<T>(function: &str, result: io::Result<T>) {
    match result {
        Ok(_) => println!("\n{function}: ok"),
        Err(error) => println!("\n{function}: error: {error}"),
    }
}

#[test]
#[ignore = "a child of the tests above"]
fn child_without_console() {
    if std::env::var_os("PATHLAMP_TEST_DETACHED").is_none() {
        return;
    }
    print_outcome("console", File::open("CONIN$"));
    print_outcome("size", tty::size());
    print_outcome("raw_mode", tty::raw_mode());
    print_outcome("open_input", tty::open_input());
    print_outcome("discard_input", tty::discard_input());
    println!("\nvt_console: {}", tty::vt_console());
}
