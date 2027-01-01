//! The terminal this process runs in: its size, and raw input.
//!
//! On Windows the terminal is the console this process is attached to,
//! opened by name (`CONIN$`, `CONOUT$`) and never through the standard
//! streams, which may be a document or a pipe. Without a console every
//! function returns an error. What a console has no counterpart of (the
//! line discipline of a pseudo-terminal) is
//! [`io::ErrorKind::Unsupported`].

use std::fs::File;
use std::io;
use std::path::Path;
use std::sync::OnceLock;
use std::time::Duration;

use crate::console;

/// A terminal size in character cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size {
    pub cols: u16,
    pub rows: u16,
}

/// The size of the terminal on standard output, as the kernel reports
/// it now. An error when standard output is not a terminal. On Windows
/// it is the size of the console's window, not of its buffer with the
/// lines scrolled away, wherever standard output goes.
pub fn size() -> io::Result<Size> {
    imp::size()
}

/// Whether this process has a console that processes virtual terminal
/// sequences, found without changing the console for good, once per
/// process. Never on a Unix, where a terminal says what it is in the
/// environment.
pub fn vt_console() -> bool {
    static FOUND: OnceLock<bool> = OnceLock::new();
    *FOUND.get_or_init(imp::vt_console)
}

/// Lets standard output be written escape sequences, until the guard is
/// dropped. For output that is only written; the viewer has
/// [`raw_mode`].
///
/// A Windows console processes them only when told to, and tells the
/// programs after this one the same, so its mode is given back: by the
/// drop, and when Ctrl-C, Ctrl-Break or the closing of the console ends
/// the process. A console that knows none is an
/// [`io::ErrorKind::Unsupported`] error: write it plain text. Where
/// standard output is anything else (a file, a pipe, any terminal on a
/// Unix) there is nothing to do. One guard at a time.
pub fn output_sequences() -> io::Result<OutputSequences> {
    imp::take_output().map(OutputSequences)
}

/// Standard output processing escape sequences, until dropped.
pub struct OutputSequences(());

impl Drop for OutputSequences {
    fn drop(&mut self) {
        imp::give_back_output();
    }
}

/// Whether another process group than this one is the terminal's foreground
/// group, as for a job that a shell has stopped or runs in the background.
/// Setting the terminal's modes then stops the process (`SIGTTOU`), and
/// what is written lands on what the shell shows. Not so without a
/// controlling terminal, and never on Windows.
pub fn in_background() -> bool {
    imp::in_background()
}

/// Standard output past the lock and the buffer of [`io::stdout`], for
/// one who cannot wait for whoever holds that lock.
pub fn unlocked_output() -> io::Result<File> {
    imp::unlocked_output()
}

/// For the handler of the console's events
/// ([`crate::signals::ConsoleEvent`]), which end the process without a
/// drop.
#[cfg(windows)]
pub(crate) use imp::give_back_output;

/// Waits until standard output takes more: before a write that is to block
/// as short as it can, or after it said that it would block
/// ([`io::ErrorKind::WouldBlock`]), since another program may have left the
/// terminal non-blocking. A Windows console never says so; there this is that
/// error again.
///
/// It asks again and again. Linux wakes a program that is blocked in a write
/// to a pseudo-terminal, or that waits for room there, only once most of
/// what was written before is read, up to 20 kB; but whoever asks is told of
/// room much earlier.
pub fn wait_for_output() -> io::Result<()> {
    imp::wait_for_output()
}

/// The title of the Windows console, in UTF-16; `None` on a Unix, whose
/// terminals keep theirs on a stack of their own, and without a console.
pub fn console_title() -> Option<Vec<u16>> {
    imp::console_title()
}

/// Sets the title of the Windows console to `title`; does nothing on a
/// Unix.
pub fn set_console_title(title: &[u16]) -> io::Result<()> {
    imp::set_console_title(title)
}

/// Where keys come from: the controlling terminal device (`/dev/tty` on
/// Unix, `CONIN$` on Windows), never standard input. Standard input is
/// reserved for a document piped in, so keys must keep working when it
/// is a pipe or a file. `pathlamp-term` reads its events from exactly
/// this device.
pub fn input_device() -> &'static Path {
    imp::INPUT_DEVICE.as_ref()
}

/// Opens [`input_device`] for reading what the terminal sends.
pub fn open_input() -> io::Result<InputDevice> {
    imp::open_input().map(InputDevice)
}

/// Opens [`input_device`] as a file, to be a program's standard input.
pub(crate) fn open_device() -> io::Result<File> {
    imp::open_device()
}

/// What the terminal sends, read by [`InputDevice::wait`] and then
/// [`InputDevice::read`], so that a thread that must stop reading on
/// request never is in a read, which nothing interrupts. Between the
/// two nothing has been taken from the terminal: what is there is still
/// for whoever reads first.
pub struct InputDevice(imp::Input);

impl InputDevice {
    /// Waits at most `timeout` for something to read, or for the end or
    /// a failure, so that a read would not block; `true` when there is.
    pub fn wait(&self, timeout: Duration) -> io::Result<bool> {
        self.0.wait(timeout)
    }

