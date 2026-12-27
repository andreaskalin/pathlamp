//! Standard output as every sequence for the terminal is written to it.
//!
//! `O_NONBLOCK` belongs to the open terminal, not to the program that sets
//! it: one that ends or crashes without taking it back leaves it to the shell
//! and to every program after it, and one that runs beside pathlamp may set it
//! at any time. A write then fails with `WouldBlock` once the terminal is
//! some kilobytes behind, in the middle of a sequence, where a blocking one
//! would wait. [`Patient`] waits instead, for frames, pictures and what gives
//! the terminal back alike, so that nobody else has to know. The flag stays as
//! it is: it is not pathlamp's.

use std::io::{self, StdoutLock, Write};

use pathlamp_platform::tty;

/// Standard output, locked.
pub(crate) fn stdout() -> Patient<StdoutLock<'static>> {
    Patient::new(io::stdout().lock())
}

/// Writes on `W`, which may be non-blocking, as if it were blocking.
pub(crate) struct Patient<W> {
    out: W,
    /// Waits until `out` may take more.
    wait: fn() -> io::Result<()>,
}

impl<W: Write> Patient<W> {
    pub(crate) fn new(out: W) -> Patient<W> {
        Patient {
            out,
            wait: tty::wait_for_output,
        }
    }

    /// What `write` gives once it does not say any more that it would
    /// block, which says too that it has taken nothing.
    fn until_taken<T>(&mut self, mut write: impl FnMut(&mut W) -> io::Result<T>) -> io::Result<T> {
        loop {
            match write(&mut self.out) {
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => (self.wait)()?,
                written => return written,
            }
        }
    }
}

impl<W: Write> Write for Patient<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.until_taken(|out| out.write(bytes))
    }

    fn flush(&mut self) -> io::Result<()> {
        self.until_taken(W::flush)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    thread_local! {
        /// How often a test has waited, and so made room.
        static WAITED: Cell<usize> = const { Cell::new(0) };
    }

    fn make_room() -> io::Result<()> {
        WAITED.set(WAITED.get() + 1);
        Ok(())
    }

    /// Takes three bytes, or a flush, and then nothing until it was waited
    /// for.
    #[derive(Default)]
    struct Narrow {
        taken: Vec<u8>,
        uses: usize,
    }

    impl Narrow {
        fn take(&mut self) -> io::Result<()> {
            if self.uses > WAITED.get() {
                return Err(io::ErrorKind::WouldBlock.into());
            }
            self.uses += 1;
            Ok(())
        }
    }

    impl Write for Narrow {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.take()?;
            let some = &bytes[..bytes.len().min(3)];
            self.taken.extend(some);
            Ok(some.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            self.take()
        }
    }

    #[test]
    fn what_a_terminal_would_not_take_yet_is_written_after_one_wait_each_time() {
        let mut out = Patient {
            out: Narrow::default(),
            wait: make_room,
        };
        out.write_all(b"\x1b_Gq=2,m=0\x1b\\").unwrap();
        out.flush().unwrap();
        assert_eq!(out.out.taken, b"\x1b_Gq=2,m=0\x1b\\");
        // Four pieces and the flush, the first of which had room.
        assert_eq!(WAITED.get(), 4);
    }

    #[test]
    fn a_wait_that_fails_is_the_failure_of_the_write() {
        let mut out = Patient {
            out: Narrow::default(),
            wait: || Err(io::Error::other("the terminal is gone")),
        };
        let failed = out.write_all(b"1234").unwrap_err();
        assert_eq!(failed.to_string(), "the terminal is gone");
    }
}
