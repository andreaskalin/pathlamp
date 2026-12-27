//! Whether another process gets any further: the time it has had on the
//! processor, and whether a child of it runs.
//!
//! One look costs a few small reads. Only Linux and macOS tell; there is
//! no look on other systems.

/// What [`look`] saw of a process.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Look {
    /// The work it has done until now.
    pub worked: Worked,
    /// Whether a child of it runs. One that has ended does not, also while
    /// the process has not asked for its exit status. A Linux without the
    /// list of children in `/proc` cannot tell, and then it is `true`.
    pub child_runs: bool,
}

/// The time on the processor that all threads of a process have had, in
/// units of the system's own: for comparing with an earlier one only. The
/// same twice means that the process did nothing in between.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Worked(pub [u64; 2]);

/// Looks at the process `pid`; `None` when there is none, when the system
/// does not tell, or when it has only just started and no time is counted
/// yet.
pub fn look(pid: u32) -> Option<Look> {
    imp::look(pid)
}

#[cfg(target_os = "linux")]
mod imp {
    use std::fs;
    use std::path::{Path, PathBuf};

    use super::{Look, Worked};

    /// The time is the sum over the threads of the process, in nanoseconds,
    /// and beside it the ticks of the whole process: they are too coarse
    /// for a git that works for some microseconds now and then, but count
    /// the threads that have ended too.
    pub fn look(pid: u32) -> Option<Look> {
        let process = PathBuf::from(format!("/proc/{pid}"));
        let mut nanoseconds = 0;
        let mut child_runs = false;
        for thread in fs::read_dir(process.join("task")).ok()?.flatten() {
            let thread = thread.path();
            nanoseconds += time_of(&thread).unwrap_or_default();
            child_runs = child_runs || has_running_child(&thread);
        }
        // A Linux that keeps no such account says 0 of every thread.
        (nanoseconds > 0).then_some(())?;
        let fields = stat(&process)?;
        let ticks = |at: usize| fields.get(at)?.parse::<u64>().ok();
        Some(Look {
            worked: Worked([nanoseconds, ticks(USER)? + ticks(SYSTEM)?]),
            child_runs,
        })
    }

    /// The time on the processor of a thread, by its directory.
    fn time_of(thread: &Path) -> Option<u64> {
        let text = fs::read_to_string(thread.join("schedstat")).ok()?;
        text.split(' ').next()?.parse().ok()
    }

    /// Whether a child that this thread started runs.
    fn has_running_child(thread: &Path) -> bool {
        match fs::read_to_string(thread.join("children")) {
            Ok(children) => children.split_ascii_whitespace().any(runs),
            // The thread is gone, or no thread has the list.
            Err(_) => !Path::new("/proc/thread-self/children").exists(),
        }
    }

    fn runs(pid: &str) -> bool {
        stat(&Path::new("/proc").join(pid))
            .is_some_and(|fields| !["Z", "X"].contains(&fields[STATE].as_str()))
    }

    /// Where [`stat`] has the state, and the ticks in the process's own
    /// code and in the system.
    const STATE: usize = 0;
    const USER: usize = 11;
    const SYSTEM: usize = 12;

