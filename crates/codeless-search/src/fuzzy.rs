//! Fuzzy matching: the pure scorer behind `text.fuzzy`, the finders and
//! the filtered lists. Every character of the query must occur in the
//! candidate, in order; the best alignment wins.

/// One candidate that matched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FuzzyMatch {
    /// Position of the candidate in the input.
    pub index: usize,
    pub score: i64,
    /// Indices of the matched characters (`char`s, not bytes), strictly
    /// increasing.
    pub positions: Vec<usize>,
}

/// Score of one matched character.
const MATCH: i64 = 16;
/// Bonus for a match at a word start.
const WORD_START: i64 = 10;
/// Bonus for a match right after the previous matched character.
const CONSECUTIVE: i64 = 12;
/// Penalty for the first skipped character between two matches.
const GAP_OPEN: i64 = 3;
/// Penalty for each further skipped character.
const GAP_EXTEND: i64 = 1;
/// Marks an alignment that does not exist.
const NONE: i64 = i64::MIN / 2;

/// The candidates that `query` matches, best first, ties in input order.
/// An empty query gives every candidate, score 0, no positions.
pub fn fuzzy_match<'a>(
    query: &str,
    candidates: impl IntoIterator<Item = &'a str>,
) -> Vec<FuzzyMatch> {
    let mut matcher = Matcher::new(query);
    let mut found: Vec<FuzzyMatch> = candidates
        .into_iter()
        .enumerate()
        .filter_map(|(index, candidate)| {
            let (score, positions) = matcher.score(candidate)?;
            Some(FuzzyMatch {
                index,
                score,
                positions,
            })
        })
        .collect();
    rank(&mut found);
    found
}

/// Sorts `found` best first, ties in input order, as [`fuzzy_match`]
/// gives them.
pub fn rank(found: &mut [FuzzyMatch]) {
    found.sort_by(|a, b| b.score.cmp(&a.score).then(a.index.cmp(&b.index)));
}

/// The score of one candidate and the matched character positions, or
/// `None` when the query does not match. Case is smart: insensitive
/// unless the query has an upper-case letter. Of all the ways to place
/// the query's characters in order, the best-scoring one is taken: a
/// bonus for a word start and for a run, a penalty per gap, and a
/// shorter candidate wins a tie.
pub fn fuzzy_score(query: &str, candidate: &str) -> Option<(i64, Vec<usize>)> {
    Matcher::new(query).score(candidate)
}

/// One query, scored against many candidates: [`fuzzy_score`] with its
/// tables kept from one candidate to the next.
pub struct Matcher {
    query: Vec<char>,
    insensitive: bool,
    /// The query is ASCII.
    ascii: bool,
    /// The candidate's characters.
    chars: Vec<char>,
    /// `lo[i]..=hi[i]`: where `query[i]` can sit in an alignment of the
    /// whole query; outside it no alignment exists.
    lo: Vec<usize>,
    hi: Vec<usize>,
    /// `best[i * width + j]`: the best score with `query[i]` at `j`;
    /// `from[..]`: where `query[i - 1]` sits in that alignment. Only the
    /// cells of row `i` within `lo[i]..=hi[i]` are written and read.
    best: Vec<i64>,
    from: Vec<usize>,
}

impl Matcher {
    pub fn new(query: &str) -> Matcher {
        let query: Vec<char> = query.chars().collect();
        let insensitive = !query.iter().any(|ch| ch.is_uppercase());
        Matcher {
            lo: vec![0; query.len()],
            hi: vec![0; query.len()],
            ascii: query.iter().all(char::is_ascii),
            query,
            insensitive,
            chars: Vec::new(),
            best: Vec::new(),
            from: Vec::new(),
        }
    }

    /// Whether the query's bytes occur in order in `candidate`, both
    /// ASCII: most candidates leave here, before their characters are
    /// collected.
    fn in_order(&self, candidate: &[u8]) -> bool {
        let mut rest = candidate.iter();
        self.query.iter().all(|&q| {
            let q = q as u8;
            if self.insensitive {
                let q = q.to_ascii_lowercase();
                rest.any(|b| b.to_ascii_lowercase() == q)
            } else {
                rest.any(|&b| b == q)
            }
        })
    }

    fn same(&self, a: char, b: char) -> bool {
        if a.is_ascii() && b.is_ascii() {
            a == b || (self.insensitive && a.eq_ignore_ascii_case(&b))
        } else {
            a == b || (self.insensitive && a.to_lowercase().eq(b.to_lowercase()))
        }
    }

