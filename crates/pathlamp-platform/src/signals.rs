//! Signals: sending one to a process, and receiving them in this one.
//!
//! Windows has no signals to send, and no job control: those functions
//! return an [`io::ErrorKind::Unsupported`] error there. What it has is
//! the events of the console ([`ConsoleEvent`]), which end a program that
//! does nothing about them. One handler takes them for the whole process
//! and does what [`answer_console_event`] says: whoever took the terminal
//! gets them from [`listen`] as the signals they stand for, and
//! [`ignore_interrupts`] leaves Ctrl-C and Ctrl-Break to the program
//! that has it meanwhile.

use std::io;
use std::time::Duration;

/// The signals pathlamp sends or handles, named without the `SIG`
/// prefix and without leaking platform numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Signal {
    /// `SIGHUP`: the terminal went away.
    Hup,
    /// `SIGINT`: interrupt.
    Int,
    /// `SIGQUIT`: end, with a core dump (Ctrl-\\).
    Quit,
    /// `SIGTERM`: please terminate.
    Term,
    /// `SIGKILL`: end the process, which cannot refuse.
    Kill,
    /// `SIGTSTP`: stop request from the terminal (Ctrl-Z).
    Tstp,
    /// `SIGCONT`: continue after a stop.
    Cont,
    /// `SIGWINCH`: the terminal changed size.
    Winch,
}

impl Signal {
    /// The exit status a shell reports for a process this signal ended:
    /// 128 plus the signal's number. A program that handles the signal
    /// to clean up first exits with it, so its caller sees the same.
    pub fn exit_status(self) -> i32 {
        imp::exit_status(self)
    }
}

/// Sends `signal` to the process `pid`.
///
/// `pid` 0 is refused: to `kill(2)` it means the caller's whole process
/// group, never one process.
pub fn send(pid: u32, signal: Signal) -> io::Result<()> {
    if pid == 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "process id 0 names a process group, not a process",
        ));
    }
    imp::send(pid, signal)
}

/// Sends `signal` to every process in the process group `group`.
///
/// Groups 0 and 1 are refused: to `kill(2)` a negated 0 is the caller's
/// own group and a negated 1 is every process there is.
pub fn send_to_group(group: u32, signal: Signal) -> io::Result<()> {
    if group <= 1 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "process groups 0 and 1 are not single groups",
        ));
    }
    imp::send_to_group(group, signal)
}

/// What the one who takes the terminal listens for: the signals that end
/// the process and, on a Unix, those that stop and continue it.
pub const OF_THE_TERMINAL: &[Signal] = imp::OF_THE_TERMINAL;

/// How long an end by one of [`OF_THE_TERMINAL`] waits for the terminal to
/// take what is written to it, before it is given back without that.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EndLimit {
    pub time: Duration,
    /// Whether the time begins again each time the terminal takes
    /// something.
    pub begins_again: bool,
}

/// The [`EndLimit`] of the system. On a Unix it is for a terminal that takes
/// nothing: a slow one gets everything, since nobody but the sender of the
/// signal waits. Windows ends the process after five seconds, whatever the
/// terminal does, so there it is for all of it.
pub const END_LIMIT: EndLimit = imp::END_LIMIT;

/// Starts receiving `signals` in this process. Until the listener is
/// dropped they no longer have their default effect; they are queued
/// for [`Listener`] instead. A `SIGINT` or `SIGQUIT` that is ignored now
/// stays ignored and is not received: whoever started pathlamp wanted that
/// (a script's program in the background).
///
/// On Windows only [`OF_THE_TERMINAL`] can be listened for, by one
/// listener at a time, which counts as the [`TerminalUser::Viewer`]; an
/// [`io::ErrorKind::Unsupported`] error for anything else. Each of them
/// is the last: whoever receives it gives the terminal back and ends the
/// process, and if that takes longer than some seconds, Windows' limit
/// for a console that closes, the process is ended all the same.
pub fn listen(signals: &[Signal]) -> io::Result<Listener> {
    imp::listen(signals).map(Listener)
}

/// Signals received since [`listen`], in arrival order. Repeats of a
/// signal that arrive before it is read may be merged into one.
pub struct Listener(imp::Listener);

impl Iterator for Listener {
    type Item = Signal;

    /// Blocks until the next signal arrives.
    fn next(&mut self) -> Option<Signal> {
        self.0.next()
    }
}

/// Ends this process for `signal`, which a [`Listener`] received, last of
/// all: with [`Signal::exit_status`], as if the signal had ended it, or for
/// `SIGQUIT` by that signal itself, whose sender may want the core dump.
pub fn end_by(signal: Signal) -> ! {
    imp::end_by(signal)
}

/// Has `work` run when one of `signals` is about to end this process, which
/// ends by that signal all the same: its caller sees no difference. For a
/// process that does nothing else about these signals.
///
/// A signal that is ignored now stays ignored: whoever started pathlamp
/// wanted that (`nohup`, a script's program in the background). `work` runs
/// on a thread of its own, and so may do what a signal handler may not.
/// Meanwhile the other threads go on: a process that can come to its own
/// end calls [`wait_for_an_end`] last of all, or it could end with a
/// status of its own after it was sent a signal. Of several signals the
/// first ends it, but of two at the same moment either may be the first:
/// the system can give each to a thread of its own. When this fails the signals do what they did before.
///
/// It does nothing on Windows, where the events of the console end the
/// process.
pub fn before_an_end_by(
    signals: &[Signal],
    work: impl FnOnce() + Send + 'static,
) -> io::Result<()> {
    imp::before_an_end_by(signals, work)
}

