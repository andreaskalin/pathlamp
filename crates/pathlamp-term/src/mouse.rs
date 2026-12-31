//! Mouse reporting: the one place that turns the terminal's mouse modes
//! on and off, and with them its focus reports.
//!
//! Only modes 1000 (clicks and the wheel), 1002 (drags) and 1006 (SGR
//! coordinates) are requested, written directly. crossterm's
//! `EnableMouseCapture` is not used: it also turns on mode 1003, a
//! report for every cell the pointer crosses, which floods slow links
//! such as et or mosh and gives a reader nothing.
//!
//! Mode 1004, a report when the terminal or its pane gets or loses the
//! focus, goes on after them and off before them, always together with
//! them: it tells which click only brings the focus back, and nothing
//! else asks for it.
//!
//! Whether reporting is wanted is part of the terminal state
//! [`lifecycle`](crate::lifecycle) keeps: [`allow`] decides it for the
//! session before the terminal is entered, entering and resuming turn
//! the modes on when it is wanted, and the one restore routine every
//! exit and every suspend goes through turns them off again.

use std::fmt;
use std::io::{self, Write};

use crate::frame::UntilTheEnd;
use crate::{lifecycle, output};

/// Turns on reporting of clicks and the wheel (1000), drags (1002) and
/// SGR coordinates (1006).
pub const ON: &str = "\x1b[?1000h\x1b[?1002h\x1b[?1006h";

/// Turns the three modes of [`ON`] off again, in reverse order.
pub const OFF: &str = "\x1b[?1006l\x1b[?1002l\x1b[?1000l";

/// Turns on the reports of the focus (1004), which go with the mouse's.
pub const FOCUS_ON: &str = "\x1b[?1004h";

/// Turns [`FOCUS_ON`] off again.
pub const FOCUS_OFF: &str = "\x1b[?1004l";

/// What to write to go from reporting `from` to reporting `to`; nothing
/// when they are the same.
pub fn transition(from: bool, to: bool) -> Option<&'static str> {
    match (from, to) {
        (false, true) => Some(ON),
        (true, false) => Some(OFF),
        _ => None,
    }
}

/// [`transition`] with the focus reports: asked for after the mouse modes
/// and given back before them.
pub(crate) fn switch(from: bool, to: bool) -> Option<String> {
    transition(from, to).map(|modes| {
        if to {
            format!("{modes}{FOCUS_ON}")
        } else {
            format!("{FOCUS_OFF}{modes}")
        }
    })
}

/// Why [`set`] did not change mouse reporting.
#[derive(Debug)]
pub enum MouseError {
    /// The session does not use the mouse: `--mouse=never`, the
    /// configuration, or a terminal without mouse reporting.
    Never,
    /// No terminal is entered: there is nothing to report the mouse.
    NotEntered,
    /// Writing the modes failed.
    Io(io::Error),
}

impl fmt::Display for MouseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MouseError::Never => f.write_str("mouse reporting is off for this session"),
            MouseError::NotEntered => {
                f.write_str("no terminal is entered: there is no mouse to report")
            }
            MouseError::Io(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for MouseError {}

/// Decides, before the terminal is entered, whether this session uses
/// the mouse. When it does, entering turns reporting on; when it does
/// not, no mouse mode is ever written and [`set`] refuses to turn it on.
pub fn allow(allowed: bool) {
    let mut state = lifecycle::lock();
    state.mouse_allowed = allowed;
    if !state.entered {
        state.mouse = allowed;
    }
}

/// Turns mouse reporting on or off on the entered terminal, writing the
/// modes only when that changes something, and returns the new state.
/// While suspended it changes what resuming turns on.
pub fn set(on: bool) -> Result<bool, MouseError> {
    let mut state = lifecycle::lock();
    if !(state.entered || state.suspended) {
        return Err(MouseError::NotEntered);
    }
    if on && !state.mouse_allowed {
        return Err(MouseError::Never);
    }
    if state.entered {
        write(switch(state.mouse, on).as_deref()).map_err(MouseError::Io)?;
    }
    state.mouse = on;
    Ok(on)
}

/// Whether mouse reporting is on: wanted, and a terminal entered (or
/// suspended, to be taken back).
pub fn enabled() -> bool {
    let state = lifecycle::lock();
    state.mouse && (state.entered || state.suspended)
}

/// What the mouse is doing, for a client to show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reporting {
    /// The terminal reports the mouse to pathlamp.
    On,
    /// Released: the session uses the mouse, but reporting is off now.
    Off,
    /// The session does not use the mouse at all (`--mouse=never`, the
    /// option `term.mouse`, or a terminal without mouse reporting).
    Unavailable,
}

/// The mouse as a client shows it; see [`Reporting`].
pub fn state() -> Reporting {
    let allowed = lifecycle::lock().mouse_allowed;
    if !allowed {
        Reporting::Unavailable
    } else if enabled() {
        Reporting::On
    } else {
        Reporting::Off
    }
}

