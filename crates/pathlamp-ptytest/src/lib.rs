//! A pseudo-terminal test harness: run a binary (usually the real
//! `pathlamp`) in a PTY of a fixed size, type at it, resize it, signal
//! it, and inspect the screen it draws through a `vt100` model.
//!
//! Determinism is the harness's job, not the caller's:
//!
//! * The size is fixed at [`Harness::spawn`] and changes only through
//!   [`Harness::resize`].
//! * The child's environment is exactly `TERM`, `COLORTERM`,
//!   `LANG=C.UTF-8`, `TZ=UTC` and `HOME` (a fresh temporary directory,
//!   also the working directory), plus `SHELL=/bin/sh`, which
//!   `portable-pty` always sets and which is pinned here so that it
//!   does not come from the password database. Nothing is inherited.
//!   `PATH` is not set: the binary is given by path, never looked up.
//!   [`Options::bare`] leaves out what a Windows shell does not set
//!   (`TERM`, `COLORTERM`, `LANG`), and [`Options::env`] adds to it.
//! * `--no-query` is the first argument unless [`Options::no_query`] is
//!   false, for a test that wants query behaviour (and answers the
//!   queries itself) or a binary that is not pathlamp.
//! * [`Harness::wait_for`] is the only way to synchronise with what the
//!   child draws ([`Harness::wait_for_output`] with the bytes it writes,
//!   for what draws nothing, such as a terminal query). There is no sleep-based helper; the pauses in the
//!   harness are between the bytes of [`Harness::send_bytewise`] and
//!   those of a slow terminal ([`Reading::Slowly`]).

mod screen;

use std::io::{self, Read, Write};
use std::path::Path;
use std::sync::mpsc;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

pub use pathlamp_platform::signals::Signal;
pub use pathlamp_platform::tty::Size;
pub use portable_pty::ExitStatus;
use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};
pub use screen::Screen;

/// The pause between bytes in [`Harness::send_bytewise`], long enough
/// that the child reads each byte on its own.
const BYTE_DELAY: Duration = Duration::from_millis(5);

/// How often [`Harness::close_console`] and [`Harness::wait_ended`] look
/// whether the child has ended: nothing signals it.
const EXIT_POLL: Duration = Duration::from_millis(5);

/// How often [`Harness::spawn`] asks for a terminal before it gives up,
/// and the pause between two calls: 1.9 s of waiting in all.
const OPEN_ATTEMPTS: u32 = 20;
const OPEN_PAUSE: Duration = Duration::from_millis(100);

/// How the child is started, beyond its path, arguments and size.
#[derive(Debug, Clone)]
pub struct Options {
    /// `TERM` for the child.
    pub term: String,
    /// `COLORTERM` for the child.
    pub colorterm: String,
    /// Pass `--no-query` as the first argument.
    pub no_query: bool,
    /// Set no `TERM`, `COLORTERM` or `LANG`, as a Windows shell sets
    /// none; `term` and `colorterm` are then not used.
    pub bare: bool,
    /// Variables to set besides, over those above.
    pub env: Vec<(String, String)>,
}

impl Default for Options {
    /// `TERM=xterm-256color`, `COLORTERM=truecolor`, `--no-query`,
    /// nothing added.
    fn default() -> Self {
        Self {
            term: "xterm-256color".into(),
            colorterm: "truecolor".into(),
            no_query: true,
            bare: false,
            env: Vec::new(),
        }
    }
}

/// How the terminal takes what the child writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reading {
    /// As fast as it comes, as from the start.
    All,
    /// Not at all, as a stopped multiplexer or a dead connection does: once
    /// the system's buffer is full, a write of the child's does not return.
    Nothing,
    /// `bytes`, then a `pause`, and so on, however few of them the system
    /// gives at a time (macOS: about a hundred).
    Slowly { bytes: usize, pause: Duration },
}

/// The most that is read at a time.
const READ_SIZE: usize = 4096;

/// The terminal modes the child has set, as far as a shell after it
/// would notice them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Modes {
    /// The line discipline is not the one a shell needs: canonical
    /// input, echo or signal keys is off. Read from the PTY itself (see
    /// [`pathlamp_platform::tty::pty_line_discipline`]), not from the
    /// output.
    pub raw: bool,
    /// The alternate screen is shown.
    pub alternate_screen: bool,
    /// The cursor is visible.
    pub cursor_visible: bool,
    /// Bracketed paste is on.
    pub bracketed_paste: bool,
}

