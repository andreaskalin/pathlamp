//! `fuzzy_match` within its budget: 100 000 generated paths of about 50
//! characters, the cap of `search.files`, scored for three patterns
//! (none matches, a few match, every path matches), each timed and
//! printed. With `CODELESS_BENCH_FUZZY_MS` set (as `cargo xtask bench`
//! sets it on its release build) a pattern scored slower than that
//! fails; without it the test only measures.

use std::time::{Duration, Instant};

use pathlamp_search::fuzzy::fuzzy_match;

/// How many paths are scored: `search.files`' cap.
const PATHS: usize = 100_000;

/// Words with none of `j`, `k`, `q`, `w`, `x`, `y` or `z`.
const WORDS: [&str; 28] = [
    "alpha", "bravo", "charlie", "delta", "echo", "golf", "hotel", "india", "lima", "mother",
    "oscar", "papa", "romeo", "sierra", "tango", "uniform", "victor", "bundle", "render", "parser",
    "layout", "theme", "model", "source", "option", "stream", "handle", "matter",
];

/// Every thousandth path ends in this word, the only one with a `k`, a
/// `w` or a `y`.
const RARE: &str = "kiwy";

/// The patterns timed: none matches, one path in a thousand matches,
/// every path matches (the longest, the slowest).
const PATTERNS: [(&str, usize); 3] = [("qz", 0), ("kwy", PATHS / 1000), ("cratesrc", PATHS)];

/// `crates/<word>-<word>/src/<word>/<word>/<word>_<n>.rs`, from a fixed
/// seed.
fn paths() -> Vec<String> {
    let mut seed: u64 = 0x5eed;
    let mut word = || {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        WORDS[(seed >> 33) as usize % WORDS.len()]
    };
    (0..PATHS)
        .map(|n| {
            let (a, b, c, d, e) = (word(), word(), word(), word(), word());
            let last = if n % 1000 == 999 { RARE } else { e };
            format!("crates/{a}-{b}/src/{c}/{d}/{last}_{n:05}.rs")
        })
        .collect()
}

/// The fastest of three runs, and the number of matches.
fn timed(pattern: &str, paths: &[String]) -> (Duration, usize) {
    (0..3)
        .map(|_| {
            let started = Instant::now();
            let found = fuzzy_match(pattern, paths.iter().map(String::as_str));
            (started.elapsed(), found.len())
        })
        .min()
        .expect("three runs")
}

#[test]
fn scoring_the_capped_list_stays_within_the_budget() {
    let paths = paths();
    let mean = paths.iter().map(String::len).sum::<usize>() / paths.len();
    assert!((40..=60).contains(&mean), "mean length {mean}");
    let budget = std::env::var("CODELESS_BENCH_FUZZY_MS")
        .ok()
        .map(|ms| Duration::from_millis(ms.parse().expect("a number of ms")));
    let build = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    for (pattern, expected) in PATTERNS {
        let (elapsed, matches) = timed(pattern, &paths);
        println!(
            "text.fuzzy: {} ms for `{pattern}` over {PATHS} paths of {mean} characters, \
             {matches} matches, {build}",
            elapsed.as_millis()
        );
        assert_eq!(matches, expected, "`{pattern}`");
        if let Some(budget) = budget {
            assert!(elapsed <= budget, "`{pattern}`: {elapsed:?} > {budget:?}");
        }
    }
}
