//! An incremental search: the state of a search being typed. Pure;
//! where the search started in navigation terms is the caller's.

use pathlamp_text::{Range, TextStore};

use crate::shown::Span;
use crate::{Matcher, PatternError, Query, Reached, Stopped};

/// Which match counts as the first one from the origin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Direction {
    /// The nearest match at or after the origin.
    #[default]
    Forward,
    /// The nearest match before the origin.
    Backward,
}

impl Direction {
    /// The other way.
    #[must_use]
    pub fn reversed(self) -> Self {
        match self {
            Direction::Forward => Direction::Backward,
            Direction::Backward => Direction::Forward,
        }
    }
}

/// A live search over one text: the last valid query, and the match it is
/// at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    query: Query,
    direction: Direction,
    current: Option<Reached>,
}

impl Session {
    /// The search for `query` in `direction` that is at the match `current`
    /// ([`newest`]).
    pub fn new(query: Query, direction: Direction, current: Option<Reached>) -> Session {
        Session {
            query,
            direction,
            current,
        }
    }

    /// The last valid query.
    pub fn query(&self) -> &Query {
        &self.query
    }

    pub fn direction(&self) -> Direction {
        self.direction
    }

    /// The current match, if any.
    pub fn current(&self) -> Option<Range> {
        self.current.map(|reached| reached.range)
    }

    /// Whether finding the current match went past the end (or, backward,
    /// the start) of the text and on from the other end.
    pub fn wrapped(&self) -> bool {
        self.current.is_some_and(|reached| reached.wrapped)
    }
}

/// What a search for the newest of some patterns found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// Which of the queries was searched for: the first that compiles;
    /// `None` when none does.
    pub valid: Option<usize>,
    /// Its first match from the origin.
    pub current: Option<Reached>,
    /// What is wrong with the first of the queries, when that is not the
    /// one searched for.
    pub fault: Option<PatternError>,
}

/// Searches `text` from the byte offset `origin` for the first of
/// `queries` that compiles: a pattern being typed that is not valid leaves
/// the search that of the last valid one. `keep_going` is asked as
/// [`Matcher::first`] asks it, and before each pattern is compiled.
pub fn newest(
    text: &TextStore,
    queries: &[Query],
    origin: usize,
    direction: Direction,
    mut keep_going: impl FnMut() -> bool,
) -> Result<Found, Stopped> {
    let mut fault = None;
    for (index, query) in queries.iter().enumerate() {
        if !keep_going() {
            return Err(Stopped);
        }
        match Matcher::for_text(query, text) {
            Ok(matcher) => {
                return Ok(Found {
                    valid: Some(index),
                    current: matcher.first(text, origin, direction, keep_going)?,
                    fault,
                });
            }
            Err(error) => fault = fault.or(Some(error)),
        }
    }
    Ok(Found {
        valid: None,
        current: None,
        fault,
    })
}

/// The index of the first of `matches` from the byte offset `origin` in
/// `direction`, and whether it was found only by wrapping around.
pub fn first_from(matches: &[Range], origin: usize, direction: Direction) -> Option<(usize, bool)> {
    if matches.is_empty() {
        return None;
    }
    let after = matches.partition_point(|r| r.start.offset < origin);
    Some(match direction {
        Direction::Forward if after < matches.len() => (after, false),
        Direction::Forward => (0, true),
        Direction::Backward if after > 0 => (after - 1, false),
        Direction::Backward => (matches.len() - 1, true),
    })
}

/// The index of the match `count` steps from the byte offset `origin` in
/// `direction`, and whether it was reached only by wrapping around.
/// Unlike [`first_from`], a match at the origin does not count: the
/// first step forward is the first match starting after it, the first
/// step backward the last one starting before it. `count` is at least 1.
pub fn step(
    matches: &[Range],
    origin: usize,
    direction: Direction,
    count: usize,
) -> Option<(usize, bool)> {
    if matches.is_empty() {
        return None;
    }
    let len = matches.len();
    let count = count.max(1);
    Some(match direction {
        Direction::Forward => {
            let after = matches.partition_point(|r| r.start.offset <= origin);
            let more = count - 1;
            ((after + more % len) % len, more >= len - after)
        }
        Direction::Backward => {
            let before = matches.partition_point(|r| r.start.offset < origin);
            match before.checked_sub(count) {
                Some(index) => (index, false),
                None => ((len - (count - before) % len) % len, true),
            }
        }
    })
}

