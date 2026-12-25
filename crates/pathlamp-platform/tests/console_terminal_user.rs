//! Whose terminal it is when an event of a Windows console comes. A
//! decision without a console, so it is tested on every system; what is
//! then done with the event is in `console_events`.

use std::time::Duration;

use pathlamp_platform::signals::{ConsoleEvent, Listening, TerminalUser, terminal_user};

const EVERY_EVENT: [ConsoleEvent; 5] = [
    ConsoleEvent::CtrlC,
    ConsoleEvent::CtrlBreak,
    ConsoleEvent::Close,
    ConsoleEvent::LogOff,
    ConsoleEvent::Shutdown,
];

fn after(millis: u64) -> Option<Duration> {
    Some(Duration::from_millis(millis))
}

#[test]
fn it_is_the_program_s_while_interrupts_are_left_to_it() {
    for event in EVERY_EVENT {
        for listening in [Listening::Yes, Listening::No] {
            assert_eq!(
                terminal_user(event, true, listening, None),
                TerminalUser::Program,
                "{event:?} {listening:?}"
            );
        }
    }
}

#[test]
fn it_is_the_viewer_s_when_no_program_had_it() {
    for event in EVERY_EVENT {
        assert_eq!(
            terminal_user(event, false, Listening::Yes, None),
            TerminalUser::Viewer,
            "{event:?}"
        );
    }
}

/// The interrupt that ended the program reaches this process on a thread
/// of its own, which may start after the program's end is seen.
#[test]
fn an_interrupt_just_after_the_program_is_still_the_program_s() {
    let user = |event, ago| terminal_user(event, false, Listening::Yes, after(ago));
    for ago in [0, 999] {
        assert_eq!(user(ConsoleEvent::CtrlC, ago), TerminalUser::Program);
    }
    assert_eq!(user(ConsoleEvent::CtrlC, 1000), TerminalUser::Viewer);
    // Shorter: Ctrl-Break is the reader's way to end the viewer, where
    // Ctrl-C is a key.
    for ago in [0, 99] {
        assert_eq!(user(ConsoleEvent::CtrlBreak, ago), TerminalUser::Program);
    }
    assert_eq!(user(ConsoleEvent::CtrlBreak, 100), TerminalUser::Viewer);
}

#[test]
fn the_end_of_the_console_is_never_taken_for_a_late_interrupt() {
    for event in [
        ConsoleEvent::Close,
        ConsoleEvent::LogOff,
        ConsoleEvent::Shutdown,
    ] {
        assert_eq!(
            terminal_user(event, false, Listening::Yes, after(0)),
            TerminalUser::Viewer,
            "{event:?}"
        );
    }
}

/// Without a viewer Ctrl-C is no key, and ends this process at once.
#[test]
fn without_a_viewer_it_is_nobody_s_as_soon_as_the_program_is_gone() {
    for event in EVERY_EVENT {
        for ago in [None, after(0)] {
            assert_eq!(
                terminal_user(event, false, Listening::No, ago),
                TerminalUser::Nobody,
                "{event:?} {ago:?}"
            );
        }
    }
}