/// Why a harness operation failed. The screen at the time of failure
/// is part of the message, for debugging.
#[derive(Debug)]
pub enum Error {
    /// The condition did not hold within `waited`.
    Timeout { waited: Duration, screen: Screen },
    /// The child closed the terminal before the condition held.
    Exited { screen: Screen },
    /// Spawning or talking to the child failed.
    Io(io::Error),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Timeout { waited, screen } => {
                write!(f, "timed out after {waited:?}; screen:\n{screen}")
            }
            Error::Exited { screen } => write!(f, "the child exited first; screen:\n{screen}"),
            Error::Io(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        Error::Io(error)
    }
}

fn pty_error(error: impl std::fmt::Display) -> Error {
    Error::Io(io::Error::other(error.to_string()))
}

/// Calls `open` until it succeeds, at most `attempts` times, with
/// `pause` between two calls; the error is the last one.
fn open_again<T, E>(
    attempts: u32,
    mut open: impl FnMut() -> Result<T, E>,
    mut pause: impl FnMut(),
) -> Result<T, E> {
    for _ in 1..attempts {
        if let Ok(opened) = open() {
            return Ok(opened);
        }
        pause();
    }
    open()
}

/// A child process in a pseudo-terminal, and the screen it has drawn.
/// Dropping the harness kills and reaps the child and removes its
/// temporary home.
pub struct Harness {
    child: Mutex<Box<dyn Child + Send + Sync>>,
    pid: u32,
    /// `None` once [`Harness::close_console`] has closed it.
    master: Option<Box<dyn MasterPty + Send>>,
    writer: Mutex<Box<dyn Write + Send>>,
    output: Arc<Output>,
    reading: Arc<Pace>,
    home: tempfile::TempDir,
}

/// The [`Reading`] the thread that reads is to go by.
struct Pace {
    reading: Mutex<Reading>,
    changed: Condvar,
}

impl Pace {
    fn set(&self, reading: Reading) {
        *self.reading.lock().unwrap_or_else(|e| e.into_inner()) = reading;
        self.changed.notify_all();
    }

    /// Waits while nothing is to be read; how much is, and the pause after.
    fn next(&self) -> (usize, Duration) {
        let mut reading = self.reading.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            match *reading {
                Reading::All => return (READ_SIZE, Duration::ZERO),
                Reading::Slowly { bytes, pause } => return (bytes.clamp(1, READ_SIZE), pause),
                Reading::Nothing => {
                    reading = self
                        .changed
                        .wait(reading)
                        .unwrap_or_else(|e| e.into_inner());
                }
            }
        }
    }
}

/// Everything the child has written, as a modelled screen.
struct Output {
    state: Mutex<State>,
    changed: Condvar,
}

struct State {
    parser: vt100::Parser,
    /// The first bytes of a U+FFFD that a read ended in the middle of,
    /// held back until the rest arrives.
    pending: Vec<u8>,
    /// Every byte the child has written.
    bytes: Vec<u8>,
    closed: bool,
}

impl Output {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Waits for a change, or gives the guard back as `Err` once
    /// `deadline` has passed.
    fn wait<'a>(
        &self,
        state: MutexGuard<'a, State>,
        deadline: Instant,
    ) -> Result<MutexGuard<'a, State>, MutexGuard<'a, State>> {
        let now = Instant::now();
        if now >= deadline {
            return Err(state);
        }
        Ok(self
            .changed
            .wait_timeout(state, deadline - now)
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .0)
    }

    /// Waits until the child has written more than `seen` bytes or closed
    /// the terminal, which may have happened already; `None` once
    /// `deadline` has passed. For who looked, let go of the lock, and has
    /// seen the terminal open: nothing that came meanwhile is missed.
    fn wait_past(&self, seen: usize, deadline: Instant) -> Option<MutexGuard<'_, State>> {
        let mut state = self.lock();
        loop {
            if Instant::now() >= deadline {
                return None;
            }
            if state.closed || state.bytes.len() > seen {
                return Some(state);
            }
            state = self.wait(state, deadline).ok()?;
        }
    }
}

