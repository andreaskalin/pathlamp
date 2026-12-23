//! An incremental search: the state of a search being typed. Pure;
//! where the search started in navigation terms is the caller's.

use pathlamp_text::{Range, TextStore};

use crate::{PatternError, Query, find};

/// Which match counts as the first one from the origin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Direction {
    /// The nearest match at or after the origin.
    #[default]
    Forward,
    /// The nearest match before the origin.
    Backward,
}

/// A live search over one text: the last valid query, its matches, and
/// which of them is current.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    query: Query,
    direction: Direction,
    /// The byte offset the search started from.
    origin: usize,
    matches: Vec<Range>,
    current: Option<usize>,
    wrapped: bool,
}

impl Session {
    /// Starts a search for `query` from the byte offset `origin`. An
    /// invalid pattern is an error: there is no earlier one to keep.
    pub fn start(
        text: &TextStore,
        query: Query,
        origin: usize,
        direction: Direction,
    ) -> Result<Session, PatternError> {
        let matches = find(text, &query)?;
        let mut session = Session {
            query,
            direction,
            origin,
            matches,
            current: None,
            wrapped: false,
        };
        session.settle();
        Ok(session)
    }

    /// Searches again with `pattern` and the options the search started
    /// with, from the same origin. An invalid pattern is a pattern not
    /// finished yet: the last valid one's matches stay, and the result
    /// is false.
    pub fn update(&mut self, text: &TextStore, pattern: &str) -> bool {
        let query = Query {
            pattern: pattern.to_owned(),
            ..self.query.clone()
        };
        let Ok(matches) = find(text, &query) else {
            return false;
        };
        self.query = query;
        self.matches = matches;
        self.settle();
        true
    }

    /// Goes on in another text, from the byte offset `origin` there: the
    /// matches were found in the old one, so there are none, and no
    /// current one, until [`update`](Session::update).
    pub fn move_to_text(&mut self, origin: usize) {
        self.origin = origin;
        self.matches.clear();
        self.settle();
    }

    /// The last valid query.
    pub fn query(&self) -> &Query {
        &self.query
    }

    pub fn direction(&self) -> Direction {
        self.direction
    }

    /// Every match of the last valid query, in order.
    pub fn matches(&self) -> &[Range] {
        &self.matches
    }

    /// The current match, if any.
    pub fn current(&self) -> Option<Range> {
        self.matches.get(self.current?).copied()
    }

    /// Whether finding the current match went past the end (or, backward,
    /// the start) of the text and on from the other end.
    pub fn wrapped(&self) -> bool {
        self.wrapped
    }

    /// Makes the first match from the origin current.
    fn settle(&mut self) {
        let first = first_from(&self.matches, self.origin, self.direction);
        self.current = first.map(|(index, _)| index);
        self.wrapped = first.is_some_and(|(_, wrapped)| wrapped);
    }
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
            let target = matches.partition_point(|r| r.start.offset <= origin) + count - 1;
            (target % len, target >= len)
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
/// index in `matches` of the first. `matches` must be ordered and
/// non-overlapping, as [`find`] returns them; a lookup, not a scan.
pub fn overlapping(matches: &[Range], start: usize, end: usize) -> (usize, &[Range]) {
    let first = matches.partition_point(|r| r.end.offset <= start);
    let last = matches.partition_point(|r| r.start.offset < end);
    (first, &matches[first..last.max(first)])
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

    fn line_of(session: &Session) -> Option<usize> {
        session.current().map(|r| r.start.line)
    }

    #[test]
    fn in_another_text_there_is_no_match_until_an_update_from_the_new_origin() {
        let mut session =
            Session::start(&store(), query("markless"), 35, Direction::Forward).unwrap();
        assert_eq!((line_of(&session), session.wrapped()), (Some(1), true));
        let text = TextStore::from_bytes(b"two\none two\nthree two\n");

        session.move_to_text(5);

        assert_eq!(session.current(), None);
        assert!(session.matches().is_empty());
        assert!(!session.wrapped());
        assert_eq!(session.query(), &query("markless"), "the query stays");
        assert!(session.update(&text, "two"));
        assert_eq!(line_of(&session), Some(2), "the first from the new origin");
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
        let s = Session::start(&store(), query("markless"), 0, Direction::Forward).unwrap();
        assert_eq!(line_of(&s), Some(1));
        assert!(!s.wrapped());
        let s = Session::start(&store(), query("markless"), 14, Direction::Forward).unwrap();
        assert_eq!(line_of(&s), Some(2));
        let s = Session::start(&store(), query("markless"), 17, Direction::Forward).unwrap();
        assert_eq!(line_of(&s), Some(2), "a match at the origin counts");
    }

    #[test]
    fn backward_finds_the_nearest_match_before_the_origin() {
        let end = TEXT.len();
        let s = Session::start(&store(), query("markless"), end, Direction::Backward).unwrap();
        assert_eq!(line_of(&s), Some(3));
        let s = Session::start(&store(), query("markless"), 26, Direction::Backward).unwrap();
        assert_eq!(line_of(&s), Some(2));
        assert!(!s.wrapped());
    }

    #[test]
    fn passing_the_end_wraps_and_says_so() {
        let s = Session::start(&store(), query("one"), 5, Direction::Forward).unwrap();
        assert_eq!(line_of(&s), Some(1));
        assert!(s.wrapped());
        let s = Session::start(&store(), query("three"), 0, Direction::Backward).unwrap();
        assert_eq!(line_of(&s), Some(3));
        assert!(s.wrapped());
    }

    #[test]
    fn no_match_has_no_current_match() {
        let s = Session::start(&store(), query("absent"), 0, Direction::Forward).unwrap();
        assert_eq!(s.current(), None);
        assert!(s.matches().is_empty());
        assert!(!s.wrapped());
    }

    #[test]
    fn an_invalid_pattern_cannot_start_a_search() {
        let q = Query {
            pattern: "(".into(),
            mode: Mode::Regex,
            ..Query::default()
        };
        let e = Session::start(&store(), q, 0, Direction::Forward).unwrap_err();
        assert_eq!(e.offset, 0);
    }

    #[test]
    fn update_searches_again_from_the_origin_with_the_same_options() {
        let q = Query {
            pattern: "x".into(),
            mode: Mode::Regex,
            ..Query::default()
        };
        let mut s = Session::start(&store(), q, 14, Direction::Forward).unwrap();
        assert_eq!(s.current(), None);
        assert!(s.update(&store(), "mark.ess"));
        assert_eq!(line_of(&s), Some(2));
        assert_eq!(s.query().mode, Mode::Regex);
        assert_eq!(s.query().pattern, "mark.ess");
        assert!(s.update(&store(), "t[wh]"));
        assert_eq!(line_of(&s), Some(3), "`two` starts before the origin");
        assert!(s.update(&store(), "one"));
        assert_eq!(line_of(&s), Some(1));
        assert!(s.wrapped());
    }

    #[test]
    fn an_invalid_update_keeps_the_last_valid_matches() {
        let q = Query {
            pattern: "markless".into(),
            mode: Mode::Regex,
            ..Query::default()
        };
        let mut s = Session::start(&store(), q, 14, Direction::Forward).unwrap();
        let before = s.clone();
        assert!(!s.update(&store(), "markless("));
        assert_eq!(s, before);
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
    fn step_on_no_matches_is_none() {
        assert_eq!(step(&[], 0, Direction::Forward, 1), None);
    }
}
