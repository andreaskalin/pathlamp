//! Suspend and resume, on the real binary in a PTY: with and without a
//! job-control shell to return to. Uses the debug-only `--debug-hold`
//! hook, whose line gains ` (resumed N)` after every resume, so a test
//! can see that a redraw happened and not only that the screen is right.
#![cfg(debug_assertions)]

use std::path::Path;
use std::time::Duration;

use pathlamp_ptytest::{Harness, Modes, Options, Screen, Signal, Size};

/// Generous, so a loaded CI machine does not fail a test; every wait
/// ends as soon as its predicate holds.
const TIMEOUT: Duration = Duration::from_secs(10);

const SIZE: Size = Size { cols: 80, rows: 24 };

const HOLDING: &str = "codeless: holding, q to quit";

/// The modes codeless holds the terminal in.
const ENTERED: Modes = Modes {
    raw: true,
    alternate_screen: true,
    cursor_visible: false,
    bracketed_paste: true,
};

/// The modes a shell expects to find.
const RESTORED: Modes = Modes {
    raw: false,
    alternate_screen: false,
    cursor_visible: true,
    bracketed_paste: false,
};

fn codeless() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_pathlamp"))
}

/// The screen shows exactly `first` on the top row and nothing else:
/// what a full redraw of the hold line leaves.
fn only_line(screen: &Screen, first: &str) -> bool {
    screen.rows()[0] == first && screen.rows()[1..].iter().all(String::is_empty)
}

/// Whether the shell's prompt (`$`, or `#` for root, as in a CI
/// container) is the last line with anything on it.
fn prompt_last(screen: &Screen) -> bool {
    screen
        .rows()
        .iter()
        .rev()
        .find(|row| !row.is_empty())
        .is_some_and(|row| row.ends_with(['$', '#']))
}

/// codeless in `--debug-hold` as the direct child of the harness: the
/// session leader of its terminal, like the command of a multiplexer
/// pane, with no shell to return to.
fn holding_without_a_shell() -> Harness {
    let harness = Harness::spawn(codeless(), &["--debug-hold"], SIZE, Options::default()).unwrap();
    harness.wait_for(|s| s.contains(HOLDING), TIMEOUT).unwrap();
    harness
}

/// `/bin/sh` as an interactive shell with job control and without line
/// editing, so that it reads in canonical mode and changes no terminal
/// mode of its own; once it shows a prompt.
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

/// Runs a command line in the shell.
fn type_line(harness: &Harness, line: &str) {
    harness.send_keys(&format!("{line}\r")).unwrap();
}

fn pathlamp_line(args: &str) -> String {
    format!("'{}' {args}", codeless().display())
}

/// codeless in `--debug-hold` as a job of an interactive shell.
fn holding_under_a_shell() -> Harness {
    let harness = job_control_shell();
    type_line(&harness, &pathlamp_line("--debug-hold"));
    harness
        .wait_for(|s| only_line(s, HOLDING), TIMEOUT)
        .unwrap();
    assert_eq!(harness.modes().unwrap(), ENTERED);
    harness
}

/// Waits until the shell reports the job stopped and prompts again.
fn wait_stopped_at_prompt(harness: &Harness) {
    harness
        .wait_for(|s| s.contains("Stopped") && prompt_last(s), TIMEOUT)
        .unwrap();
}

/// `fg`, then waits for the first redraw after the resume.
fn fg(harness: &Harness) {
    type_line(harness, "fg");
    harness
        .wait_for(|s| only_line(s, &format!("{HOLDING} (resumed 1)")), TIMEOUT)
        .unwrap();
}

/// `q`, then waits for the shell's prompt after codeless has exited.
fn quit(harness: &Harness) {
    harness.send_keys("q").unwrap();
    harness
        .wait_for(|s| !s.contains(HOLDING) && prompt_last(s), TIMEOUT)
        .unwrap();
    assert_eq!(harness.modes().unwrap(), RESTORED);
}

#[test]
fn sigtstp_under_a_job_control_shell_leaves_raw_mode_and_the_alternate_screen() {
    let harness = holding_under_a_shell();
    harness.signal_foreground(Signal::Tstp).unwrap();
    wait_stopped_at_prompt(&harness);
    // The shell reads in canonical mode but sets no mode itself: raw
    // mode is off because codeless turned it off before stopping.
    assert_eq!(harness.modes().unwrap(), RESTORED);
}

#[test]
fn sigcont_after_a_suspend_restores_raw_mode_the_alternate_screen_and_redraws_all() {
    let harness = holding_under_a_shell();
    harness.signal_foreground(Signal::Tstp).unwrap();
    wait_stopped_at_prompt(&harness);
    fg(&harness);
    assert_eq!(harness.modes().unwrap(), ENTERED);
    quit(&harness);
}

