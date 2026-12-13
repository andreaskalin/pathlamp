//! Generic matching over any ordered list of named items: the list
//! filter (narrow and stay) and find (step to the next match, leave the
//! list alone). Directory listings use them, and so does any other list
//! of labels. Pure; the matcher is a case-insensitive substring test.

/// Whether `label` contains `text`, ignoring case. The empty `text`
/// matches everything.
pub fn matches(label: &str, text: &str) -> bool {
    text.is_empty() || label.to_lowercase().contains(&text.to_lowercase())
}

/// The indices of the `labels` that match `text`, in order.
pub fn filter_indices<S: AsRef<str>>(labels: &[S], text: &str) -> Vec<usize> {
    let needle = text.to_lowercase();
    labels
        .iter()
        .enumerate()
        .filter(|(_, l)| needle.is_empty() || l.as_ref().to_lowercase().contains(&needle))
        .map(|(i, _)| i)
        .collect()
}

/// Which way [`find`] steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Next,
    Prev,
}

/// The index of the next (or previous) label matching `text` strictly
/// after (before) `from`, wrapping around the ends; `from` itself is
/// the last candidate, so a lone match is found again. `None` when
/// nothing matches. `from` may be past the end.
pub fn find<S: AsRef<str>>(
    labels: &[S],
    from: usize,
    text: &str,
    direction: Direction,
) -> Option<usize> {
    let n = labels.len();
    (1..=n)
        .map(|step| match direction {
            Direction::Next => (from + step) % n,
            Direction::Prev => (from % n + n - step % n) % n,
        })
        .find(|&i| matches(labels[i].as_ref(), text))
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    const NAMES: [&str; 5] = ["Arch.md", "b.rs", "architecture.md", "c.txt", "march"];

    #[test]
    fn matching_ignores_case_and_empty_matches_all() {
        assert!(matches("README.md", "readme"));
        assert!(matches("x", ""));
        assert!(!matches("a.rs", ".md"));
    }

    #[test]
    fn filter_keeps_matching_indices_in_order() {
        assert_eq!(filter_indices(&NAMES, "arch"), [0, 2, 4]);
        assert_eq!(filter_indices(&NAMES, ""), [0, 1, 2, 3, 4]);
    }

    #[test]
    fn find_steps_and_wraps_both_ways() {
        assert_eq!(find(&NAMES, 0, "arch", Direction::Next), Some(2));
        assert_eq!(find(&NAMES, 4, "arch", Direction::Next), Some(0));
        assert_eq!(find(&NAMES, 0, "arch", Direction::Prev), Some(4));
        assert_eq!(find(&NAMES, 2, "arch", Direction::Prev), Some(0));
        assert_eq!(find(&NAMES, 1, "arch", Direction::Next), Some(2));
    }

    #[test]
    fn a_lone_match_is_found_again_and_no_match_is_none() {
        assert_eq!(find(&NAMES, 3, "c.txt", Direction::Next), Some(3));
        assert_eq!(find(&NAMES, 3, "zzz", Direction::Prev), None);
        assert_eq!(find::<&str>(&[], 0, "a", Direction::Next), None);
    }

    proptest! {
        #[test]
        fn find_returns_a_match_whenever_one_exists(
            labels in prop::collection::vec("[a-cA-C.]{0,4}", 0..8),
            from in 0usize..10,
            text in "[a-c]{0,2}",
            next in any::<bool>(),
        ) {
            let direction = if next { Direction::Next } else { Direction::Prev };
            let hits = filter_indices(&labels, &text);
            match find(&labels, from, &text, direction) {
                Some(i) => prop_assert!(hits.contains(&i)),
                None => prop_assert!(hits.is_empty()),
            }
        }

        #[test]
        fn stepping_next_through_all_matches_cycles_in_order(
            labels in prop::collection::vec("[a-c]{0,3}", 1..8),
            text in "[a-c]{1,2}",
        ) {
            let hits = filter_indices(&labels, &text);
            prop_assume!(!hits.is_empty());
            let mut at = hits[0];
            for k in 1..=hits.len() {
                at = find(&labels, at, &text, Direction::Next).unwrap();
                prop_assert_eq!(at, hits[k % hits.len()]);
            }
        }

        #[test]
        fn prev_undoes_next_from_a_match(
            labels in prop::collection::vec("[a-c]{0,3}", 1..8),
            text in "[a-c]{1,2}",
        ) {
            let hits = filter_indices(&labels, &text);
            prop_assume!(!hits.is_empty());
            let start = hits[0];
            let there = find(&labels, start, &text, Direction::Next).unwrap();
            prop_assert_eq!(find(&labels, there, &text, Direction::Prev), Some(start));
        }
    }
}