impl Harness {
    /// Starts `bin` with `args` in a new pseudo-terminal of `size`.
    pub fn spawn(
        bin: impl AsRef<Path>,
        args: &[&str],
        size: Size,
        options: Options,
    ) -> Result<Self, Error> {
        let home = tempfile::Builder::new()
            .prefix("pathlamp-ptytest-")
            .tempdir()?;
        // One harness at a time opens its terminal and spawns:
        //
        // * Building a command reads the password database (`getpwuid`)
        //   when this process has no `SHELL`, as in a CI job, and musl's
        //   lookup shares unlocked static buffers, so two at once can
        //   corrupt the heap.
        // * `openpty` has failed on macOS. Several threads opening at
        //   once got "failed to openpty: Unknown error: -6", and with
        //   this lock in place one open among many still got "Device not
        //   configured" (`ENXIO`, 2026-12-25). Likely, but not shown: a
        //   terminal that is being closed, in this process or another,
        //   is given out again before it is ready. The lock cannot
        //   prevent that, as terminals are closed at any time, so
        //   `openpty` is also called again after an error.
        //
        // The lock stays held during those pauses: an open has failed,
        // so the other threads are not to add to the opens meanwhile,
        // and the wait is short and bounded.
        static SPAWN: Mutex<()> = Mutex::new(());
        let spawning = SPAWN
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        // Every error is tried again: `portable-pty` gives it as text.
        let pair = open_again(
            OPEN_ATTEMPTS,
            || native_pty_system().openpty(pty_size(size)),
            || std::thread::sleep(OPEN_PAUSE),
        )
        .map_err(pty_error)?;
        let mut command = CommandBuilder::new(bin.as_ref());
        if options.no_query {
            command.arg("--no-query");
        }
        command.args(args);
        command.env_clear();
        if !options.bare {
            command.env("TERM", &options.term);
            command.env("COLORTERM", &options.colorterm);
            command.env("LANG", "C.UTF-8");
        }
        command.env("TZ", "UTC");
        command.env("SHELL", "/bin/sh");
        command.env("HOME", home.path());
        for (name, value) in &options.env {
            command.env(name, value);
        }
        command.cwd(home.path());
        let child = pair.slave.spawn_command(command).map_err(pty_error)?;
        drop(spawning);
        // Only the child holds the slave now, so the master reads end
        // of file once the child is gone.
        drop(pair.slave);
        let pid = child
            .process_id()
            .ok_or_else(|| io::Error::other("the child has no process id"))?;
        let reader = pair.master.try_clone_reader().map_err(pty_error)?;
        let writer = pair.master.take_writer().map_err(pty_error)?;
        let output = Arc::new(Output {
            state: Mutex::new(State {
                parser: vt100::Parser::new(size.rows, size.cols, 0),
                pending: Vec::new(),
                bytes: Vec::new(),
                closed: false,
            }),
            changed: Condvar::new(),
        });
        let drain = Arc::clone(&output);
        let reading = Arc::new(Pace {
            reading: Mutex::new(Reading::All),
            changed: Condvar::new(),
        });
        let pace = Arc::clone(&reading);
        std::thread::spawn(move || read_until_closed(reader, &drain, &pace));
        Ok(Self {
            child: Mutex::new(child),
            pid,
            master: Some(pair.master),
            writer: Mutex::new(writer),
            output,
            reading,
            home,
        })
    }

    /// Has the terminal take what the child writes as `reading` says. A read
    /// that is under way still takes what comes first, at most 4096 bytes.
    pub fn read(&self, reading: Reading) {
        self.reading.set(reading);
    }

    /// The child's process id.
    pub fn pid(&self) -> u32 {
        self.pid
    }

    /// The child's temporary `HOME` and working directory.
    pub fn home(&self) -> &Path {
        self.home.path()
    }

    /// Types `text` at the child.
    pub fn send_keys(&self, text: &str) -> Result<(), Error> {
        self.send_raw(text.as_bytes())
    }

    /// Writes `bytes` to the terminal in one write.
    pub fn send_raw(&self, bytes: &[u8]) -> Result<(), Error> {
        let mut writer = self
            .writer
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        writer.write_all(bytes)?;
        writer.flush()?;
        Ok(())
    }

