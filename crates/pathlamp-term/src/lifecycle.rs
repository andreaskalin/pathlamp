//! Entering and leaving the terminal: the one place that switches the
//! terminal's modes, and the one routine that gives them back.
//!
//! [`enter`] turns on raw mode, the alternate screen, a hidden cursor,
//! bracketed paste and, when the session uses the mouse
//! ([`crate::mouse`]), mouse and focus reports. [`leave`] undoes them in the
//! exact reverse order, ending with raw mode off and the cursor shown.
//!
//! [`configure`] decides, before [`enter`], whether the alternate screen
//! and bracketed paste are used, as [`crate::mouse::allow`] decides the
//! mouse. Without the alternate screen pathlamp draws in place, as
//! `less -X` does: entering scrolls what the screen showed away (into
//! the scrollback), so the frame is drawn on a blank screen from its top
//! row, and leaving keeps what is drawn, puts the cursor at the start of
//! the last row and erases that row (the status line) without a
//! newline, so the shell's prompt starts on it, as after `less -X`.
//! Every way pathlamp ends goes through the same restore routine:
//!
//! * a normal quit calls [`leave`];
//! * a panic on the thread that first called [`enter`] runs the hook of
//!   this module, which restores the terminal and then writes the message
//!   (and a backtrace, when `RUST_BACKTRACE` asks for one) to standard
//!   error, on the main screen. A panic on any other thread (a job, a
//!   watcher) leaves the terminal as it is: the program survives it and
//!   goes on drawing and reading keys;
//! * `SIGTERM`, `SIGHUP`, `SIGINT` and `SIGQUIT` are received on a thread
//!   [`enter`] starts, which restores the terminal, runs the
//!   [`on_signal_exit`] cleanup and exits with 128 plus the signal's number,
//!   as if the signal had ended the process; for `SIGQUIT` that signal does
//!   end it, with a core dump where those are had. Ctrl-C and Ctrl-\ typed
//!   are keys, and a `SIGINT` or `SIGQUIT` that was ignored when pathlamp
//!   started stays so. On Windows Ctrl-Break, a Ctrl-C sent by another
//!   program, a closed console, a log-off and a shutdown come to the same
//!   thread as the signals they stand for ([`signals::ConsoleEvent`]).
//!
//! # Panic messages
//!
//! The hook writes a panic's message itself, every line sanitised as one
//! row of text, and never calls the hook it replaces: the default hook
//! would write the payload raw, and a payload can quote file content. It
//! is installed by [`caught_panics`], first in the program, so that a
//! panic is written the same way whether or not the terminal is ever
//! entered; [`enter`] and [`on_panic`] install it where nobody did.
//! While the terminal is entered, a panic on another thread than the
//! one that entered writes nothing at all: its message is kept, and the
//! restore routine writes the kept messages, in order, to standard
//! error once the terminal is given back (by [`leave`], the panic of the
//! entering thread, a signal, or a suspend). Any other panic writes its
//! message at once, after the kept ones, and so does every panic of a
//! program that never entered. Code that must run on a panic
//! registers it with [`on_panic`] instead of chaining a hook of its own.
//! A panic that the program catches and goes on after, one of the markdown
//! parser, is none of these: the hook does nothing ([`caught_panics`]).
//!
//! Suspending (Ctrl-Z) gives the terminal back through the same
//! restore routine and takes it over again through the same sequence
//! as [`enter`]; see [`crate::suspend`]. The signal thread also receives
//! `SIGTSTP` and `SIGCONT` for it, and hands them to a second thread: that
//! one waits for the terminal, and a signal that ends the process must be
//! received meanwhile. A process that is continued without a
//! suspend before gives the modes back and takes them again.
//!
//! # One writer at a time
//!
//! Whether the terminal is entered is one flag behind one mutex, and the
//! modes are only switched while holding it. The signal thread and the
//! main thread can therefore never restore at the same time: whichever
//! comes second finds the flag clear and writes nothing. Once a signal
//! ends the process, a thread that would enter, leave or, as the one
//! that entered, panic waits for that end instead (`ENDING`): nobody
//! takes the terminal again or exits first with a status of its own.
//!
//! What holds, whatever the order of the threads:
//!
//! * Whoever enters and gets an error still leaves. A giving back that fails
//!   under the lock keeps what it could not undo, and the next one tries that
//!   again, in the foreground. Past the lock (a forced end, or a panic in the
//!   middle of a frame) what is written is tried once.
//! * The signal thread waits for nothing but signals: `SIGTSTP` and `SIGCONT`
//!   are only noted there, for the thread that may wait for the lock.
//! * A giving back that is for good (leave, a panic, the end) clears
//!   `suspended`, so that a resume still on its way takes nothing.
//!
//! A frame that the terminal does not take holds the lock for as long as
//! that lasts. The end waits for it with a limit ([`signals::END_LIMIT`]),
//! after which the terminal is given back past the lock, by `force_back`. On
//! a Unix the limit is for a terminal that takes nothing: it begins again
//! whenever something is taken, so that a slow one gets everything whole;
//! one that takes less than about 700 bytes in a second counts as taking
//! nothing ([`output`]).
//! Windows gives a program whose console closes some seconds, so there it is
//! for all of the wait. Once it is over nobody has the terminal: the rest of
//! the frame, or of a take-over, is dropped, and what else asks for the
//! terminal is told that it is not entered. When the lock is free before the
//! process has ended, the terminal is given back once more, after whatever
//! was written meanwhile.
//!
//! The thread that entered can panic while the lock is held. By itself, in
//! the middle of a frame or of switching modes: then the hook gives the
//! terminal back past its own lock at once. By another thread, such as the
//! one that resumes: then the hook waits for the lock, a second
//! at most (`PANIC_LIMIT`), and gives the terminal back past it after that,
//! as for a signal. Either way nobody has the terminal from then on
//! (`PANICKED`), also if the panic is caught.
//!
//! A suspend holds the lock while the process is stopped. Nobody waits for
//! it then, since every thread is stopped, but the time counts: the wait of
//! the hook may be over once the process is continued. The terminal was given
//! back before the stop, so that nothing is left to be given back past the
//! lock, and the resume finds that nobody has the terminal any more. A signal
//! that ends the process is received when it is continued; the resume does
//! nothing after that (`IS_TO_END`).
//!
//! Sending pictures takes the lock again and again, and a mutex may give it
//! to the same thread each time. So whoever else wants it says so first
//! ([`wish`]), and sending stops after the chunk it is at and stands back,
//! asleep, until every such thread has had the lock ([`lock_to_send`]):
//! `SIGTERM`, `SIGTSTP` and `SIGCONT` wait for one chunk, not for a picture.
//! Nobody stands back for a thread that only waits for something else, and
//! whoever stands back holds nothing that such a thread may wait for.
//!
//! Locking is safe on the signal thread because it is an ordinary
//! thread: the actual signal handler (in `pathlamp-platform`, through
//! `signal-hook`; on Windows the console's control handler) only queues
//! the signal, and the thread receives it from that queue.