    /// Takes what is there, in order, after [`InputDevice::wait`] said
    /// so. Empty when it was nothing to a terminal's reader, as the
    /// release of a key on Windows. The end is an
    /// [`io::ErrorKind::UnexpectedEof`] error. Off Windows, an
    /// [`io::ErrorKind::WouldBlock`] error while the process is in the
    /// background: what was typed is not for it, and [`InputDevice::wait`] may
    /// say again at once that there is something.
    ///
    /// Resizes come from here on Windows only; on a Unix they are the
    /// signal [`Winch`](crate::signals::Signal::Winch).
    pub fn read(&mut self) -> io::Result<Vec<console::Output>> {
        self.0.read()
    }
}

/// Reads a file (a pipe, another terminal) as the terminal's bytes.
#[cfg(unix)]
impl From<File> for InputDevice {
    fn from(file: File) -> InputDevice {
        InputDevice(imp::Input(file))
    }
}

/// Discards whatever the controlling terminal has received and nobody
/// has read yet (`tcflush` with `TCIFLUSH`), so that it does not reach
/// the next program to read the terminal.
pub fn discard_input() -> io::Result<()> {
    imp::discard_input()
}

/// The last thing before the end of a process whose terminal took nothing.
/// A BSD, and so macOS, holds up the end of the terminal's last user until
/// the terminal has taken what was written to it. Waits at most `patience`
/// for that, and then throws away (`tcflush` with `TCOFLUSH`) what is left.
///
/// Only where this process leads its session, as when it was started directly
/// in a new terminal: the end of any other is not held up by it, and what
/// gives the terminal back is to stay there for the shell. Linux says of a
/// pseudo-terminal that nothing is left, so there it returns at once, as on
/// Windows.
pub fn discard_untaken_output(patience: Duration) {
    imp::discard_untaken_output(patience);
}

/// Waits at most `timeout` for `file` to have something to read, or to
/// have reached its end or failed, so that a read would not block;
/// `true` when it has. A thread that must stop reading on request
/// waits here rather than in a read, which nothing interrupts. Works
/// on a terminal on every Unix, macOS included. On macOS only, an error
/// for a descriptor numbered `FD_SETSIZE` (1024) or higher. Not on
/// Windows, where only [`InputDevice::wait`] waits.
#[cfg(unix)]
pub fn wait_readable(file: &File, timeout: Duration) -> io::Result<bool> {
    imp::wait_readable(file, timeout)
}

/// Puts the terminal into raw mode: no line buffering, no echo, no
/// signal keys, no output processing. The previous mode is restored when
/// the guard is dropped.
///
/// On a Unix it is the terminal on standard input, and the controlling
/// terminal where standard input is something else (a document).
///
/// On Windows it is the console, wherever standard input comes from, and
/// both its modes: the keys come as a terminal's sequences, with the
/// resizes among them, and the output processes sequences. A console
/// that knows none is an [`io::ErrorKind::Unsupported`] error, and left
/// as it was.
pub fn raw_mode() -> io::Result<RawMode> {
    imp::raw_mode().map(RawMode)
}

/// Raw mode on the terminal, until given back or dropped.
pub struct RawMode(imp::RawMode);

impl RawMode {
    /// Restores the previous mode, once: a later call and the drop then
    /// do nothing. After an error it can be tried again.
    pub fn give_back(&mut self) -> io::Result<()> {
        self.0.give_back()
    }
}

/// The line discipline of a terminal: the three settings a shell needs
/// on to be usable, and raw mode turns off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineDiscipline {
    /// Canonical input: the kernel buffers and edits a line (`ICANON`).
    pub canonical: bool,
    /// Typed characters are echoed (`ECHO`).
    pub echo: bool,
    /// Ctrl-C, Ctrl-Z and Ctrl-\\ send signals (`ISIG`).
    pub signals: bool,
}

/// The line discipline of the pseudo-terminal whose controlling side is
/// `master`, as the program on the other side has left it.
///
/// Read through the master: on Linux `tcgetattr` on a PTY master reports
/// the settings of its slave, and they stay readable after the slave's
/// last user has exited, for as long as the master is open. Other Unix
/// systems are untested. Windows has no line discipline to read and
/// returns an [`io::ErrorKind::Unsupported`] error.
#[cfg(feature = "pty")]
pub fn pty_line_discipline(master: &dyn portable_pty::MasterPty) -> io::Result<LineDiscipline> {
    imp::pty_line_discipline(master)
}

/// Every setting of the pseudo-terminal whose controlling side is
/// `master` (`termios`), as text, to compare with that of another time.
/// Read as [`pty_line_discipline`] reads, with the same limits.
#[cfg(feature = "pty")]
pub fn pty_settings(master: &dyn portable_pty::MasterPty) -> io::Result<String> {
    imp::pty_settings(master)
}

