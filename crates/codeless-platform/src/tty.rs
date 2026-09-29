//! The terminal this process runs in: its size, and raw input.
//!
//! On Windows none of this exists yet; every function returns an
//! [`io::ErrorKind::Unsupported`] error.

use std::io;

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

#[cfg(unix)]
mod imp {
    use std::io;
    use std::mem::MaybeUninit;

    use super::Size;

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

    fn unsupported() -> io::Error {
        io::Error::new(
            io::ErrorKind::Unsupported,
            "terminal control is not supported on Windows yet",
        )
    }

    pub fn size() -> io::Result<Size> {
        Err(unsupported())
    }

    pub struct RawMode {
        _never: Infallible,
    }

    pub fn raw_mode() -> io::Result<RawMode> {
        Err(unsupported())
    }
}