use std::cell::Cell;
use std::io::{self, Write};
use std::ops::{Deref, DerefMut};
use std::panic::{self, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, Once, OnceLock, TryLockError};
use std::thread::{self, ThreadId};
use std::time::{Duration, Instant};

use crossterm::cursor::{Hide, MoveTo, Show};
use crossterm::event::{
    self, DisableBracketedPaste, EnableBracketedPaste, Event, KeyCode, KeyEvent, KeyEventKind,
    KeyModifiers,
};
use crossterm::style::{Attribute, Print, SetAttribute};
use crossterm::terminal::{
    Clear, ClearType, EndSynchronizedUpdate, EnterAlternateScreen, LeaveAlternateScreen,
};
use crossterm::{execute, queue};
use pathlamp_platform::signals::{self, EndLimit, Signal};
use pathlamp_platform::tty;

use crate::frame::UntilTheEnd;
use crate::output::{self, Patient};
use crate::{mouse, panics, pictures, query, suspend, title};

/// Whether the terminal is entered, whether it was given back by a
/// suspend and is to be taken back on resume, whether the session uses
/// the mouse and whether reporting is wanted now (see [`crate::mouse`]),
/// which modes [`configure`] wants (restoring undoes those in
/// [`TAKEN`]), what the terminal has of the pictures (see
/// [`crate::pictures`]), and whether the signal threads exist yet (they
/// are set up once, by the first [`enter`], with the panic hook if it is
/// not installed yet, and stay for the life of the process).
pub(crate) struct State {
    pub(crate) entered: bool,
    pub(crate) suspended: bool,
    /// How many times it was given back by a suspend.
    pub(crate) suspends: u64,
    pub(crate) mouse_allowed: bool,
    pub(crate) mouse: bool,
    /// Whether the session writes a window title and uses the title
    /// stack, and the last title set, as its sequence (see
    /// [`crate::title`]).
    pub(crate) title_allowed: bool,
    pub(crate) title: Option<String>,
    pub(crate) pictures: pictures::Engine,
    wanted: Screen,
    guarded: bool,
}

/// The screen modes [`configure`] switches.
#[derive(Clone, Copy)]
struct Screen {
    alternate_screen: bool,
    bracketed_paste: bool,
}

const FULL: Screen = Screen {
    alternate_screen: true,
    bracketed_paste: true,
};

static STATE: Mutex<State> = Mutex::new(State {
    entered: false,
    suspended: false,
    suspends: 0,
    mouse_allowed: false,
    mouse: false,
    title_allowed: false,
    title: None,
    pictures: pictures::Engine::new(),
    wanted: FULL,
    guarded: false,
});

thread_local! {
    /// Whether this thread has a [`Locked`], which `try_lock` cannot tell
    /// from another thread's: for the panic hook.
    static HOLDS: Cell<bool> = const { Cell::new(false) };
}

/// The state, locked. The lock is only ever taken as one of these.
pub(crate) struct Locked(MutexGuard<'static, State>);

impl Locked {
    /// Whoever writes to the terminal asks the state for it, and does not
    /// have it any more once the terminal may have been given back past
    /// this lock.
    fn new(mut state: MutexGuard<'static, State>) -> Self {
        HOLDS.set(true);
        if no_longer_ours() {
            state.entered = false;
            state.suspended = false;
        }
        Self(state)
    }
}

impl Drop for Locked {
    fn drop(&mut self) {
        // Before the lock itself, which goes with the field.
        HOLDS.set(false);
    }
}

impl Deref for Locked {
    type Target = State;

    fn deref(&self) -> &State {
        &self.0
    }
}

impl DerefMut for Locked {
    fn deref_mut(&mut self) -> &mut State {
        &mut self.0
    }
}

/// How many [`Wish`]es there are, and that there is none any more. Locked
/// only to count, never while waiting for another lock.
static WISHES: Mutex<usize> = Mutex::new(0);
static NO_WISHES: Condvar = Condvar::new();

fn wishes() -> MutexGuard<'static, usize> {
    WISHES
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Says, while it lives, that its thread is to have the lock before the
/// next chunk of a picture is sent ([`lock_to_send`]). [`lock`] makes one;
/// for one who takes the lock twice, one made before keeps the turn between
/// the two.
pub(crate) struct Wish(());

pub(crate) fn wish() -> Wish {
    *wishes() += 1;
    Wish(())
}

impl Drop for Wish {
    fn drop(&mut self) {
        let mut wishes = wishes();
        *wishes -= 1;
        if *wishes == 0 {
            NO_WISHES.notify_all();
        }
    }
}

/// Whether a thread waits for the lock, or is about to.
#[doc(hidden)]
pub fn is_wished_for() -> bool {
    *wishes() > 0
}

/// The flag stays meaningful after a panic elsewhere, so a poisoned
/// lock is used as it is.
pub(crate) fn lock() -> Locked {
    // Until it has the lock.
    let _wish = wish();
    take_lock()
}

fn take_lock() -> Locked {
    Locked::new(
        STATE
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()),
    )
}

/// The lock for a turn of sending pictures: once nobody else wants it.
/// Whoever wants it after that waits for this one turn.
pub(crate) fn lock_to_send() -> Locked {
    let none = NO_WISHES
        .wait_while(wishes(), |wishes| *wishes > 0)
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    drop(none);
    take_lock()
}

