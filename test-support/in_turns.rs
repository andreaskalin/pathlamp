// Timing in turns, for the tests that put a bound on a time. No crate
// has this file as part of it: a test takes it in with `#[path]`, so it
// adds no crate and no dependency.
//
// What a bound compares is measured in turns, round after round, and the
// fastest of each counts: load only adds time, and a quiet moment or a
// busy stretch then falls on all of them alike.
//
// Wall time, not CPU time: the standard library has no clock of a
// thread's CPU time, one costs `cfg(unix)` and `cfg(windows)`, which only
// `pathlamp-platform` may have, or a new dependency, and many of these
// tests wait for another thread or process.

use std::time::{Duration, Instant};

/// The most rounds before a bound counts as broken.
const ROUNDS: usize = 15;

/// After this long no further round is begun, once there have been
/// [`FEWEST`].
const LIMIT: Duration = Duration::from_secs(30);

/// The rounds a bound has before [`LIMIT`] can end them.
const FEWEST: usize = 3;

/// Runs `round`, which measures each time once, until `holds` of the
/// fastest of each over all rounds. It asks after `at_least` rounds: more
/// than one where a time the bound is made from could by itself be slow
/// enough to let slow code pass.
///
/// `Ok` with the fastest times when the bound holds, `Err` with them when
/// it never did.
pub fn in_turns<T: AsMut<[Duration]>>(
    at_least: usize,
    mut round: impl FnMut() -> T,
    holds: impl Fn(&T) -> bool,
) -> Result<T, T> {
    let started = Instant::now();
    let mut fastest = round();
    let mut rounds = 1;
    loop {
        if rounds >= at_least && holds(&fastest) {
            return Ok(fastest);
        }
        let out_of_time = rounds >= FEWEST && started.elapsed() > LIMIT;
        if rounds >= at_least && (rounds >= ROUNDS || out_of_time) {
            return Err(fastest);
        }
        let mut times = round();
        for (best, took) in fastest.as_mut().iter_mut().zip(times.as_mut()) {
            *best = (*best).min(*took);
        }
        rounds += 1;
    }
}