/// Writes `sequence`, if any, to standard output and flushes it, unless the
/// terminal was given back past the lock, which the caller holds.
pub(crate) fn write(sequence: Option<&str>) -> io::Result<()> {
    match sequence {
        Some(sequence) => {
            let mut stdout = UntilTheEnd(output::stdout());
            stdout.write_all(sequence.as_bytes())?;
            stdout.flush()
        }
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The private modes `sequence` sets (`h`) or resets (`l`), in order.
    fn modes(sequence: &str, end: char) -> Vec<u16> {
        sequence
            .split("\x1b[?")
            .skip(1)
            .map(|mode| {
                let number = mode.strip_suffix(end).expect("one mode per sequence");
                number.parse().unwrap()
            })
            .collect()
    }

    #[test]
    fn on_requests_exactly_click_drag_and_sgr_modes() {
        assert!(ON.starts_with("\x1b[?"), "{ON:?}");
        assert_eq!(modes(ON, 'h'), [1000, 1002, 1006]);
        assert!(!ON.contains("1003"), "{ON:?}");
    }

    #[test]
    fn off_clears_the_same_modes_in_reverse_order() {
        assert!(OFF.starts_with("\x1b[?"), "{OFF:?}");
        assert_eq!(modes(OFF, 'l'), [1006, 1002, 1000]);
    }

    #[test]
    fn a_transition_writes_only_on_a_change() {
        assert_eq!(transition(false, true), Some(ON));
        assert_eq!(transition(true, false), Some(OFF));
        assert_eq!(transition(true, true), None);
        assert_eq!(transition(false, false), None);
    }

    use std::sync::Mutex;

    /// The mouse functions read process-global state: tests that set it
    /// run one at a time.
    static GLOBAL: Mutex<()> = Mutex::new(());

    /// Runs `check` with the lifecycle state set as given, none of it
    /// touching the terminal, and puts the state back to its start.
    fn with_state(
        entered: bool,
        suspended: bool,
        allowed: bool,
        mouse: bool,
        check: impl FnOnce(),
    ) {
        let _serial = GLOBAL.lock().unwrap_or_else(|e| e.into_inner());
        {
            let mut state = lifecycle::lock();
            state.entered = entered;
            state.suspended = suspended;
            state.mouse_allowed = allowed;
            state.mouse = mouse;
        }
        check();
        let mut state = lifecycle::lock();
        state.entered = false;
        state.suspended = false;
        state.mouse_allowed = false;
        state.mouse = false;
    }

    #[test]
    fn the_state_tells_on_and_released_from_unavailable() {
        with_state(true, false, true, true, || {
            assert_eq!(state(), Reporting::On)
        });
        with_state(true, false, true, false, || {
            assert_eq!(state(), Reporting::Off);
        });
        with_state(true, false, false, false, || {
            assert_eq!(state(), Reporting::Unavailable);
        });
        with_state(false, false, false, false, || {
            assert_eq!(state(), Reporting::Unavailable);
        });
    }

    #[test]
    fn errors_say_what_is_wrong() {
        assert_eq!(
            MouseError::Never.to_string(),
            "mouse reporting is off for this session"
        );
        assert_eq!(
            MouseError::NotEntered.to_string(),
            "no terminal is entered: there is no mouse to report"
        );
        let io = io::Error::other("pipe closed");
        assert_eq!(MouseError::Io(io).to_string(), "pipe closed");
    }

    #[test]
    fn reporting_is_on_when_wanted_and_a_terminal_is_entered_or_suspended() {
        with_state(true, false, true, true, || assert!(enabled()));
        with_state(false, true, true, true, || assert!(enabled()));
        with_state(true, true, true, true, || assert!(enabled()));
    }

    #[test]
    fn reporting_is_off_when_not_wanted_or_no_terminal_is_held() {
        with_state(false, false, true, true, || assert!(!enabled()));
        with_state(true, false, true, false, || assert!(!enabled()));
        with_state(false, true, true, false, || assert!(!enabled()));
        with_state(false, false, false, false, || assert!(!enabled()));
    }

    #[test]
    fn while_suspended_set_changes_what_resuming_turns_on() {
        with_state(false, true, true, false, || {
            assert!(set(true).unwrap());
            assert!(enabled());
            assert!(!set(false).unwrap());
            assert!(!enabled());
        });
    }

    #[test]
    fn without_a_terminal_set_is_refused() {
        with_state(false, false, true, false, || {
            assert!(matches!(set(true), Err(MouseError::NotEntered)));
            assert!(matches!(set(false), Err(MouseError::NotEntered)));
        });
    }

    #[test]
    fn a_session_without_the_mouse_refuses_on_but_accepts_off() {
        with_state(false, true, false, false, || {
            assert!(matches!(set(true), Err(MouseError::Never)));
            assert!(!enabled());
            assert!(!set(false).unwrap());
        });
    }
}
