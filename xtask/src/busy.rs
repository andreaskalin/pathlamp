//! Retrying a start that fails with `ExecutableFileBusy`.
//!
//! A test writes a script and runs it at once. If another thread of the
//! same process forks between the script's open and close, the child
//! holds the write handle until it execs, and the start fails with
//! "Text file busy". The handle is gone a moment later, so a few more
//! tries succeed.

use std::io;
use std::time::Duration;

const RETRIES: u32 = 20;
const PAUSE: Duration = Duration::from_millis(5);

/// `start()`, tried again while it fails with `ExecutableFileBusy`, up
/// to `RETRIES` more times; any other result is returned as it is.
pub fn retry_busy<T>(mut start: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    let mut tries = 0;
    loop {
        match start() {
            Err(error) if error.kind() == io::ErrorKind::ExecutableFileBusy && tries < RETRIES => {
                tries += 1;
                std::thread::sleep(PAUSE);
            }
            other => return other,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn busy() -> io::Error {
        io::Error::from(io::ErrorKind::ExecutableFileBusy)
    }

    #[test]
    fn a_start_that_is_busy_twice_and_then_works_succeeds() {
        let mut calls = 0;
        let result = retry_busy(|| {
            calls += 1;
            if calls <= 2 { Err(busy()) } else { Ok(calls) }
        });
        assert_eq!(result.unwrap(), 3);
    }

    #[test]
    fn a_start_that_is_always_busy_gives_up_with_the_error() {
        let mut calls = 0;
        let result: io::Result<()> = retry_busy(|| {
            calls += 1;
            Err(busy())
        });
        assert_eq!(
            result.unwrap_err().kind(),
            io::ErrorKind::ExecutableFileBusy
        );
        assert_eq!(calls, RETRIES + 1);
    }

    #[test]
    fn another_error_is_returned_at_once() {
        let mut calls = 0;
        let result: io::Result<()> = retry_busy(|| {
            calls += 1;
            Err(io::Error::from(io::ErrorKind::NotFound))
        });
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::NotFound);
        assert_eq!(calls, 1);
    }
}