/// Sets the line discipline of the pseudo-terminal whose controlling
/// side is `master`, as a shell does when it takes the terminal back;
/// every other setting stays as it is. Linux applies settings made
/// through the master to its slave; other Unix systems are untested.
#[cfg(feature = "pty")]
pub fn set_pty_line_discipline(
    master: &dyn portable_pty::MasterPty,
    line: LineDiscipline,
) -> io::Result<()> {
    imp::set_pty_line_discipline(master, line)
}

/// The process group in the foreground of the pseudo-terminal whose
/// controlling side is `master`: the one the terminal sends Ctrl-Z and
/// Ctrl-C to.
#[cfg(feature = "pty")]
pub fn pty_foreground_process_group(master: &dyn portable_pty::MasterPty) -> io::Result<u32> {
    imp::pty_foreground_process_group(master)
}

#[cfg(unix)]
mod imp {
    use std::fs::File;
    use std::io::{self, IsTerminal, Read};
    use std::mem::MaybeUninit;
    use std::os::fd::{AsFd, AsRawFd};
    use std::thread;
    use std::time::{Duration, Instant};

    use super::Size;
    use crate::console::Output;
    use crate::signals::{JobControl, job_control};

    pub const INPUT_DEVICE: &str = "/dev/tty";

    pub fn open_device() -> io::Result<File> {
        File::open(INPUT_DEVICE)
    }

    pub fn unlocked_output() -> io::Result<File> {
        Ok(File::from(io::stdout().as_fd().try_clone_to_owned()?))
    }

    pub fn wait_for_output() -> io::Result<()> {
        const ASK_AGAIN: Duration = Duration::from_millis(50);
        loop {
            match wait_writable(&io::stdout(), Some(ASK_AGAIN)) {
                Ok(true) => return Ok(()),
                Ok(false) => {}
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(error) => return Err(error),
            }
        }
    }

    /// Whether `file` takes more, waited for at most `timeout`, or for as
    /// long as it takes without one.
    pub fn wait_writable(file: &impl AsRawFd, timeout: Option<Duration>) -> io::Result<bool> {
        wait(file, For::Writing, timeout)
    }

    pub fn wait_readable(file: &File, timeout: Duration) -> io::Result<bool> {
        wait(file, For::Reading, Some(timeout))
    }

    /// What a file is waited for.
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum For {
        Reading,
        Writing,
    }

    pub fn vt_console() -> bool {
        false
    }

    pub fn take_output() -> io::Result<()> {
        Ok(())
    }

    pub fn give_back_output() {}

    pub fn console_title() -> Option<Vec<u16>> {
        None
    }

    pub fn set_console_title(_title: &[u16]) -> io::Result<()> {
        Ok(())
    }

    pub fn open_input() -> io::Result<Input> {
        open_device().map(Input)
    }

    pub struct Input(pub File);

    impl Input {
        pub fn wait(&self, timeout: Duration) -> io::Result<bool> {
            wait_readable(&self.0, timeout)
        }

