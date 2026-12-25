//! The built `pathlamp` in a Windows pseudo-console, as PowerShell in
//! Windows Terminal would start it: no `TERM`, `COLORTERM` or `LANG`,
//! and the console's modes as a shell has them, without virtual terminal
//! processing.
//!
//! The harness does not start `pathlamp` itself but this test executable,
//! to run the test `child_shell` (each test file that uses this has one,
//! which calls [`shell`]). That child stands in for the shell: it sets the
//! modes, writes a line, runs `pathlamp`, and once that has ended writes
//! the exit status and the modes before and after.

// Each test file uses a part of this.
#![allow(dead_code)]

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::windows::io::AsRawHandle;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use pathlamp_ptytest::{Harness, Options, Screen, Size};
use windows_sys::Win32::System::Console::{
    CONSOLE_CURSOR_INFO, CONSOLE_MODE, CTRL_BREAK_EVENT, CTRL_C_EVENT, ENABLE_ECHO_INPUT,
    ENABLE_LINE_INPUT, ENABLE_PROCESSED_INPUT, ENABLE_PROCESSED_OUTPUT, ENABLE_WRAP_AT_EOL_OUTPUT,
    GenerateConsoleCtrlEvent, GetConsoleCursorInfo, GetConsoleMode, SetConsoleCtrlHandler,
    SetConsoleMode,
};

/// How long to wait for one thing, a first start on a busy runner
/// included.
pub const DEADLINE: Duration = Duration::from_secs(30);

pub const SIZE: Size = Size {
    cols: 100,
    rows: 30,
};

pub const PATHLAMP: &str = env!("CARGO_BIN_EXE_pathlamp");

/// The line the shell writes before it runs `pathlamp`.
pub const MARKER: &str = "shell-before-pathlamp";

/// The arguments of `pathlamp`, separated by [`SEPARATOR`].
const ARGS: &str = "VIEWER_TEST_ARGS";
/// A file whose content the shell pipes to `pathlamp`.
const PIPE: &str = "VIEWER_TEST_PIPE";
/// A file; once it is there, the shell sends Ctrl-Break (see
/// [`press_break`]).
const BREAK: &str = "VIEWER_TEST_BREAK";
const SEPARATOR: char = '\x1f';

