//! What highlighting the hits on a screen costs does not grow with the
//! input, however much of standard input or of a pipe has arrived: it is
//! counted in the runs of the engine, and in the lines the matches are in.

use pathlamp_search::{Matcher, Mode, Query};
use pathlamp_text::TextStore;

/// The runs of the engine, and the matches, for a screen of 40 rows in the
/// middle of the first 100 lines of a text of `lines` lines.
fn screen_of(lines: usize) -> (usize, usize) {
    let line = "2026-12-31 err: the job did not end\n";
    let text = TextStore::from_bytes(line.repeat(lines).as_bytes());
    let matcher = Matcher::new(&Query {
        pattern: "err".into(),
        mode: Mode::Regex,
        ..Query::default()
    })
    .unwrap();
    let screen = 30 * line.len()..70 * line.len();
    let mut runs = 0;
    let found = matcher.overlapping(&text, screen.start, screen.end, || {
        runs += 1;
        true
    });
    (runs, found.unwrap().len())
}

#[test]
fn the_matches_of_a_screen_cost_the_same_in_a_grown_input() {
    let short = screen_of(100);
    assert_eq!(short.1, 40);
    assert_eq!(screen_of(100_000), short);
}