        pub fn read(&mut self) -> io::Result<Vec<Output>> {
            let mut buffer = [0; 4096];
            let read = without_stop_for_reading(|| self.0.read(&mut buffer));
            match read.map_err(|error| or_from_the_background(error, &self.0))? {
                0 => Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "the terminal input ended",
                )),
                n => Ok(vec![Output::Bytes(buffer[..n].to_vec())]),
            }
        }
    }

    /// Runs `read` with `SIGTTIN` blocked on this thread. The system then
    /// answers a read of the terminal from the background with `EIO`, where it
    /// would stop the whole process. A look before the read would not do: the
    /// process may be stopped, and continued in the background, between them.
    fn without_stop_for_reading<T>(read: impl FnOnce() -> T) -> T {
        let mut reading = MaybeUninit::uninit();
        let mut before = MaybeUninit::uninit();
        // SAFETY: sigemptyset and the first call of pthread_sigmask set the
        // sets they are given, and cannot fail with these arguments; the mask
        // put back is the one that was there.
        unsafe {
            libc::sigemptyset(reading.as_mut_ptr());
            libc::sigaddset(reading.as_mut_ptr(), libc::SIGTTIN);
            libc::pthread_sigmask(libc::SIG_BLOCK, reading.as_ptr(), before.as_mut_ptr());
            let result = read();
            libc::pthread_sigmask(libc::SIG_SETMASK, before.as_ptr(), std::ptr::null_mut());
            result
        }
    }

    /// `error` of a read of `terminal`, or [`io::ErrorKind::WouldBlock`] when
    /// it was one from the background, of a job that its shell can bring back or
    /// has brought back since. The system says `EIO` then, and also when the
    /// terminal is gone, which has no foreground any more, or the shell that
    /// started the process is: nothing will ever be read then, and the error
    /// stays as it is. Of a shell further up (`git log`, whose pager this is)
    /// nothing is known here: without it the job waits until the terminal is
    /// gone.
    pub fn or_from_the_background(error: io::Error, terminal: &File) -> io::Error {
        if error.raw_os_error() != Some(libc::EIO) {
            return error;
        }
        // SAFETY: none of these has a memory-safety precondition.
        let (foreground, own, has_shell) = unsafe {
            (
                libc::tcgetpgrp(terminal.as_raw_fd()),
                libc::getpgrp(),
                libc::getsid(libc::getppid()) == libc::getsid(0),
            )
        };
        if foreground == own || (foreground >= 0 && has_shell) {
            io::ErrorKind::WouldBlock.into()
        } else {
            error
        }
    }

    /// With `poll`, which has no limit on the descriptor's number (a
    /// raised open-files limit can put the terminal above `FD_SETSIZE`,
    /// where `select` fails). Not on macOS: see the other definition.
    #[cfg(not(target_os = "macos"))]
    fn wait(file: &impl AsRawFd, wanted: For, timeout: Option<Duration>) -> io::Result<bool> {
        let mut poll = libc::pollfd {
            fd: file.as_raw_fd(),
            events: match wanted {
                For::Reading => libc::POLLIN,
                For::Writing => libc::POLLOUT,
            },
            revents: 0,
        };
        // -1 is for as long as it takes.
        let millis = timeout.map_or(-1, |timeout| {
            libc::c_int::try_from(timeout.as_millis()).unwrap_or(libc::c_int::MAX)
        });
        // SAFETY: poll reads and writes one `pollfd` through the pointer;
        // the descriptor is open for as long as `file` lives.
        let ready = unsafe { libc::poll(&mut poll, 1, millis) };
        match ready {
            -1 => Err(io::Error::last_os_error()),
            0 => Ok(false),
            // Ready, at its end (POLLHUP) or failed (POLLERR, POLLNVAL):
            // a read or a write would not block either way.
            _ => Ok(poll.revents != 0),
        }
    }

    /// With `select`, not `poll`, on macOS only: its `poll` does not
    /// support devices (poll(2), BUGS) and answers `POLLNVAL` for a
    /// terminal at once, so a reader would block in its read after all.
    /// The price is an error for a descriptor at or above `FD_SETSIZE`.
    #[cfg(target_os = "macos")]
    fn wait(file: &impl AsRawFd, wanted: For, timeout: Option<Duration>) -> io::Result<bool> {
        let fd = file.as_raw_fd();
        if usize::try_from(fd).map_or(true, |fd| fd >= libc::FD_SETSIZE) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "the descriptor is beyond what select can wait for",
            ));
        }
        let mut ready = MaybeUninit::<libc::fd_set>::zeroed();
        // SAFETY: FD_ZERO and FD_SET write within the one `fd_set`, and
        // `fd` is below FD_SETSIZE.
        let mut ready = unsafe {
            libc::FD_ZERO(ready.as_mut_ptr());
            libc::FD_SET(fd, ready.as_mut_ptr());
            ready.assume_init()
        };
        // Cast to the types the system has (`time_t` and `suseconds_t`
        // differ in width between systems): the seconds are capped to
        // fit 32 bits, the microseconds are under a million.
        let mut time = timeout.map(|timeout| libc::timeval {
            tv_sec: timeout.as_secs().min(i32::MAX as u64) as _,
            tv_usec: timeout.subsec_micros() as _,
        });
        // Null is for as long as it takes.
        let time = time.as_mut().map_or(std::ptr::null_mut(), |time| time as _);
        let none = std::ptr::null_mut();
        let (readable, writable): (*mut libc::fd_set, *mut libc::fd_set) = match wanted {
            For::Reading => (&mut ready, none),
            For::Writing => (none, &mut ready),
        };
        // SAFETY: select reads and writes the one `fd_set` and the
        // `timeval`, if any, through the pointers, the other sets are null;
        // the descriptor is open for as long as `file` lives.
        let ready = unsafe { libc::select(fd + 1, readable, writable, none, time) };
        match ready {
            -1 => Err(io::Error::last_os_error()),
            0 => Ok(false),
            // Ready, at its end or failed: a read or a write would not
            // block either way.
            _ => Ok(true),
        }
    }

    pub fn discard_input() -> io::Result<()> {
        let device = open_device()?;
        // SAFETY: tcflush has no memory-safety preconditions; the
        // descriptor is open for as long as `device` lives.
        check(unsafe { libc::tcflush(device.as_raw_fd(), libc::TCIFLUSH) })
    }

    pub fn discard_untaken_output(patience: Duration) {
        if job_control() == JobControl::SessionLeader {
            discard_untaken(&io::stdout(), patience);
        }
    }

    /// Returns once `file` has taken everything, or it was thrown away. A
    /// thread whose write that lets go on may write the rest of it, so this
    /// looks again, but not for ever.
    pub fn discard_untaken(file: &impl AsRawFd, patience: Duration) {
        const PAUSE: Duration = Duration::from_millis(5);
        let give_up = Instant::now() + patience;
        while untaken(file) > 0 && Instant::now() < give_up {
            thread::sleep(PAUSE);
        }
        for _ in 0..10 {
            if untaken(file) == 0 {
                break;
            }
            // SAFETY: tcflush has no memory-safety preconditions; the
            // descriptor is open for as long as `file` lives.
            unsafe { libc::tcflush(file.as_raw_fd(), libc::TCOFLUSH) };
            thread::sleep(PAUSE);
        }
    }

    /// How many bytes written to `file` it has not taken; 0 when it does not
    /// say.
    fn untaken(file: &impl AsRawFd) -> libc::c_int {
        let mut bytes = 0;
        // SAFETY: TIOCOUTQ writes one `c_int` through the pointer.
        check(unsafe { libc::ioctl(file.as_raw_fd(), libc::TIOCOUTQ, &mut bytes) })
            .map_or(0, |()| bytes)
    }

    fn check(result: libc::c_int) -> io::Result<()> {
        if result == -1 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    }

    pub fn in_background() -> bool {
        // `/dev/tty` is the controlling terminal, whatever the streams are.
        let Ok(terminal) = File::open(INPUT_DEVICE) else {
            return false;
        };
        // SAFETY: tcgetpgrp(3) and getpgrp(2) have no memory-safety
        // preconditions.
        let (foreground, own) = unsafe { (libc::tcgetpgrp(terminal.as_raw_fd()), libc::getpgrp()) };
        foreground >= 0 && foreground != own
    }

    pub fn size() -> io::Result<Size> {
        let mut size = MaybeUninit::<libc::winsize>::zeroed();
        // SAFETY: TIOCGWINSZ writes one `winsize` through the pointer.
        check(unsafe { libc::ioctl(libc::STDOUT_FILENO, libc::TIOCGWINSZ, size.as_mut_ptr()) })?;
        // SAFETY: zeroed is a valid `winsize`, and the ioctl succeeded.
        let size = unsafe { size.assume_init() };
        Ok(Size {
            cols: size.ws_col,
            rows: size.ws_row,
        })
    }

    #[cfg(feature = "pty")]
    fn master_fd(master: &dyn portable_pty::MasterPty) -> io::Result<libc::c_int> {
        master.as_raw_fd().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::Unsupported,
                "this pseudo-terminal has no file descriptor",
            )
        })
    }

    fn termios(fd: libc::c_int) -> io::Result<libc::termios> {
        let mut termios = MaybeUninit::<libc::termios>::zeroed();
        // SAFETY: tcgetattr writes one `termios` through the pointer.
        check(unsafe { libc::tcgetattr(fd, termios.as_mut_ptr()) })?;
        // SAFETY: zeroed is a valid `termios`, and tcgetattr succeeded.
        Ok(unsafe { termios.assume_init() })
    }

    fn set_termios(fd: libc::c_int, termios: &libc::termios) -> io::Result<()> {
        // SAFETY: `termios` is a valid, initialised `termios`.
        check(unsafe { libc::tcsetattr(fd, libc::TCSANOW, termios) })
    }

    #[cfg(feature = "pty")]
    pub fn set_pty_line_discipline(
        master: &dyn portable_pty::MasterPty,
        line: super::LineDiscipline,
    ) -> io::Result<()> {
        let fd = master_fd(master)?;
        let mut termios = termios(fd)?;
        for (flag, on) in [
            (libc::ICANON, line.canonical),
            (libc::ECHO, line.echo),
            (libc::ISIG, line.signals),
        ] {
            if on {
                termios.c_lflag |= flag;
            } else {
                termios.c_lflag &= !flag;
            }
        }
        set_termios(fd, &termios)
    }

    #[cfg(feature = "pty")]
    pub fn pty_foreground_process_group(master: &dyn portable_pty::MasterPty) -> io::Result<u32> {
        // SAFETY: tcgetpgrp has no memory-safety preconditions.
        let group = unsafe { libc::tcgetpgrp(master_fd(master)?) };
        u32::try_from(group).map_err(|_| io::Error::last_os_error())
    }

    #[cfg(feature = "pty")]
    pub fn pty_line_discipline(
        master: &dyn portable_pty::MasterPty,
    ) -> io::Result<super::LineDiscipline> {
        let flags = termios(master_fd(master)?)?.c_lflag;
        Ok(super::LineDiscipline {
            canonical: flags & libc::ICANON != 0,
            echo: flags & libc::ECHO != 0,
            signals: flags & libc::ISIG != 0,
        })
    }

    #[cfg(feature = "pty")]
    pub fn pty_settings(master: &dyn portable_pty::MasterPty) -> io::Result<String> {
        let settings = termios(master_fd(master)?)?;
        Ok(format!(
            "input {:o}, output {:o}, control {:o}, local {:o}, characters {:?}",
            settings.c_iflag,
            settings.c_oflag,
            settings.c_cflag,
            // Without the note to read again what was typed before, which some
            // systems set by themselves when canonical input is back.
            settings.c_lflag & !libc::PENDIN,
            settings.c_cc
        ))
    }

    pub struct RawMode {
        /// The terminal, when it is not standard input.
        device: Option<File>,
        /// The settings before, until given back.
        before: Option<libc::termios>,
    }

    pub fn raw_mode() -> io::Result<RawMode> {
        let device = if io::stdin().is_terminal() {
            None
        } else {
            Some(File::options().read(true).write(true).open(INPUT_DEVICE)?)
        };
        let mut raw = RawMode {
            device,
            before: None,
        };
        let before = termios(raw.fd())?;
        let mut settings = before;
        // SAFETY: cfmakeraw only modifies the struct it is given.
        unsafe { libc::cfmakeraw(&mut settings) };
        set_termios(raw.fd(), &settings)?;
        raw.before = Some(before);
        Ok(raw)
    }

    impl RawMode {
        fn fd(&self) -> libc::c_int {
            self.device
                .as_ref()
                .map_or(libc::STDIN_FILENO, |device| device.as_raw_fd())
        }

        pub fn give_back(&mut self) -> io::Result<()> {
            if let Some(before) = &self.before {
                set_termios(self.fd(), before)?;
                self.before = None;
            }
            Ok(())
        }
    }

    impl Drop for RawMode {
        fn drop(&mut self) {
            // A failure leaves nothing better to do while dropping.
            let _ = self.give_back();
        }
    }
}

