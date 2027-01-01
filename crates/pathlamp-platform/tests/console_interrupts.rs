//! While `signals::ignore_interrupts` is held, Ctrl-C ends the program
//! that was started meanwhile and not this process; once it is given
//! back, this process is ended again. What `foreground` tests on a Unix.
//! These tests only exist on Windows, and run on the Windows CI job; as
//! in `console_modes`, a test runs one of the `child_*` tests in a
//! pseudo-console and judges what it prints.
#![cfg(windows)]

use std::io;
use std::process::Command;
use std::thread;
use std::time::Duration;

use pathlamp_platform::signals::ignore_interrupts;
use pathlamp_platform::spawn::{Input, Output, RunSpec, run};
use pathlamp_ptytest::{Harness, Options, Size};
use windows_sys::Win32::Foundation::STATUS_CONTROL_C_EXIT;
use windows_sys::Win32::System::Console::{
    CTRL_BREAK_EVENT, CTRL_C_EVENT, ENABLE_ECHO_INPUT, ENABLE_LINE_INPUT, ENABLE_PROCESSED_INPUT,
    GetStdHandle, STD_INPUT_HANDLE, SetConsoleCtrlHandler, SetConsoleMode,
};

const DEADLINE: Duration = Duration::from_secs(30);

/// How long a child waits for the Ctrl-C that ends it: longer than the
/// test waits for that.
const LONGER: Duration = Duration::from_secs(60);

/// What Windows ends a program with that leaves Ctrl-C to it.
const ENDED_BY_CTRL_C: i32 = STATUS_CONTROL_C_EXIT;

#[track_caller]
fn wait_says(console: &Harness, line: &str) {
    let ended = "test result: FAILED";
    let screen = console
        .wait_for(
            |screen| screen.contains(line) || screen.contains(ended),
            DEADLINE,
        )
        .unwrap_or_else(|error| panic!("waiting for `{line}`: {error}"));
    assert!(screen.contains(line), "no `{line}`:\n{screen}");
}

#[test]
fn ctrl_c_ends_the_program_and_not_this_process_until_the_guard_is_dropped() {
    let options = Options {
        no_query: false,
        ..Options::default()
    };
    let size = Size {
        cols: 100,
        rows: 30,
    };
    let args = ["child_shell", "--exact", "--ignored", "--nocapture"];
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
    wait_says(&console, "program: ready");
    console.send_raw(b"\x03").unwrap();
    wait_says(&console, &format!("program: {ENDED_BY_CTRL_C:x}"));
    wait_says(&console, "guard: dropped");
    console.send_raw(b"\x03").unwrap();
    wait_says(&console, &format!("holder: {ENDED_BY_CTRL_C:x}"));
}

// The children. Run only by the test above.

/// As in `console_modes`: a child run by hand does nothing.
fn in_the_harness() -> bool {
    std::env::var("HOME").is_ok_and(|home| home.contains("pathlamp-ptytest-"))
}

/// The arguments that make this executable run the child test `role`.
fn arguments(role: &str) -> [String; 4] {
    [role, "--exact", "--ignored", "--nocapture"].map(str::to_owned)
}

fn code(code: Option<i32>) -> String {
    code.map_or_else(|| "no code".to_owned(), |code| format!("{code:x}"))
}

unsafe extern "system" fn survive(event: u32) -> windows_sys::core::BOOL {
    i32::from(event == CTRL_C_EVENT || event == CTRL_BREAK_EVENT)
}

/// Lives through Ctrl-C, as a shell does, and says how `child_holds`
/// ended.
#[test]
#[ignore = "a child of the test above"]
fn child_shell() {
    if !in_the_harness() {
        return;
    }
    // Ctrl-C is a signal, and nothing this process inherited says to
    // ignore it, which the programs it starts would inherit too.
    // SAFETY: the standard input is the console's, open for as long as
    // the process; no handler is passed in the second call, and the
    // function passed in the third is there for as long as the process.
    let done = unsafe {
        SetConsoleMode(
            GetStdHandle(STD_INPUT_HANDLE),
            ENABLE_PROCESSED_INPUT | ENABLE_LINE_INPUT | ENABLE_ECHO_INPUT,
        ) != 0
            && SetConsoleCtrlHandler(None, 0) != 0
            && SetConsoleCtrlHandler(Some(survive), 1) != 0
    };
    assert!(done, "{}", io::Error::last_os_error());
    let status = Command::new(std::env::current_exe().unwrap())
        .args(arguments("child_holds"))
        .status()
        .unwrap();
    println!("\nholder: {}", code(status.code()));
}

/// Runs a program while it holds the guard, and waits for its own end
/// after.
#[test]
#[ignore = "a child of the test above"]
fn child_holds() {
    if !in_the_harness() {
        return;
    }
    let program = RunSpec {
        program: std::env::current_exe().unwrap(),
        args: arguments("child_program").map(Into::into).to_vec(),
        env: Vec::new(),
        stdin: Input::Terminal,
        stdout: Output::Inherit,
        stderr: Output::Inherit,
        limit: 0,
        own_group: false,
    };
    {
        let _ignored = ignore_interrupts().unwrap();
        let finished = run(program).unwrap().wait().unwrap();
        println!("\nprogram: {}", code(finished.code));
    }
    println!("guard: dropped");
    thread::sleep(LONGER);
}

#[test]
#[ignore = "a child of the test above"]
fn child_program() {
    if !in_the_harness() {
        return;
    }
    println!("\nprogram: ready");
    thread::sleep(LONGER);
}