/// Lets a signal that [`before_an_end_by`] has received end this process:
/// called last of all, when the output is written and before the process
/// ends with a status of its own. Returns at once when there was no such
/// signal, and after some seconds when the work before the end takes
/// longer than that.
pub fn wait_for_an_end() {
    if imp::is_ending() {
        std::thread::sleep(PATIENCE_WITH_AN_END);
    }
}

/// Whether a signal that [`before_an_end_by`] has received is ending this
/// process: nothing new is to be begun.
pub fn is_ending() -> bool {
    imp::is_ending()
}

/// How long [`wait_for_an_end`] waits at most.
const PATIENCE_WITH_AN_END: Duration = Duration::from_secs(5);

/// Stops this process the way the default `SIGTSTP` action would, even
/// while a [`Listener`] handles `SIGTSTP`. Returns once the process is
/// continued (`SIGCONT`).
pub fn stop_self() -> io::Result<()> {
    imp::stop_self()
}

/// Stops this process's whole process group with `SIGSTOP`, and returns
/// once this process is continued (`SIGCONT`), or at once if a `SIGCONT`
/// from elsewhere took the stop back before it had any effect. That a
/// [`Listener`] receives that `SIGCONT` is not certain: a stop signal that
/// follows it at once, `SIGTSTP` too when it is handled, discards it.
///
/// The whole group, not only this process: a program that started
/// pathlamp and waits for it (`git commit` running an editor) is in the
/// same job and must stop too, or the shell never learns that the job
/// stopped and never takes the terminal back (signal-hook issue #132;
/// Helix does the same). `SIGSTOP`, not `SIGTSTP`: a `SIGTSTP` raised
/// while a [`Listener`] handles it would only reach the listener again.
///
/// Check [`job_control`] first. `SIGSTOP` cannot be ignored: without a
/// job-control shell to continue it, the process stays stopped.
pub fn stop_process_group() -> io::Result<()> {
    imp::stop_process_group()
}

/// [`stop_process_group`] for a `SIGTSTP`, unless a `SIGCONT` came after that:
/// also one that no handler has received yet ([`continued_since_tstp`] says
/// nothing of it), which the stop would discard. One that comes in the moment
/// between that look and the stop is lost, and so is one that a thread has
/// taken from the system but not yet begun to handle.
pub fn stop_for_tstp() -> io::Result<()> {
    imp::stop_for_tstp()
}

/// Whether [`stop_process_group`] was called since a [`Listener`]'s signal
/// handler last received `SIGTSTP`. Then that `SIGTSTP`, which the listener
/// may hand on only after the stop, came before it. If not, it came after
/// the process was continued: the system keeps none that comes in between.
/// One that comes in the moment in which the process is about to stop may
/// count as after it.
pub fn stopped_since_tstp() -> bool {
    imp::stopped_since_tstp()
}

/// Whether a [`Listener`]'s signal handler has received a `SIGCONT` after the
/// last `SIGTSTP`. Then that `SIGTSTP` is to stop nothing any more: the system
/// itself discards a stop that waits when a `SIGCONT` comes. The listener does
/// not tell, since it hands on those that wait by their numbers.
///
/// Of two that are sent at the same moment the system may run the handlers on
/// two threads at once, and then either may count as the last.
pub fn continued_since_tstp() -> bool {
    imp::continued_since_tstp()
}

/// Whether a job-control shell can take the terminal back if this
/// process stops, and continue it later.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobControl {
    /// This process runs in a job of its own, below a session leader
    /// that is not in that job: an interactive shell with job control.
    Available,
    /// This process leads its session: it was started directly in a new
    /// terminal (the command of a multiplexer pane, `setsid`), and no
    /// shell is there to return to.
    SessionLeader,
    /// This process is in its session leader's own process group: the
    /// leader started it without job control (`sh -c`, a script), and
    /// would wait for a stopped process forever.
    LeadersGroup,
    /// The platform has no job control.
    Unsupported,
}

impl JobControl {
    /// Why suspending is impossible, for a message; `None` when it is
    /// possible.
    pub fn refusal(self) -> Option<&'static str> {
        match self {
            JobControl::Available => None,
            JobControl::SessionLeader => {
                Some("no shell to return to: pathlamp leads its terminal session")
            }
            JobControl::LeadersGroup => {
                Some("no shell to return to: pathlamp was started without job control")
            }
            JobControl::Unsupported => Some("no job control on this platform"),
        }
    }
}

/// Whether this process can be suspended to a shell.
///
/// The rule, from POSIX job control: a job-control shell leads its
/// session and starts every job in a process group of its own. So when
/// this process leads its session, or shares its process group with the
/// session leader, nothing above it does job control. The rule was
/// inferred, then verified in a pseudo-terminal for a direct child, a
/// child of `sh -c` and a job of `sh -i`; it is not verified against a
/// real multiplexer pane.
pub fn job_control() -> JobControl {
    imp::job_control()
}