#[cfg(windows)]
mod imp {
    use std::fs::File;
    use std::io;
    use std::os::windows::io::{AsHandle, AsRawHandle};
    use std::sync::Mutex;
    use std::time::Duration;

    use windows_sys::Win32::Foundation::{self, WAIT_FAILED, WAIT_OBJECT_0};
    use windows_sys::Win32::System::Console::{
        self, CONSOLE_SCREEN_BUFFER_INFO, FlushConsoleInputBuffer, GetConsoleMode,
        GetConsoleScreenBufferInfo, GetConsoleTitleW, GetNumberOfConsoleInputEvents, INPUT_RECORD,
        KEY_EVENT, ReadConsoleInputW, SetConsoleMode, SetConsoleTitleW, WINDOW_BUFFER_SIZE_EVENT,
    };
    use windows_sys::Win32::System::Threading::{INFINITE, WaitForSingleObject};

    use super::Size;
    use crate::console::{self, Key, Modal, Output, Record, Sequences, Translator};
    use crate::signals;

    // The numbers `crate::console` writes out are those of Windows.
    const _: () = {
        assert!(console::ENABLE_PROCESSED_INPUT == Console::ENABLE_PROCESSED_INPUT);
        assert!(console::ENABLE_LINE_INPUT == Console::ENABLE_LINE_INPUT);
        assert!(console::ENABLE_ECHO_INPUT == Console::ENABLE_ECHO_INPUT);
        assert!(console::ENABLE_WINDOW_INPUT == Console::ENABLE_WINDOW_INPUT);
        assert!(console::ENABLE_VIRTUAL_TERMINAL_INPUT == Console::ENABLE_VIRTUAL_TERMINAL_INPUT);
        assert!(console::ENABLE_PROCESSED_OUTPUT == Console::ENABLE_PROCESSED_OUTPUT);
        assert!(
            console::ENABLE_VIRTUAL_TERMINAL_PROCESSING
                == Console::ENABLE_VIRTUAL_TERMINAL_PROCESSING
        );
        assert!(console::DISABLE_NEWLINE_AUTO_RETURN == Console::DISABLE_NEWLINE_AUTO_RETURN);
        assert!(console::ERROR_INVALID_PARAMETER as u32 == Foundation::ERROR_INVALID_PARAMETER);
    };