/// [`lock`], if no thread holds it.
fn try_lock() -> Option<Locked> {
    match STATE.try_lock() {
        Ok(state) => Some(Locked::new(state)),
        Err(TryLockError::Poisoned(poisoned)) => Some(Locked::new(poisoned.into_inner())),
        Err(TryLockError::WouldBlock) => None,
    }
}

/// What the last take-over took and nobody has given back. Apart from
/// [`State`], for [`force_back`]: its lock is held only to read or set
/// this and to switch raw mode off, never while the terminal is written
/// to.
struct Taken {
    raw: Option<tty::RawMode>,
    /// Whether the title stack was pushed. Taken by whoever pops it, right
    /// before that: a second pop would take a title of the shell's.
    title_pushed: bool,
    modes: Option<Modes>,
}

/// The modes set by writing to the terminal that can be undone twice.
#[derive(Clone)]
struct Modes {
    /// `None` once it is given back.
    screen: Option<Screen>,
    /// Whether the session uses the mouse; that it is reported now is
    /// [`State`]'s.
    mouse: bool,
    /// The pictures the terminal may have, by id.
    pictures: Vec<u32>,
    /// The title a Windows console had, which has no title stack.
    console_title: Option<Vec<u16>>,
    /// Whether a [`restore`] has switched mouse reporting off; one that
    /// comes after it, for what failed, does not write that again.
    mouse_given_back: bool,
}

static TAKEN: Mutex<Taken> = Mutex::new(Taken {
    raw: None,
    title_pushed: false,
    modes: None,
});

/// Says which pictures are to be deleted if the terminal is forced back;
/// called before the first byte of a new one is written.
pub(crate) fn may_have_pictures(ids: Vec<u32>) {
    if let Some(modes) = &mut taken().modes {
        modes.pictures = ids;
    }
}

/// What [`force_back`] undid, until it is undone once more by
/// [`restore_once_free`], which holds this lock as it writes.
static FORCED: Mutex<Option<Modes>> = Mutex::new(None);

fn taken() -> MutexGuard<'static, Taken> {
    TAKEN
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The thread that first called [`enter`]: only its panic restores the
/// terminal.
static OWNER: OnceLock<ThreadId> = OnceLock::new();

fn is_owner() -> bool {
    OWNER.get() == Some(&thread::current().id())
}

/// Whether the process is ending ([`end`]), set by the thread that gives
/// the terminal back for it, before it does. It stays set.
static ENDING: AtomicBool = AtomicBool::new(false);

pub(crate) fn ending() -> bool {
    ENDING.load(Ordering::SeqCst)
}

/// Whether a signal that ends the process was received, set before the wait
/// for the lock begins. From then on nobody stops the process, or takes the
/// terminal for a `SIGCONT`.
static IS_TO_END: AtomicBool = AtomicBool::new(false);

pub(crate) fn is_to_end() -> bool {
    IS_TO_END.load(Ordering::SeqCst)
}

/// Whether a panic of the thread that entered found the lock held, so that
/// the terminal is, or is about to be, given back past it
/// ([`give_back_on_panic`]). It stays set, also when the panic is caught:
/// the terminal is not entered again.
static PANICKED: AtomicBool = AtomicBool::new(false);

/// Whether the terminal may have been given back past the lock, by a
/// signal or a panic: nobody has it any more.
pub(crate) fn no_longer_ours() -> bool {
    ending() || PANICKED.load(Ordering::SeqCst)
}

/// Waits for the end of the process, which is [`ENDING`]. Called without
/// the lock, which a clean-up may want.
pub(crate) fn wait_for_the_end() -> ! {
    loop {
        thread::park();
    }
}

/// The lock, to enter or to leave: never while the process is
/// [`ENDING`].
fn lock_to_switch() -> Locked {
    let state = lock();
    if ending() {
        drop(state);
        wait_for_the_end();
    }
    state
}

/// Decides, before the terminal is entered, whether entering uses the
/// alternate screen and bracketed paste; both are used until this is
/// called. Without the alternate screen pathlamp draws in place (see
/// the module documentation). Called while entered, it applies from
/// the next take-over: the next [`enter`], or the resume after a
/// suspend; leaving always undoes what was written.
pub fn configure(alternate_screen: bool, bracketed_paste: bool) {
    lock().wanted = Screen {
        alternate_screen,
        bracketed_paste,
    };
}

/// Whether the terminal is entered now: taken over and not suspended or
/// given back.
pub fn entered() -> bool {
    lock().entered
}

/// What [`fail_once`] makes fail.
#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fails {
    /// A take-over, once it has raw mode and has written everything.
    TakeOver,
    /// The writing of the modes that are given back: nothing of them is.
    GivingBack,
    /// The switching off of mouse reporting, and no other part.
    MouseOff,
    /// The switching off of raw mode.
    RawModeOff,
}

static FAILS: Mutex<Option<Fails>> = Mutex::new(None);

/// Makes the next `what` fail: for the tests of what is left then.
#[doc(hidden)]
pub fn fail_once(what: Fails) {
    *FAILS.lock().unwrap_or_else(|e| e.into_inner()) = Some(what);
}

/// The error [`fail_once`] asked for, if it is for `what`.
fn injected(what: Fails) -> io::Result<()> {
    let mut fails = FAILS.lock().unwrap_or_else(|e| e.into_inner());
    match fails.take_if(|fails| *fails == what) {
        Some(_) => Err(io::Error::other(format!("injected failure: {what:?}"))),
        None => Ok(()),
    }
}

/// Takes over the terminal on standard output: raw mode, the alternate
/// screen, a hidden cursor, bracketed paste, and mouse reporting when
/// [`crate::mouse::allow`] said so. The first call also
/// installs the panic hook and starts the signal thread that restore
/// the terminal whenever the process ends early.
///
/// The thread of the first call is the one whose panic restores the
/// terminal; a panic on any other thread leaves it entered.
///
/// Calling it while already entered does nothing. If it fails part way,
/// [`leave`] still undoes what was done.
///
/// Refused after a panic of that thread that came while the terminal was
/// locked, in the middle of a frame for example, and was caught.
pub fn enter() -> io::Result<()> {
    let mut state = lock_to_switch();
    if PANICKED.load(Ordering::SeqCst) {
        return Err(io::Error::other(
            "the terminal was given back for a panic, for good",
        ));
    }
    if !state.guarded {
        guard()?;
        state.guarded = true;
        // Not set before: `guarded` is set with it.
        let _ = OWNER.set(thread::current().id());
    }
    if state.entered {
        return Ok(());
    }
    take_over(&mut state)
}