/// The options of a program in a Windows shell, with `env` added.
fn options(env: &[(&str, &str)]) -> Options {
    let mut added: Vec<(String, String)> = env
        .iter()
        .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
        .collect();
    // The control pipe is named after the user.
    if let Ok(user) = std::env::var("USERNAME") {
        added.push(("USERNAME".into(), user));
    }
    Options {
        no_query: false,
        bare: true,
        env: added,
        ..Options::default()
    }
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

fn spawn(bin: &str, args: &[&str], env: &[(&str, &str)]) -> Harness {
    let terminal = Harness::spawn(bin, args, SIZE, options(env)).unwrap();
    answer_the_pseudo_console(&terminal);
    terminal
}

/// `pathlamp` itself in the pseudo-console, with nothing between.
pub fn start_alone(args: &[&str]) -> Harness {
    start_alone_with(args, &[])
}

/// As [`start_alone`], with `env` added.
pub fn start_alone_with(args: &[&str], env: &[(&str, &str)]) -> Harness {
    spawn(PATHLAMP, args, env)
}

/// A shell in the pseudo-console that runs `pathlamp` with `args`, `env`
/// added, and `piped` (a file) on its standard input if given.
pub fn start(args: &[&str], env: &[(&str, &str)], piped: Option<&str>) -> Harness {
    let joined = args.join(&SEPARATOR.to_string());
    let mut env = env.to_vec();
    env.push((ARGS, &joined));
    if let Some(piped) = piped {
        env.push((PIPE, piped));
    }
    start_child("child_shell", &env)
}

/// The child test `name` of this test executable in the pseudo-console,
/// with `env` added.
pub fn start_child(name: &str, env: &[(&str, &str)]) -> Harness {
    let executable = std::env::current_exe().unwrap();
    let args = [name, "--exact", "--ignored", "--nocapture"];
    spawn(executable.to_str().unwrap(), &args, env)
}

/// The variable for [`start`] that lets [`press_break`] with the same
/// `file`, not there yet, press Ctrl-Break.
pub fn break_key(file: &str) -> (&'static str, &str) {
    (BREAK, file)
}

/// Presses Ctrl-Break in the pseudo-console of a shell that [`start`]
/// started with [`break_key`] of `file`. No byte a terminal sends stands
/// for that key, so the shell asks Windows for the event. It reaches the
/// programs of that console and no others: not this process, which is
/// not in it.
#[track_caller]
pub fn press_break(file: &str) {
    fs::write(file, "").unwrap();
}

/// Whether the shell has ended: its last line and the test runner's
/// after it, or a failure. The runner's line alone does not say so: an
/// editor that is a test executable prints one too.
fn shell_ended(screen: &Screen) -> bool {
    let text = screen.to_string();
    let last = text.split_once("modes-after:").map(|(_, rest)| rest);
    last.is_some_and(|rest| rest.contains("test result:")) || text.contains("test result: FAILED")
}

/// Waits until `predicate` holds, and returns the screen. Fails with the
/// screen when the deadline passes, or `pathlamp` ended first.
#[track_caller]
pub fn wait(terminal: &Harness, what: &str, predicate: impl Fn(&Screen) -> bool) -> Screen {
    let screen = terminal
        .wait_for(|screen| predicate(screen) || shell_ended(screen), DEADLINE)
        .unwrap_or_else(|error| panic!("waiting for {what}: {error}"));
    assert!(predicate(&screen), "no {what}; screen:\n{screen}");
    screen
}

/// Waits for `text` anywhere on the screen.
#[track_caller]
pub fn wait_text(terminal: &Harness, text: &str) -> Screen {
    wait(terminal, &format!("`{text}`"), |screen| {
        screen.contains(text)
    })
}

/// Types `keys` as a terminal sends them.
#[track_caller]
pub fn type_keys(terminal: &Harness, keys: &str) {
    terminal
        .send_keys(keys)
        .unwrap_or_else(|error| panic!("could not send {keys:?}: {error}"));
}

/// Waits for the shell to end, and returns the screen.
#[track_caller]
pub fn wait_shell_end(terminal: &Harness) -> Screen {
    // A pseudo-console does not end its output when the child ends, so
    // there is no exit to wait for.
    terminal
        .wait_for(shell_ended, DEADLINE)
        .unwrap_or_else(|error| panic!("pathlamp did not end: {error}"))
}

/// The rest of the screen's row that holds `label`.
#[track_caller]
pub fn after<'a>(screen: &'a Screen, label: &str) -> &'a str {
    screen
        .rows()
        .iter()
        .find_map(|row| row.split_once(label))
        .unwrap_or_else(|| panic!("no `{label}` on the screen:\n{screen}"))
        .1
        .trim()
}

/// `pathlamp` ended with status 0, and left the console's modes and the
/// shell's screen as they were: its own frame is gone.
#[track_caller]
pub fn assert_ended_well(terminal: &Harness, document_text: &str) {
    let screen = wait_shell_end(terminal);
    assert_eq!(after(&screen, "status:"), "0", "{screen}");
    assert_eq!(
        after(&screen, "modes-after:"),
        after(&screen, "modes-before:"),
        "the console's modes are not as before:\n{screen}"
    );
    assert!(
        screen.contains(MARKER),
        "the shell's screen is not back:\n{screen}"
    );
    assert!(
        !screen.contains(document_text),
        "the document is still on the screen:\n{screen}"
    );
}

