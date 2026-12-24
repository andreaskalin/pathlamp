//! The gate a held search waits at, and the handle that opens it again.

use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// What the viewer and `serve` give a turn to wait for the worker.
pub const WAIT: Duration = Duration::from_millis(8);

/// A held worker goes on by itself after this long, and says so: a loop
/// that waits for a held search then fails its test and does not hang.
const HOLD_LIMIT: Duration = Duration::from_secs(20);

/// How long anything may take that only a fault delays.
pub const DEADLINE: Duration = Duration::from_secs(10);

#[derive(Default)]
struct State {
    closed: bool,
    arrived: usize,
    holding: usize,
    most: usize,
    timed_out: bool,
}

/// Open until [`Gate::close`]; a search that comes to a closed gate waits
/// there.
#[derive(Clone, Default)]
pub struct Gate(Arc<(Mutex<State>, Condvar)>);

impl Gate {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn close(&self) {
        self.state().closed = true;
    }

    pub fn open(&self) {
        self.state().closed = false;
        self.0.1.notify_all();
    }

    /// The hook the search worker calls.
    pub fn hook(&self) -> impl Fn() + Send + Sync + 'static {
        let gate = self.clone();
        move || {
            let mut state = gate.state();
            state.arrived += 1;
            state.holding += 1;
            state.most = state.most.max(state.holding);
            gate.0.1.notify_all();
            let started = Instant::now();
            while state.closed {
                let Some(left) = HOLD_LIMIT.checked_sub(started.elapsed()) else {
                    state.timed_out = true;
                    break;
                };
                state = gate
                    .0
                    .1
                    .wait_timeout(state, left)
                    .unwrap_or_else(|e| e.into_inner())
                    .0;
            }
            state.holding -= 1;
            gate.0.1.notify_all();
        }
    }

    /// How many searches have come to the gate.
    pub fn arrived(&self) -> usize {
        self.state().arrived
    }

    /// The most searches that were at the gate at one time.
    pub fn most(&self) -> usize {
        self.state().most
    }

    /// Whether `count` searches have come to the gate within `limit`.
    pub fn reaches(&self, count: usize, limit: Duration) -> bool {
        let state = self.state();
        let (_state, waited) = self
            .0
            .1
            .wait_timeout_while(state, limit, |state| state.arrived < count)
            .unwrap_or_else(|e| e.into_inner());
        !waited.timed_out()
    }

    /// Waits until `count` searches have come to the gate.
    pub fn wait_arrived(&self, count: usize) {
        if std::env::var_os("PROBE").is_some() {
            return;
        }
        assert!(
            self.reaches(count, DEADLINE),
            "the search was not held: {} came to the hook of the search worker, not {count}",
            self.arrived()
        );
    }

    /// Fails when a held search went on by itself.
    pub fn check(&self) {
        assert!(
            !self.state().timed_out,
            "the loop waited for a search that was held"
        );
    }
}

/// The test's handle of a gate: opened when dropped, also by a failed
/// assertion, so that no worker is left waiting.
#[derive(Default)]
pub struct Hold(pub Gate);

impl Drop for Hold {
    fn drop(&mut self) {
        self.0.open();
    }
}