/// The one take-over routine, for [`enter`] and for resuming. It sets
/// every mode even if it was set before: after a stop the shell has set
/// its own, whatever pathlamp last set. What must not be set twice, the
/// alternate screen and the title pushed, is undone first when nobody has
/// given it back ([`undo_to_take_again`]).
///
/// Nothing is written any more once the terminal was given back past the
/// lock, which the caller holds. If this fails before raw mode is on, the
/// state is as it was, suspended for example.
pub(crate) fn take_over(state: &mut State) -> io::Result<()> {
    // Off (to the saved mode) first, or raw would be saved as the mode
    // to give back. Raw mode is taken before anything is written:
    // crossterm's first command on Windows switches virtual terminal
    // processing on, for good, and that is not the shell's mode either.
    give_back_raw_mode()?;
    let raw = tty::raw_mode()?;
    taken().raw = Some(raw);
    let written = take_modes(state);
    if no_longer_ours() {
        // Given back past the lock, maybe before raw mode was on.
        give_back_raw_mode()?;
    }
    written
}

/// The part of [`take_over`] that writes, with raw mode on.
fn take_modes(state: &mut State) -> io::Result<()> {
    // Also what a giving back that failed has left.
    if state.entered || taken().modes.is_some() {
        undo_to_take_again(state)?;
        taken().modes = None;
    }
    let screen = state.wanted;
    // Before anything says that there is something to undo: in place,
    // undoing erases a row.
    let rows = if screen.alternate_screen {
        0
    } else {
        tty::size()?.rows
    };
    state.entered = true;
    state.suspended = false;
    // It may have been resized, or have other colours, since.
    query::resumed();
    taken().modes = Some(Modes {
        screen: Some(screen),
        mouse: state.mouse_allowed,
        pictures: state.pictures.ids(),
        console_title: None,
        mouse_given_back: false,
    });
    // Once `modes` says what is to be undone: this may wait for another
    // thread that writes, and the terminal be given back meanwhile.
    let out = &mut UntilTheEnd(output::stdout());
    // Any that could not be deleted when the terminal was given back.
    state.pictures.give_back(out)?;
    if screen.alternate_screen {
        queue!(out, EnterAlternateScreen)?;
    } else {
        // From wherever the cursor is, one newline per row scrolls every
        // row up to the cursor's into the scrollback and leaves the
        // screen blank.
        queue!(out, Print("\r\n".repeat(usize::from(rows))), MoveTo(0, 0))?;
    }
    queue!(out, Hide)?;
    if screen.bracketed_paste {
        queue!(out, EnableBracketedPaste)?;
    }
    if let Some(on) = mouse::switch(false, state.mouse) {
        out.write_all(on.as_bytes())?;
    }
    out.flush()?;
    if state.title_allowed && !no_longer_ours() {
        let console_title = tty::console_title();
        {
            let mut taken = taken();
            taken.title_pushed = true;
            if let Some(modes) = &mut taken.modes {
                modes.console_title = console_title;
            }
        }
        out.write_all(title::PUSH.as_bytes())?;
        out.write_all(state.title.as_deref().unwrap_or_default().as_bytes())?;
        out.flush()?;
    }
    injected(Fails::TakeOver)
}

/// Undoes what the last take-over wrote, for the next one: the process was
/// continued without a suspend before. A terminal that is told to enter the
/// alternate screen while it is on it may keep that screen as the shell's
/// (zellij does), and a title pushed twice is popped once at the end. In
/// place the cursor stays where it is, below whatever the shell wrote.
fn undo_to_take_again(state: &mut State) -> io::Result<()> {
    let out = &mut UntilTheEnd(output::stdout());
    // While the terminal still shows them: zellij would show them on the
    // shell's screen after the end.
    state.pictures.give_back(out)?;
    let Some(modes) = taken().modes.clone() else {
        return Ok(());
    };
    if let Some(off) = mouse::switch(state.mouse, false) {
        out.write_all(off.as_bytes())?;
    }
    // Popped by whoever takes it, whatever happens meanwhile: past the
    // check of `out`.
    if !no_longer_ours() && take_title_push() {
        out.0.write_all(title::POP.as_bytes())?;
    }
    if let Some(title) = &modes.console_title {
        let _ = tty::set_console_title(title);
    }
    if let Some(screen) = modes.screen {
        if screen.bracketed_paste {
            queue!(out, DisableBracketedPaste)?;
        }
        queue!(out, SetAttribute(Attribute::Reset))?;
        if screen.alternate_screen {
            queue!(out, LeaveAlternateScreen)?;
        }
    }
    out.flush()
}

/// Gives the terminal back: the pictures deleted, mouse reporting off,
/// bracketed paste off, attributes reset, the main screen (in place: the
/// cursor at the start of the last row, which is erased), the cursor
/// shown, then raw mode off, everything flushed. Calling it when nothing
/// is taken does nothing, so calling it twice is harmless. After an error
/// the next call tries again what is left.
pub fn leave() -> io::Result<()> {
    let mut state = lock_to_switch();
    state.suspended = false;
    let restored = restore(&mut state);
    drop(state);
    if ending() {
        // Forced meanwhile, past the lock.
        wait_for_the_end();
    }
    restored
}