/// The canonical path of the file or directory `path` as people write
/// it, `C:\...`: without the `\\?\` the standard library gives it.
#[track_caller]
pub fn plain(path: &Path) -> String {
    let canonical = fs::canonicalize(path).unwrap();
    let text = canonical.to_str().unwrap();
    let plain = text
        .strip_prefix(r"\\?\")
        .unwrap_or_else(|| panic!("no extended form: {text}"));
    assert_eq!(&plain[1..3], r":\", "not on a drive: {text}");
    plain.to_owned()
}

// The child.

/// Whether this process is a child a test started: the harness gives it
/// a home of its own. Run by hand (`--ignored`), a child does nothing to
/// the terminal it is in.
pub fn in_the_harness() -> bool {
    std::env::var("HOME").is_ok_and(|home| home.contains("pathlamp-ptytest-"))
}

fn console(name: &str) -> File {
    OpenOptions::new()
        .read(true)
        .write(true)
        .open(name)
        .unwrap_or_else(|error| panic!("open {name}: {error}"))
}

/// The mode of the console's input buffer (`CONIN$`) or of its active
/// screen buffer (`CONOUT$`).
pub fn mode(name: &str) -> CONSOLE_MODE {
    let console = console(name);
    let mut mode = 0;
    // SAFETY: the handle is open while `console` lives, and one mode is
    // written through the pointer.
    let done = unsafe { GetConsoleMode(console.as_raw_handle(), &mut mode) };
    assert_ne!(done, 0, "GetConsoleMode: {}", io::Error::last_os_error());
    mode
}

fn set_mode(name: &str, mode: CONSOLE_MODE) {
    let console = console(name);
    // SAFETY: the handle is open while `console` lives.
    let done = unsafe { SetConsoleMode(console.as_raw_handle(), mode) };
    assert_ne!(done, 0, "SetConsoleMode: {}", io::Error::last_os_error());
}

/// Whether the console shows its cursor.
fn cursor_visible() -> bool {
    let console = console("CONOUT$");
    let mut info = CONSOLE_CURSOR_INFO::default();
    // SAFETY: the handle is open while `console` lives, and one
    // `CONSOLE_CURSOR_INFO` is written through the pointer.
    let done = unsafe { GetConsoleCursorInfo(console.as_raw_handle(), &mut info) };
    assert_ne!(
        done,
        0,
        "GetConsoleCursorInfo: {}",
        io::Error::last_os_error()
    );
    info.bVisible != 0
}

unsafe extern "system" fn survive(event: u32) -> windows_sys::core::BOOL {
    i32::from(event == CTRL_C_EVENT || event == CTRL_BREAK_EVENT)
}

/// Lets this process live through Ctrl-C and Ctrl-Break, as a shell
/// does. Not the programs it starts: they inherit no handler function.
/// What they would inherit is that Ctrl-C is ignored, which whatever
/// started the tests may have asked for, so that is switched off.
fn survive_interrupts() {
    // SAFETY: no handler is passed in the first call; the function
    // passed in the second is there for as long as the process.
    let done = unsafe {
        SetConsoleCtrlHandler(None, 0) != 0 && SetConsoleCtrlHandler(Some(survive), 1) != 0
    };
    assert!(
        done,
        "SetConsoleCtrlHandler: {}",
        io::Error::last_os_error()
    );
}

/// Sends Ctrl-Break to every process of the console this one is in.
/// Only for a child in the harness: anywhere else that is the console of
/// whoever runs the tests.
pub fn send_break() {
    assert!(in_the_harness());
    // SAFETY: no memory is passed.
    let sent = unsafe { GenerateConsoleCtrlEvent(CTRL_BREAK_EVENT, 0) };
    assert_ne!(
        sent,
        0,
        "GenerateConsoleCtrlEvent: {}",
        io::Error::last_os_error()
    );
}

/// Sends Ctrl-Break once `file` is there, if it is in time.
fn send_break_when_asked(file: String) {
    thread::spawn(move || {
        let end = Instant::now() + 2 * DEADLINE;
        while Instant::now() < end {
            if Path::new(&file).exists() {
                send_break();
                return;
            }
            thread::sleep(Duration::from_millis(20));
        }
    });
}

fn modes() -> String {
    format!("{:x} {:x}", mode("CONIN$"), mode("CONOUT$"))
}

/// The shell's part, for the test `child_shell` of a file that uses
/// [`start`].
pub fn shell() {
    let Ok(args) = std::env::var(ARGS) else {
        return;
    };
    if !in_the_harness() {
        return;
    }
    assert_eq!(std::env::var_os("TERM"), None);
    survive_interrupts();
    if let Ok(file) = std::env::var(BREAK) {
        send_break_when_asked(file);
    }
    set_mode(
        "CONIN$",
        ENABLE_PROCESSED_INPUT | ENABLE_LINE_INPUT | ENABLE_ECHO_INPUT,
    );
    set_mode(
        "CONOUT$",
        ENABLE_PROCESSED_OUTPUT | ENABLE_WRAP_AT_EOL_OUTPUT,
    );
    let before = modes();
    println!("\n{MARKER}");
    let piped = std::env::var(PIPE).ok();
    let mut command = Command::new(PATHLAMP);
    command.args(args.split(SEPARATOR).filter(|arg| !arg.is_empty()));
    if piped.is_some() {
        command.stdin(Stdio::piped());
    }
    let mut pathlamp = command.spawn().expect("pathlamp starts");
    if let Some(piped) = piped {
        let content = fs::read(piped).expect("the piped file is read");
        let mut input = pathlamp.stdin.take().expect("a piped standard input");
        input.write_all(&content).expect("the document is written");
    }
    let status = pathlamp.wait().expect("pathlamp is waited for");
    match status.code() {
        Some(code) => println!("\nstatus: {code}"),
        None => println!("\nstatus: none"),
    }
    println!("modes-before: {before}");
    println!("cursor-visible: {}", cursor_visible());
    println!("modes-after: {}", modes());
}
