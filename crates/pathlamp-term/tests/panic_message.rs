//! Where a panic's message goes, in a real pseudo-terminal, through the
//! `pathlamp-term-fixture` binary (story panic-message-sanitised).
//!
//! While the terminal is entered, a panic on a thread other than the
//! one that entered it writes nothing to the terminal. Its message is
//! kept, sanitised as one row of text (every control character becomes
//! U+FFFD), and written to standard error once the terminal is left, in
//! the order the panics happened. A panic on the thread that entered,
//! or one while the terminal is not entered, restores (if need be) and
//! then writes its message at once, as before, but sanitised too.
//!
//! The pty merges standard output and standard error, so "on standard
//! error after leaving" is checked as "in the output after the leave
//! sequence".

use std::path::Path;
use std::time::Duration;

use pathlamp_ptytest::{ExitStatus, Harness, Modes, Options, Size};

const TIMEOUT: Duration = Duration::from_secs(10);

const SIZE: Size = Size { cols: 80, rows: 24 };

/// The last mode `enter` writes (the mouse is not allowed here).
const ENTERED: &[u8] = b"\x1b[?2004h";
/// The first mode `leave` (and the panic hook's restore) writes.
const LEAVING: &[u8] = b"\x1b[?2004l";
/// The main screen, then the cursor shown: the end of the restore.
const LEFT_SCREEN: &[u8] = b"\x1b[?1049l";
const SHOWN: &[u8] = b"\x1b[?25h";

/// The fixture's hostile message part, `\x1b]0;pwned\x07\u{9b}31m`, as
/// sanitise-line makes it: ESC, BEL and U+009B each become U+FFFD and
/// the readable text stays.
const SANITISED: &str = "\u{fffd}]0;pwned\u{fffd}\u{fffd}31m";

const RESTORED: Modes = Modes {
    raw: false,
    alternate_screen: false,
    cursor_visible: true,
    bracketed_paste: false,
};

struct Run {
    status: ExitStatus,
    output: Vec<u8>,
    modes: Modes,
    screen: String,
}

/// Runs the fixture through `steps` to its exit.
fn run(steps: &[&str]) -> Run {
    let fixture = Path::new(env!("CARGO_BIN_EXE_pathlamp-term-fixture"));
    let harness = Harness::spawn(fixture, steps, SIZE, Options::default()).unwrap();
    let status = harness.wait_exit(TIMEOUT).unwrap();
    Run {
        status,
        output: harness.output(),
        modes: harness.modes().unwrap(),
        screen: harness.screen().rows().join("\n"),
    }
}

fn find(haystack: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    haystack[from..]
        .windows(needle.len())
        .position(|window| window == needle)
        .map(|at| at + from)
}

/// The output as text, for failure messages: escapes made visible.
fn shown(bytes: &[u8]) -> String {
    format!("{:?}", String::from_utf8_lossy(bytes))
}

/// The bytes written after the terminal was left: after the first
/// restore's main screen and shown cursor.
fn after_leaving(output: &[u8]) -> &[u8] {
    let left = find(output, LEFT_SCREEN, 0)
        .unwrap_or_else(|| panic!("the terminal was never left: {}", shown(output)));
    let shown_at = find(output, SHOWN, left)
        .unwrap_or_else(|| panic!("no cursor shown after leaving: {}", shown(output)));
    &output[shown_at + SHOWN.len()..]
}

/// Asserts that `bytes` hold no terminal control: no C0 control but
/// carriage return and line feed, no DEL, no C1 control (encoded or as
/// a raw byte), so no ESC and no BEL.
fn assert_no_control(bytes: &[u8], context: &str) {
    for &byte in bytes {
        assert!(
            byte == b'\r' || byte == b'\n' || !(byte < 0x20 || byte == 0x7f || byte == 0x9b),
            "{context}: control byte {byte:#04x} in {}",
            shown(bytes)
        );
    }
    let text = String::from_utf8_lossy(bytes);
    assert!(
        !text.chars().any(|c| ('\u{80}'..='\u{9f}').contains(&c)),
        "{context}: C1 control in {}",
        shown(bytes)
    );
}

/// Asserts that `needles` occur in `text` in this order.
fn assert_in_order(text: &str, needles: &[&str]) {
    let mut from = 0;
    for needle in needles {
        let at = text[from..]
            .find(needle)
            .unwrap_or_else(|| panic!("{needle:?} not found (in order) in {text:?}"));
        from += at + needle.len();
    }
}

#[test]
fn a_worker_panic_while_entered_writes_nothing_until_the_terminal_is_left() {
    // Criterion 1: between the end of `enter` and the start of `leave`
    // the terminal receives not one byte: neither the escape sequences
    // the message holds, nor the message itself.
    let run = run(&["enter", "hostile-worker-panic", "leave"]);
    assert!(run.status.success(), "{:?}\n{}", run.status, run.screen);
    let entered = find(&run.output, ENTERED, 0).expect("entered") + ENTERED.len();
    let leaving = find(&run.output, LEAVING, entered).expect("left");
    let between = &run.output[entered..leaving];
    assert!(
        between.is_empty(),
        "written to the entered terminal: {}",
        shown(between)
    );
}

