//! The terminal this process runs in: its size, and raw input.
//!
//! On Windows none of this exists yet; every function returns an
//! [`io::ErrorKind::Unsupported`] error.

use std::fs::File;
use std::io;
use std::path::Path;

/// A terminal size in character cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size {
    pub cols: u16,
    pub rows: u16,
}

/// The size of the terminal on standard output, as the kernel reports
/// it now. An error when standard output is not a terminal.
pub fn size() -> io::Result<Size> {
    imp::size()
}

/// Where keys come from: the controlling terminal device (`/dev/tty` on
/// Unix, `CONIN$` on Windows), never standard input. Standard input is
/// reserved for a document piped in, so keys must keep working when it
/// is a pipe or a file. `pathlamp-term` reads its events from exactly
/// this device.
pub fn input_device() -> &'static Path {
    imp::INPUT_DEVICE.as_ref()
}

/// Opens [`input_device`] for reading the bytes the terminal sends.
/// Unsupported on Windows, where the console delivers input records,
/// not bytes.
pub fn open_input() -> io::Result<File> {
    imp::open_input()
}

/// Discards whatever the controlling terminal has received and nobody
/// has read yet (`tcflush` with `TCIFLUSH`), so that it does not reach
/// the next program to read the terminal.
pub fn discard_input() -> io::Result<()> {
    imp::discard_input()
}

/// Waits at most `timeout` for `file` to have something to read, or to
/// have reached its end or failed, so that a read would not block;
/// `true` when it has. A thread that must stop reading on request
/// waits here rather than in a read, which nothing interrupts. Works
/// on a terminal on every Unix, macOS included. On macOS only, an error
/// for a descriptor numbered `FD_SETSIZE` (1024) or higher.
pub fn wait_readable(file: &File, timeout: std::time::Duration) -> io::Result<bool> {
    imp::wait_readable(file, timeout)
}

/// Puts the terminal on standard input into raw mode: no line
/// buffering, no echo, no signal keys, no output processing. The
/// previous mode is restored when the guard is dropped.
pub fn raw_mode() -> io::Result<RawMode> {
    imp::raw_mode().map(|restore| RawMode {
        _restore_on_drop: restore,
    })
}

/// Raw mode on standard input, until dropped.
pub struct RawMode {
    _restore_on_drop: imp::RawMode,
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
    use std::io;
    use std::mem::MaybeUninit;
    use std::os::fd::AsRawFd;

    use super::Size;

    pub const INPUT_DEVICE: &str = "/dev/tty";

    pub fn open_input() -> io::Result<File> {
        File::open(INPUT_DEVICE)
    }