/// The matches that intersect the byte range `start..end`, with the
/// index in `matches` of the first. One of no character is in the range
/// when its place is at `start` or after it and before `end`, or when the
/// range is that place. `matches` must be ordered and non-overlapping, as
/// [`find`](crate::find) returns them; a lookup, not a scan.
pub fn overlapping(matches: &[Range], start: usize, end: usize) -> (usize, &[Range]) {
    let first = matches.partition_point(|r| is_before(&offsets(r), start));
    let last = matches.partition_point(|r| begins_by(&offsets(r), &(start..end)));
    (first, &matches[first..last.max(first)])
}

fn offsets(range: &Range) -> Span {
    range.start.offset..range.end.offset
}

/// Whether the match `found` has nothing at the byte offset `start` or after
/// it.
fn is_before(found: &Span, start: usize) -> bool {
    found.end < start || (found.end == start && !found.is_empty())
}

/// Whether the match `found` starts before the end of `range`, or is the
/// place that `range` is.
fn begins_by(found: &Span, range: &Span) -> bool {
    found.start < range.end || (found.is_empty() && *found == *range)
}

/// Whether the match `found` is one of those [`overlapping`] gives for
/// `range`.
pub(crate) fn has_to_do(found: &Span, range: &Span) -> bool {
    !is_before(found, range.start) && begins_by(found, range)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Mode;
    use crate::find;

    const TEXT: &str = "one markless\ntwo markless\nthree markless\n";

    fn store() -> TextStore {
        TextStore::from_bytes(TEXT.as_bytes())
    }

    fn query(pattern: &str) -> Query {
        Query {
            pattern: pattern.into(),
            ..Query::default()
        }
    }

    /// A search for `query` from the byte offset `origin`.
    fn start(
        text: &TextStore,
        query: Query,
        origin: usize,
        direction: Direction,
    ) -> Result<Session, PatternError> {
        let found = newest(
            text,
            std::slice::from_ref(&query),
            origin,
            direction,
            || true,
        );
        let found = found.expect("it is never told to stop");
        match found.fault {
            None => Ok(Session::new(query, direction, found.current)),
            Some(fault) => Err(fault),
        }
    }

    /// `session`, begun at the byte offset `origin`, with `pattern` typed
    /// after its own; whether that is valid.
    fn update(session: &mut Session, origin: usize, pattern: &str) -> bool {
        let typed = Query {
            pattern: pattern.to_owned(),
            ..session.query().clone()
        };
        let queries = [typed, session.query().clone()];
        let direction = session.direction();
        let found = newest(&store(), &queries, origin, direction, || true);
        let found = found.expect("it is never told to stop");
        let query = queries[found.valid.expect("the last one is")].clone();
        *session = Session::new(query, direction, found.current);
        found.valid == Some(0)
    }

    fn line_of(session: &Session) -> Option<usize> {
        session.current().map(|r| r.start.line)
    }

    #[test]
    fn overlapping_returns_matches_that_intersect_with_the_first_index() {
        let matches = find(&store(), &query("markless")).unwrap();
        let second = matches[1];
        let (first, found) = overlapping(&matches, second.start.offset, second.end.offset);
        assert_eq!((first, found), (1, &matches[1..2]));
        let (first, found) = overlapping(&matches, second.start.offset + 3, TEXT.len());
        assert_eq!((first, found.len()), (1, 2));
        let (_, none) = overlapping(&matches, 0, 4);
        assert!(none.is_empty());
        let (_, touching) = overlapping(&matches, matches[0].end.offset, second.start.offset);
        assert!(touching.is_empty());
    }

    #[test]
    fn a_match_of_no_character_overlaps_the_bytes_from_its_place_on() {
        // At 0 and 5, with `foo` between them.
        let text = TextStore::from_bytes(b"\nfoo\n\nb");
        let matches = find(&text, &regex("^$|foo")).unwrap();
        for (start, end, wanted) in [
            (0, 0, 0..1),
            (0, 1, 0..1),
            (0, 2, 0..2),
            (1, 1, 1..1),
            (4, 5, 2..2),
            (4, 6, 2..3),
            (5, 5, 2..3),
            (5, 6, 2..3),
            (6, 7, 3..3),
        ] {
            let found = overlapping(&matches, start, end);
            let asked = format!("{start}..{end}");
            assert_eq!(found, (wanted.start, &matches[wanted]), "{asked}");
        }
    }

    proptest::proptest! {
        #[test]
        fn overlapping_agrees_with_a_scan(a in 0usize..45, b in 0usize..45) {
            let (start, end) = (a.min(b), a.max(b));
            let matches = find(&store(), &query("markless")).unwrap();
            let (first, found) = overlapping(&matches, start, end);
            let scanned: Vec<Range> = matches
                .iter()
                .copied()
                .filter(|r| r.start.offset < end && r.end.offset > start)
                .collect();
            proptest::prop_assert_eq!(found, &scanned[..]);
            if let Some(r) = found.first() {
                proptest::prop_assert_eq!(&matches[first], r);
            }
        }
    }

    #[test]
    fn forward_finds_the_first_match_at_or_after_the_origin() {
        let s = start(&store(), query("markless"), 0, Direction::Forward).unwrap();
        assert_eq!(line_of(&s), Some(1));
        assert!(!s.wrapped());
        let s = start(&store(), query("markless"), 14, Direction::Forward).unwrap();
        assert_eq!(line_of(&s), Some(2));
        let s = start(&store(), query("markless"), 17, Direction::Forward).unwrap();
        assert_eq!(line_of(&s), Some(2), "a match at the origin counts");
    }

    #[test]
    fn backward_finds_the_nearest_match_before_the_origin() {
        let end = TEXT.len();
        let s = start(&store(), query("markless"), end, Direction::Backward).unwrap();
        assert_eq!(line_of(&s), Some(3));
        let s = start(&store(), query("markless"), 26, Direction::Backward).unwrap();
        assert_eq!(line_of(&s), Some(2));
        assert!(!s.wrapped());
    }

    #[test]
    fn passing_the_end_wraps_and_says_so() {
        let s = start(&store(), query("one"), 5, Direction::Forward).unwrap();
        assert_eq!(line_of(&s), Some(1));
        assert!(s.wrapped());
        let s = start(&store(), query("three"), 0, Direction::Backward).unwrap();
        assert_eq!(line_of(&s), Some(3));
        assert!(s.wrapped());
    }

    #[test]
    fn no_match_has_no_current_match() {
        let s = start(&store(), query("absent"), 0, Direction::Forward).unwrap();
        assert_eq!(s.current(), None);
        assert!(!s.wrapped());
    }

    #[test]
    fn an_invalid_pattern_cannot_start_a_search() {
        let q = Query {
            pattern: "(".into(),
            mode: Mode::Regex,
            ..Query::default()
        };
        let e = start(&store(), q, 0, Direction::Forward).unwrap_err();
        assert_eq!(e.offset, 0);
    }

    #[test]
    fn update_searches_again_from_the_origin_with_the_same_options() {
        let q = Query {
            pattern: "x".into(),
            mode: Mode::Regex,
            ..Query::default()
        };
        let mut s = start(&store(), q, 14, Direction::Forward).unwrap();
        assert_eq!(s.current(), None);
        assert!(update(&mut s, 14, "mark.ess"));
        assert_eq!(line_of(&s), Some(2));
        assert_eq!(s.query().mode, Mode::Regex);
        assert_eq!(s.query().pattern, "mark.ess");
        assert!(update(&mut s, 14, "t[wh]"));
        assert_eq!(line_of(&s), Some(3), "`two` starts before the origin");
        assert!(update(&mut s, 14, "one"));
        assert_eq!(line_of(&s), Some(1));
        assert!(s.wrapped());
    }

    #[test]
    fn an_invalid_update_keeps_the_last_valid_query_and_match() {
        let q = Query {
            pattern: "markless".into(),
            mode: Mode::Regex,
            ..Query::default()
        };
        let mut s = start(&store(), q, 14, Direction::Forward).unwrap();
        let before = s.clone();
        assert!(!update(&mut s, 14, "markless("));
        assert_eq!(s, before);
    }

    fn regex(pattern: &str) -> Query {
        Query {
            pattern: pattern.into(),
            mode: Mode::Regex,
            ..Query::default()
        }
    }

    fn newest_of(patterns: &[&str], keep_going: impl FnMut() -> bool) -> Result<Found, Stopped> {
        let queries: Vec<Query> = patterns.iter().map(|pattern| regex(pattern)).collect();
        newest(&store(), &queries, 14, Direction::Forward, keep_going)
    }

    #[test]
    fn the_newest_pattern_that_is_valid_is_searched_for() {
        let line = |found: &Found| found.current.map(|reached| reached.range.start.line);
        let found = newest_of(&["three", "one"], || true).unwrap();
        assert_eq!((found.valid, line(&found)), (Some(0), Some(3)));
        assert_eq!(found.fault, None);
        let found = newest_of(&["t(", "t[", "two", "one"], || true).unwrap();
        assert_eq!((found.valid, line(&found)), (Some(2), Some(2)));
        assert_eq!(
            found.fault,
            Matcher::new(&regex("t(")).err(),
            "the newest's"
        );
        let found = newest_of(&["t("], || true).unwrap();
        assert_eq!((found.valid, found.current), (None, None));
        assert!(found.fault.is_some());
        assert_eq!(newest_of(&["two"], || false), Err(Stopped));
    }

    #[test]
    fn a_search_told_to_stop_does_not_compile_the_next_pattern() {
        assert_eq!(newest_of(&["t("], || false), Err(Stopped));
    }

    #[test]
    fn first_from_on_no_matches_is_none() {
        assert_eq!(first_from(&[], 0, Direction::Forward), None);
        assert_eq!(first_from(&[], 0, Direction::Backward), None);
    }

    fn starts(offsets: &[usize]) -> Vec<Range> {
        offsets
            .iter()
            .map(|&offset| {
                let pos = pathlamp_text::Pos {
                    offset,
                    line: 1,
                    col: 1,
                };
                Range {
                    start: pos,
                    end: pos,
                }
            })
            .collect()
    }

    #[test]
    fn step_forward_skips_a_match_at_the_origin() {
        let m = starts(&[10, 20, 30]);
        assert_eq!(step(&m, 10, Direction::Forward, 1), Some((1, false)));
        assert_eq!(step(&m, 0, Direction::Forward, 3), Some((2, false)));
        assert_eq!(step(&m, 15, Direction::Forward, 3), Some((0, true)));
        assert_eq!(step(&m, 30, Direction::Forward, 1), Some((0, true)));
    }

    #[test]
    fn step_backward_skips_a_match_at_the_origin() {
        let m = starts(&[10, 20, 30]);
        assert_eq!(step(&m, 20, Direction::Backward, 1), Some((0, false)));
        assert_eq!(step(&m, 40, Direction::Backward, 3), Some((0, false)));
        assert_eq!(step(&m, 10, Direction::Backward, 1), Some((2, true)));
        assert_eq!(step(&m, 15, Direction::Backward, 2), Some((2, true)));
        assert_eq!(step(&m, 15, Direction::Backward, 5), Some((2, true)));
    }

    #[test]
    fn step_takes_the_largest_count_round_and_round() {
        let m = starts(&[10, 20, 30]);
        let same = (usize::MAX - 1) % m.len() + 1;
        for origin in [0, 10, 15, 30, 40] {
            for direction in [Direction::Forward, Direction::Backward] {
                assert_eq!(
                    step(&m, origin, direction, usize::MAX),
                    step(&m, origin, direction, same).map(|(index, _)| (index, true)),
                    "{direction:?} from {origin}"
                );
            }
        }
    }

    #[test]
    fn step_on_no_matches_is_none() {
        assert_eq!(step(&[], 0, Direction::Forward, 1), None);
    }
}
