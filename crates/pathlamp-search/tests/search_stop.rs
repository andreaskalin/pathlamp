//! A search is told to stop through `keep_going`: it then answers
//! `Stopped`, which is not "nothing found", and leaves the rest of the
//! text unread.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use pathlamp_search::{Direction, Matcher, Mode, Query, Stopped};
use pathlamp_text::TextStore;

fn regex(pattern: &str) -> Matcher {
    Matcher::new(&Query {
        pattern: pattern.into(),
        mode: Mode::Regex,
        ..Query::default()
    })
    .unwrap_or_else(|e| panic!("{pattern}: {e}"))
}

fn lines(line: &str, count: usize) -> TextStore {
    TextStore::from_bytes(line.repeat(count).as_bytes())
}

/// About 4 MB in 100 000 lines.
fn many_lines() -> TextStore {
    lines("    let other = call(a, b, c) + 1;\r\n", 100_000)
}

/// Runs each of the four searches with a `keep_going` that says true
/// `looks` times and false from then on, and hands `check` which it was,
/// whether it ended as `Stopped`, how often it asked and how long it took.
fn each_search(
    matcher: &Matcher,
    text: &TextStore,
    looks: usize,
    mut check: impl FnMut(&str, bool, usize, Duration),
) {
    let end = text.text().len();
    for which in ["first", "step", "overlapping", "lines"] {
        let mut asked = 0;
        let keep_going = || {
            asked += 1;
            asked <= looks
        };
        let started = Instant::now();
        let stopped = match which {
            "first" => matcher
                .first(text, 0, Direction::Forward, keep_going)
                .is_err_and(|e| e == Stopped),
            "step" => matcher
                .step(text, 0, Direction::Forward, 1_000_000, keep_going)
                .is_err_and(|e| e == Stopped),
            "lines" => matcher.lines(text, keep_going).is_err(),
            _ => matcher.overlapping(text, 0, end, keep_going).is_err(),
        };
        let taken = started.elapsed();
        check(which, stopped, asked, taken);
    }
}

/// One full list of the matches, the best of three.
fn full(matcher: &Matcher, text: &TextStore) -> Duration {
    (0..3)
        .map(|_| {
            let started = Instant::now();
            std::hint::black_box(matcher.find(text));
            started.elapsed()
        })
        .min()
        .expect("three runs")
}

#[test]
fn a_search_told_to_stop_at_once_is_stopped_and_asks_no_more() {
    let text = many_lines();
    // With many matches, with none, and across lines.
    for pattern in ["call", "zzz", r"1;\r\n\s+zzz"] {
        each_search(&regex(pattern), &text, 0, |which, stopped, asked, _| {
            assert!(stopped, "{pattern} {which}");
            assert_eq!(asked, 1, "{pattern} {which}");
        });
    }
}

#[test]
fn a_text_without_a_match_is_looked_at_between_its_pieces() {
    let text = many_lines();
    let matcher = regex("zzz");
    let mut asked = 0;
    let answer = matcher.first(&text, 0, Direction::Forward, || {
        asked += 1;
        true
    });
    assert_eq!(answer, Ok(None));
    assert!(asked >= text.text().len() / (64 * 1024), "{asked} looks");
    asked = 0;
    let lines = matcher.lines(&text, || {
        asked += 1;
        true
    });
    assert_eq!(lines, Ok(Vec::new()));
    assert!(asked >= text.text().len() / (64 * 1024), "{asked} looks");
}

#[test]
fn a_search_stopped_under_way_leaves_the_rest_unread() {
    let text = many_lines();
    // The reference reads the whole text and finds nothing.
    let matcher = regex("zzz");
    let reference = full(&matcher, &text);
    each_search(&matcher, &text, 2, |which, stopped, asked, taken| {
        assert!(stopped, "{which}");
        assert_eq!(asked, 3, "{which}");
        assert!(taken * 5 < reference, "{which}: {taken:?} of {reference:?}");
    });
}

#[test]
fn the_matches_of_one_long_line_are_looked_at_between() {
    let text = lines("call(a, b) + ", 20_000);
    let matcher = regex("call");
    let mut asked = 0;
    let found = matcher.overlapping(&text, 0, text.text().len(), || {
        asked += 1;
        true
    });
    assert_eq!(found.map(|found| found.len()), Ok(20_000));
    assert!(asked >= 20, "{asked} looks");
    each_search(&matcher, &text, 3, |which, stopped, asked, _| {
        // `first` has its answer before it could be stopped.
        if which != "first" {
            assert!(stopped, "{which}");
            assert_eq!(asked, 4, "{which}");
        }
    });
}

/// The call of the engine on a long line cannot be cut: the search stops
/// after it, and does not go on into the lines that follow.
#[test]
fn a_stop_during_a_long_line_takes_effect_after_it() {
    let long = format!("{}\n", "x".repeat(200_000));
    let rest = "    let other = call(a, b, c) + 1;\n".repeat(100_000);
    let text = TextStore::from_bytes(format!("{long}{rest}").as_bytes());
    let matcher = regex("zzz");
    let reference = full(&matcher, &text);
    each_search(&matcher, &text, 1, |which, stopped, asked, taken| {
        assert!(stopped, "{which}");
        assert_eq!(asked, 2, "{which}");
        assert!(taken * 3 < reference, "{which}: {taken:?} of {reference:?}");
    });
}

/// The flag of a worker, set from the thread that started it while the
/// search runs: at its first look the search waits until that is done.
#[test]
fn a_flag_set_by_another_thread_stops_the_search() {
    let text = many_lines();
    let stop = AtomicBool::new(false);
    let (under_way, is_under_way) = mpsc::channel();
    let (set, is_set) = mpsc::channel();
    let answer = std::thread::scope(|scope| {
        let flag = &stop;
        scope.spawn(move || {
            // Fails when the search ended without a look.
            if is_under_way.recv().is_ok() {
                flag.store(true, Ordering::Relaxed);
                set.send(()).expect("the search waits");
            }
        });
        let mut first_look = true;
        regex("zzz").first(&text, 0, Direction::Forward, move || {
            let go_on = !flag.load(Ordering::Relaxed);
            if first_look {
                first_look = false;
                under_way.send(()).expect("the other thread waits");
                is_set.recv().expect("the flag is set");
            }
            go_on
        })
    });
    assert_eq!(answer, Err(Stopped));
}