/// Blocks until the child process `pid` is stopped (by `SIGSTOP`,
/// `SIGTSTP` or [`stop_self`]). `pid` must be a child of this process.
/// The stop is only observed, not consumed: waiting for the child's
/// exit later works as usual.
pub fn wait_until_stopped(pid: u32) -> io::Result<()> {
    imp::wait_until_stopped(pid)
}

/// Ignores `SIGINT` and `SIGQUIT` in this process until the guard is
/// dropped, which puts back what they did before; as `system(3)` does
/// while its child runs, so that Ctrl-C or Ctrl-\\ meant for a program
/// holding the terminal does not end pathlamp too. A program started
/// meanwhile in this process's group gets their default action back
/// ([`spawn::run`](crate::spawn::run)).
///
/// On Windows it is Ctrl-C and Ctrl-Break, and the program started
/// meanwhile inherits nothing of it. One that comes just after the drop
/// may still be the program's ([`terminal_user`]).
pub fn ignore_interrupts() -> io::Result<Interrupts> {
    imp::ignore_interrupts().map(|restore| Interrupts {
        _restore_on_drop: restore,
    })
}

/// `SIGINT` and `SIGQUIT` ignored, until dropped.
pub struct Interrupts {
    _restore_on_drop: imp::Interrupts,
}

/// What a Windows console tells its programs, each on a thread of its
/// own: the counterpart of the signals a terminal sends on a Unix.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConsoleEvent {
    /// Ctrl-C, where it is no key.
    CtrlC,
    /// Ctrl-Break, which is a key nowhere.
    CtrlBreak,
    /// The window of the console was closed.
    Close,
    /// The user is logging off.
    LogOff,
    /// The system is shutting down.
    Shutdown,
}

impl ConsoleEvent {
    /// The event Windows gives a control handler as `number`
    /// (`CTRL_C_EVENT` and so on); `None` for a number it does not
    /// document.
    pub fn from_number(number: u32) -> Option<ConsoleEvent> {
        match number {
            0 => Some(ConsoleEvent::CtrlC),
            1 => Some(ConsoleEvent::CtrlBreak),
            2 => Some(ConsoleEvent::Close),
            5 => Some(ConsoleEvent::LogOff),
            6 => Some(ConsoleEvent::Shutdown),
            _ => None,
        }
    }

    /// Its counterpart on a Unix.
    pub fn signal(self) -> Signal {
        match self {
            ConsoleEvent::CtrlC | ConsoleEvent::CtrlBreak => Signal::Int,
            ConsoleEvent::Close | ConsoleEvent::LogOff => Signal::Hup,
            ConsoleEvent::Shutdown => Signal::Term,
        }
    }

    /// The exit status of a program that this event ended: what a shell
    /// on a Unix reports for its counterpart there
    /// ([`Signal::exit_status`]), on every system. An interrupt is
    /// `SIGINT`, the end of the console or the session `SIGHUP`, and a
    /// shutdown `SIGTERM`.
    pub fn exit_status(self) -> i32 {
        self.signal().exit_status()
    }
}

/// Who uses the terminal when a [`ConsoleEvent`] comes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TerminalUser {
    /// Nobody took it: pathlamp prints at most.
    Nobody,
    /// The viewer.
    Viewer,
    /// A program pathlamp started and waits for
    /// ([`ignore_interrupts`]).
    Program,
}

/// Whether there is a [`Listener`] for [`OF_THE_TERMINAL`]: whether the
/// viewer has taken the terminal at some time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Listening {
    Yes,
    No,
}

/// Who uses the terminal when `event` comes: whether interrupts are
/// ignored now ([`ignore_interrupts`]), whether the viewer is there, and
/// how long ago they were last ignored, if ever.
///
/// An interrupt that ended the program reaches this process on a thread
/// of its own, which may start after the program's end is seen. So in
/// the viewer a Ctrl-C that comes within a second is the program's as
/// well: it is a key there, so nobody else's event. Ctrl-Break is the
/// reader's way to end the viewer, and is never taken for a late one.
pub fn terminal_user(
    event: ConsoleEvent,
    ignoring: bool,
    listening: Listening,
    ignored_ago: Option<Duration>,
) -> TerminalUser {
    let late = match event {
        ConsoleEvent::CtrlC => Duration::from_secs(1),
        ConsoleEvent::CtrlBreak
        | ConsoleEvent::Close
        | ConsoleEvent::LogOff
        | ConsoleEvent::Shutdown => Duration::ZERO,
    };
    match (ignoring, listening) {
        (true, _) => TerminalUser::Program,
        (false, Listening::No) => TerminalUser::Nobody,
        (false, Listening::Yes) if ignored_ago.is_some_and(|ago| ago < late) => {
            TerminalUser::Program
        }
        (false, Listening::Yes) => TerminalUser::Viewer,
    }
}

/// What pathlamp's control handler does with a [`ConsoleEvent`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConsoleAnswer {
    /// Leaves it to the next handler; the last one, Windows' own, ends
    /// the process.
    PassOn,
    /// Says that it is handled, and does nothing.
    Swallow,
    /// Gives the terminal back, cleans up and ends the process with
    /// [`ConsoleEvent::exit_status`].
    End,
}

