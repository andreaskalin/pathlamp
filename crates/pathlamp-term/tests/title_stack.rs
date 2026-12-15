//! The window title and xterm's title stack in a real pseudo-terminal,
//! through the `pathlamp-term-fixture` binary (ext 3, session-title).
//!
//! When the session writes a title (`title::allow(true)` before the
//! terminal is entered), the reader's own title is pushed on the stack
//! (`CSI 22 ; 2 t`) when the terminal is taken over, before the first
//! title, and popped (`CSI 23 ; 2 t`) by the one restore routine: on
//! quit, on suspend, on a panic and on a signal. Resuming pushes it
//! again and writes pathlamp's title again, which the pop on suspend
//! took away. A session that does not write a title touches no stack.
//!
//! Decisions the tests pin (the story is silent on them): a title set
//! again unchanged writes nothing; after a resume the last title is
//! written again, after the push.

#![cfg(unix)]

use std::path::Path;
use std::time::Duration;

use pathlamp_ptytest::{Harness, Options, Screen, Signal, Size};

const TIMEOUT: Duration = Duration::from_secs(10);
const SIZE: Size = Size { cols: 80, rows: 24 };

/// Pushes the window title on xterm's title stack.
const PUSH: &str = "\x1b[22;2t";
/// Pops it.
const POP: &str = "\x1b[23;2t";
/// Opens a title sequence (OSC 2).
const OSC2: &str = "\x1b]2;";

/// The title the tests set: plain ASCII, so that a shell can type it.
const TITLE: &str = "pathlamp: review";
const TITLE_STEP: &str = "title=pathlamp: review";

/// What the fixture's `hold` step shows.
const HOLDING: &str = "fixture holding, q to quit";

fn fixture() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_pathlamp-term-fixture"))
}

/// One title or stack sequence in the output.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Seen {
    Push,
    Pop,
    /// An OSC 2 and the text up to its terminator (ST or BEL).
    Title(String),
}

/// Every title and stack sequence in `bytes`, in order.
fn seen(bytes: &[u8]) -> Vec<Seen> {
    let out = String::from_utf8_lossy(bytes);
    let mut found = Vec::new();
    let mut rest = &out[..];
    loop {
        let next = [PUSH, POP, OSC2]
            .into_iter()
            .filter_map(|pattern| rest.find(pattern).map(|at| (at, pattern)))
            .min();
        let Some((at, pattern)) = next else {
            return found;
        };
        rest = &rest[at + pattern.len()..];
        match pattern {
            PUSH => found.push(Seen::Push),
            POP => found.push(Seen::Pop),
            _ => {
                let end = rest
                    .find(['\x07', '\x1b'])
                    .unwrap_or_else(|| panic!("an unterminated OSC 2: {rest:?}"));
                found.push(Seen::Title(rest[..end].to_owned()));
                rest = &rest[end..];
            }
        }
    }
}

fn title() -> Seen {
    Seen::Title(TITLE.to_owned())
}

/// Runs the fixture through `steps` to a successful exit and returns
/// every byte it wrote.
fn written(steps: &[&str]) -> Vec<u8> {
    let harness = Harness::spawn(fixture(), steps, SIZE, Options::default()).unwrap();
    let status = harness.wait_exit(TIMEOUT).unwrap();
    assert!(
        status.success(),
        "{steps:?}: {status:?}\n{}",
        harness.screen()
    );
    harness.output()
}

#[test]
fn the_stack_is_pushed_before_the_first_title_and_popped_on_quit() {
    let bytes = written(&["title-allow", "enter", TITLE_STEP, "leave"]);
    assert_eq!(
        seen(&bytes),
        [Seen::Push, title(), Seen::Pop],
        "{bytes:?}"
    );
}

#[test]
fn a_title_set_again_unchanged_writes_nothing_and_another_title_is_written() {
    let bytes = written(&[
        "title-allow",
        "enter",
        TITLE_STEP,
        TITLE_STEP,
        "title=pathlamp: other",
        "leave",
    ]);
    assert_eq!(
        seen(&bytes),
        [
            Seen::Push,
            title(),
            Seen::Title("pathlamp: other".into()),
            Seen::Pop
        ],
        "{bytes:?}"
    );
}

#[test]
fn entering_again_after_leaving_pushes_and_pops_again() {
    let bytes = written(&[
        "title-allow",
        "enter",
        TITLE_STEP,
        "leave",
        "enter",
        "leave",
    ]);
    let seen = seen(&bytes);
    assert_eq!(seen.first(), Some(&Seen::Push), "{seen:?}");
    assert_eq!(
        seen.iter().filter(|s| **s == Seen::Push).count(),
        2,
        "{seen:?}"
    );
    assert_eq!(
        seen.iter().filter(|s| **s == Seen::Pop).count(),
        2,
        "{seen:?}"
    );
    assert_eq!(seen.last(), Some(&Seen::Pop), "{seen:?}");
}