#[test]
fn a_worker_panic_while_entered_never_writes_its_control_bytes() {
    // Criterion 1, without a `leave`: whatever happens to the message,
    // no ESC, BEL or C1 byte of it reaches the terminal. The only
    // escapes written are `enter`'s own.
    let run = run(&["enter", "hostile-worker-panic"]);
    assert!(run.status.success(), "{:?}\n{}", run.status, run.screen);
    let entered = find(&run.output, ENTERED, 0).expect("entered") + ENTERED.len();
    assert_no_control(&run.output[entered..], "after entering");
    let text = String::from_utf8_lossy(&run.output);
    assert!(!text.contains("\x1b]0;"), "{}", shown(&run.output));
    assert!(!text.contains('\x07'), "{}", shown(&run.output));
    assert!(!text.contains('\u{9b}'), "{}", shown(&run.output));
}

#[test]
fn worker_panic_messages_reach_standard_error_sanitised_after_leaving_in_order() {
    // Criterion 2: the kept messages are written once the terminal is
    // left, each one sanitised as a row of text, all of them, in order.
    let run = run(&[
        "enter",
        "hostile-worker-panic",
        "hostile-worker-panic",
        "leave",
    ]);
    assert!(run.status.success(), "{:?}\n{}", run.status, run.screen);
    assert_eq!(run.modes, RESTORED, "{}", run.screen);
    let after = after_leaving(&run.output);
    assert_no_control(after, "after leaving");
    let text = String::from_utf8_lossy(after);
    assert_in_order(
        &text,
        &[
            "hostile-worker",
            &format!("hostile worker 1 {SANITISED} end"),
            "hostile-worker",
            &format!("hostile worker 2 {SANITISED} end"),
            "done",
        ],
    );
    // The location is kept, as the default message has it.
    assert!(text.contains("fixture.rs"), "{text:?}");
}

#[test]
fn a_main_thread_panic_restores_then_writes_its_message_sanitised() {
    // Criterion 3: a panic on the thread that entered still restores
    // every mode and then writes its message, now sanitised.
    let run = run(&["enter", "hostile-panic"]);
    assert!(!run.status.success(), "{:?}\n{}", run.status, run.screen);
    assert_eq!(run.modes, RESTORED, "{}", run.screen);
    let after = after_leaving(&run.output);
    assert_no_control(after, "after the restore");
    let text = String::from_utf8_lossy(after);
    assert!(
        text.contains(&format!("hostile main {SANITISED} end")),
        "{text:?}"
    );
    assert!(text.contains("fixture.rs"), "{text:?}");
}

#[test]
fn a_main_thread_panic_after_a_worker_panic_writes_both_messages_in_order() {
    // Criterion 2 and 3 together: the panic that ends the program also
    // writes the worker's kept message, first, then its own.
    let run = run(&["enter", "hostile-worker-panic", "hostile-panic"]);
    assert!(!run.status.success(), "{:?}\n{}", run.status, run.screen);
    assert_eq!(run.modes, RESTORED, "{}", run.screen);
    let entered = find(&run.output, ENTERED, 0).expect("entered") + ENTERED.len();
    let leaving = find(&run.output, LEAVING, entered).expect("restored");
    let between = &run.output[entered..leaving];
    assert!(
        between.is_empty(),
        "written to the entered terminal: {}",
        shown(between)
    );
    let after = after_leaving(&run.output);
    assert_no_control(after, "after the restore");
    let text = String::from_utf8_lossy(after);
    assert_in_order(
        &text,
        &[
            &format!("hostile worker 1 {SANITISED} end"),
            &format!("hostile main {SANITISED} end"),
        ],
    );
}

#[test]
fn a_worker_panic_after_leaving_writes_its_message_at_once_sanitised() {
    // Not entered (the hook is installed, the terminal given back): the
    // message is written at once, before the fixture's `done`, as
    // before, but sanitised.
    let run = run(&["enter", "leave", "hostile-worker-panic"]);
    assert!(run.status.success(), "{:?}\n{}", run.status, run.screen);
    let after = after_leaving(&run.output);
    assert_no_control(after, "after leaving");
    let text = String::from_utf8_lossy(after);
    assert_in_order(
        &text,
        &[
            "hostile-worker",
            &format!("hostile worker 1 {SANITISED} end"),
            "done",
        ],
    );
}

/// The message of a panic on the thread that entered, with the variables
/// that ask for a backtrace set to `asked`.
fn message_with_backtrace_set_to(asked: &str) -> String {
    let fixture = Path::new(env!("CARGO_BIN_EXE_pathlamp-term-fixture"));
    let options = Options {
        env: ["RUST_BACKTRACE", "RUST_LIB_BACKTRACE"]
            .map(|name| (name.to_owned(), asked.to_owned()))
            .to_vec(),
        ..Options::default()
    };
    let harness = Harness::spawn(fixture, &["enter", "panic"], SIZE, options).unwrap();
    harness.wait_exit(TIMEOUT).unwrap();
    let output = harness.output();
    String::from_utf8_lossy(after_leaving(&output)).into_owned()
}

#[test]
fn a_backtrace_is_in_the_message_only_when_it_is_asked_for() {
    let plain = message_with_backtrace_set_to("0");
    assert!(plain.contains("the main thread panics"), "{plain:?}");
    assert!(!plain.contains("backtrace:"), "{plain:?}");
    let asked = message_with_backtrace_set_to("1");
    assert!(asked.contains("stack backtrace:"), "{asked:?}");
}