    /// Writes `bytes` one at a time with a short pause after each, so
    /// the child receives an escape sequence in fragments.
    pub fn send_bytewise(&self, bytes: &[u8]) -> Result<(), Error> {
        for byte in bytes {
            self.send_raw(std::slice::from_ref(byte))?;
            std::thread::sleep(BYTE_DELAY);
        }
        Ok(())
    }

    /// Resizes the terminal; the child receives `SIGWINCH`. The model
    /// takes the new size first, so everything drawn afterwards lands
    /// on a screen of that size.
    pub fn resize(&self, size: Size) -> Result<(), Error> {
        self.output
            .lock()
            .parser
            .screen_mut()
            .set_size(size.rows, size.cols);
        self.master()?.resize(pty_size(size)).map_err(pty_error)
    }

    fn master(&self) -> Result<&(dyn MasterPty + Send), Error> {
        self.master
            .as_deref()
            .ok_or_else(|| pty_error("the console has been closed"))
    }

    /// Closes the terminal's controlling side, as closing the window of
    /// a Windows pseudo-console does, and waits at most `timeout` for
    /// the child to end. For Windows: on a Unix the harness goes on
    /// reading the terminal, so the child is told nothing.
    pub fn close_console(mut self, timeout: Duration) -> Result<ExitStatus, Error> {
        let master = self.master.take();
        let writer = std::mem::replace(
            &mut *self
                .writer
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()),
            Box::new(io::sink()),
        );
        // On a thread of its own: an older Windows returns from closing
        // a pseudo-console only once its programs have ended.
        std::thread::spawn(move || drop((writer, master)));
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(status) = self.lock_child().try_wait()? {
                return Ok(status);
            }
            if Instant::now() >= deadline {
                return Err(Error::Timeout {
                    waited: timeout,
                    screen: self.screen(),
                });
            }
            std::thread::sleep(EXIT_POLL);
        }
    }

    /// Sends `signal` to the child process.
    pub fn signal(&self, signal: Signal) -> Result<(), Error> {
        Ok(pathlamp_platform::signals::send(self.pid, signal)?)
    }

    /// Sends `signal` to the terminal's foreground process group, as
    /// the terminal itself does for Ctrl-Z or Ctrl-C: the job a shell
    /// in the harness runs in the foreground, or the child when no
    /// shell has handed the terminal on.
    pub fn signal_foreground(&self, signal: Signal) -> Result<(), Error> {
        let group = pathlamp_platform::tty::pty_foreground_process_group(self.master()?)?;
        Ok(pathlamp_platform::signals::send_to_group(group, signal)?)
    }

    /// Switches canonical input, echo and signal keys back on, as a
    /// job-control shell does when it takes the terminal back from a
    /// stopped job. What the child set is lost; it must set it again.
    pub fn set_cooked(&self) -> Result<(), Error> {
        let cooked = pathlamp_platform::tty::LineDiscipline {
            canonical: true,
            echo: true,
            signals: true,
        };
        Ok(pathlamp_platform::tty::set_pty_line_discipline(
            self.master()?,
            cooked,
        )?)
    }

    /// The screen as drawn so far.
    pub fn screen(&self) -> Screen {
        Screen::of(self.output.lock().parser.screen())
    }

    /// The modes the terminal is in now. The screen modes come from the
    /// output modelled so far, so wait for the child to draw (or exit)
    /// first. Still readable after the child has exited.
    pub fn modes(&self) -> Result<Modes, Error> {
        let line = pathlamp_platform::tty::pty_line_discipline(self.master()?)?;
        let state = self.output.lock();
        let screen = state.parser.screen();
        Ok(Modes {
            raw: !(line.canonical && line.echo && line.signals),
            alternate_screen: screen.alternate_screen(),
            cursor_visible: !screen.hide_cursor(),
            bracketed_paste: screen.bracketed_paste(),
        })
    }

    /// Every setting of the line discipline (`termios`), as text, to
    /// compare with that of another time. Still there after the child has
    /// exited.
    pub fn settings(&self) -> Result<String, Error> {
        Ok(pathlamp_platform::tty::pty_settings(self.master()?)?)
    }

    /// Waits until `predicate` holds for the screen, and returns that
    /// screen. Fails as soon as the timeout elapses or the child closes
    /// the terminal without the predicate holding.
    ///
    /// The terminal is read while the predicate is asked, so it may wait
    /// for the child. The timeout is looked at between two questions, and
    /// the predicate is asked again only once the child has written more.
    pub fn wait_for(
        &self,
        predicate: impl Fn(&Screen) -> bool,
        timeout: Duration,
    ) -> Result<Screen, Error> {
        let deadline = Instant::now() + timeout;
        let mut state = self.output.lock();
        loop {
            let screen = Screen::of(state.parser.screen());
            let (seen, closed) = (state.bytes.len(), state.closed);
            drop(state);
            if predicate(&screen) {
                return Ok(screen);
            }
            if closed {
                return Err(Error::Exited { screen });
            }
            state = self
                .output
                .wait_past(seen, deadline)
                .ok_or(Error::Timeout {
                    waited: timeout,
                    screen,
                })?;
        }
    }

    /// Every byte the child has written so far, escape sequences and
    /// all, whether or not the screen model shows it.
    pub fn output(&self) -> Vec<u8> {
        self.output.lock().bytes.clone()
    }

    /// Waits until `predicate` holds for every byte the child has
    /// written so far, and returns them. Fails, and reads the terminal
    /// meanwhile, as [`Harness::wait_for`] does.
    pub fn wait_for_output(
        &self,
        predicate: impl Fn(&[u8]) -> bool,
        timeout: Duration,
    ) -> Result<Vec<u8>, Error> {
        let deadline = Instant::now() + timeout;
        // What the predicate is asked about, outside the lock; only what
        // is new is copied to it.
        let mut bytes = Vec::new();
        let mut state = self.output.lock();
        loop {
            bytes.extend_from_slice(&state.bytes[bytes.len()..]);
            let closed = state.closed;
            drop(state);
            if predicate(&bytes) {
                return Ok(bytes);
            }
            if closed {
                return Err(Error::Exited {
                    screen: self.screen(),
                });
            }
            state = self
                .output
                .wait_past(bytes.len(), deadline)
                .ok_or_else(|| Error::Timeout {
                    waited: timeout,
                    screen: self.screen(),
                })?;
        }
    }

    /// Waits until the child process is stopped (by `SIGTSTP`,
    /// `SIGSTOP` or its own suspend), without consuming that state.
    pub fn wait_stopped(&self, timeout: Duration) -> Result<(), Error> {
        let (sender, receiver) = mpsc::channel();
        let pid = self.pid;
        // Blocks until the child stops, or is reaped when the harness
        // is dropped; a wait that times out leaves it to end then.
        std::thread::spawn(move || {
            let _ = sender.send(pathlamp_platform::signals::wait_until_stopped(pid));
        });
        match receiver.recv_timeout(timeout) {
            Ok(result) => Ok(result?),
            Err(_) => Err(Error::Timeout {
                waited: timeout,
                screen: self.screen(),
            }),
        }
    }

    /// Waits until the child closes the terminal, then reaps it and
    /// returns its exit status.
    pub fn wait_exit(&self, timeout: Duration) -> Result<ExitStatus, Error> {
        let deadline = Instant::now() + timeout;
        let mut state = self.output.lock();
        while !state.closed {
            state = self
                .output
                .wait(state, deadline)
                .map_err(|state| Error::Timeout {
                    waited: timeout,
                    screen: Screen::of(state.parser.screen()),
                })?;
        }
        drop(state);
        Ok(self.lock_child().wait()?)
    }

    /// Waits until the child has ended, whether or not all that it wrote is
    /// read, and returns its exit status.
    pub fn wait_ended(&self, timeout: Duration) -> Result<ExitStatus, Error> {
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(status) = self.lock_child().try_wait()? {
                return Ok(status);
            }
            if Instant::now() >= deadline {
                return Err(Error::Timeout {
                    waited: timeout,
                    screen: self.screen(),
                });
            }
            std::thread::sleep(EXIT_POLL);
        }
    }

    fn lock_child(&self) -> MutexGuard<'_, Box<dyn Child + Send + Sync>> {
        self.child
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