/// What to do with `event` while `user` has the terminal.
pub fn answer_console_event(event: ConsoleEvent, user: TerminalUser) -> ConsoleAnswer {
    match (user, event) {
        (TerminalUser::Nobody, _) => ConsoleAnswer::PassOn,
        (TerminalUser::Program, ConsoleEvent::CtrlC | ConsoleEvent::CtrlBreak) => {
            ConsoleAnswer::Swallow
        }
        _ => ConsoleAnswer::End,
    }
}

/// The signal numbers [`ignore_interrupts`] ignores, for
/// [`spawn::run`](crate::spawn::run) to give a child their default.
#[cfg(unix)]
pub(crate) use imp::INTERRUPTS as INTERRUPT_NUMBERS;

/// For [`tty::output_sequences`](crate::tty::output_sequences), whose
/// mode the handler gives back.
#[cfg(windows)]
pub(crate) use imp::handle_console_events;

#[cfg(unix)]
mod imp {
    use std::io;
    use std::mem::MaybeUninit;
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use std::sync::atomic::{AtomicI32, AtomicU64, Ordering};
    use std::sync::{Mutex, mpsc};
    use std::thread;
    use std::time::Duration;

    use signal_hook::consts::signal::{
        SIGCONT, SIGHUP, SIGINT, SIGKILL, SIGQUIT, SIGTERM, SIGTSTP, SIGWINCH,
    };
    use signal_hook::iterator::Signals;

    use super::{EndLimit, Signal};

    fn number(signal: Signal) -> libc::c_int {
        match signal {
            Signal::Hup => SIGHUP,
            Signal::Int => SIGINT,
            Signal::Quit => SIGQUIT,
            Signal::Term => SIGTERM,
            Signal::Kill => SIGKILL,
            Signal::Tstp => SIGTSTP,
            Signal::Cont => SIGCONT,
            Signal::Winch => SIGWINCH,
        }
    }

    fn signal(number: libc::c_int) -> Option<Signal> {
        [
            Signal::Hup,
            Signal::Int,
            Signal::Quit,
            Signal::Term,
            Signal::Kill,
            Signal::Tstp,
            Signal::Cont,
            Signal::Winch,
        ]
        .into_iter()
        .find(|&s| self::number(s) == number)
    }

    pub fn exit_status(signal: Signal) -> i32 {
        128 + number(signal)
    }

