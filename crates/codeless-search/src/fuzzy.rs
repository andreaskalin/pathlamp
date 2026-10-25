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
    let mut found: Vec<FuzzyMatch> = candidates
        .into_iter()
        .enumerate()
        .filter_map(|(index, candidate)| {
            let (score, positions) = fuzzy_score(query, candidate)?;
            Some(FuzzyMatch {
                index,
                score,
                positions,
            })
        })
        .collect();
    found.sort_by(|a, b| b.score.cmp(&a.score).then(a.index.cmp(&b.index)));
    found
}

/// The score of one candidate and the matched character positions, or
/// `None` when the query does not match. Case is smart: insensitive
/// unless the query has an upper-case letter. Of all the ways to place
/// the query's characters in order, the best-scoring one is taken: a
/// bonus for a word start and for a run, a penalty per gap, and a
/// shorter candidate wins a tie.
pub fn fuzzy_score(query: &str, candidate: &str) -> Option<(i64, Vec<usize>)> {
    let q: Vec<char> = query.chars().collect();
    if q.is_empty() {
        return Some((0, Vec::new()));
    }
    let c: Vec<char> = candidate.chars().collect();
    if q.len() > c.len() {
        return None;
    }
    let insensitive = !q.iter().any(|ch| ch.is_uppercase());
    let same = |a: char, b: char| a == b || (insensitive && a.to_lowercase().eq(b.to_lowercase()));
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
            let here = MATCH + if word_start(&c, j) { WORD_START } else { 0 };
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