impl Drop for Harness {
    fn drop(&mut self) {
        let mut child = self.lock_child();
        // Both fail harmlessly when the child has already been reaped.
        let _ = child.kill();
        // Or the thread that reads would stay, and the terminal with it; and
        // a system may have the end wait until the terminal took it all.
        self.reading.set(Reading::All);
        let _ = child.wait();
    }
}

fn pty_size(size: Size) -> PtySize {
    PtySize {
        rows: size.rows,
        cols: size.cols,
        pixel_width: 0,
        pixel_height: 0,
    }
}

/// Feeds everything the child writes into the model until the terminal
/// closes, waking every waiter after each read.
fn read_until_closed(mut reader: Box<dyn Read + Send>, output: &Output, pace: &Pace) {
    let mut buffer = [0; READ_SIZE];
    // Since the last pause.
    let mut taken = 0;
    loop {
        let (most, pause) = pace.next();
        let rest = most.saturating_sub(taken).max(1);
        let read = match reader.read(&mut buffer[..rest]) {
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            read => read,
        };
        let mut state = output.lock();
        match read {
            Ok(n) if n > 0 => {
                let State {
                    parser, pending, ..
                } = &mut *state;
                parser.process(&screen::give_replacement_a_column(pending, &buffer[..n]));
                state.bytes.extend_from_slice(&buffer[..n]);
                taken += n;
            }
            // End of file, or EIO once the child's side is closed.
            _ => state.closed = true,
        }
        output.changed.notify_all();
        if state.closed {
            return;
        }
        drop(state);
        if taken >= most {
            taken = 0;
            std::thread::sleep(pause);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An open that fails `failures` times, each time with the number
    /// of the call, and then gives `"terminal"`; and how often it was
    /// called and paused.
    fn open_failing(failures: u32, attempts: u32) -> (Result<&'static str, u32>, u32, u32) {
        let (mut calls, mut pauses) = (0, 0);
        let result = open_again(
            attempts,
            || {
                calls += 1;
                if calls > failures {
                    Ok("terminal")
                } else {
                    Err(calls)
                }
            },
            || pauses += 1,
        );
        (result, calls, pauses)
    }

    #[test]
    fn an_open_that_succeeds_at_once_is_not_paused_for() {
        assert_eq!(open_failing(0, 5), (Ok("terminal"), 1, 0));
    }

    #[test]
    fn an_open_that_fails_a_few_times_gives_the_terminal() {
        assert_eq!(open_failing(3, 5), (Ok("terminal"), 4, 3));
    }

    #[test]
    fn an_open_that_succeeds_at_the_last_attempt_gives_the_terminal() {
        assert_eq!(open_failing(4, 5), (Ok("terminal"), 5, 4));
    }

    #[test]
    fn an_open_that_always_fails_gives_its_last_error_after_the_bound() {
        assert_eq!(open_failing(u32::MAX, 5), (Err(5), 5, 4));
    }

    /// Gives a little at each read, as macOS does of a terminal, whatever is
    /// asked for.
    struct Little {
        left: usize,
    }

    impl Read for Little {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            let given = self.left.min(buffer.len()).min(100);
            buffer[..given].fill(b'x');
            self.left -= given;
            Ok(given)
        }
    }

    #[test]
    fn a_slow_terminal_takes_its_bytes_before_each_pause_however_few_a_read_gives() {
        let size = Size { cols: 80, rows: 24 };
        let output = Output {
            state: Mutex::new(State {
                parser: vt100::Parser::new(size.rows, size.cols, 0),
                pending: Vec::new(),
                bytes: Vec::new(),
                closed: false,
            }),
            changed: Condvar::new(),
        };
        let pause = Duration::from_millis(20);
        let pace = Pace {
            reading: Mutex::new(Reading::Slowly { bytes: 2000, pause }),
            changed: Condvar::new(),
        };
        let started = Instant::now();
        read_until_closed(Box::new(Little { left: 20_000 }), &output, &pace);
        let took = started.elapsed();
        assert_eq!(output.lock().bytes.len(), 20_000);
        // 10 pauses, where one after each read would be 200.
        assert!(took >= 10 * pause, "{took:?}");
        assert!(took < 100 * pause, "{took:?}");
    }
}
