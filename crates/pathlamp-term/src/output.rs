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
//! ([`times_taken`]), and hands on only so much at once, after a wait for room:
//! a blocking write returns only when all of it is taken, and on Linux maybe
//! long after that ([`tty::wait_for_output`]).

use std::io::{self, StdoutLock, Write};
use std::sync::atomic::{AtomicU64, Ordering};

use pathlamp_platform::{signals, tty};

/// The most that is handed on at once. Linux says that a pseudo-terminal has
/// room again each time about twice as much was read: at 960 bytes in a
/// second (a serial line of 9600 baud) every 1.1 seconds, within the 1.5 of
/// the end's limit. A terminal that takes less than about 700 bytes in a
/// second counts as one that takes nothing.
///
/// Where the limit is for all of the end, smaller pieces would bring nothing.
const AT_ONCE: usize = if signals::END_LIMIT.begins_again {
    512
} else {
    8192
};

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
    /// How much was written since the last flush, which `out` may still have
    /// in a buffer of its own.
    unflushed: usize,
    /// Whether there was room for that, and what is to follow it up to
    /// [`AT_ONCE`].
    has_room: bool,
}

impl<W: Write> Patient<W> {
    pub(crate) fn new(out: W) -> Patient<W> {
        Patient {
            out,
            wait: tty::wait_for_output,
            unflushed: 0,
            has_room: false,
        }
    }

    /// Does not ask for room before the first write: a terminal that says it
    /// has none may still take something short.
    pub(crate) fn without_asking(out: W) -> Patient<W> {
        Patient {
            has_room: true,
            ..Patient::new(out)
        }
    }

    /// Waits until the next of `bytes` can be written without a wait. It
    /// does so before the first of what is flushed together, so that nothing
    /// of that is in a buffer meanwhile, where nobody could take it back.
    pub(crate) fn make_room(&mut self, bytes: &[u8]) -> io::Result<()> {
        if self.unflushed + bytes.len().min(AT_ONCE) > AT_ONCE {
            self.flush()?;
        }
        if !self.has_room {
            // If it cannot wait, the write does.
            let _ = (self.wait)();
            self.has_room = true;
        }
        Ok(())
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
        self.make_room(bytes)?;
        let some = &bytes[..bytes.len().min(AT_ONCE)];
        let written = self.until_taken(|out| out.write(some))?;
        self.unflushed += written;
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.until_taken(W::flush)?;
        self.unflushed = 0;
        self.has_room = false;
        Ok(())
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
            unflushed: 0,
            has_room: false,
        };
        out.write_all(b"\x1b_Gq=2,m=0\x1b\\").unwrap();
        out.flush().unwrap();
        assert_eq!(out.out.taken, b"\x1b_Gq=2,m=0\x1b\\");
        // Four pieces and the flush, the first of which had room.
        assert_eq!(WAITED.get(), 4);
    }

    /// Keeps whatever it is given until the flush, and remembers how much
    /// each flush had.
    #[derive(Default)]
    struct Wide {
        kept: usize,
        flushed: Vec<usize>,
    }

    impl Write for Wide {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.kept += bytes.len();
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            self.flushed.push(std::mem::take(&mut self.kept));
            Ok(())
        }
    }

    #[test]
    fn a_long_write_is_counted_as_it_goes_and_not_only_when_all_of_it_is_taken() {
        let before = times_taken();
        let mut out = Patient {
            out: Wide::default(),
            wait: make_room,
            unflushed: 0,
            has_room: false,
        };
        out.write_all(&[b'x'; 2 * AT_ONCE + 7]).unwrap();
        out.flush().unwrap();
        assert_eq!(out.out.flushed, [AT_ONCE, AT_ONCE, 7]);
        // Each after a wait for room.
        assert_eq!(WAITED.get(), 3);
        // At least: other tests write too.
        assert!(times_taken() >= before + 3);
    }

    #[test]
    fn many_short_writes_are_handed_on_together_but_never_too_many() {
        let mut out = Patient {
            out: Wide::default(),
            wait: make_room,
            unflushed: 0,
            has_room: false,
        };
        for _ in 0..AT_ONCE {
            out.write_all(b"123").unwrap();
        }
        out.flush().unwrap();
        assert_eq!(out.out.flushed.iter().sum::<usize>(), 3 * AT_ONCE);
        assert!(out.out.flushed.iter().all(|&n| n <= AT_ONCE));
        assert_eq!(out.out.flushed.len(), 4);
    }

    #[test]
    fn a_wait_that_fails_is_the_failure_of_the_write() {
        let mut out = Patient {
            out: Narrow::default(),
            wait: || Err(io::Error::other("the terminal is gone")),
            unflushed: 0,
            has_room: false,
        };
        let failed = out.write_all(b"1234").unwrap_err();
        assert_eq!(failed.to_string(), "the terminal is gone");
    }

    #[test]
    fn without_asking_the_first_write_waits_for_no_room() {
        let mut out = Patient::without_asking(Narrow::default());
        out.wait = make_room;
        assert_eq!(out.write(b"ab").unwrap(), 2);
        assert_eq!(WAITED.get(), 0);
    }

    /// A terminal that is gone is not one to wait for.
    #[test]
    fn a_write_that_fails_for_another_reason_than_to_block_fails_at_once() {
        struct Gone;
        impl Write for Gone {
            fn write(&mut self, _: &[u8]) -> io::Result<usize> {
                Err(io::ErrorKind::BrokenPipe.into())
            }

            fn flush(&mut self) -> io::Result<()> {
                Err(io::ErrorKind::BrokenPipe.into())
            }
        }
        // A wait would be asked for only to try again.
        fn no_wait() -> io::Result<()> {
            Err(io::ErrorKind::Unsupported.into())
        }
        let mut out = Patient::without_asking(Gone);
        out.wait = no_wait;
        let failed = out.write(b"ab").unwrap_err();
        assert_eq!(failed.kind(), io::ErrorKind::BrokenPipe);
        let failed = out.flush().unwrap_err();
        assert_eq!(failed.kind(), io::ErrorKind::BrokenPipe);
    }
}