/// The one restore routine. Every exit path, and suspending, reaches it
/// holding the lock.
///
/// The terminal counts as not entered from here on, whatever fails: nothing
/// is to be drawn on it. What could not be undone stays in [`TAKEN`] for the
/// next call, and only that: each part is taken off as it succeeds. A pop of
/// the title is tried once all the same, since a second one would take the
/// shell's.
///
/// What is left is tried again only in the foreground: the job may be stopped
/// by now, or end as the shell's `kill` of a stopped job has it.
pub(crate) fn restore(state: &mut State) -> io::Result<()> {
    if !state.entered && (!is_left() || tty::in_background()) {
        return Ok(());
    }
    state.entered = false;
    // Raw mode went off before what was written failed, and with it what
    // lets a Windows console process sequences.
    let _sequences = if taken().raw.is_none() {
        Some(tty::output_sequences()?)
    } else {
        None
    };
    // `execute!` flushes. Raw mode goes last, and goes even if writing
    // failed: a line discipline left raw is the worst outcome. Mouse
    // reporting stays wanted, for a resume or another `enter`.
    let deleted = state.pictures.give_back(&mut output::stdout());
    let mut modes = taken().modes.clone();
    let undone = modes
        .as_mut()
        .map_or(Ok(()), |modes| give_back_modes(state.mouse, modes));
    if let Some(modes) = modes {
        // Kept for the pictures too, which [`State`] has.
        let is_done = deleted.is_ok() && modes.mouse_given_back && modes.screen.is_none();
        let mut taken = taken();
        // Not if it was taken meanwhile, to be undone past the lock.
        if taken.modes.is_some() {
            taken.modes = (!is_done).then_some(modes);
        }
    }
    let written = deleted.and(undone);
    let cooked = give_back_raw_mode();
    // The messages of panics on other threads while entered, now that
    // nothing is drawn over them.
    panics::write_kept();
    written.and(cooked)
}

/// Whether something that was taken is not given back.
fn is_left() -> bool {
    let taken = taken();
    taken.raw.is_some() || taken.modes.is_some()
}

/// Raw mode off, if it is on. After an error it still counts as on, so
/// that the next restore tries again.
fn give_back_raw_mode() -> io::Result<()> {
    let mut taken = taken();
    if let Some(raw) = &mut taken.raw {
        injected(Fails::RawModeOff)?;
        raw.give_back()?;
    }
    taken.raw = None;
    Ok(())
}

/// Whether the title is to be popped now, by the caller.
fn take_title_push() -> bool {
    std::mem::take(&mut taken().title_pushed)
}

/// The half of [`restore`] that writes: undoes `modes`, and the mouse
/// reporting if it is on. Each is undone whatever becomes of the others, and
/// taken off `modes` when it is.
fn give_back_modes(mouse: bool, modes: &mut Modes) -> io::Result<()> {
    injected(Fails::GivingBack)?;
    let write = |sequence: &str| {
        let mut stdout = output::stdout();
        stdout.write_all(sequence.as_bytes())?;
        stdout.flush()
    };
    let is_on = mouse && !modes.mouse_given_back;
    let mouse = mouse::switch(is_on, false).map_or(Ok(()), |off| {
        injected(Fails::MouseOff)?;
        write(&off)
    });
    modes.mouse_given_back = mouse.is_ok();
    let popped = if take_title_push() {
        write(title::POP)
    } else {
        Ok(())
    };
    if let Some(title) = modes.console_title.take() {
        // A title that stays is no reason to say that leaving failed.
        let _ = tty::set_console_title(&title);
    }
    let written = modes.screen.map_or(Ok(()), |screen| {
        give_back_screen(&mut output::stdout(), screen)
    });
    if written.is_ok() {
        modes.screen = None;
    }
    mouse.and(popped).and(written)
}

/// Undoes the modes `taken` names, on `out`, and flushes it.
fn give_back_screen(out: &mut impl Write, taken: Screen) -> io::Result<()> {
    if taken.bracketed_paste {
        queue!(out, DisableBracketedPaste)?;
    }
    queue!(out, SetAttribute(Attribute::Reset))?;
    if taken.alternate_screen {
        queue!(out, LeaveAlternateScreen)?;
    } else {
        // Without a size, a row past the end: terminals put the cursor
        // on the last row.
        let last = tty::size().map_or(u16::MAX, |size| size.rows.saturating_sub(1));
        queue!(out, MoveTo(0, last), Clear(ClearType::CurrentLine))?;
    }
    queue!(out, Show)?;
    out.flush()
}

/// How long the end of the process waits for the lock and for the
/// terminal to be given back, before [`force_back`].
static END_LIMIT: Mutex<EndLimit> = Mutex::new(signals::END_LIMIT);

/// Sets how long the end of the process waits before it forces the
/// terminal back, which otherwise is the system's
/// ([`signals::END_LIMIT`]): for the tests of the forced end.
#[doc(hidden)]
pub fn limit_end(time: Duration) {
    END_LIMIT.lock().unwrap_or_else(|e| e.into_inner()).time = time;
}

/// How long the panic of the thread that entered waits for another thread
/// that holds the lock, before the terminal is given back past it.
static PANIC_LIMIT: Mutex<Duration> = Mutex::new(PANIC_PATIENCE);

/// The limit of that wait, and after it of the wait for each of the two
/// things [`force_back`] writes: the message comes after them.
const PANIC_PATIENCE: Duration = Duration::from_secs(1);

/// Sets how long the panic of the thread that entered waits for the lock:
/// for the tests in which it is to come free in time on any machine.
#[doc(hidden)]
pub fn limit_panic(limit: Duration) {
    *PANIC_LIMIT.lock().unwrap_or_else(|e| e.into_inner()) = limit;
}

/// How long the end waits for each thing that is written once the limit
/// has run out, and for the terminal to take that. There are four, together
/// with the limit well below the five seconds Windows gives a program whose
/// console closes.
const FORCED_PATIENCE: Duration = Duration::from_millis(300);

/// Runs `work`, which may block for ever, on a thread of its own, which
/// says when it is done; an error when there is no thread for it.
fn begin(work: impl FnOnce() + Send + 'static) -> io::Result<Receiver<()>> {
    let (done, wait) = mpsc::channel();
    thread::Builder::new().spawn(move || {
        work();
        let _ = done.send(());
    })?;
    Ok(wait)
}

/// [`begin`]s `work` and waits for it at most `limit`. Whether it was done
/// by then; without the thread it is not, at once.
fn within(limit: Duration, work: impl FnOnce() + Send + 'static) -> bool {
    begin(work).is_ok_and(|done| done.recv_timeout(limit).is_ok())
}

/// How often [`is_done_in`] looks whether the terminal has taken something.
const LOOK: Duration = Duration::from_millis(50);

