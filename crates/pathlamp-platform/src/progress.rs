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

/// Looks at the process `pid`; `None` when there is none, or when the
/// system does not tell.
pub fn look(pid: u32) -> Option<Look> {
    imp::look(pid)
}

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

        fn look(&self) -> Look {
            look(self.0.id()).expect("the process is there, and the system tells")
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