#[test]
fn ctrl_z_under_a_job_control_shell_suspends_and_fg_resumes() {
    let harness = holding_under_a_shell();
    harness.send_raw(&[0x1a]).unwrap();
    wait_stopped_at_prompt(&harness);
    assert_eq!(harness.modes().unwrap(), RESTORED);
    // The shell is usable: it runs a command.
    type_line(&harness, "echo still here");
    harness
        .wait_for(|s| s.rows().iter().any(|r| r == "still here"), TIMEOUT)
        .unwrap();
    fg(&harness);
    assert_eq!(harness.modes().unwrap(), ENTERED);
    quit(&harness);
}

#[test]
fn sigcont_without_a_suspend_redraws_the_same_screen() {
    let harness = holding_without_a_shell();
    harness.signal(Signal::Cont).unwrap();
    harness
        .wait_for(|s| only_line(s, &format!("{HOLDING} (resumed 1)")), TIMEOUT)
        .unwrap();
    assert_eq!(harness.modes().unwrap(), ENTERED);
}

#[test]
fn sigcont_turns_raw_mode_on_again_after_someone_else_turned_it_off() {
    let harness = holding_without_a_shell();
    harness.set_cooked().unwrap();
    assert!(!harness.modes().unwrap().raw);
    harness.signal(Signal::Cont).unwrap();
    harness
        .wait_for(|s| s.contains("(resumed 1)"), TIMEOUT)
        .unwrap();
    assert_eq!(harness.modes().unwrap(), ENTERED);
}

#[test]
fn ctrl_z_without_a_job_control_shell_is_refused_and_codeless_keeps_holding() {
    let harness = holding_without_a_shell();
    harness.send_raw(&[0x1a]).unwrap();
    let screen = harness
        .wait_for(|s| joined(s).contains("no shell to return to"), TIMEOUT)
        .unwrap();
    assert!(joined(&screen).contains("cannot suspend"), "{screen}");
    assert!(screen.contains(HOLDING), "{screen}");
    assert_eq!(harness.modes().unwrap(), ENTERED);
    harness.send_keys("q").unwrap();
    assert_eq!(harness.wait_exit(TIMEOUT).unwrap().exit_code(), 0);
}

#[test]
fn sigtstp_without_a_job_control_shell_is_ignored() {
    let harness = holding_without_a_shell();
    harness.signal(Signal::Tstp).unwrap();
    // Quitting works, so codeless was not stopped; had it been, this
    // wait would time out.
    harness.send_keys("q").unwrap();
    assert_eq!(harness.wait_exit(TIMEOUT).unwrap().exit_code(), 0);
    assert_eq!(harness.modes().unwrap(), RESTORED);
}

/// The screen's rows run together, so that text the terminal wrapped
/// onto a second row is found whole.
fn joined(screen: &Screen) -> String {
    screen.rows().concat()
}

#[test]
fn term_suspend_as_the_direct_command_of_a_terminal_returns_1006() {
    // `codeless run` never enters the terminal: no terminal is the
    // answer, before the missing job-control shell. The entered viewer's
    // refusal (1004) is `ctrl_z_without_a_job_control_shell_is_refused…`.
    let harness = Harness::spawn(
        codeless(),
        &["run", "term.suspend"],
        SIZE,
        Options::default(),
    )
    .unwrap();
    let status = harness.wait_exit(TIMEOUT).unwrap();
    assert_eq!(status.exit_code(), 1, "{status:?}");
    let text = joined(&harness.screen());
    assert!(text.contains("\"code\":1006"), "{text}");
    assert!(text.contains("term.no_terminal"), "{text}");
}

#[test]
fn term_suspend_under_a_shell_without_job_control_returns_1006() {
    let options = Options {
        no_query: false,
        ..Options::default()
    };
    let script = format!("{}; echo \"status $?\"", pathlamp_line("run term.suspend"));
    let harness = Harness::spawn(Path::new("/bin/sh"), &["-c", &script], SIZE, options).unwrap();
    harness.wait_exit(TIMEOUT).unwrap();
    let text = joined(&harness.screen());
    assert!(text.contains("status 1"), "{text}");
    assert!(text.contains("\"code\":1006"), "{text}");
    assert!(text.contains("term.no_terminal"), "{text}");
}

#[test]
fn term_suspend_under_a_job_control_shell_without_a_terminal_returns_1006() {
    let harness = job_control_shell();
    type_line(&harness, &pathlamp_line("run term.suspend"));
    let screen = harness
        .wait_for(|s| joined(s).contains("term.no_"), TIMEOUT)
        .unwrap();
    let text = joined(&screen);
    assert!(text.contains("\"code\":1006"), "{text}");
    assert!(text.contains("term.no_terminal"), "{text}");
}