    pub const INPUT_DEVICE: &str = "CONIN$";
    const OUTPUT_DEVICE: &str = "CONOUT$";

    /// Opens the console's input buffer or active screen buffer by name.
    /// For reading and writing: Microsoft's pages ask for the one for
    /// some calls and for the other for the rest.
    fn open(name: &str) -> io::Result<File> {
        File::options().read(true).write(true).open(name)
    }

    /// The outcome of a console function that returned `done`.
    fn check(done: windows_sys::core::BOOL) -> io::Result<()> {
        if done == 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    }

    pub fn open_device() -> io::Result<File> {
        open(INPUT_DEVICE)
    }

    pub fn open_input() -> io::Result<Input> {
        Ok(Input {
            console: open_device()?,
            translator: Translator::default(),
            records: vec![INPUT_RECORD::default(); RECORDS],
        })
    }

    /// How many records one read takes at most: a paste comes as one per
    /// UTF-16 unit.
    const RECORDS: usize = 1024;

    /// The console's input buffer, read as records.
    pub struct Input {
        console: File,
        translator: Translator,
        records: Vec<INPUT_RECORD>,
    }

    impl Input {
        pub fn wait(&self, timeout: Duration) -> io::Result<bool> {
            // INFINITE is the highest number, so the cap is one below.
            let millis = u32::try_from(timeout.as_millis()).unwrap_or(INFINITE);
            // SAFETY: the handle is open for as long as `self` lives.
            let waited = unsafe {
                WaitForSingleObject(self.console.as_raw_handle(), millis.min(INFINITE - 1))
            };
            match waited {
                WAIT_FAILED => Err(io::Error::last_os_error()),
                // The handle is signalled while there are unread records.
                waited => Ok(waited == WAIT_OBJECT_0),
            }
        }

