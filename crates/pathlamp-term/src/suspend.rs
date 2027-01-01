//! Suspending to the shell (Ctrl-Z) and taking the terminal back.
//!
//! [`suspend`] gives the terminal back through the same restore routine
//! as [`lifecycle::leave`](crate::lifecycle::leave) and stops the job;
//! [`resume`] takes it over again. The order follows research section 2:
//!
//! * suspend: the answers the terminal owes waited for (see below); then
//!   (pop the kitty keyboard flags and switch off focus
//!   reporting, once something turns them on; nothing does yet) the
//!   pictures deleted, mouse reporting off, bracketed paste off,
//!   attributes reset, the main screen, the cursor shown, raw mode off,
//!   flushed; then stop;
//! * resume: raw mode on; if there was no suspend, the pictures, the mouse,
//!   the title, bracketed paste and the alternate screen given back as
//!   above; then the alternate screen, the cursor hidden, bracketed paste
//!   on, mouse reporting on if it was on, the title pushed and written, the
//!   screen cleared, the size read again, and a full redraw by whoever owns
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
//! outside (`kill -TSTP`) reaches, through the signal thread
//! [`lifecycle::enter`](crate::lifecycle::enter) starts, a thread beside it
//! that takes the same path. Stopping sends `SIGSTOP` to the process group, never
//! `SIGTSTP` to this process: that would only come back to the thread
//! that handles it. The state stays locked from the first byte that gives
//! the terminal back until the process is continued: whoever gets the lock
//! and finds the process suspended knows that it runs again.
//!
//! [`resume`] runs on that thread too, on every `SIGCONT`, the only way
//! a stopped process continues, whether it follows our own suspend or
//! arrives unsolicited (after an external `SIGSTOP`, or a stray
//! `kill -CONT`). It is idempotent: it takes over everything again
//! rather than trusting what survived, because the shell sets its own
//! terminal modes while pathlamp is stopped. Without a suspend before it,
//! nobody has left the alternate screen or popped the title, so it does
//! that first: a terminal need not take either twice. When nothing is
//! entered or suspended it does nothing.
//!
//! A `SIGCONT` can get lost: a stop signal that comes before it is
//! received discards it, `SIGTSTP` too, although that is handled and the
//! process runs. So a `SIGTSTP` that was received after the stop, and finds
//! the process suspended, stops it once more, for the shell to continue it
//! again. The other way round a `SIGCONT` takes back a `SIGTSTP` that came
//! before it and has not stopped the process yet: that one does nothing.
//!
//! # The answers that are on their way
//!
//! An answer to a question ([`crate::query`]) that comes after the terminal
//! was given back is typed at the shell. So a suspend first waits for all
//! that are owed to the questions of the last query timeout, and never for
//! longer than half a second: a slower one may reach the shell. What is
//! typed meanwhile is dropped ([`crate::input`]). All requests to suspend
//! that are made during one wait, by the key, the command or `SIGTSTP`, are
//! for one stop: whichever comes first finds that no other has suspended
//! since it was made, and the others do nothing. For a `SIGTSTP` the wait
//! is on a thread of its own, so that the one that stops can handle the next
//! signal.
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
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use crossterm::cursor::MoveTo;
use crossterm::execute;
use crossterm::terminal::{Clear, ClearType};
use pathlamp_platform::signals::{self, JobControl};
use pathlamp_platform::tty;
pub use pathlamp_platform::tty::Size;

use crate::frame::UntilTheEnd;
use crate::lifecycle::{self, State};
use crate::{input, output, query};

/// The longest a suspend waits for the answers the terminal owes, whatever
/// the timeout of a query is. One that is slower may reach the shell.
const PATIENCE: Duration = Duration::from_millis(500);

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
/// [`resume`] on a thread of its own, which may still be running when
/// this returns.
///
/// Refused, without touching the terminal, when there is no job-control
/// shell to return to or the terminal is not entered.
///
/// Waits first for the answers the terminal still owes, for half a second
/// at most: they would be typed at the shell. The input must be read
/// meanwhile, on another thread ([`crate::input::Reader`]).
pub fn suspend() -> Result<(), SuspendError> {
    let made = {
        let state = lifecycle::lock();
        // A refusal does not wait.
        may_suspend(&state)?;
        state.suspends
    };
    let keys = input::drop_keys();
    // Without the lock: a signal may end the process meanwhile.
    let_answers_come();
    {
        let mut state = lifecycle::lock();
        if state.suspends != made {
            // By a signal, and that one stop was for this request too.
            return Ok(());
        }
        may_suspend(&state)?;
        give_back(&mut state).map_err(SuspendError::Io)?;
        // Not after the stop, when keys are pathlamp's again.
        drop(keys);
        if !lifecycle::is_to_end() {
            return stop(&state).map_err(SuspendError::Io);
        }
    }
    // Not stopped in the middle of the end.
    lifecycle::wait_for_the_end();
}

/// Stops the job and returns once it is continued, holding the lock from
/// before the terminal was given back. So no thread sees the terminal
/// given back and the stop still to come: when `SIGTSTP` is handled and
/// finds it given back, that stop is over (see [`on_tstp`]).
fn stop(_locked: &State) -> io::Result<()> {
    signals::stop_process_group()
}