#[test]
fn a_panic_on_the_thread_that_entered_pops_the_stack() {
    let steps = &["title-allow", "enter", TITLE_STEP, "panic"];
    let harness = Harness::spawn(fixture(), steps, SIZE, Options::default()).unwrap();
    let status = harness.wait_exit(TIMEOUT).unwrap();
    assert!(!status.success(), "{status:?}\n{}", harness.screen());
    let bytes = harness.output();
    assert_eq!(
        seen(&bytes),
        [Seen::Push, title(), Seen::Pop],
        "{bytes:?}"
    );
}

#[test]
fn sigterm_pops_the_stack() {
    let steps = &["title-allow", "enter", TITLE_STEP, "hold"];
    let harness = Harness::spawn(fixture(), steps, SIZE, Options::default()).unwrap();
    harness
        .wait_for(|s| s.contains(HOLDING), TIMEOUT)
        .unwrap();
    harness.signal(Signal::Term).unwrap();
    let status = harness.wait_exit(TIMEOUT).unwrap();
    assert!(!status.success(), "{status:?}\n{}", harness.screen());
    let bytes = harness.output();
    assert_eq!(
        seen(&bytes),
        [Seen::Push, title(), Seen::Pop],
        "{bytes:?}"
    );
}

#[test]
fn sighup_pops_the_stack() {
    let steps = &["title-allow", "enter", TITLE_STEP, "hold"];
    let harness = Harness::spawn(fixture(), steps, SIZE, Options::default()).unwrap();
    harness
        .wait_for(|s| s.contains(HOLDING), TIMEOUT)
        .unwrap();
    harness.signal(Signal::Hup).unwrap();
    let status = harness.wait_exit(TIMEOUT).unwrap();
    assert!(!status.success(), "{status:?}\n{}", harness.screen());
    let bytes = harness.output();
    assert_eq!(
        seen(&bytes),
        [Seen::Push, title(), Seen::Pop],
        "{bytes:?}"
    );
}

/// Whether the shell's prompt (`$`, or `#` for root) is the last line
/// with anything on it.
fn prompt_last(screen: &Screen) -> bool {
    screen
        .rows()
        .iter()
        .rev()
        .find(|row| !row.is_empty())
        .is_some_and(|row| row.ends_with(['$', '#']))
}

/// `/bin/sh` as an interactive shell with job control and without line
/// editing, once it shows a prompt.
fn job_control_shell() -> Harness {
    let options = Options {
        no_query: false,
        ..Options::default()
    };
    let harness = Harness::spawn(
        Path::new("/bin/sh"),
        &["+o", "emacs", "+o", "vi", "-i"],
        SIZE,
        options,
    )
    .unwrap();
    harness.wait_for(prompt_last, TIMEOUT).unwrap();
    harness
}

fn type_line(harness: &Harness, line: &str) {
    harness.send_keys(&format!("{line}\r")).unwrap();
}

#[test]
fn suspend_pops_the_stack_and_resume_pushes_it_and_writes_the_title_again() {
    let harness = job_control_shell();
    type_line(
        &harness,
        &format!(
            "'{}' title-allow enter '{TITLE_STEP}' hold leave",
            fixture().display()
        ),
    );
    harness
        .wait_for(|s| s.contains(HOLDING), TIMEOUT)
        .unwrap();
    // Ctrl-Z, read by `hold` as a key: a suspend.
    harness.send_raw(&[0x1a]).unwrap();
    harness
        .wait_for(|s| s.contains("Stopped") && prompt_last(s), TIMEOUT)
        .unwrap();
    let suspended = seen(&harness.output());
    assert_eq!(
        suspended,
        [Seen::Push, title(), Seen::Pop],
        "on suspend"
    );
    type_line(&harness, "fg");
    harness
        .wait_for(|s| s.contains("(resumed 1)"), TIMEOUT)
        .unwrap();
    harness.send_keys("q").unwrap();
    harness
        .wait_for(|s| s.contains("done") && prompt_last(s), TIMEOUT)
        .unwrap();
    assert_eq!(
        seen(&harness.output()),
        [
            Seen::Push,
            title(),
            Seen::Pop,
            Seen::Push,
            title(),
            Seen::Pop
        ],
        "after resume and quit"
    );
}

#[test]
fn a_session_that_writes_no_title_writes_no_title_and_no_stack_sequence() {
    // The control: allowed, the same steps write the stack and a title.
    let allowed = written(&["title-allow", "enter", TITLE_STEP, "leave"]);
    assert!(!seen(&allowed).is_empty(), "{allowed:?}");
    let bytes = written(&["enter", TITLE_STEP, "leave"]);
    assert_eq!(seen(&bytes), [], "{bytes:?}");
    let bytes = String::from_utf8_lossy(&bytes);
    assert!(
        !bytes.contains("\x1b]2;") && !bytes.contains("\x1b[22;") && !bytes.contains("\x1b[23;"),
        "{bytes:?}"
    );
}