    /// Sets `lo` and `hi` for the candidate in `chars`: the first
    /// placement of each query character after the one before, and the
    /// last before the one after. False when the query does not occur in
    /// order.
    fn bounds(&mut self) -> bool {
        let mut j = 0;
        for i in 0..self.query.len() {
            let Some(at) = (j..self.chars.len()).find(|&k| self.same(self.chars[k], self.query[i]))
            else {
                return false;
            };
            self.lo[i] = at;
            j = at + 1;
        }
        let mut end = self.chars.len();
        for i in (0..self.query.len()).rev() {
            let at = (self.lo[i]..end)
                .rev()
                .find(|&k| self.same(self.chars[k], self.query[i]))
                .expect("the forward placement is a placement");
            self.hi[i] = at;
            end = at;
        }
        true
    }

    /// [`fuzzy_score`] of `candidate` for this matcher's query.
    pub fn score(&mut self, candidate: &str) -> Option<(i64, Vec<usize>)> {
        let n = self.query.len();
        if n == 0 {
            return Some((0, Vec::new()));
        }
        if self.ascii && candidate.is_ascii() && !self.in_order(candidate.as_bytes()) {
            return None;
        }
        self.chars.clear();
        self.chars.extend(candidate.chars());
        let width = self.chars.len();
        if n > width || !self.bounds() {
            return None;
        }
        if self.best.len() < n * width {
            self.best.resize(n * width, NONE);
            self.from.resize(n * width, 0);
        }
        for i in 0..n {
            let qc = self.query[i];
            let row = i * width;
            let (lo, hi) = (self.lo[i], self.hi[i]);
            // The cells of the row before that can be read, NONE elsewhere.
            let before = |best: &[i64], k: usize| {
                if i > 0 && k >= self.lo[i - 1] && k <= self.hi[i - 1] {
                    best[row - width + k]
                } else {
                    NONE
                }
            };
            // The best `best[i - 1][k] + k` over k <= j - 2, with its k: a
            // gap of g characters costs GAP_OPEN + (g - 1) * GAP_EXTEND.
            let mut spread: Option<(i64, usize)> = None;
            if i > 0 {
                for k in self.lo[i - 1]..lo.saturating_sub(1) {
                    let v = before(&self.best, k);
                    if v > NONE {
                        let value = v + k as i64 * GAP_EXTEND;
                        if spread.is_none_or(|(w, _)| value > w) {
                            spread = Some((value, k));
                        }
                    }
                }
            }
            for j in lo..=hi {
                if j >= 2 && j - 2 >= lo.saturating_sub(1) {
                    let v = before(&self.best, j - 2);
                    if v > NONE {
                        let value = v + (j - 2) as i64 * GAP_EXTEND;
                        if spread.is_none_or(|(w, _)| value > w) {
                            spread = Some((value, j - 2));
                        }
                    }
                }
                self.best[row + j] = NONE;
                if !self.same(self.chars[j], qc) {
                    continue;
                }
                let here = MATCH
                    + if word_start(&self.chars, j) {
                        WORD_START
                    } else {
                        0
                    };
                if i == 0 {
                    self.best[row + j] = here;
                    continue;
                }
                let mut choice: Option<(i64, usize)> = None;
                if j >= 1 {
                    let v = before(&self.best, j - 1);
                    if v > NONE {
                        choice = Some((v + CONSECUTIVE, j - 1));
                    }
                }
                if let Some((v, k)) = spread {
                    let value = v - GAP_OPEN - j as i64 * GAP_EXTEND + 2 * GAP_EXTEND;
                    if choice.is_none_or(|(w, _)| value > w) {
                        choice = Some((value, k));
                    }
                }
                if let Some((value, k)) = choice {
                    self.best[row + j] = here + value;
                    self.from[row + j] = k;
                }
            }
        }
        let last = (n - 1) * width;
        let (end, top) = (self.lo[n - 1]..=self.hi[n - 1])
            .filter(|&j| self.best[last + j] > NONE)
            .map(|j| (j, self.best[last + j]))
            .fold(None, |acc: Option<(usize, i64)>, (j, v)| match acc {
                Some((_, w)) if w >= v => acc,
                _ => Some((j, v)),
            })?;
        let mut positions = vec![0; n];
        let mut j = end;
        for i in (0..n).rev() {
            positions[i] = j;
            j = self.from[i * width + j];
        }
        Some((top - width as i64, positions))
    }
}

