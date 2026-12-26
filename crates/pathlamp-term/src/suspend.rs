//! Suspending to the shell (Ctrl-Z) and taking the terminal back.
//!
//! [`suspend`] gives the terminal back through the same restore routine
//! as [`lifecycle::leave`](crate::lifecycle::leave) and stops the job;
//! [`resume`] takes it over again. The order follows research section 2:
//!
//! * suspend: the answer to an open question ([`crate::query`]) waited
//!   for; then (pop the kitty keyboard flags and switch off focus
//!   reporting, once something turns them on; nothing does yet) the
//!   pictures deleted, mouse reporting off, bracketed paste off,
//!   attributes reset, the main screen, the cursor shown, raw mode off,
//!   flushed; then stop;
//! * resume: raw mode on, the pictures deleted if any are left (there was
//!   no suspend), the alternate screen, the cursor hidden,
//!   bracketed paste on, mouse reporting on if it was on, the screen
//!   cleared, the size read again, and a full redraw by whoever owns
//!   the screen.
//!
//! The alternate screen and bracketed paste are those
//! [`lifecycle::configure`](crate::lifecycle::configure) asked for: in
//! place, suspending leaves the frame with the cursor on its erased last row, and
//! resuming scrolls the shell's lines away before the redraw.
//!
//! # Who calls what
//!
//! Raw mode clears `ISIG`, so Ctrl-Z arrives as a key; the key handler
//! calls [`suspend`], which is also `term.suspend`. A `SIGTSTP` sent from
//! outside (`kill -TSTP`) reaches the signal thread
//! [`lifecycle::enter`](crate::lifecycle::enter) starts, which takes the
//! same path. Stopping sends `SIGSTOP` to the process group, never
//! `SIGTSTP` to this process: that would only come back to the thread
//! that handles it.
//!
//! [`resume`] runs on the signal thread on every `SIGCONT`, the only way
//! a stopped process continues, whether it follows our own suspend or
//! arrives unsolicited (after an external `SIGSTOP`, or a stray
//! `kill -CONT`). It is idempotent: it takes over everything again
//! rather than trusting what survived, because the shell sets its own
//! terminal modes while pathlamp is stopped. When nothing is entered or
//! suspended it does nothing.
//!
//! # The redraw request
//!
//! The screen's owner registers a [`Redraw`] with [`set_redraw`]; every
//! resume calls it, after clearing the screen, with the size read again.
//! It must draw everything: nothing on the screen survived. It runs on
//! whichever thread resumed, while the terminal is locked, so it must
//! not call back into `lifecycle` or this module. An event loop sends
//! itself a redraw event from it.

use std::fmt;
use std::io;
use std::sync::{Mutex, MutexGuard};
use std::time::Instant;

use crossterm::cursor::MoveTo;
use crossterm::execute;
use crossterm::terminal::{Clear, ClearType};
use pathlamp_platform::signals::{self, JobControl};
use pathlamp_platform::tty;
pub use pathlamp_platform::tty::Size;

use crate::lifecycle::{self, State};
use crate::{input, query};

/// Redraws the whole screen after a resume, at the size given.
pub type Redraw = Box<dyn FnMut(Size) -> io::Result<()> + Send>;

static REDRAW: Mutex<Option<Redraw>> = Mutex::new(None);

fn redraw_slot() -> MutexGuard<'static, Option<Redraw>> {
    REDRAW
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Registers the redraw every later [`resume`] calls, replacing the one
/// before; `None` removes it.
pub fn set_redraw(redraw: Option<Redraw>) {
    *redraw_slot() = redraw;
}

/// Why [`suspend`] did not suspend.
#[derive(Debug)]
pub enum SuspendError {
    /// No job-control shell would take the terminal back and continue
    /// pathlamp later; stopping would freeze the terminal.
    NoJobControl(JobControl),
    /// The terminal is not entered: there is nothing to give back.
    NotEntered,
    /// Giving the terminal back or stopping failed.
    Io(io::Error),
}