/// Waits until it is `done`, or `limit` is over; whether it was done.
fn is_done_in(limit: EndLimit, done: &Receiver<()>) -> bool {
    let mut waited = Duration::ZERO;
    let mut taken = output::times_taken();
    while waited < limit.time {
        let start = Instant::now();
        match done.recv_timeout(LOOK.min(limit.time - waited)) {
            Ok(()) => return true,
            Err(RecvTimeoutError::Disconnected) => return false,
            Err(RecvTimeoutError::Timeout) => {}
        }
        // Not all the time the process may have been stopped for.
        waited += start.elapsed().min(2 * LOOK);
        let now = output::times_taken();
        if limit.begins_again && now != taken {
            waited = Duration::ZERO;
        }
        taken = now;
    }
    false
}

/// Gives the terminal back past every lock that is held while it is
/// written to, for the end of the process: undoes what [`TAKEN`] names,
/// whatever another thread has undone of it. The terminal may take
/// nothing at all, and raw mode goes off in any case. It goes after the
/// other modes here too: a Windows console processes sequences only with
/// it. Then come the messages of panics, as in [`restore`].
///
/// Each of the two things that are written is waited for at most
/// `patience`.
fn force_back(patience: Duration) {
    // Taken: whoever comes second has nothing to undo.
    let modes = taken().modes.take();
    if let Some(modes) = modes {
        *forced() = Some(modes.clone());
        within(patience, move || {
            let _ = tty::unlocked_output()
                .and_then(|out| undo_modes(&mut Patient::without_asking(out), &modes));
        });
    }
    let _ = give_back_raw_mode();
    within(patience, panics::write_kept);
}

/// Gives the terminal back past the lock this thread holds itself, for its
/// panic, in the middle of whatever it was writing.
fn give_back_past_own_lock() {
    // In a `let`: undoing them takes the lock of `TAKEN` too.
    let modes = taken().modes.take();
    if let Some(modes) = modes {
        // Through the buffer, which may hold the start of a frame: it would
        // be written to the shell's screen at the exit. Whatever lock of
        // standard output this thread has, it can take it again.
        let _ = undo_modes(&mut output::stdout(), &modes);
    }
    let _ = give_back_raw_mode();
}

fn forced() -> MutexGuard<'static, Option<Modes>> {
    FORCED
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Undoes `modes` in one write on `out`, whatever of them is still on and
/// wherever a frame was cut off.
fn undo_modes(out: &mut impl Write, modes: &Modes) -> io::Result<()> {
    if let Some(title) = &modes.console_title {
        let _ = tty::set_console_title(title);
    }
    // ST first: the frame may have been cut off inside a string.
    let mut sequences = b"\x1b\\".to_vec();
    queue!(sequences, EndSynchronizedUpdate)?;
    sequences.extend(pictures::delete_unseen(&modes.pictures));
    if modes.mouse {
        sequences.extend_from_slice(mouse::FOCUS_OFF.as_bytes());
        sequences.extend_from_slice(mouse::OFF.as_bytes());
    }
    if take_title_push() {
        sequences.extend_from_slice(title::POP.as_bytes());
    }
    if let Some(screen) = modes.screen {
        give_back_screen(&mut sequences, screen)?;
    }
    out.write_all(&sequences)?;
    out.flush()
}

/// Cleanup to run when a signal ends the process.
static ON_SIGNAL_EXIT: Mutex<Option<Box<dyn Fn() + Send>>> = Mutex::new(None);

/// Registers `cleanup` to run on the signal thread once the terminal is
/// restored and before the process exits for a signal, so
/// that what a normal exit removes (a socket file) is removed on this
/// path too and not left to a race with another thread. One cleanup at
/// a time; a later call replaces the earlier. It must not [`enter`] or
/// [`leave`], which wait for the end of the process then.
pub fn on_signal_exit(cleanup: impl Fn() + Send + 'static) {
    *ON_SIGNAL_EXIT.lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(cleanup));
}

/// Code to run on every panic, after the terminal is restored (if this
/// panic restores it) and before the message is written.
/// Shared, so that a panicking thread holds the lock only to copy them
/// out and runs them with the lock released.
type Cleanup = Arc<dyn Fn() + Send + Sync>;
static ON_PANIC: Mutex<Vec<Cleanup>> = Mutex::new(Vec::new());

/// Registers `cleanup` to run on every panic, on the panicking thread,
/// once the terminal is restored (when the panic restores it) and before
/// the message is written; it can tell the threads apart itself. Every
/// registered cleanup runs, in the order registered, also while another
/// thread's panic runs them: a cleanup can run on two threads at once,
/// and runs again on every panic, so it must be idempotent. It must not use
/// the terminal, whose lock the panicking thread may hold. It also installs
/// the panic hook, if nothing has yet, so the cleanup runs before the
/// terminal is first entered too.
///
/// This replaces a hook of one's own: a hook that chained to the one
/// before it would end at the default hook, which writes the panic's
/// message raw.
pub fn on_panic(cleanup: impl Fn() + Send + Sync + 'static) {
    install_panic_hook();
    ON_PANIC
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(Arc::new(cleanup));
}

/// What [`caught_panics`] was given.
static IS_CAUGHT: OnceLock<fn() -> bool> = OnceLock::new();

/// Installs the panic hook of this module (see its documentation), and has
/// it do nothing for a panic that the program catches and goes on after:
/// `is_caught` says so of the calling thread, in the hook.
///
/// Called once, first in the program.
pub fn caught_panics(is_caught: fn() -> bool) {
    let _ = IS_CAUGHT.set(is_caught);
    install_panic_hook();
}

/// Installs the panic hook, once per process. It replaces the hook
/// before it, which is never called (see the module documentation).
fn install_panic_hook() {
    static INSTALLED: Once = Once::new();
    INSTALLED.call_once(|| {
        panic::set_hook(Box::new(on_panic_hook));
    });
}

