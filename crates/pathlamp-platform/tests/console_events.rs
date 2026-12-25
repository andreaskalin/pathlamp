//! What pathlamp does with each event a Windows console tells it of, and
//! the exit status it then ends with. A decision without a console, so
//! it is tested on every system; that the handler follows it is tested
//! on Windows (`windows_interrupts` of the `pathlamp` crate).

use pathlamp_platform::signals::{ConsoleAnswer, ConsoleEvent, TerminalUser, answer_console_event};

const EVERY_EVENT: [ConsoleEvent; 5] = [
    ConsoleEvent::CtrlC,
    ConsoleEvent::CtrlBreak,
    ConsoleEvent::Close,
    ConsoleEvent::LogOff,
    ConsoleEvent::Shutdown,
];

/// The numbers of `CTRL_C_EVENT`, `CTRL_BREAK_EVENT`, `CTRL_CLOSE_EVENT`,
/// `CTRL_LOGOFF_EVENT` and `CTRL_SHUTDOWN_EVENT`.
#[test]
fn an_event_is_known_by_the_number_windows_gives_it() {
    let known: Vec<(u32, ConsoleEvent)> = (0..=100)
        .filter_map(|number| Some((number, ConsoleEvent::from_number(number)?)))
        .collect();
    let numbers = [0, 1, 2, 5, 6];
    assert_eq!(known, Vec::from_iter(numbers.into_iter().zip(EVERY_EVENT)));
}

/// Ctrl-C is a key in raw mode; one that comes as an event all the same
/// (sent by another program) is no different from Ctrl-Break.
#[test]
fn an_interrupt_in_the_viewer_gives_the_terminal_back_and_ends_pathlamp() {
    for event in [ConsoleEvent::CtrlC, ConsoleEvent::CtrlBreak] {
        assert_eq!(
            answer_console_event(event, TerminalUser::Viewer),
            ConsoleAnswer::End,
            "{event:?}"
        );
    }
}

/// 128 plus the number of `SIGINT`, as pathlamp ended by that signal.
#[test]
fn the_exit_status_after_an_interrupt_is_that_of_sigint() {
    assert_eq!(ConsoleEvent::CtrlC.exit_status(), 130);
    assert_eq!(ConsoleEvent::CtrlBreak.exit_status(), 130);
}

/// The program gets the event as well, and does with it what it likes.
#[test]
fn an_interrupt_while_a_program_has_the_terminal_is_not_pathlamp_s() {
    for event in [ConsoleEvent::CtrlC, ConsoleEvent::CtrlBreak] {
        assert_eq!(
            answer_console_event(event, TerminalUser::Program),
            ConsoleAnswer::Swallow,
            "{event:?}"
        );
    }
}

/// Whoever has the terminal, it is going away.
#[test]
fn the_end_of_the_console_or_the_session_always_ends_pathlamp_too() {
    for event in [
        ConsoleEvent::Close,
        ConsoleEvent::LogOff,
        ConsoleEvent::Shutdown,
    ] {
        for user in [TerminalUser::Viewer, TerminalUser::Program] {
            assert_eq!(
                answer_console_event(event, user),
                ConsoleAnswer::End,
                "{event:?} {user:?}"
            );
        }
    }
}

/// 128 plus the numbers of `SIGHUP` and `SIGTERM`.
#[test]
fn the_exit_status_after_a_hangup_or_a_shutdown_is_that_of_the_signal() {
    assert_eq!(ConsoleEvent::Close.exit_status(), 129);
    assert_eq!(ConsoleEvent::LogOff.exit_status(), 129);
    assert_eq!(ConsoleEvent::Shutdown.exit_status(), 143);
}

/// Windows ends the process, as it does any program that prints.
#[test]
fn an_event_while_nobody_has_the_terminal_is_passed_on() {
    for event in EVERY_EVENT {
        assert_eq!(
            answer_console_event(event, TerminalUser::Nobody),
            ConsoleAnswer::PassOn,
            "{event:?}"
        );
    }
}