    pub fn send(pid: u32, signal: Signal) -> io::Result<()> {
        let pid = libc::pid_t::try_from(pid)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "process id out of range"))?;
        // SAFETY: kill(2) has no memory-safety preconditions.
        if unsafe { libc::kill(pid, number(signal)) } == 0 {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    }

    pub fn send_to_group(group: u32, signal: Signal) -> io::Result<()> {
        let group = libc::pid_t::try_from(group).map_err(|_| {
            io::Error::new(io::ErrorKind::InvalidInput, "process group out of range")
        })?;
        // SAFETY: kill(2) has no memory-safety preconditions.
        if unsafe { libc::kill(-group, number(signal)) } == 0 {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    }

    /// How many times [`stop_process_group`] was called.
    static STOPS: AtomicU64 = AtomicU64::new(0);

    /// What [`STOPS`] was when the last `SIGTSTP` was received.
    static STOPS_AT_TSTP: AtomicU64 = AtomicU64::new(0);

    pub fn stopped_since_tstp() -> bool {
        STOPS_AT_TSTP.load(Ordering::SeqCst) != STOPS.load(Ordering::SeqCst)
    }

    /// How many times `SIGCONT` was received.
    static CONTS: AtomicU64 = AtomicU64::new(0);

    /// What [`CONTS`] was when the last `SIGTSTP` was received.
    static CONTS_AT_TSTP: AtomicU64 = AtomicU64::new(0);

    pub fn continued_since_tstp() -> bool {
        CONTS_AT_TSTP.load(Ordering::SeqCst) != CONTS.load(Ordering::SeqCst)
    }

    /// Has every `SIGTSTP` noted in [`STOPS_AT_TSTP`] and [`CONTS_AT_TSTP`],
    /// and every `SIGCONT` in [`CONTS`], from the first call on.
    fn note_stops_and_conts() -> io::Result<()> {
        static NOTED: Mutex<bool> = Mutex::new(false);
        let mut noted = NOTED.lock().unwrap_or_else(|e| e.into_inner());
        if !*noted {
            let tstp = || {
                // The most: two threads may be in the handler at once.
                STOPS_AT_TSTP.fetch_max(STOPS.load(Ordering::SeqCst), Ordering::SeqCst);
                CONTS_AT_TSTP.fetch_max(CONTS.load(Ordering::SeqCst), Ordering::SeqCst);
            };
            let cont = || {
                CONTS.fetch_add(1, Ordering::SeqCst);
            };
            // SAFETY: the actions only use atomics, which is safe in a
            // signal handler.
            unsafe {
                signal_hook::low_level::register(SIGTSTP, tstp)?;
                signal_hook::low_level::register(SIGCONT, cont)?;
            }
            // Or the second of two that come together interrupts the handler
            // of the first before that has noted anything.
            hold_back(SIGCONT, SIGTSTP)?;
            hold_back(SIGTSTP, SIGCONT)?;
            *noted = true;
        }
        Ok(())
    }

    /// Has `signal` wait while a thread is in the handler of `during`.
    fn hold_back(signal: libc::c_int, during: libc::c_int) -> io::Result<()> {
        let mut action = action_of(during)?;
        // SAFETY: the set is the initialised one of that action.
        unsafe { libc::sigaddset(&mut action.sa_mask, signal) };
        let mut unused = action;
        sigaction(during, &action, &mut unused)
    }

    pub fn stop_process_group() -> io::Result<()> {
        // Before the stop: one received after it must not seem older.
        STOPS.fetch_add(1, Ordering::SeqCst);
        // SAFETY: kill(2) has no memory-safety preconditions.
        if unsafe { libc::kill(0, libc::SIGSTOP) } != 0 {
            return Err(io::Error::last_os_error());
        }
        // The system may leave the stop to another thread, the main one for
        // example, and this one would go on until that has run. But a change
        // of the signal mask does not return while a signal is pending that
        // the thread does not block, and `SIGSTOP` cannot be blocked.
        let mut all = MaybeUninit::uninit();
        let mut before = MaybeUninit::uninit();
        // SAFETY: sigfillset and the first call of pthread_sigmask set the
        // sets they are given, and cannot fail with these arguments; the
        // mask is put back at once.
        unsafe {
            libc::sigfillset(all.as_mut_ptr());
            libc::pthread_sigmask(libc::SIG_SETMASK, all.as_ptr(), before.as_mut_ptr());
            libc::pthread_sigmask(libc::SIG_SETMASK, before.as_ptr(), std::ptr::null_mut());
        }
        Ok(())
    }

    pub fn stop_for_tstp() -> io::Result<()> {
        let mut cont = MaybeUninit::uninit();
        let mut before = MaybeUninit::uninit();
        let mut pending = MaybeUninit::uninit();
        // Only what the thread that asks blocks is said to be pending.
        // SAFETY: sigemptyset, sigpending and pthread_sigmask set the sets
        // they are given, and none can fail with these arguments.
        let is_pending = unsafe {
            libc::sigemptyset(cont.as_mut_ptr());
            libc::sigaddset(cont.as_mut_ptr(), SIGCONT);
            libc::pthread_sigmask(libc::SIG_BLOCK, cont.as_ptr(), before.as_mut_ptr());
            libc::sigpending(pending.as_mut_ptr());
            libc::sigismember(pending.as_ptr(), SIGCONT) == 1
        };
        let stopped = if is_pending || continued_since_tstp() {
            Ok(())
        } else {
            stop_process_group()
        };
        // SAFETY: the mask is the one that was there.
        unsafe {
            libc::pthread_sigmask(libc::SIG_SETMASK, before.as_ptr(), std::ptr::null_mut());
        }
        stopped
    }

    pub fn job_control() -> super::JobControl {
        // SAFETY: getpid, getsid and getpgrp have no preconditions, and
        // getsid(0) cannot fail for the calling process.
        let (pid, session, group) = unsafe { (libc::getpid(), libc::getsid(0), libc::getpgrp()) };
        if session == pid {
            super::JobControl::SessionLeader
        } else if group == session {
            super::JobControl::LeadersGroup
        } else {
            super::JobControl::Available
        }
    }

    pub const OF_THE_TERMINAL: &[Signal] = &[
        Signal::Term,
        Signal::Hup,
        Signal::Int,
        Signal::Quit,
        Signal::Tstp,
        Signal::Cont,
    ];

    pub const END_LIMIT: EndLimit = EndLimit {
        time: Duration::from_millis(1500),
        begins_again: true,
    };

    pub struct Listener(Signals);

    pub fn listen(signals: &[Signal]) -> io::Result<Listener> {
        if signals.contains(&Signal::Tstp) {
            // First, so that they are noted before the listener hears of them:
            // the actions of a signal run in the order they were registered.
            note_stops_and_conts()?;
        }
        let mut heard = Vec::new();
        for &signal in signals {
            let interrupts = matches!(signal, Signal::Int | Signal::Quit);
            if !(interrupts && is_ignored(number(signal))?) {
                heard.push(number(signal));
            }
        }
        Signals::new(heard).map(Listener)
    }

    impl Listener {
        pub fn next(&mut self) -> Option<Signal> {
            self.0.forever().find_map(signal)
        }
    }

    /// The number of the first signal that [`before_an_end_by`] received,
    /// 0 before that. Set in the signal handler: the thread that ends the
    /// process wakes later, and gets several signals by their numbers.
    static ENDS_BY: AtomicI32 = AtomicI32::new(0);

    pub fn is_ending() -> bool {
        ENDS_BY.load(Ordering::SeqCst) != 0
    }

    /// Notes `signal` if it is the first; the one that was.
    fn first(signal: libc::c_int) -> libc::c_int {
        match ENDS_BY.compare_exchange(0, signal, Ordering::SeqCst, Ordering::SeqCst) {
            Ok(_) => signal,
            Err(first) => first,
        }
    }

    fn note_end_by(signal: libc::c_int) -> io::Result<()> {
        let note = move || {
            first(signal);
        };
        // SAFETY: the action only uses an atomic, which is safe in a signal
        // handler.
        unsafe { signal_hook::low_level::register(signal, note) }.map(drop)
    }

    pub fn before_an_end_by(
        signals: &[Signal],
        work: impl FnOnce() + Send + 'static,
    ) -> io::Result<()> {
        let mut heard = Vec::new();
        for &signal in signals {
            let before = action_of(number(signal))?;
            if !ignores(&before) {
                heard.push((number(signal), before));
            }
        }
        if heard.is_empty() {
            return Ok(());
        }
        let (told, listening) = mpsc::channel();
        // The thread first: without it the signals would have no effect.
        thread::Builder::new()
            .name("pathlamp-last-work".into())
            .spawn(move || {
                // The queue first, which can fail while the signals still do
                // what they did. Then the note before the queue, for each:
                // that is the order in the signal handler.
                let queued = Signals::new([] as [libc::c_int; 0]).and_then(|signals| {
                    let added = heard.iter().try_for_each(|&(signal, _)| {
                        note_end_by(signal)?;
                        signals.add_signal(signal)
                    });
                    if added.is_err() {
                        // A handler that ends nothing must not stay.
                        for (signal, before) in &heard {
                            let mut unused = *before;
                            let _ = sigaction(*signal, before, &mut unused);
                        }
                    }
                    added.map(|()| signals)
                });
                let mut signals = match queued {
                    Ok(signals) => signals,
                    Err(error) => {
                        let _ = told.send(Err(error));
                        return;
                    }
                };
                let _ = told.send(Ok(()));
                // One that came before it was queued is only noted.
                let signal = match ENDS_BY.load(Ordering::SeqCst) {
                    0 => signals.forever().next().map(first),
                    noted => Some(noted),
                };
                if let Some(signal) = signal {
                    // A panic there must not keep the process either.
                    let _ = catch_unwind(AssertUnwindSafe(work));
                    let _ = signal_hook::low_level::emulate_default_handler(signal);
                }
            })?;
        listening.recv().unwrap_or(Ok(()))
    }

    /// What `signal` does in this process now.
    fn action_of(signal: libc::c_int) -> io::Result<libc::sigaction> {
        // SAFETY: an all-zero `sigaction` is valid; it is overwritten.
        let mut now: libc::sigaction = unsafe { std::mem::zeroed() };
        // SAFETY: without a new action the call only writes the present one
        // through the pointer.
        if unsafe { libc::sigaction(signal, std::ptr::null(), &mut now) } != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(now)
    }

    fn ignores(action: &libc::sigaction) -> bool {
        action.sa_sigaction == libc::SIG_IGN
    }

    fn is_ignored(signal: libc::c_int) -> io::Result<bool> {
        action_of(signal).map(|now| ignores(&now))
    }

    pub fn end_by(signal: Signal) -> ! {
        if signal == Signal::Quit {
            // Does not return, except for an error.
            let _ = signal_hook::low_level::emulate_default_handler(SIGQUIT);
        }
        std::process::exit(signal.exit_status())
    }

    pub fn stop_self() -> io::Result<()> {
        signal_hook::low_level::emulate_default_handler(SIGTSTP)
    }

    /// The interrupt signals [`ignore_interrupts`] ignores.
    pub const INTERRUPTS: [libc::c_int; 2] = [libc::SIGINT, libc::SIGQUIT];

    /// What each of [`INTERRUPTS`] did before, in that order.
    pub struct Interrupts([libc::sigaction; 2]);

    fn sigaction(
        signal: libc::c_int,
        action: &libc::sigaction,
        old: &mut libc::sigaction,
    ) -> io::Result<()> {
        // SAFETY: both pointers are to valid, initialised `sigaction`s.
        if unsafe { libc::sigaction(signal, action, old) } == 0 {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    }

    pub fn ignore_interrupts() -> io::Result<Interrupts> {
        // SAFETY: an all-zero `sigaction` is valid: no flags, an empty
        // mask, and the handler set below.
        let mut ignore: libc::sigaction = unsafe { std::mem::zeroed() };
        ignore.sa_sigaction = libc::SIG_IGN;
        // SAFETY: as above; these are overwritten by the old actions.
        let mut saved: [libc::sigaction; 2] = unsafe { std::mem::zeroed() };
        sigaction(INTERRUPTS[0], &ignore, &mut saved[0])?;
        if let Err(error) = sigaction(INTERRUPTS[1], &ignore, &mut saved[1]) {
            let mut unused = saved[0];
            let _ = sigaction(INTERRUPTS[0], &saved[0], &mut unused);
            return Err(error);
        }
        Ok(Interrupts(saved))
    }

    impl Drop for Interrupts {
        fn drop(&mut self) {
            for (signal, previous) in INTERRUPTS.into_iter().zip(self.0) {
                let mut unused = previous;
                // Nothing better to do while dropping than carry on.
                let _ = sigaction(signal, &previous, &mut unused);
            }
        }
    }

    pub fn wait_until_stopped(pid: u32) -> io::Result<()> {
        let pid = libc::id_t::try_from(pid)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "process id out of range"))?;
        loop {
            let mut info = MaybeUninit::<libc::siginfo_t>::zeroed();
            // SAFETY: waitid writes one `siginfo_t` through the pointer.
            // WNOWAIT leaves the child's state for a later wait.
            let result = unsafe {
                libc::waitid(
                    libc::P_PID,
                    pid,
                    info.as_mut_ptr(),
                    libc::WSTOPPED | libc::WNOWAIT,
                )
            };
            if result == 0 {
                return Ok(());
            }
            let error = io::Error::last_os_error();
            if error.kind() != io::ErrorKind::Interrupted {
                return Err(error);
            }
        }
    }
}

