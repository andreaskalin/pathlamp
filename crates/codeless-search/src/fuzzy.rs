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

/// The candidates that `query` matches, best first, ties in input order.
pub fn fuzzy_match<'a>(
    query: &str,
    candidates: impl IntoIterator<Item = &'a str>,
) -> Vec<FuzzyMatch> {
    let _ = (query, candidates);
    Vec::new()
}

/// The score of one candidate and the matched character positions, or
/// `None` when the query does not match.
pub fn fuzzy_score(query: &str, candidate: &str) -> Option<(i64, Vec<usize>)> {
    let _ = (query, candidate);
    None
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
    }
}