    /// With `poll`, which has no limit on the descriptor's number (a
    /// raised open-files limit can put the terminal above `FD_SETSIZE`,
    /// where `select` fails). Not on macOS: see the other definition.
    #[cfg(not(target_os = "macos"))]
    pub fn wait_readable(file: &File, timeout: std::time::Duration) -> io::Result<bool> {
        let mut poll = libc::pollfd {
            fd: file.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        let millis = libc::c_int::try_from(timeout.as_millis()).unwrap_or(libc::c_int::MAX);
        // SAFETY: poll reads and writes one `pollfd` through the pointer;
        // the descriptor is open for as long as `file` lives.
        let ready = unsafe { libc::poll(&mut poll, 1, millis) };
        match ready {
            -1 => Err(io::Error::last_os_error()),
            0 => Ok(false),
            // Readable, at its end (POLLHUP) or failed (POLLERR,
            // POLLNVAL): a read would not block either way.
            _ => Ok(poll.revents != 0),
        }
    }

    /// With `select`, not `poll`, on macOS only: its `poll` does not
    /// support devices (poll(2), BUGS) and answers `POLLNVAL` for a
    /// terminal at once, so a reader would block in its read after all.
    /// The price is an error for a descriptor at or above `FD_SETSIZE`.
    #[cfg(target_os = "macos")]
    pub fn wait_readable(file: &File, timeout: std::time::Duration) -> io::Result<bool> {
        let fd = file.as_raw_fd();
        if usize::try_from(fd).map_or(true, |fd| fd >= libc::FD_SETSIZE) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "the descriptor is beyond what select can wait for",
            ));
        }
        let mut readable = MaybeUninit::<libc::fd_set>::zeroed();
        // SAFETY: FD_ZERO and FD_SET write within the one `fd_set`, and
        // `fd` is below FD_SETSIZE.
        let mut readable = unsafe {
            libc::FD_ZERO(readable.as_mut_ptr());
            libc::FD_SET(fd, readable.as_mut_ptr());
            readable.assume_init()
        };
        // Cast to the types the system has (`time_t` and `suseconds_t`
        // differ in width between systems): the seconds are capped to
        // fit 32 bits, the microseconds are under a million.
        let mut time = libc::timeval {
            tv_sec: timeout.as_secs().min(i32::MAX as u64) as _,
            tv_usec: timeout.subsec_micros() as _,
        };
        // SAFETY: select reads and writes the one `fd_set` and the
        // `timeval` through the pointers, the other sets are null; the
        // descriptor is open for as long as `file` lives.
        let ready = unsafe {
            libc::select(
                fd + 1,
                &mut readable,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                &mut time,
            )
        };
        match ready {
            -1 => Err(io::Error::last_os_error()),
            0 => Ok(false),
            // Readable, at its end or failed: a read would not block
            // either way.
            _ => Ok(true),
        }
    }

    pub fn discard_input() -> io::Result<()> {
        let device = open_input()?;
        // SAFETY: tcflush has no memory-safety preconditions; the
        // descriptor is open for as long as `device` lives.
        check(unsafe { libc::tcflush(device.as_raw_fd(), libc::TCIFLUSH) })
    }

    fn check(result: libc::c_int) -> io::Result<()> {
        if result == -1 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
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

    #[cfg(feature = "pty")]
    fn termios(fd: libc::c_int) -> io::Result<libc::termios> {
        let mut termios = MaybeUninit::<libc::termios>::zeroed();
        // SAFETY: tcgetattr writes one `termios` through the pointer.
        check(unsafe { libc::tcgetattr(fd, termios.as_mut_ptr()) })?;
        // SAFETY: zeroed is a valid `termios`, and tcgetattr succeeded.
        Ok(unsafe { termios.assume_init() })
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
        // SAFETY: `termios` is a valid, initialised `termios`.
        check(unsafe { libc::tcsetattr(fd, libc::TCSANOW, &termios) })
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

    pub struct RawMode(libc::termios);

    pub fn raw_mode() -> io::Result<RawMode> {
        let mut saved = MaybeUninit::<libc::termios>::zeroed();
        // SAFETY: tcgetattr writes one `termios` through the pointer.
        check(unsafe { libc::tcgetattr(libc::STDIN_FILENO, saved.as_mut_ptr()) })?;
        // SAFETY: zeroed is a valid `termios`, and tcgetattr succeeded.
        let saved = unsafe { saved.assume_init() };
        let mut raw = saved;
        // SAFETY: cfmakeraw only modifies the struct it is given.
        unsafe { libc::cfmakeraw(&mut raw) };
        // SAFETY: `raw` is a valid, initialised `termios`.
        check(unsafe { libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, &raw) })?;
        Ok(RawMode(saved))
    }

    impl Drop for RawMode {
        fn drop(&mut self) {
            // SAFETY: `self.0` is the `termios` read at construction.
            // A failure leaves nothing better to do while dropping.
            unsafe { libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, &self.0) };
        }
    }
}

#[cfg(windows)]
mod imp {
    use std::convert::Infallible;
    use std::io;

    use super::Size;

    pub const INPUT_DEVICE: &str = "CONIN$";

    pub fn open_input() -> io::Result<std::fs::File> {
        Err(unsupported())
    }

    pub fn discard_input() -> io::Result<()> {
        Err(unsupported())
    }

    pub fn wait_readable(_file: &std::fs::File, _timeout: std::time::Duration) -> io::Result<bool> {
        Err(unsupported())
    }

    fn unsupported() -> io::Error {
        io::Error::new(
            io::ErrorKind::Unsupported,
            "terminal control is not supported on Windows yet",
        )
    }

    pub fn size() -> io::Result<Size> {
        Err(unsupported())
    }

    #[cfg(feature = "pty")]
    pub fn pty_line_discipline(
        _master: &dyn portable_pty::MasterPty,
    ) -> io::Result<super::LineDiscipline> {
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

    pub struct RawMode {
        _never: Infallible,
    }

    pub fn raw_mode() -> io::Result<RawMode> {
        Err(unsupported())
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn keys_come_from_the_controlling_terminal_device_not_standard_input() {
        assert_eq!(input_device(), Path::new("/dev/tty"));
    }
}
