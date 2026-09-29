//! Signals: sending one to a process, and receiving them in this one.
//!
//! On Windows none of this exists; every function returns an
//! [`io::ErrorKind::Unsupported`] error.

use std::io;

/// The signals codeless sends or handles, named without the `SIG`
/// prefix and without leaking platform numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Signal {
    /// `SIGHUP`: the terminal went away.
    Hup,
    /// `SIGINT`: interrupt.
    Int,
    /// `SIGTERM`: please terminate.
    Term,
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

/// Starts receiving `signals` in this process. Until the listener is
/// dropped they no longer have their default effect; they are queued
/// for [`Listener`] instead.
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

/// Stops this process the way the default `SIGTSTP` action would, even
/// while a [`Listener`] handles `SIGTSTP`. Returns once the process is
/// continued (`SIGCONT`).
pub fn stop_self() -> io::Result<()> {
    imp::stop_self()
}

/// Blocks until the child process `pid` is stopped (by `SIGSTOP`,
/// `SIGTSTP` or [`stop_self`]). `pid` must be a child of this process.
/// The stop is only observed, not consumed: waiting for the child's
/// exit later works as usual.
pub fn wait_until_stopped(pid: u32) -> io::Result<()> {
    imp::wait_until_stopped(pid)
}

#[cfg(unix)]
mod imp {
    use std::io;

    use signal_hook::consts::signal::{SIGCONT, SIGHUP, SIGINT, SIGTERM, SIGTSTP, SIGWINCH};
    use signal_hook::iterator::Signals;

    use super::Signal;

    fn number(signal: Signal) -> libc::c_int {
        match signal {
            Signal::Hup => SIGHUP,
            Signal::Int => SIGINT,
            Signal::Term => SIGTERM,
            Signal::Tstp => SIGTSTP,
            Signal::Cont => SIGCONT,
            Signal::Winch => SIGWINCH,
        }
    }

    fn signal(number: libc::c_int) -> Option<Signal> {
        [
            Signal::Hup,
            Signal::Int,
            Signal::Term,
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

    pub struct Listener(Signals);

    pub fn listen(signals: &[Signal]) -> io::Result<Listener> {
        Signals::new(signals.iter().map(|&s| number(s))).map(Listener)
    }

    impl Listener {
        pub fn next(&mut self) -> Option<Signal> {
            self.0.forever().find_map(signal)
        }
    }

    pub fn stop_self() -> io::Result<()> {
        signal_hook::low_level::emulate_default_handler(SIGTSTP)
    }

    pub fn wait_until_stopped(pid: u32) -> io::Result<()> {
        let pid = libc::id_t::try_from(pid)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "process id out of range"))?;
        loop {
            let mut info = std::mem::MaybeUninit::<libc::siginfo_t>::zeroed();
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
    use std::convert::Infallible;
    use std::io;

    use super::Signal;

    fn unsupported() -> io::Error {
        io::Error::new(
            io::ErrorKind::Unsupported,
            "signals are not supported on Windows",
        )
    }

    /// Never reached: no signal arrives on Windows. A generic failure.
    pub fn exit_status(_signal: Signal) -> i32 {
        1
    }

    pub fn send(_pid: u32, _signal: Signal) -> io::Result<()> {
        Err(unsupported())
    }

    pub struct Listener(Infallible);

    pub fn listen(_signals: &[Signal]) -> io::Result<Listener> {
        Err(unsupported())
    }

    impl Listener {
        pub fn next(&mut self) -> Option<Signal> {
            match self.0 {}
        }
    }

    pub fn stop_self() -> io::Result<()> {
        Err(unsupported())
    }

    pub fn wait_until_stopped(_pid: u32) -> io::Result<()> {
        Err(unsupported())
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
    #[cfg_attr(windows, ignore = "signals are unsupported on Windows")]
    fn the_exit_status_for_a_signal_is_128_plus_its_number() {
        assert_eq!(Signal::Hup.exit_status(), 129);
        assert_eq!(Signal::Int.exit_status(), 130);
        assert_eq!(Signal::Term.exit_status(), 143);
    }

    #[test]
    fn process_id_zero_is_refused_rather_than_signalling_the_whole_group() {
        let error = send(0, Signal::Cont).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput);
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
