//! A pattern with much to keep track of, `(.{0,300}foo){3}`, fills the
//! cache of the engine's fast automaton, which then crawls. With more room
//! than the `regex` crate gives it by default (2 MB, `dfa_size_limit`) it
//! does not. The reference is that crate with its default, so the bound
//! holds on any machine and in any build.

use std::time::{Duration, Instant};

use pathlamp_search::{Matcher, Mode, Query};
use pathlamp_text::TextStore;

const PATTERN: &str = "(.{0,300}foo){3}";

/// 100 kB of lines of 100 to 300 printable characters, with `foo` about
/// every 2 000: each character is chosen by itself, so the automaton meets
/// ever new states.
fn text() -> TextStore {
    let mut text = String::new();
    let mut state = 0x2545_f491_4f6c_dd1d_u64;
    let mut pick = |bound: u64| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        u8::try_from(state % bound).unwrap_or(u8::MAX)
    };
    while text.len() < 100_000 {
        for _ in 0..100 + u32::from(pick(200)) {
            if pick(250) == 0 && pick(8) == 0 {
                text.push_str("foo");
            } else {
                text.push(char::from(b' ' + pick(90)));
            }
        }
        text.push('\n');
    }
    TextStore::from_bytes(text.as_bytes())
}

#[test]
fn a_pattern_that_fills_the_default_cache_does_not_crawl() {
    let text = text();
    let crate_default = regex::RegexBuilder::new(PATTERN)
        .case_insensitive(true)
        .multi_line(true)
        .crlf(true)
        .build()
        .unwrap();
    let started = Instant::now();
    let matches = crate_default.find_iter(text.text()).count();
    let reference = started.elapsed();
    // Compiled here: what is timed is the run over the text.
    let matcher = Matcher::new(&Query {
        pattern: PATTERN.into(),
        mode: Mode::Regex,
        ..Query::default()
    })
    .unwrap();

    let search: Duration = (0..3)
        .map(|_| {
            let started = Instant::now();
            assert_eq!(matcher.find(&text).len(), matches);
            started.elapsed()
        })
        .min()
        .expect("three runs");

    println!("{matches} matches: {search:?}, the crate's default {reference:?}");
    assert!(
        search * 5 < reference,
        "{search:?}, the crate's default {reference:?}"
    );
}