/// Whether `c[j]` starts a word: the first character, one after a
/// separator, or an upper-case letter after a lower-case one.
fn word_start(c: &[char], j: usize) -> bool {
    let Some(&prev) = j.checked_sub(1).map(|p| &c[p]) else {
        return true;
    };
    matches!(prev, '/' | '\\' | '_' | '-' | '.' | ' ')
        || (prev.is_lowercase() && c[j].is_uppercase())
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn order(query: &str, candidates: &[&str]) -> Vec<usize> {
        fuzzy_match(query, candidates.iter().copied())
            .iter()
            .map(|m| m.index)
            .collect()
    }

    fn score(query: &str, candidate: &str) -> i64 {
        fuzzy_score(query, candidate).unwrap().0
    }

    #[test]
    fn arch_ranks_the_architecture_doc_first_and_drops_non_matches() {
        let files = [
            "docs/command-api.md",
            "docs/architecture.md",
            "crates/codeless-search/src/lib.rs",
        ];
        let found = fuzzy_match("arch", files.iter().copied());
        assert_eq!(found[0].index, 1);
        assert_eq!(found[0].positions, vec![5, 6, 7, 8]);
        // `command-api.md` has no `h`.
        assert!(found.iter().all(|m| m.index != 0));
    }

    #[test]
    fn a_candidate_equal_to_the_query_outranks_one_that_contains_it() {
        assert_eq!(order("arch", &["architecture", "arch"]), vec![1, 0]);
        assert!(score("arch", "arch") > score("arch", "arch.md"));
    }

    #[test]
    fn a_word_start_outranks_the_same_characters_inside_a_word() {
        assert!(score("arch", "docs/architecture.md") > score("arch", "docs/research.md"));
        assert!(score("fb", "foo_bar") > score("fb", "afobar"));
        assert!(score("fb", "fooBar") > score("fb", "afobar"));
    }

    #[test]
    fn a_run_of_consecutive_matches_outranks_the_same_characters_spread_out() {
        assert!(score("abc", "xabcx") > score("abc", "xaxbxcx"));
    }

    #[test]
    fn each_skipped_character_costs_more() {
        let scores: Vec<i64> = ["xaxb", "xaxxb", "xaxxxb"]
            .iter()
            .map(|c| score("ab", c) + c.len() as i64)
            .collect();
        assert_eq!(scores[0] - scores[1], 1);
        assert_eq!(scores[1] - scores[2], 1);
    }

    #[test]
    fn the_best_alignment_is_found_not_the_first_greedy_one() {
        // Greedy takes the first `a` and the first `b`; the best takes
        // the run `ab` at the end.
        let (_, positions) = fuzzy_score("ab", "a_xxxxb_ab").unwrap();
        assert_eq!(positions, vec![8, 9]);
    }

    #[test]
    fn a_shorter_candidate_wins_a_tie() {
        assert!(score("ab", "ab") > score("ab", "abxxxx"));
        assert_eq!(order("ab", &["abxxxx", "ab"]), vec![1, 0]);
    }

    #[test]
    fn equal_scores_keep_input_order() {
        assert_eq!(order("a", &["a", "a", "a"]), vec![0, 1, 2]);
    }

    #[test]
    fn an_empty_query_gives_every_candidate_with_score_zero() {
        let found = fuzzy_match("", ["x", "", "y"]);
        assert_eq!(
            found,
            vec![
                FuzzyMatch {
                    index: 0,
                    score: 0,
                    positions: vec![]
                },
                FuzzyMatch {
                    index: 1,
                    score: 0,
                    positions: vec![]
                },
                FuzzyMatch {
                    index: 2,
                    score: 0,
                    positions: vec![]
                },
            ]
        );
    }

    #[test]
    fn a_missing_character_excludes_the_candidate() {
        assert_eq!(fuzzy_score("abz", "abc"), None);
        assert_eq!(fuzzy_score("ba", "ab"), None);
        assert_eq!(order("abz", &["abc", "zab", "abz"]), vec![2]);
    }

    #[test]
    fn smart_case_is_insensitive_for_a_lower_case_query_only() {
        assert!(fuzzy_score("readme", "README.md").is_some());
        assert!(fuzzy_score("Readme", "README.md").is_none());
        assert!(fuzzy_score("README", "README.md").is_some());
    }

    #[test]
    fn positions_count_characters_not_bytes() {
        let (_, positions) = fuzzy_score("ob", "åäö/ob").unwrap();
        assert_eq!(positions, vec![4, 5]);
    }

    #[test]
    fn a_query_longer_than_the_candidate_does_not_match() {
        assert_eq!(fuzzy_score("abc", "ab"), None);
        assert_eq!(fuzzy_score("a", ""), None);
    }

    #[test]
    fn a_gap_that_costs_more_than_a_match_earns_still_matches() {
        // The alignment's running score goes below zero here: it is
        // still an alignment, and only a missing character excludes.
        let candidate = format!("a{}b", "x".repeat(100));
        let (score, positions) = fuzzy_score("ab", &candidate).unwrap();
        assert_eq!(positions, vec![0, 101]);
        assert!(score < 0);
        assert!(score < self::score("ab", "axb"));
    }

    #[test]
    fn a_character_matches_what_lower_cases_to_it_outside_ascii() {
        // The Kelvin sign lower-cases to an ASCII `k`.
        assert_eq!(fuzzy_score("k", "\u{212a}").unwrap().1, vec![0]);
        assert!(fuzzy_score("\u{212a}", "k").is_none());
        assert!(fuzzy_score("K", "\u{212a}").is_none());
        assert!(fuzzy_score("k", "x\u{212a}").is_some());
    }

    #[test]
    fn an_ascii_query_with_an_upper_case_letter_matches_the_same_letters_exactly() {
        // The case-sensitive pre-filter must not drop an exact match.
        assert_eq!(fuzzy_score("Ab", "Ab").unwrap().1, vec![0, 1]);
        assert_eq!(fuzzy_score("Ab", "xAyb").unwrap().1, vec![1, 3]);
        assert!(fuzzy_score("Ab", "ab").is_none());
        assert!(fuzzy_score("Ab", "bA").is_none());
    }

    /// Alignments of equal score are told apart the same way every
    /// time, so a result does not move between runs or versions: the
    /// plain programme and the matcher place a tie alike.
    fn placed(query: &str, candidate: &str) -> Vec<usize> {
        let got = fuzzy_score(query, candidate).unwrap();
        assert_eq!(Some(got.clone()), plain_score(query, candidate));
        got.1
    }

    #[test]
    fn of_two_earlier_matches_with_one_total_the_earlier_is_kept() {
        // `a` at 0 (word start) and `a` at 10 (not) leave the same
        // total before the `b`; the gap is the longer for the first.
        assert_eq!(placed("ab", "axxxxxxxxxaxb"), vec![0, 12]);
        assert_eq!(placed("ba", "bbbxxxxx_xb_xaaa"), vec![0, 13]);
        assert_eq!(placed("bab", "b_xaxaxb"), vec![0, 3, 7]);
    }

    #[test]
    fn the_same_tie_holds_when_the_earlier_match_is_met_inside_the_scan() {
        assert_eq!(placed("ab", "a_xbxxbaxxa_bxa_"), vec![0, 12]);
        assert_eq!(placed("baa", "xbxxaxxax_a"), vec![1, 4, 10]);
    }

    #[test]
    fn a_run_and_a_gap_of_equal_score_resolve_to_the_run_or_the_gap_alike_each_time() {
        assert_eq!(placed("aba", "_xxabbaabxa_"), vec![3, 5, 6]);
        assert_eq!(placed("aab", "aaxxaa_xaxxab"), vec![0, 11, 12]);
    }

    /// The matcher as it was before it was made cheaper (2026-10-25):
    /// the full dynamic programme over every query character and every
    /// candidate character, with fresh tables per candidate. The test
    /// oracle for the cheaper one.
    fn plain_score(query: &str, candidate: &str) -> Option<(i64, Vec<usize>)> {
        let q: Vec<char> = query.chars().collect();
        if q.is_empty() {
            return Some((0, Vec::new()));
        }
        let c: Vec<char> = candidate.chars().collect();
        if q.len() > c.len() {
            return None;
        }
        let insensitive = !q.iter().any(|ch| ch.is_uppercase());
        let same =
            |a: char, b: char| a == b || (insensitive && a.to_lowercase().eq(b.to_lowercase()));
        let width = c.len();
        // best[i][j]: the best score with q[i] matched at c[j]; from[i][j]:
        // where q[i - 1] sits in that alignment.
        let mut best = vec![vec![NONE; width]; q.len()];
        let mut from = vec![vec![0usize; width]; q.len()];
        for (i, &qc) in q.iter().enumerate() {
            // The best `best[i - 1][k] + k` over k <= j - 2, with its k: a
            // gap of g characters costs GAP_OPEN + (g - 1) * GAP_EXTEND.
            let mut spread: Option<(i64, usize)> = None;
            for j in 0..width {
                if j >= 2 && i > 0 && best[i - 1][j - 2] > NONE {
                    let value = best[i - 1][j - 2] + (j - 2) as i64 * GAP_EXTEND;
                    if spread.is_none_or(|(v, _)| value > v) {
                        spread = Some((value, j - 2));
                    }
                }
                if !same(c[j], qc) {
                    continue;
                }
                let here = MATCH
                    + if plain_word_start(&c, j) {
                        WORD_START
                    } else {
                        0
                    };
                if i == 0 {
                    best[0][j] = here;
                    continue;
                }
                let mut choice: Option<(i64, usize)> = None;
                if j >= 1 && best[i - 1][j - 1] > NONE {
                    choice = Some((best[i - 1][j - 1] + CONSECUTIVE, j - 1));
                }
                if let Some((v, k)) = spread {
                    let value = v - GAP_OPEN - j as i64 * GAP_EXTEND + 2 * GAP_EXTEND;
                    if choice.is_none_or(|(w, _)| value > w) {
                        choice = Some((value, k));
                    }
                }
                if let Some((value, k)) = choice {
                    best[i][j] = here + value;
                    from[i][j] = k;
                }
            }
        }
        let last = q.len() - 1;
        let (end, top) = (0..width)
            .filter(|&j| best[last][j] > NONE)
            .map(|j| (j, best[last][j]))
            .fold(None, |acc: Option<(usize, i64)>, (j, v)| match acc {
                Some((_, w)) if w >= v => acc,
                _ => Some((j, v)),
            })?;
        let mut positions = vec![0; q.len()];
        let mut j = end;
        for i in (0..q.len()).rev() {
            positions[i] = j;
            j = from[i][j];
        }
        Some((top - width as i64, positions))
    }

    fn plain_word_start(c: &[char], j: usize) -> bool {
        let Some(&prev) = j.checked_sub(1).map(|p| &c[p]) else {
            return true;
        };
        matches!(prev, '/' | '\\' | '_' | '-' | '.' | ' ')
            || (prev.is_lowercase() && c[j].is_uppercase())
    }

    proptest! {
        #[test]
        fn positions_spell_the_query_and_the_result_is_sorted(
            query in "[a-cA-C/_ ]{0,4}",
            candidates in proptest::collection::vec("[a-cA-C/_ .]{0,10}", 0..8),
        ) {
            let found = fuzzy_match(&query, candidates.iter().map(String::as_str));
            let insensitive = !query.chars().any(char::is_uppercase);
            let same = |a: char, b: char| {
                a == b || (insensitive && a.to_lowercase().eq(b.to_lowercase()))
            };
            for m in &found {
                let chars: Vec<char> = candidates[m.index].chars().collect();
                prop_assert_eq!(m.positions.len(), query.chars().count());
                prop_assert!(m.positions.windows(2).all(|w| w[0] < w[1]));
                for (p, q) in m.positions.iter().zip(query.chars()) {
                    prop_assert!(same(chars[*p], q));
                }
            }
            for pair in found.windows(2) {
                prop_assert!(
                    pair[0].score > pair[1].score
                        || (pair[0].score == pair[1].score && pair[0].index < pair[1].index)
                );
            }
            // Nothing that matches is left out.
            let expected = candidates
                .iter()
                .filter(|c| {
                    let mut chars = c.chars();
                    query.chars().all(|q| chars.any(|ch| same(ch, q)))
                })
                .count();
            prop_assert_eq!(found.len(), expected);
        }
        #[test]
        fn the_matcher_scores_and_places_as_the_plain_dynamic_programme(
            query in "[a-dA-D/_. åÅK\u{212a}İi-]{0,5}",
            candidate in "[a-dA-D/_. åÅK\u{212a}İi-]{0,24}",
        ) {
            prop_assert_eq!(fuzzy_score(&query, &candidate), plain_score(&query, &candidate));
        }

        #[test]
        fn the_ranking_is_the_plain_programmes_sorted_by_score_then_input_order(
            query in "[a-cA-C/_]{0,3}",
            candidates in proptest::collection::vec("[a-cA-C/_ .]{0,12}", 0..12),
        ) {
            let mut expected: Vec<FuzzyMatch> = candidates
                .iter()
                .enumerate()
                .filter_map(|(index, c)| {
                    let (score, positions) = plain_score(&query, c)?;
                    Some(FuzzyMatch { index, score, positions })
                })
                .collect();
            expected.sort_by(|a, b| b.score.cmp(&a.score).then(a.index.cmp(&b.index)));
            prop_assert_eq!(fuzzy_match(&query, candidates.iter().map(String::as_str)), expected);
        }
    }
}