/// The panic hook: restores the terminal for a panic of the thread that
/// entered it, runs the [`on_panic`] cleanups, then writes the message,
/// or keeps it while the terminal stays entered. Nothing of that for a
/// panic that is caught ([`caught_panics`]).
fn on_panic_hook(info: &panic::PanicHookInfo<'_>) {
    if IS_CAUGHT.get().is_some_and(|is_caught| is_caught()) {
        return;
    }
    let entered = if is_owner() {
        give_back_on_panic();
        false
    } else {
        // Not waited for. Whether the terminal stays entered is unknown
        // while the lock is held, so the message is kept, the safe side.
        // Not where nobody ever entered: nothing would write it then.
        OWNER.get().is_some() && try_lock().is_none_or(|state| state.entered)
    };
    run_cleanups();
    let message = panics::message(info);
    if entered {
        panics::keep(message);
    } else {
        panics::write(&message);
    }
    // Its unwinding would end the process, with a status of its own.
    if ending() && is_owner() {
        wait_for_the_end();
    }
}

/// Runs the [`on_panic`] cleanups on the panicking thread, every time,
/// also while another thread's panic runs them or a registration holds
/// the lock: the lock is held only to copy them out, never while one
/// runs, so the wait is short and no cleanup waits for another thread's.
///
/// A panic inside a cleanup is a panic inside the panic hook, which
/// Rust does not hook again: the process aborts ("panicked while
/// processing panic"). By then the terminal is restored, since that
/// happens before the cleanups run, but the cleanups after the one that
/// panicked do not run and the message is not written. A re-entry flag
/// could never act, and this is only called from the hook, so there is
/// none.
fn run_cleanups() {
    // Not `unwrap`: poisoned only by a panic while registering, after
    // which the list is still whole.
    let cleanups = ON_PANIC.lock().unwrap_or_else(|e| e.into_inner()).clone();
    for cleanup in &cleanups {
        cleanup();
    }
}

/// Which of `SIGTSTP` and `SIGCONT` were received and are still to be
/// handled. Several of one are handled once, as the system delivers several
/// that are pending: each `SIGTSTP` for itself could stop the process again,
/// after a `SIGCONT` that came for all of them.
struct Stops {
    tstp: bool,
    cont: bool,
}

static STOPS: Mutex<Stops> = Mutex::new(Stops {
    tstp: false,
    cont: false,
});
static NEW_STOPS: Condvar = Condvar::new();

fn stops() -> MutexGuard<'static, Stops> {
    STOPS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// How long `SIGTSTP` and `SIGCONT` wait before they are handled. A signal
/// that came while the process was stopped is delivered at the same moment as
/// the `SIGCONT`, maybe on another thread, and so may be received a little
/// later. If it ends the process, nothing is to be written on the shell's
/// screen, and the process is not to be stopped again, maybe for good.
///
/// 20 ms, because that is many times what a loaded machine takes to run
/// another thread, and less than a reader notices after `fg`. A Ctrl-Z typed
/// is a key and does not wait.
const FOR_AN_END: Duration = Duration::from_millis(20);

/// Waits [`FOR_AN_END`], in which the process runs: a stop meanwhile takes
/// one piece of it only. Whether the process is to end.
fn is_to_end_soon() -> bool {
    const PIECE: Duration = Duration::from_millis(1);
    let mut left = FOR_AN_END;
    while !is_to_end() && !left.is_zero() {
        thread::sleep(PIECE);
        left -= PIECE;
    }
    is_to_end()
}

/// Handles [`STOPS`] until the process is to end, each after a wait of its
/// own: the process may be stopped and continued while the one before is
/// handled.
///
/// `SIGTSTP` first, unless a `SIGCONT` came after it, which
/// [`suspend::on_tstp`] knows. A `SIGCONT` that came before it, or continued
/// the process since, is what the terminal is taken for afterwards.
fn stop_and_resume() {
    loop {
        let new = NEW_STOPS
            .wait_while(stops(), |stops| !(stops.tstp || stops.cont))
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        drop(new);
        if is_to_end_soon() {
            return;
        }
        // Not in the condition, where the lock would last for all of it.
        let tstp = std::mem::take(&mut stops().tstp);
        if tstp {
            suspend::on_tstp();
            if is_to_end_soon() {
                return;
            }
        }
        let cont = std::mem::take(&mut stops().cont);
        if cont {
            // Nobody to report a failure to; the next SIGCONT or key
            // tries again.
            let _ = suspend::resume();
        }
    }
}

/// Installs the panic hook and starts the signal thread, and the one that
/// stops and resumes for it.
fn guard() -> io::Result<()> {
    let listener = signals::listen(signals::OF_THE_TERMINAL)?;
    thread::Builder::new()
        .name("pathlamp-term-stops".into())
        .spawn(stop_and_resume)?;
    thread::Builder::new()
        .name("pathlamp-term-signals".into())
        .spawn(move || {
            for signal in listener {
                match signal {
                    Signal::Tstp => stops().tstp = true,
                    Signal::Cont => stops().cont = true,
                    _ => end(signal),
                }
                NEW_STOPS.notify_one();
            }
        })?;
    install_panic_hook();
    Ok(())
}

/// Gives the terminal back once the lock is free, and sets `given_back`,
/// unless that is set: then it was forced back meanwhile. Whoever held the
/// lock, or this, may have written after that, so it is given back once
/// more.
fn restore_once_free(given_back: &AtomicBool) {
    let mut state = lock();
    if !given_back.swap(true, Ordering::SeqCst) {
        state.suspended = false;
        let _ = restore(&mut state);
    }
    let mut forced = forced();
    if let Some(modes) = forced.take() {
        state.entered = false;
        // Raw mode is off, and with it what lets a Windows console
        // process sequences.
        if let Ok(_sequences) = tty::output_sequences() {
            // Not past the buffer, which may hold the rest of a frame.
            let _ = undo_modes(&mut output::stdout(), &modes);
        }
        panics::write_kept();
    }
}

/// Waits, but not for long, until nobody gives a forced terminal back
/// once more, and keeps anybody from beginning to while the result lives.
fn no_more_restoring() -> Option<MutexGuard<'static, Option<Modes>>> {
    let limit = Instant::now() + FORCED_PATIENCE;
    loop {
        match FORCED.try_lock() {
            Ok(forced) => return Some(forced),
            Err(TryLockError::Poisoned(poisoned)) => return Some(poisoned.into_inner()),
            Err(TryLockError::WouldBlock) if Instant::now() >= limit => return None,
            Err(TryLockError::WouldBlock) => thread::sleep(Duration::from_millis(5)),
        }
    }
}

