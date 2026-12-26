// The time a piece of work takes of the CPU, for the timing tests whose
// work is all on the thread that does them. No crate has this file as
// part of it: a test takes it in with `#[path]`.
//
// Fastest-of-several in turns (`in_turns.rs`) is not enough under a
// steady load: a short run often fits in the slice of the CPU it gets and
// a long one never does, so wall time shows a long run many times too
// slow however often it is made. The CPU time of the thread leaves out
// the waiting.
//
// Linux has it in `/proc/thread-self/schedstat`, read with no dependency
// and no `cfg`. Where that cannot be read (macOS, Windows) the time is
// wall time, as the standard library has no clock of a thread's CPU time.
// Not for work that waits for another thread or a process: its time, and
// the waiting, would not be counted.

use std::time::{Duration, Instant};

/// How long this thread has run on a CPU, where the system says so.
fn on_cpu() -> Option<Duration> {
    // The kernel counts a running thread's time at its ticks only; giving
    // up the CPU makes it count up to now.
    std::thread::yield_now();
    let stat = std::fs::read_to_string("/proc/thread-self/schedstat").ok()?;
    let nanos = stat.split_whitespace().next()?.parse().ok()?;
    // A kernel that does not count says 0 always.
    (nanos > 0).then(|| Duration::from_nanos(nanos))
}

/// What `work` returns, and the time it took: this thread's time on the
/// CPU, else the time passed.
pub fn thread_time<T>(work: impl FnOnce() -> T) -> (T, Duration) {
    let before = on_cpu();
    let started = Instant::now();
    let done = work();
    let wall = started.elapsed();
    let took = match (before, on_cpu()) {
        (Some(before), Some(after)) => after.saturating_sub(before),
        _ => wall,
    };
    (done, took)
}