    /// The fields of `stat` after the name of the program, the second,
    /// which may have spaces and need not be text; at least the state.
    fn stat(process: &Path) -> Option<Vec<String>> {
        let bytes = fs::read(process.join("stat")).ok()?;
        let text = String::from_utf8_lossy(&bytes);
        let (_, rest) = text.rsplit_once(") ")?;
        Some(rest.split(' ').map(str::to_owned).collect())
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use std::io;
    use std::mem::{MaybeUninit, size_of, size_of_val};

    use super::{Look, Worked};

    pub fn look(pid: u32) -> Option<Look> {
        // To the system 0 is the calling process, or the kernel.
        let pid = libc::pid_t::try_from(pid).ok().filter(|&pid| pid > 0)?;
        let mut usage = MaybeUninit::<libc::rusage_info_v0>::zeroed();
        // SAFETY: with this flavor the call writes one `rusage_info_v0`
        // through the pointer, whatever the type of the parameter says.
        let result =
            unsafe { libc::proc_pid_rusage(pid, libc::RUSAGE_INFO_V0, usage.as_mut_ptr().cast()) };
        if result != 0 {
            return None;
        }
        // SAFETY: plain numbers, which were zeroed and then written.
        let usage = unsafe { usage.assume_init() };
        Some(Look {
            worked: Worked([usage.ri_user_time, usage.ri_system_time]),
            child_runs: has_running_child(pid),
        })
    }

    /// Whether one of the first children of `pid` runs; git has few.
    fn has_running_child(pid: libc::pid_t) -> bool {
        let mut children = [0 as libc::pid_t; 256];
        // SAFETY: the call writes at most the given number of bytes.
        let _ = unsafe {
            libc::proc_listchildpids(
                pid,
                children.as_mut_ptr().cast(),
                size_of_val(&children) as libc::c_int,
            )
        };
        // What was not written stays 0.
        children.into_iter().filter(|&child| child > 0).any(runs)
    }

    fn runs(pid: libc::pid_t) -> bool {
        let mut info = MaybeUninit::<libc::proc_bsdinfo>::zeroed();
        let size = size_of::<libc::proc_bsdinfo>() as libc::c_int;
        // SAFETY: the call writes at most `size` bytes through the pointer.
        let written = unsafe {
            libc::proc_pidinfo(
                pid,
                libc::PROC_PIDTBSDINFO,
                0,
                info.as_mut_ptr().cast(),
                size,
            )
        };
        if written != size {
            // One that has ended is not found; one of another user is
            // there, and may not be looked at.
            return io::Error::last_os_error().raw_os_error() == Some(libc::EPERM);
        }
        // SAFETY: plain numbers and bytes, which were written whole.
        unsafe { info.assume_init() }.pbi_status != libc::SZOMB
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
mod imp {
    pub fn look(_pid: u32) -> Option<super::Look> {
        None
    }
}

#[cfg(all(test, any(target_os = "linux", target_os = "macos")))]
mod tests {
    use std::process::{Child, Command};
    use std::time::{Duration, Instant};

    use super::*;

    /// `sh` running a script, ended when dropped.
    struct Script(Child);

    impl Script {
        fn start(script: &str) -> Script {
            Script(
                Command::new("/bin/sh")
                    .args(["-c", script])
                    .spawn()
                    .unwrap(),
            )
        }

        /// Looks as soon as there is something to see.
        #[track_caller]
        fn look(&self) -> Look {
            let give_up = Instant::now() + Duration::from_secs(20);
            loop {
                if let Some(look) = look(self.0.id()) {
                    return look;
                }
                assert!(Instant::now() < give_up, "nothing to see");
                std::thread::sleep(Duration::from_millis(5));
            }
        }

        /// Looks until `wanted` holds of a look and the one before it.
        #[track_caller]
        fn wait_until(&self, what: &str, wanted: impl Fn(Look, Look) -> bool) {
            let give_up = Instant::now() + Duration::from_secs(20);
            let mut before = self.look();
            loop {
                std::thread::sleep(Duration::from_millis(100));
                let now = self.look();
                if wanted(before, now) {
                    return;
                }
                assert!(Instant::now() < give_up, "never {what}: {now:?}");
                before = now;
            }
        }
    }

    impl Drop for Script {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    #[test]
    fn a_process_that_sleeps_does_not_work_and_has_no_child() {
        let script = Script::start("exec sleep 60");
        script.wait_until("at rest", |before, now| {
            before.worked == now.worked && !now.child_runs
        });
    }

    #[test]
    fn a_process_that_is_busy_works() {
        let script = Script::start("while :; do :; done");
        script.wait_until("at work", |before, now| before.worked != now.worked);
    }

    #[test]
    fn a_child_runs_until_it_has_ended_also_when_nobody_asks_for_its_status() {
        let script = Script::start("sleep 3 & exec sleep 60");
        script.wait_until("with a child", |_, now| now.child_runs);
        script.wait_until("without a child", |_, now| !now.child_runs);
    }

    #[test]
    fn there_is_nothing_to_see_of_a_process_that_is_gone() {
        let mut script = Script::start("exit 0");
        script.0.wait().unwrap();
        assert_eq!(look(script.0.id()), None);
        assert_eq!(look(0), None);
        assert_eq!(look(u32::MAX), None);
    }
}