        pub fn read(&mut self) -> io::Result<Vec<Output>> {
            // ReadConsoleInputW waits for a record when there is none,
            // and somebody else may have taken those `wait` saw.
            if self.unread()? == 0 {
                return Ok(Vec::new());
            }
            let mut read = 0;
            // SAFETY: the handle is open for as long as `self` lives, at
            // most RECORDS records, the length of `records`, are written
            // through the one pointer, and their count through the other.
            check(unsafe {
                ReadConsoleInputW(
                    self.console.as_raw_handle(),
                    self.records.as_mut_ptr(),
                    RECORDS as u32,
                    &mut read,
                )
            })?;
            let records: Vec<Record> = self.records[..read as usize].iter().map(record).collect();
            Ok(self.translator.feed(&records))
        }

        /// How many records there are to read.
        fn unread(&self) -> io::Result<u32> {
            let mut count = 0;
            // SAFETY: the handle is open for as long as `self` lives, and
            // one count is written through the pointer.
            check(unsafe {
                GetNumberOfConsoleInputEvents(self.console.as_raw_handle(), &mut count)
            })?;
            Ok(count)
        }
    }

    /// `record` in our own types.
    fn record(record: &INPUT_RECORD) -> Record {
        match u32::from(record.EventType) {
            KEY_EVENT => {
                // SAFETY: the event of a record of this type is a key's.
                let key = unsafe { record.Event.KeyEvent };
                Record::Key(Key {
                    down: key.bKeyDown != 0,
                    repeat: key.wRepeatCount,
                    // SAFETY: both members are plain numbers, and the
                    // wide functions write this one.
                    unit: unsafe { key.uChar.UnicodeChar },
                    virtual_key: key.wVirtualKeyCode,
                })
            }
            WINDOW_BUFFER_SIZE_EVENT => Record::Resize,
            _ => Record::Other,
        }
    }

    pub fn discard_input() -> io::Result<()> {
        let input = open_device()?;
        // SAFETY: the handle is open for as long as `input` lives.
        check(unsafe { FlushConsoleInputBuffer(input.as_raw_handle()) })
    }

    #[cfg(feature = "pty")]
    fn unsupported() -> io::Error {
        io::Error::new(
            io::ErrorKind::Unsupported,
            "a Windows console has no such thing",
        )
    }

    pub fn in_background() -> bool {
        false
    }

    pub fn size() -> io::Result<Size> {
        let output = open(OUTPUT_DEVICE)?;
        let mut info = CONSOLE_SCREEN_BUFFER_INFO::default();
        // SAFETY: the handle is open for as long as `output` lives, and
        // one `CONSOLE_SCREEN_BUFFER_INFO` is written through the pointer.
        check(unsafe { GetConsoleScreenBufferInfo(output.as_raw_handle(), &mut info) })?;
        // The first and the last cell shown, both included.
        let window = info.srWindow;
        let cells = |first: i16, last: i16| {
            u16::try_from(i32::from(last) - i32::from(first) + 1).map_err(io::Error::other)
        };
        Ok(Size {
            cols: cells(window.Left, window.Right)?,
            rows: cells(window.Top, window.Bottom)?,
        })
    }

    #[cfg(feature = "pty")]
    pub fn pty_line_discipline(
        _master: &dyn portable_pty::MasterPty,
    ) -> io::Result<super::LineDiscipline> {
        Err(unsupported())
    }

    #[cfg(feature = "pty")]
    pub fn pty_settings(_master: &dyn portable_pty::MasterPty) -> io::Result<String> {
        Err(unsupported())
    }

    #[cfg(feature = "pty")]
    pub fn set_pty_line_discipline(
        _master: &dyn portable_pty::MasterPty,
        _line: super::LineDiscipline,
    ) -> io::Result<()> {
        Err(unsupported())
    }

    #[cfg(feature = "pty")]
    pub fn pty_foreground_process_group(_master: &dyn portable_pty::MasterPty) -> io::Result<u32> {
        Err(unsupported())
    }

    impl Modal for File {
        fn mode(&self) -> io::Result<u32> {
            let mut mode = 0;
            // SAFETY: the handle is open for as long as the file lives,
            // and one mode is written through the pointer.
            check(unsafe { GetConsoleMode(self.as_raw_handle(), &mut mode) })?;
            Ok(mode)
        }

        fn set_mode(&self, mode: u32) -> io::Result<()> {
            // SAFETY: the handle is open for as long as the file lives.
            check(unsafe { SetConsoleMode(self.as_raw_handle(), mode) })
        }
    }

    pub fn unlocked_output() -> io::Result<File> {
        Ok(File::from(io::stdout().as_handle().try_clone_to_owned()?))
    }

    pub fn discard_untaken_output(_patience: Duration) {}

    pub fn wait_for_output() -> io::Result<()> {
        Err(io::ErrorKind::WouldBlock.into())
    }

    pub fn vt_console() -> bool {
        open(OUTPUT_DEVICE).and_then(Sequences::take).is_ok()
    }

    /// Standard output while it processes sequences. Here and not in the
    /// guard, since an interrupt comes on a thread of its own and ends
    /// the process without a drop.
    static OUTPUT: Mutex<Option<Sequences<File>>> = Mutex::new(None);