#[cfg(windows)]
mod imp {
    use std::io;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc::{self, Receiver, Sender};
    use std::sync::{Mutex, MutexGuard};
    use std::thread;
    use std::time::{Duration, Instant};

    use windows_sys::Win32::System::Console::{
        self, CTRL_BREAK_EVENT, CTRL_C_EVENT, CTRL_CLOSE_EVENT, CTRL_LOGOFF_EVENT,
        CTRL_SHUTDOWN_EVENT,
    };
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};
    use windows_sys::core::BOOL;

    use super::{
        ConsoleAnswer, ConsoleEvent, EndLimit, Listening, Signal, TerminalUser,
        answer_console_event, terminal_user,
    };
    use crate::tty;

    // The numbers `ConsoleEvent::from_number` writes out are those of
    // Windows.
    const _: () = {
        assert!(CTRL_C_EVENT == 0);
        assert!(CTRL_BREAK_EVENT == 1);
        assert!(CTRL_CLOSE_EVENT == 2);
        assert!(CTRL_LOGOFF_EVENT == 5);
        assert!(CTRL_SHUTDOWN_EVENT == 6);
    };

    fn unsupported() -> io::Error {
        io::Error::new(
            io::ErrorKind::Unsupported,
            "signals are not supported on Windows",
        )
    }

    /// 128 plus the number the signal has on a Unix, for those a
    /// console event stands for; a generic failure for the rest.
    pub fn exit_status(signal: Signal) -> i32 {
        match signal {
            Signal::Hup => 129,
            Signal::Int => 130,
            Signal::Term => 143,
            _ => 1,
        }
    }

    pub fn end_by(signal: Signal) -> ! {
        std::process::exit(signal.exit_status())
    }

    pub fn send(_pid: u32, _signal: Signal) -> io::Result<()> {
        Err(unsupported())
    }

    pub const OF_THE_TERMINAL: &[Signal] = &[Signal::Int, Signal::Hup, Signal::Term];

    pub const END_LIMIT: EndLimit = EndLimit {
        time: Duration::from_secs(2),
        begins_again: false,
    };

    /// Where the handler sends what the one who took the terminal is to
    /// end with. Locked only to set it or to send, neither of which waits.
    static LISTENER: Mutex<Option<Sender<Signal>>> = Mutex::new(None);

    fn listener() -> MutexGuard<'static, Option<Sender<Signal>>> {
        LISTENER.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub struct Listener(Receiver<Signal>);

    pub fn listen(signals: &[Signal]) -> io::Result<Listener> {
        if signals != OF_THE_TERMINAL {
            return Err(unsupported());
        }
        handle_console_events()?;
        let (sender, receiver) = mpsc::channel();
        *listener() = Some(sender);
        Ok(Listener(receiver))
    }

    impl Listener {
        pub fn next(&mut self) -> Option<Signal> {
            self.0.recv().ok()
        }
    }

    impl Drop for Listener {
        fn drop(&mut self) {
            *listener() = None;
        }
    }

    /// Installs the one handler of this process, once. Until then an
    /// event ends the process, as Windows does it.
    pub fn handle_console_events() -> io::Result<()> {
        static INSTALLED: Mutex<bool> = Mutex::new(false);
        let mut installed = INSTALLED.lock().unwrap_or_else(|e| e.into_inner());
        if !*installed {
            // SAFETY: the handler is a function, there for as long as the
            // process.
            if unsafe { Console::SetConsoleCtrlHandler(Some(on_event), 1) } == 0 {
                return Err(io::Error::last_os_error());
            }
            *installed = true;
        }
        Ok(())
    }

    fn user(event: ConsoleEvent) -> TerminalUser {
        // In this order: a drop meanwhile says when it was before it
        // says that it is.
        let ignoring = IGNORING.load(Ordering::SeqCst) > 0;
        let ignored_ago = ignored_until().map(|then| then.elapsed());
        let listening = if listener().is_some() {
            Listening::Yes
        } else {
            Listening::No
        };
        terminal_user(event, ignoring, listening, ignored_ago)
    }

    /// An event of the console, on a thread Windows starts for it.
    unsafe extern "system" fn on_event(number: u32) -> BOOL {
        let answer = ConsoleEvent::from_number(number)
            .map(|event| (event, answer_console_event(event, user(event))));
        match answer {
            Some((_, ConsoleAnswer::Swallow)) => 1,
            Some((event, ConsoleAnswer::End)) => end(event),
            // Not handled (0): the next handler, which is the default
            // one, ends the process as it would have.
            Some((_, ConsoleAnswer::PassOn)) | None => {
                tty::give_back_output();
                0
            }
        }
    }

    /// How long the listener has to give the terminal back and end the
    /// process: less than the five seconds after which Windows does it
    /// for a console that closes.
    const PATIENCE: Duration = Duration::from_secs(4);

    /// Ends the process for `event`, through the listener if there is
    /// one. This thread takes no part in it, and so can wait for nothing
    /// that the others hold; it only sees to it that there is an end.
    fn end(event: ConsoleEvent) -> ! {
        tty::give_back_output();
        let status = event.exit_status();
        let told = listener()
            .as_ref()
            .is_some_and(|listener| listener.send(event.signal()).is_ok());
        if told {
            thread::sleep(PATIENCE);
            // Not `exit`, which runs what may be what is stuck.
            // SAFETY: no memory is passed, and the handle is this
            // process's own.
            unsafe { TerminateProcess(GetCurrentProcess(), status as u32) };
        }
        std::process::exit(status)
    }

    pub fn is_ending() -> bool {
        false
    }

    pub fn before_an_end_by(
        _signals: &[Signal],
        _work: impl FnOnce() + Send + 'static,
    ) -> io::Result<()> {
        Ok(())
    }

    pub fn stop_self() -> io::Result<()> {
        Err(unsupported())
    }

    pub fn send_to_group(_group: u32, _signal: Signal) -> io::Result<()> {
        Err(unsupported())
    }

    pub fn stopped_since_tstp() -> bool {
        false
    }

    pub fn continued_since_tstp() -> bool {
        false
    }

    pub fn stop_process_group() -> io::Result<()> {
        Err(unsupported())
    }

    pub fn stop_for_tstp() -> io::Result<()> {
        Err(unsupported())
    }

    pub fn job_control() -> super::JobControl {
        super::JobControl::Unsupported
    }

    pub fn wait_until_stopped(_pid: u32) -> io::Result<()> {
        Err(unsupported())
    }

    /// How many [`Interrupts`] there are.
    static IGNORING: AtomicUsize = AtomicUsize::new(0);

    /// When the last [`Interrupts`] was dropped. Locked only to read or
    /// set it.
    static IGNORED_UNTIL: Mutex<Option<Instant>> = Mutex::new(None);

    fn ignored_until() -> MutexGuard<'static, Option<Instant>> {
        IGNORED_UNTIL.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub struct Interrupts(());

    /// By the handler function, and not by `SetConsoleCtrlHandler(NULL,
    /// TRUE)`, which the program started meanwhile would inherit.
    pub fn ignore_interrupts() -> io::Result<Interrupts> {
        handle_console_events()?;
        IGNORING.fetch_add(1, Ordering::SeqCst);
        Ok(Interrupts(()))
    }

    impl Drop for Interrupts {
        fn drop(&mut self) {
            *ignored_until() = Some(Instant::now());
            IGNORING.fetch_sub(1, Ordering::SeqCst);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg_attr(windows, ignore = "signals are unsupported on Windows")]
    fn a_signal_sent_to_this_process_is_received_by_its_listener() {
        let mut listener = listen(&[Signal::Winch]).unwrap();
        send(std::process::id(), Signal::Winch).unwrap();
        assert_eq!(listener.next(), Some(Signal::Winch));
    }

    #[test]
    fn the_exit_status_for_a_signal_is_128_plus_its_number() {
        assert_eq!(Signal::Hup.exit_status(), 129);
        assert_eq!(Signal::Int.exit_status(), 130);
        assert_eq!(Signal::Term.exit_status(), 143);
    }

    #[test]
    fn no_job_control_has_the_refusal_the_windows_suspend_gives() {
        assert_eq!(
            JobControl::Unsupported.refusal(),
            Some("no job control on this platform")
        );
    }

    /// Runs on Windows only (the `windows` job of the CI runs it by this
    /// name): there is no `SIGTSTP` there, so `term.suspend` has nothing
    /// to do and says why.
    #[test]
    #[cfg(windows)]
    fn windows_has_no_job_control() {
        assert_eq!(job_control(), JobControl::Unsupported);
        assert_eq!(
            job_control().refusal(),
            Some("no job control on this platform")
        );
    }

    #[test]
    fn process_id_zero_is_refused_rather_than_signalling_the_whole_group() {
        let error = send(0, Signal::Cont).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput);
    }

    #[test]
    fn process_groups_0_and_1_are_refused_rather_than_signalling_everything() {
        for group in [0, 1] {
            let error = send_to_group(group, Signal::Cont).unwrap_err();
            assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput, "{group}");
        }
    }

    #[test]
    #[cfg(unix)]
    fn a_signal_sent_to_a_process_group_reaches_its_members() {
        use std::os::unix::process::{CommandExt, ExitStatusExt};
        let mut child = std::process::Command::new("/bin/sh")
            .args(["-c", "sleep 60 & wait"])
            .process_group(0)
            .spawn()
            .unwrap();
        send_to_group(child.id(), Signal::Term).unwrap();
        assert_eq!(child.wait().unwrap().signal(), Some(libc::SIGTERM));
    }

    #[test]
    #[cfg_attr(windows, ignore = "signals are unsupported on Windows")]
    fn waiting_for_a_stopped_child_returns_and_leaves_it_to_be_reaped() {
        let mut child = std::process::Command::new("/bin/sh")
            .args(["-c", "kill -STOP $$; exit 7"])
            .spawn()
            .unwrap();
        wait_until_stopped(child.id()).unwrap();
        send(child.id(), Signal::Cont).unwrap();
        assert_eq!(child.wait().unwrap().code(), Some(7));
    }
}
