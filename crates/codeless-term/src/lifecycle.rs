//! Entering and leaving the terminal: the one place that switches the
//! terminal's modes, and the one routine that gives them back.
//!
//! [`enter`] turns on raw mode, the alternate screen, a hidden cursor and
//! bracketed paste. [`leave`] undoes them in the exact reverse order,
//! ending with raw mode off and the cursor shown. Every way codeless ends
//! goes through the same restore routine:
//!
//! * a normal quit calls [`leave`];
//! * a panic runs the hook [`enter`] installs, which restores the
//!   terminal and then calls the previous hook, so the message and any
//!   backtrace still reach standard error, on the main screen;
//! * `SIGTERM` and `SIGHUP` are received on a thread [`enter`] starts,
//!   which restores the terminal and exits with 128 plus the signal's
//!   number, as if the signal had ended the process.
//!
//! The suspend story reuses [`leave`] and adds the matching resume.
//!
//! # One writer at a time
//!
//! Whether the terminal is entered is one flag behind one mutex, and the
//! modes are only switched while holding it. The signal thread and the
//! main thread can therefore never restore at the same time: whichever
//! comes second finds the flag clear and writes nothing. Locking is safe
//! on the signal thread because it is an ordinary thread: the actual
//! signal handler (in `codeless-platform`, through `signal-hook`) only
//! queues the signal, and the thread receives it from that queue.

use std::io::{self, Write};
use std::panic;
use std::sync::{Mutex, MutexGuard, TryLockError};

use codeless_platform::signals::{self, Signal};
use crossterm::cursor::{Hide, MoveTo, Show};
use crossterm::event::{
    self, DisableBracketedPaste, EnableBracketedPaste, Event, KeyCode, KeyEvent, KeyEventKind,
    KeyModifiers,
};
use crossterm::execute;
use crossterm::style::{Attribute, Print, SetAttribute};
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};

/// Whether the terminal is entered, and whether the panic hook and the
/// signal thread exist yet (they are set up once, by the first
/// [`enter`], and stay for the life of the process).
struct State {
    entered: bool,
    guarded: bool,
}

static STATE: Mutex<State> = Mutex::new(State {
    entered: false,
    guarded: false,
});

/// The flag stays meaningful after a panic elsewhere, so a poisoned
/// lock is used as it is.
fn lock() -> MutexGuard<'static, State> {
    STATE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Takes over the terminal on standard output: raw mode, the alternate
/// screen, a hidden cursor, bracketed paste. The first call also
/// installs the panic hook and starts the signal thread that restore
/// the terminal whenever the process ends early.
///
/// Calling it while already entered does nothing. If it fails part way,
/// [`leave`] still undoes what was done.
pub fn enter() -> io::Result<()> {
    let mut state = lock();
    if !state.guarded {
        guard()?;
        state.guarded = true;
    }
    if state.entered {
        return Ok(());
    }
    enable_raw_mode()?;
    state.entered = true;
    execute!(
        io::stdout(),
        EnterAlternateScreen,
        Hide,
        EnableBracketedPaste
    )
}

/// Gives the terminal back: bracketed paste off, attributes reset, the
/// main screen, the cursor shown, then raw mode off, everything
/// flushed. Calling it when not entered does nothing, so calling it
/// twice is harmless.
pub fn leave() -> io::Result<()> {
    restore(&mut lock())
}

/// The one restore routine. Every exit path reaches it holding the lock.
fn restore(state: &mut State) -> io::Result<()> {
    if !state.entered {
        return Ok(());
    }
    state.entered = false;
    // `execute!` flushes. Raw mode goes last, and goes even if writing
    // failed: a line discipline left raw is the worst outcome.
    let written = execute!(
        io::stdout(),
        DisableBracketedPaste,
        SetAttribute(Attribute::Reset),
        LeaveAlternateScreen,
        Show
    );
    let cooked = disable_raw_mode();
    written.and(cooked)
}

/// Installs the chained panic hook and starts the signal thread.
fn guard() -> io::Result<()> {
    let listener = match signals::listen(&[Signal::Term, Signal::Hup]) {
        Ok(listener) => Some(listener),
        // No such signals on this platform: nothing to guard against.
        Err(error) if error.kind() == io::ErrorKind::Unsupported => None,
        Err(error) => return Err(error),
    };
    if let Some(mut listener) = listener {
        std::thread::Builder::new()
            .name("codeless-term-signals".into())
            .spawn(move || {
                if let Some(signal) = listener.next() {
                    let _ = leave();
                    std::process::exit(signal.exit_status());
                }
            })?;
    }
    let previous = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        // Not `leave`: this thread may be the one holding the lock, if
        // the panic came from inside `enter` or `leave`. If another
        // thread holds it, that thread is switching modes itself and
        // finishes on its own.
        let _ = match STATE.try_lock() {
            Ok(mut state) => restore(&mut state),
            Err(TryLockError::Poisoned(poisoned)) => restore(&mut poisoned.into_inner()),
            Err(TryLockError::WouldBlock) => Ok(()),
        };
        previous(info);
    }));
    Ok(())
}

/// A test hook, until the viewer exists: shows `message` in the top
/// left corner and reads keys until `quit` is pressed. Call it between
/// [`enter`] and [`leave`]. `message` must be plain text; control
/// characters are refused. The tui track's event loop replaces it.
///
/// Keys come from the controlling terminal
/// ([`codeless_platform::tty::input_device`]), never from standard
/// input, because crossterm's `use-dev-tty` feature is enabled in the
/// workspace `Cargo.toml` (see the note there on crossterm #500 and the
/// unverified #839). A piped standard input therefore does not affect it.
pub fn hold(message: &str, quit: char) -> io::Result<()> {
    if message.chars().any(char::is_control) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "the message contains a control character",
        ));
    }
    let mut stdout = io::stdout();
    execute!(stdout, MoveTo(0, 0), Print(message))?;
    stdout.flush()?;
    loop {
        if let Event::Key(KeyEvent {
            code: KeyCode::Char(key),
            modifiers: KeyModifiers::NONE,
            kind: KeyEventKind::Press,
            ..
        }) = event::read()?
            && key == quit
        {
            return Ok(());
        }
    }
}
