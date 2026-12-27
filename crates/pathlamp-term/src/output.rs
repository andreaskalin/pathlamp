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
//!
//! The end by a signal waits for a terminal that is slow, but not for one that
//! takes nothing ([`crate::lifecycle`]). So [`Patient`] counts what is taken
//! ([`times_taken`]), and writes only so much at once: a blocking write returns only
//! when all of it is taken.

use std::io::{self, StdoutLock, Write};
use std::sync::atomic::{AtomicU64, Ordering};

use pathlamp_platform::tty;

/// The most that is written at once. A terminal that takes 20 kB in a second
/// has taken it in less than half of one, well within the limit of the end;
/// and it is so much that a large picture does not take noticeably longer.
const AT_ONCE: usize = 8192;

static TIMES_TAKEN: AtomicU64 = AtomicU64::new(0);

/// How many times the terminal has taken something so far, on any thread.
pub(crate) fn times_taken() -> u64 {
    TIMES_TAKEN.load(Ordering::SeqCst)
}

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
                written => {
                    if written.is_ok() {
                        TIMES_TAKEN.fetch_add(1, Ordering::SeqCst);
                    }
                    return written;
                }
            }
        }
    }
}

impl<W: Write> Write for Patient<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let some = &bytes[..bytes.len().min(AT_ONCE)];
        self.until_taken(|out| out.write(some))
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

    /// Takes whatever it is given, and remembers how much that was.
    #[derive(Default)]
    struct Wide(Vec<usize>);

    impl Write for Wide {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0.push(bytes.len());
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn a_long_write_is_counted_as_it_goes_and_not_only_when_all_of_it_is_taken() {
        let before = times_taken();
        let mut out = Patient::new(Wide::default());
        out.write_all(&[b'x'; 20_000]).unwrap();
        assert_eq!(out.out.0, [8192, 8192, 3616]);
        // At least: other tests write too.
        assert!(times_taken() >= before + 3);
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