/// Ends the process for `signal`: gives the terminal back, runs the
/// [`on_signal_exit`] cleanup and ends it ([`signals::end_by`]). Another thread may hold the lock
/// for as long as the terminal takes nothing, and giving it back writes
/// too. So it is done on a thread of its own, and past the lock when it has
/// not happened in time ([`END_LIMIT`]).
fn end(signal: Signal) -> ! {
    IS_TO_END.store(true, Ordering::SeqCst);
    let limit = *END_LIMIT.lock().unwrap_or_else(|e| e.into_inner());
    let given_back = match begin(|| restore_once_free(&ENDING)) {
        Ok(done) => is_done_in(limit, &done),
        Err(_) => {
            // No thread could force anything back either.
            restore_once_free(&ENDING);
            true
        }
    };
    if !given_back {
        ENDING.store(true, Ordering::SeqCst);
        force_back(FORCED_PATIENCE);
    }
    if let Some(cleanup) = ON_SIGNAL_EXIT
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
    {
        // The threads that wait for the end must get it.
        let _ = panic::catch_unwind(AssertUnwindSafe(cleanup));
    }
    let _whole = no_more_restoring();
    if !given_back {
        tty::discard_untaken_output(FORCED_PATIENCE);
    }
    signals::end_by(signal)
}

/// The panic hook's restore, on the thread that first entered: only its
/// panic ends the program. Any other thread's is survived (a job's is
/// caught, a watcher's thread just ends), so the terminal stays as the
/// program set it. A failure has nobody to be reported to.
fn give_back_on_panic() {
    if HOLDS.get() {
        PANICKED.store(true, Ordering::SeqCst);
        give_back_past_own_lock();
    } else if let Some(mut state) = try_lock() {
        // Or a SIGCONT before the exit would take it again.
        state.suspended = false;
        let _ = restore(&mut state);
    } else {
        let limit = *PANIC_LIMIT.lock().unwrap_or_else(|e| e.into_inner());
        if !within(limit, || restore_once_free(&PANICKED)) {
            PANICKED.store(true, Ordering::SeqCst);
            // The end by a signal gives it back itself.
            if !ending() {
                force_back(PANIC_PATIENCE);
            }
        }
    }
}

/// A test hook, until the viewer exists: shows `message` in the top
/// left corner and reads keys until `quit` is pressed. Call it between
/// [`enter`] and [`leave`]. `message` must be plain text; control
/// characters are refused. The tui track's event loop replaces it.
///
/// Keys come from the controlling terminal
/// ([`pathlamp_platform::tty::input_device`]), never from standard
/// input, because crossterm's `use-dev-tty` feature is enabled in the
/// workspace `Cargo.toml` (see the note there on crossterm #500 and the
/// unverified #839). A piped standard input therefore does not affect it.
///
/// Ctrl-Z suspends through [`suspend::suspend`]; a refusal is shown on
/// the second line. After every resume the message is drawn again with
/// ` (resumed N)` appended, so a test can tell a redraw happened.
pub fn hold(message: &str, quit: char) -> io::Result<()> {
    if message.chars().any(char::is_control) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "the message contains a control character",
        ));
    }
    let line = message.to_owned();
    let mut resumes = 0;
    suspend::set_redraw(Some(Box::new(move |_size| {
        resumes += 1;
        draw(0, &format!("{line} (resumed {resumes})"))
    })));
    let held = hold_keys(message, quit);
    suspend::set_redraw(None);
    held
}

fn hold_keys(message: &str, quit: char) -> io::Result<()> {
    draw(0, message)?;
    loop {
        let Event::Key(KeyEvent {
            code: KeyCode::Char(key),
            modifiers,
            kind: KeyEventKind::Press,
            ..
        }) = event::read()?
        else {
            continue;
        };
        if modifiers == KeyModifiers::NONE && key == quit {
            return Ok(());
        }
        if modifiers == KeyModifiers::CONTROL
            && key == 'z'
            && let Err(error) = suspend::suspend()
        {
            draw(1, &format!("pathlamp: cannot suspend: {error}"))?;
        }
    }
}

/// Writes `text` at the start of `row`.
fn draw(row: u16, text: &str) -> io::Result<()> {
    let mut stdout = io::stdout();
    execute!(stdout, MoveTo(0, row), Print(text))?;
    stdout.flush()
}

#[cfg(test)]
mod end_tests;

#[cfg(test)]
mod tests {
    use std::process::Command;

    use super::*;

    /// Set in the process that panics.
    const CHILD: &str = "PATHLAMP_TERM_TEST_PANIC_BESIDE_THE_LOCK";

    /// The hook is the process's and writes to standard error itself, so
    /// the panic is in a process of its own: this test binary again.
    #[test]
    fn a_panic_beside_the_lock_is_written_when_nobody_has_entered() {
        if std::env::var_os(CHILD).is_some() {
            install_panic_hook();
            let _held = lock();
            let panicked = thread::spawn(|| panic!("panics beside the lock")).join();
            assert!(panicked.is_err());
            return;
        }
        let name = "lifecycle::tests::a_panic_beside_the_lock_is_written_when_nobody_has_entered";
        let child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", name])
            .env(CHILD, "1")
            .output()
            .unwrap();
        assert!(child.status.success(), "{child:?}");
        let stderr = String::from_utf8_lossy(&child.stderr);
        assert!(stderr.contains("panics beside the lock"), "{child:?}");
    }

    /// The end of the process lets a terminal that is being given back once
    /// more be written whole, but does not wait for ever for one that takes
    /// nothing.
    #[test]
    fn the_end_waits_a_while_and_not_for_ever_for_a_giving_back_under_way() {
        let held = forced();
        let (says, said) = mpsc::channel();
        thread::spawn(move || {
            let start = Instant::now();
            let got = no_more_restoring().is_some();
            let _ = says.send((got, start.elapsed()));
        });
        let (got, waited) = said
            .recv_timeout(Duration::from_secs(20))
            .expect("it waits for ever");
        drop(held);
        assert!(!got);
        assert!(waited >= FORCED_PATIENCE, "only {waited:?}");
    }
}
