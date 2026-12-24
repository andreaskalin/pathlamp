//! Standard output processes escape sequences while
//! `tty::output_sequences` is held, and the console's mode is given back
//! by a drop, a panic and an interrupt. These tests only exist on
//! Windows, and run on the Windows CI job; as in `console_modes`, a test
//! runs one of the `child_*` tests in a pseudo-console and judges what it
//! prints.
#![cfg(windows)]

use std::fs::File;
use std::io;
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use pathlamp_platform::tty;
use pathlamp_ptytest::{Harness, Options, Screen, Size};
use windows_sys::Win32::System::Console::{
    CONSOLE_MODE, CTRL_BREAK_EVENT, ENABLE_PROCESSED_OUTPUT, ENABLE_VIRTUAL_TERMINAL_PROCESSING,
    ENABLE_WRAP_AT_EOL_OUTPUT, GenerateConsoleCtrlEvent, GetConsoleMode, SetConsoleMode,
};
use windows_sys::Win32::System::Threading::CREATE_NEW_PROCESS_GROUP;

const DEADLINE: Duration = Duration::from_secs(30);

/// The output mode of a shell: no virtual terminal processing.
const SHELL: CONSOLE_MODE = ENABLE_PROCESSED_OUTPUT | ENABLE_WRAP_AT_EOL_OUTPUT;

/// The same with it, and nothing else.
const PROCESSING: CONSOLE_MODE = SHELL | ENABLE_VIRTUAL_TERMINAL_PROCESSING;

/// Runs the child test `role` in a pseudo-console and returns the screen
/// once it has ended.
#[track_caller]
fn run_in_console(role: &str) -> Screen {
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
    console
        .wait_for(|screen| screen.contains("test result:"), DEADLINE)
        .unwrap_or_else(|error| panic!("{role} did not end: {error}"))
}

#[track_caller]
fn assert_says(screen: &Screen, line: &str) {
    assert!(screen.contains(line), "no `{line}`:\n{screen}");
}

#[test]
fn sequences_are_processed_while_held_and_the_mode_is_back_after_a_drop() {
    let screen = run_in_console("child_drops");
    assert_says(&screen, &format!("held: {PROCESSING:x} after: {SHELL:x}"));
}

#[test]
fn a_panic_gives_the_mode_back() {
    let screen = run_in_console("child_panics");
    assert_says(&screen, &format!("held: {PROCESSING:x} after: {SHELL:x}"));
}

/// Ctrl-Break stands for Ctrl-C, which cannot be sent to one process
/// alone; both go the same way.
#[test]
fn an_interrupt_gives_the_mode_back_and_ends_the_program() {
    let screen = run_in_console("child_interrupts_another");
    assert_says(
        &screen,
        &format!("held: {PROCESSING:x} after: {SHELL:x} success: false"),
    );
}

/// The console is there, but it is not where the output goes.
#[test]
fn a_console_is_left_alone_when_standard_output_is_a_pipe() {
    let screen = run_in_console("child_runs_another_into_a_pipe");
    assert_says(&screen, &format!("in a pipe: {SHELL:x}"));
}

// The children. Run only by the tests above.

/// As in `console_modes`: a child run by hand does nothing.
fn in_the_harness() -> bool {
    std::env::var("HOME").is_ok_and(|home| home.contains("pathlamp-ptytest-"))
}

fn console() -> File {
    File::options()
        .read(true)
        .write(true)
        .open("CONOUT$")
        .unwrap()
}

fn mode() -> CONSOLE_MODE {
    let console = console();
    let mut mode = 0;
    // SAFETY: the handle is open while `console` lives, and one mode is
    // written through the pointer.
    let done = unsafe { GetConsoleMode(console.as_raw_handle(), &mut mode) };
    assert_ne!(done, 0, "GetConsoleMode: {}", io::Error::last_os_error());
    mode
}

fn as_a_shell() {
    let console = console();
    // SAFETY: the handle is open while `console` lives.
    let done = unsafe { SetConsoleMode(console.as_raw_handle(), SHELL) };
    assert_ne!(done, 0, "SetConsoleMode: {}", io::Error::last_os_error());
}

/// This executable, to run the child test `role`.
fn another(role: &str) -> Command {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command.args([role, "--exact", "--ignored", "--nocapture"]);
    command
}

#[test]
#[ignore = "a child of the tests above"]
fn child_drops() {
    if !in_the_harness() {
        return;
    }
    as_a_shell();
    let sequences = tty::output_sequences().unwrap();
    let held = mode();
    drop(sequences);
    println!("\nheld: {held:x} after: {:x}", mode());
}

#[test]
#[ignore = "a child of the tests above"]
fn child_panics() {
    if !in_the_harness() {
        return;
    }
    as_a_shell();
    let mut held = 0;
    let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _sequences = tty::output_sequences().unwrap();
        held = mode();
        panic!("a panic while sequences are processed");
    }));
    assert!(caught.is_err());
    println!("\nheld: {held:x} after: {:x}", mode());
}

#[test]
#[ignore = "a child of the tests above"]
fn child_interrupts_another() {
    if !in_the_harness() {
        return;
    }
    as_a_shell();
    let mut other = another("child_holds")
        .creation_flags(CREATE_NEW_PROCESS_GROUP)
        .spawn()
        .unwrap();
    let end = Instant::now() + Duration::from_secs(10);
    while mode() == SHELL && Instant::now() < end {
        thread::sleep(Duration::from_millis(10));
    }
    let held = mode();
    // SAFETY: no memory is passed; the group is that of the child, which
    // has not been waited for.
    let sent = unsafe { GenerateConsoleCtrlEvent(CTRL_BREAK_EVENT, other.id()) };
    let error = io::Error::last_os_error();
    if sent == 0 {
        let _ = other.kill();
    }
    let status = other.wait().unwrap();
    assert_ne!(sent, 0, "GenerateConsoleCtrlEvent: {error}");
    println!(
        "\nheld: {held:x} after: {:x} success: {}",
        mode(),
        status.success()
    );
}

/// Holds the sequences until it is interrupted.
#[test]
#[ignore = "a child of the tests above"]
fn child_holds() {
    if !in_the_harness() {
        return;
    }
    let _sequences = tty::output_sequences().unwrap();
    thread::sleep(Duration::from_secs(15));
}

#[test]
#[ignore = "a child of the tests above"]
fn child_runs_another_into_a_pipe() {
    if !in_the_harness() {
        return;
    }
    as_a_shell();
    let output = another("child_reports_the_mode")
        .stdout(Stdio::piped())
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&output.stdout);
    let line = text.lines().find(|line| line.starts_with("in a pipe:"));
    println!("\n{}", line.unwrap_or("the other said nothing"));
}

#[test]
#[ignore = "a child of the tests above"]
fn child_reports_the_mode() {
    if !in_the_harness() {
        return;
    }
    let _sequences = tty::output_sequences().unwrap();
    println!("\nin a pipe: {:x}", mode());
}