    pub fn take_output() -> io::Result<()> {
        let Ok(output) = unlocked_output() else {
            return Ok(());
        };
        if output.mode().is_err() {
            // Not a console: whoever reads it is given what is written.
            return Ok(());
        }
        // Without the handler only an interrupt leaves the mode.
        let _ = signals::handle_console_events();
        let mut held = OUTPUT.lock().unwrap_or_else(|e| e.into_inner());
        // An older one first, or its mode would be saved as the shell's.
        *held = None;
        *held = Some(Sequences::take(output)?);
        Ok(())
    }

    pub fn give_back_output() {
        OUTPUT.lock().unwrap_or_else(|e| e.into_inner()).take();
    }

    /// How much of a title is read, in UTF-16 units; the rest of a longer
    /// one is cut off.
    const TITLE: usize = 4096;

    pub fn console_title() -> Option<Vec<u16>> {
        let mut title = vec![0; TITLE];
        // SAFETY: at most TITLE units, the length of `title`, are written
        // through the pointer, a null at their end included.
        if unsafe { GetConsoleTitleW(title.as_mut_ptr(), TITLE as u32) } == 0 {
            // No console, or an empty title: nothing to put back.
            return None;
        }
        // Not the length returned, which may be that of the whole title.
        title.truncate(title.iter().position(|&unit| unit == 0)?);
        Some(title)
    }

    pub fn set_console_title(title: &[u16]) -> io::Result<()> {
        let title: Vec<u16> = title.iter().copied().chain([0]).collect();
        // SAFETY: `title` ends with a null and lives through the call.
        check(unsafe { SetConsoleTitleW(title.as_ptr()) })
    }

    pub type RawMode = console::RawMode<File>;

    pub fn raw_mode() -> io::Result<RawMode> {
        RawMode::take(open_device()?, open(OUTPUT_DEVICE)?)
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn keys_come_from_the_controlling_terminal_device_not_standard_input() {
        assert_eq!(input_device(), Path::new("/dev/tty"));
    }

    #[test]
    fn a_full_output_is_waited_for_until_somebody_reads_it() {
        use std::io::{Read, Write};
        use std::os::unix::net::UnixStream;

        let (mut reader, mut writer) = UnixStream::pair().unwrap();
        writer.set_nonblocking(true).unwrap();
        let takes_more =
            |writer: &UnixStream| imp::wait_writable(writer, Some(Duration::ZERO)).unwrap();
        assert!(takes_more(&writer));
        while writer.write(&[0; 1000]).is_ok() {}
        assert!(!takes_more(&writer));
        reader.set_nonblocking(true).unwrap();
        while reader.read(&mut [0; 1000]).is_ok() {}
        assert!(imp::wait_writable(&writer, None).unwrap());
    }

    #[test]
    fn what_nobody_takes_is_not_waited_for_for_ever() {
        use std::io::{Read, Write};
        use std::os::unix::net::UnixStream;
        use std::time::Instant;

        let (mut reader, mut writer) = UnixStream::pair().unwrap();
        let took = |writer: &UnixStream| {
            let start = Instant::now();
            imp::discard_untaken(writer, Duration::from_millis(200));
            start.elapsed()
        };
        writer.write_all(b"left").unwrap();
        // Where a socket says how much is untaken, as a terminal does.
        if cfg!(target_os = "linux") {
            assert!(took(&writer) >= Duration::from_millis(200));
        }
        reader.read_exact(&mut [0; 4]).unwrap();
        assert!(took(&writer) < Duration::from_millis(200));
    }

    /// As when the terminal is gone: nobody is to try again for ever.
    #[test]
    fn an_error_of_what_is_no_terminal_is_not_taken_for_the_background() {
        let (reader, _writer) = std::io::pipe().unwrap();
        let reader = File::from(std::os::fd::OwnedFd::from(reader));
        let error = io::Error::from_raw_os_error(libc::EIO);
        let error = imp::or_from_the_background(error, &reader);
        assert_eq!(error.raw_os_error(), Some(libc::EIO));
    }

    /// Programs that are started get the mask of the thread that starts them.
    #[test]
    fn a_read_leaves_the_signals_of_its_thread_as_they_were() {
        use std::io::Write;

        // SAFETY: an all-zero set is valid; it is overwritten.
        let blocked = || unsafe {
            let mut now: libc::sigset_t = std::mem::zeroed();
            libc::pthread_sigmask(libc::SIG_BLOCK, std::ptr::null(), &mut now);
            libc::sigismember(&now, libc::SIGTTIN) == 1
        };
        let (reader, mut writer) = std::io::pipe().unwrap();
        let mut device = InputDevice::from(File::from(std::os::fd::OwnedFd::from(reader)));
        writer.write_all(b"key").unwrap();
        assert!(!blocked());
        device.read().unwrap();
        assert!(!blocked(), "after a read");
        drop(writer);
        device.read().unwrap_err();
        assert!(!blocked(), "after the end");
    }
}