/// [`stop`] for a `SIGTSTP`: not if a `SIGCONT` came after that.
fn stop_for_tstp(_locked: &State) -> io::Result<()> {
    signals::stop_for_tstp()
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

/// Waits for the answers the terminal still owes ([`query::settle`]), not
/// for longer than [`PATIENCE`].
fn let_answers_come() {
    query::settle_until(Some(Instant::now() + PATIENCE));
}

/// `SIGTSTP` from outside: what the default action would do, with the
/// terminal given back first. Entered or not, the process stops when a
/// shell can continue it; otherwise the signal is ignored, as the
/// kernel ignores it for a process no shell controls. One that was received
/// while the process was about to stop anyway is for that stop, also when it
/// is handled only after the process was continued.
///
/// One that was received after that stop, and finds the terminal still given back,
/// stops the process again: it was continued, and the system may have
/// discarded the `SIGCONT` for this signal before it was received, so that
/// nobody would take the terminal again. If it was not discarded, it is
/// handled once the process is continued again.
///
/// One that a `SIGCONT` followed is ignored, and the terminal stays as it is:
/// whoever sent that would not continue the process again.
pub(crate) fn on_tstp() {
    if signals::job_control() != JobControl::Available {
        return;
    }
    // The lock is taken twice.
    let wish = lifecycle::wish();
    let made = {
        let state = lifecycle::lock();
        if lifecycle::is_to_end()
            || signals::stopped_since_tstp()
            || signals::continued_since_tstp()
        {
            return;
        }
        if state.suspended {
            let _ = stop_for_tstp(&state);
            return;
        }
        state.suspends
    };
    if !query::is_owed() {
        return stop_for_signal(made, input::drop_keys());
    }
    // The wait is not for the lock.
    drop(wish);
    if WAITING.swap(true, Ordering::SeqCst) {
        return;
    }
    // Not here: other signals must be handled meanwhile, such as one more
    // like this one, which is then for the same stop.
    let keys = input::drop_keys();
    let waiting = thread::Builder::new().spawn(move || {
        let_answers_come();
        WAITING.store(false, Ordering::SeqCst);
        stop_for_signal(made, keys);
    });
    if waiting.is_err() {
        WAITING.store(false, Ordering::SeqCst);
        stop_for_signal(made, input::drop_keys());
    }
}

/// Whether a thread waits for the answers for a `SIGTSTP`.
static WAITING: AtomicBool = AtomicBool::new(false);

/// Gives the terminal back and stops, unless there was a suspend since the
/// request was `made`, or a `SIGCONT` since the last `SIGTSTP`. One that comes
/// while the terminal is given back still prevents the stop, and has the
/// terminal taken again once it is handled.
fn stop_for_signal(made: u64, keys: input::Dropping) {
    let mut state = lifecycle::lock();
    if state.suspends != made || signals::continued_since_tstp() {
        return;
    }
    // Stopping matters more than a failed write: stop regardless.
    let _ = give_back(&mut state);
    drop(keys);
    // Not stopped in the middle of the end.
    if !lifecycle::is_to_end() {
        let _ = stop_for_tstp(&state);
    }
}

/// The suspend half, holding the lock: restore, and remember that the
/// terminal is to be taken back on resume.
fn give_back(state: &mut State) -> io::Result<()> {
    state.suspended |= state.entered;
    state.suspends += 1;
    lifecycle::restore(state)
}

/// The suspend half without the stop, whose `SIGCONT` would be handled at
/// a time of its own: for the tests of what happens between the two.
#[doc(hidden)]
pub fn give_back_only() -> io::Result<()> {
    give_back(&mut lifecycle::lock())
}

/// Takes the terminal back after a stop, or gives it back and takes it
/// again when `SIGCONT` arrives while it is entered, then clears the screen
/// and calls the registered [`Redraw`]. Does nothing when the terminal is
/// neither entered nor suspended, so calling it any number of times is
/// safe, and when a signal is to end the process. If it fails before it has the terminal, the process stays
/// suspended, and the next call tries again. If the terminal is given back
/// past the lock meanwhile, for the end of the process, the rest is neither
/// written nor drawn.
pub fn resume() -> io::Result<()> {
    let mut state = lifecycle::lock();
    if lifecycle::is_to_end() || !(state.entered || state.suspended) {
        return Ok(());
    }
    lifecycle::take_over(&mut state)?;
    execute!(
        UntilTheEnd(output::stdout()),
        Clear(ClearType::All),
        MoveTo(0, 0)
    )?;
    if lifecycle::no_longer_ours() {
        return Ok(());
    }
    let size = tty::size()?;
    match redraw_slot().as_mut() {
        Some(redraw) => redraw(size),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A request that waited for answers stops the process only if no
    /// other has suspended since it was made, which this number tells.
    #[test]
    fn each_giving_back_counts_so_that_a_request_made_before_it_can_tell() {
        let made = lifecycle::lock().suspends;
        give_back_only().unwrap();
        give_back_only().unwrap();
        assert_eq!(lifecycle::lock().suspends, made + 2);
    }
}