impl fmt::Display for SuspendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SuspendError::NoJobControl(job_control) => f.write_str(
                job_control
                    .refusal()
                    .unwrap_or("job control is not available"),
            ),
            SuspendError::NotEntered => f.write_str("no terminal is entered: nothing to suspend"),
            SuspendError::Io(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for SuspendError {}

/// Suspends pathlamp to the shell: gives the terminal back, stops the
/// job, and returns once it is continued. The terminal is taken back by
/// [`resume`] on the signal thread, which may still be running when
/// this returns.
///
/// Refused, without touching the terminal, when there is no job-control
/// shell to return to or the terminal is not entered.
///
/// Waits first for the terminal's answer to a question that is still
/// open, until its timeout at most: it would be typed at the shell. The
/// input must be read meanwhile, on another thread
/// ([`crate::input::Reader`]).
pub fn suspend() -> Result<(), SuspendError> {
    // A refusal does not wait.
    may_suspend(&lifecycle::lock())?;
    // Without the lock: a signal may end the process meanwhile.
    let_answers_come(None);
    {
        let mut state = lifecycle::lock();
        may_suspend(&state)?;
        give_back(&mut state).map_err(SuspendError::Io)?;
    }
    if lifecycle::ending() {
        // Not stopped in the middle of the end.
        lifecycle::wait_for_the_end();
    }
    // Stopped outside the lock, so that the signal thread can resume.
    signals::stop_process_group().map_err(SuspendError::Io)
}

fn may_suspend(state: &State) -> Result<(), SuspendError> {
    // No terminal is the more basic answer: a headless session has
    // none, whether or not a shell could continue it.
    if !state.entered {
        return Err(SuspendError::NotEntered);
    }
    match signals::job_control() {
        JobControl::Available => Ok(()),
        refused => Err(SuspendError::NoJobControl(refused)),
    }
}

/// Waits for the answers to what the terminal was asked, if anything is
/// open, not past `limit`; and then, if one has not come, which may be on
/// its way all the same, until the terminal is quiet.
fn let_answers_come(limit: Option<Instant>) {
    if query::deadline().is_some() {
        query::settle_until(limit);
        if query::is_owed_an_answer() {
            input::quiesce();
        }
    }
}

/// `SIGTSTP` from outside: what the default action would do, with the
/// terminal given back first. Entered or not, the process stops when a
/// shell can continue it; otherwise the signal is ignored, as the
/// kernel ignores it for a process no shell controls.
pub(crate) fn on_tstp() {
    if signals::job_control() != JobControl::Available {
        return;
    }
    // Not for as long as the reader may have set: no other signal is
    // received meanwhile, not the one that ends the process either.
    if lifecycle::entered() {
        let_answers_come(Some(Instant::now() + query::DEFAULT_TIMEOUT));
    }
    // Stopping matters more than a failed write: stop regardless.
    let _ = give_back(&mut lifecycle::lock());
    let _ = signals::stop_process_group();
}

/// The suspend half, holding the lock: restore, and remember that the
/// terminal is to be taken back on resume.
fn give_back(state: &mut State) -> io::Result<()> {
    state.suspended |= state.entered;
    lifecycle::restore(state)
}

/// Takes the terminal back after a stop, or re-asserts it when
/// `SIGCONT` arrives while it is entered, then clears the screen and
/// calls the registered [`Redraw`]. Does nothing when the terminal is
/// neither entered nor suspended, so calling it any number of times is
/// safe.
pub fn resume() -> io::Result<()> {
    let mut state = lifecycle::lock();
    if !(state.entered || state.suspended) {
        return Ok(());
    }
    state.suspended = false;
    lifecycle::take_over(&mut state)?;
    execute!(io::stdout(), Clear(ClearType::All), MoveTo(0, 0))?;
    let size = tty::size()?;
    match redraw_slot().as_mut() {
        Some(redraw) => redraw(size),
        None => Ok(()),
    }
}
