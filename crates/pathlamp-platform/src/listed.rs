//! The programs that end when pathlamp ends: the list of their process
//! groups, for [`spawn::run_listed`](crate::spawn::run_listed) and
//! [`spawn::end_listed`](crate::spawn::end_listed).
//!
//! A program is on the list from its start until its exit status is asked
//! for, both under the lock of the list: until then its number is no other
//! program's, so that a signal reaches nobody else.

use std::io;
use std::process::Child;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, TryLockError};
use std::time::{Duration, Instant};

use crate::signals::{Signal, send, send_to_group};

/// How long the end of pathlamp waits for a program that is starting. That
/// takes some milliseconds, but nobody knows of what disk it is read.
const PATIENCE: Duration = Duration::from_millis(500);

/// The list, and whether pathlamp is ending.
#[derive(Debug)]
pub(crate) struct Listed {
    ending: AtomicBool,
    groups: Mutex<Vec<u32>>,
}

impl Listed {
    pub(crate) const fn new() -> Listed {
        Listed {
            ending: AtomicBool::new(false),
            groups: Mutex::new(Vec::new()),
        }
    }

    /// Puts the program that `start` starts on the list, by the group that
    /// `group` says it leads; `None`, without a start, once pathlamp is
    /// ending.
    pub(crate) fn start<T, E>(
        &self,
        start: impl FnOnce() -> Result<T, E>,
        group: impl FnOnce(&T) -> Option<u32>,
    ) -> Option<Result<T, E>> {
        let mut groups = self.lock();
        if self.is_ending() {
            return None;
        }
        let started = start();
        if let Some(group) = started.as_ref().ok().and_then(group) {
            groups.push(group);
            // The end has not waited for this start.
            if self.is_ending() {
                end_group(group);
            }
        }
        Some(started)
    }

    /// Whether the program `child`, which leads `group`, has ended; its
    /// result is kept in `child`, and it is taken off the list. Never once
    /// pathlamp is ending.
    pub(crate) fn has_ended(&self, child: &mut Child, group: Option<u32>) -> io::Result<bool> {
        let mut groups = self.lock();
        if self.is_ending() || child.try_wait()?.is_none() {
            return Ok(false);
        }
        groups.retain(|&listed| Some(listed) != group);
        Ok(true)
    }

    /// Ends every program on the list, and has no other one start.
    pub(crate) fn end(&self) {
        self.ending.store(true, Ordering::SeqCst);
        // Also when another thread is at it: its signals are sent then.
        let Some(groups) = self.lock_soon() else {
            return;
        };
        groups.iter().copied().for_each(end_group);
    }

    fn is_ending(&self) -> bool {
        self.ending.load(Ordering::SeqCst)
    }

    fn lock(&self) -> MutexGuard<'_, Vec<u32>> {
        self.groups.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The lock, if it comes free within [`PATIENCE`].
    fn lock_soon(&self) -> Option<MutexGuard<'_, Vec<u32>>> {
        let give_up = Instant::now() + PATIENCE;
        loop {
            match self.groups.try_lock() {
                Ok(groups) => return Some(groups),
                Err(TryLockError::Poisoned(poisoned)) => return Some(poisoned.into_inner()),
                Err(TryLockError::WouldBlock) if Instant::now() >= give_up => return None,
                Err(TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(1)),
            }
        }
    }

    /// The groups on the list.
    #[cfg(all(test, unix))]
    pub(crate) fn groups(&self) -> Vec<u32> {
        self.lock().clone()
    }
}

/// Asks everything in `group` to end, and insists with the program that
/// leads it. There is nobody to tell of a failure.
fn end_group(group: u32) {
    let _ = send_to_group(group, Signal::Term);
    let _ = send(group, Signal::Kill);
}
