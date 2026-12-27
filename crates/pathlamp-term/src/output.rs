//! Standard output as every sequence for the terminal is written to it.

use std::io::{self, StdoutLock, Write};

use pathlamp_platform::tty;

/// Standard output, locked.
pub(crate) fn stdout() -> Patient<StdoutLock<'static>> {
    Patient::new(io::stdout().lock())
}

/// A terminal that takes everything, as a blocking one does.
pub(crate) struct Patient<W> {
    out: W,
    /// Waits until `out` may take more.
    #[allow(dead_code)]
    wait: fn() -> io::Result<()>,
}

impl<W: Write> Patient<W> {
    pub(crate) fn new(out: W) -> Patient<W> {
        Patient {
            out,
            wait: tty::wait_for_output,
        }
    }
}

impl<W: Write> Write for Patient<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.out.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.out.flush()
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
