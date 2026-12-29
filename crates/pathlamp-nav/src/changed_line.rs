//! Where a reload changed a text: the first line of the new text that
//! differs from the old one. Lines are the [`TextStore`]'s, compared
//! without their terminators, so a terminator at the very end starts no
//! line and a text whose lines are a prefix of the other's differs at
//! the line after its last.

use pathlamp_text::TextStore;

/// The first line, 1-based, at which `old` and `new` differ: the first
/// line whose text is not the same in both, or the line after the
/// shorter text's last when its lines are a prefix of the other's.
/// `None` when every line is the same in both.
pub fn first_differing_line(old: &TextStore, new: &TextStore) -> Option<usize> {
    if old.is_same(new) {
        return None;
    }
    let (old_count, new_count) = (old.line_count(), new.line_count());
    let shared = old_count.min(new_count);
    for line in 1..=shared {
        if old.line_text(line) != new.line_text(line) {
            return Some(line);
        }
    }
    (old_count != new_count).then_some(shared + 1)
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    fn differ(old: &str, new: &str) -> Option<usize> {
        first_differing_line(
            &TextStore::from_bytes(old.as_bytes()),
            &TextStore::from_bytes(new.as_bytes()),
        )
    }

    /// The texts of a store's lines, in order.
    fn lines(store: &TextStore) -> Vec<&str> {
        (1..=store.line_count())
            .map(|n| store.line_text(n).unwrap())
            .collect()
    }

    #[test]
    fn a_changed_third_line_is_line_3() {
        assert_eq!(
            differ("# A\n\nold third\n\nfifth\n", "# A\n\nnew third\n\nfifth\n"),
            Some(3)
        );
    }

    #[test]
    fn a_change_within_the_first_line_is_line_1() {
        assert_eq!(differ("abc\nd\n", "abd\nd\n"), Some(1));
    }

    #[test]
    fn equal_texts_have_no_differing_line() {
        assert_eq!(differ("", ""), None);
        assert_eq!(differ("a\nb\n", "a\nb\n"), None);
    }

    #[test]
    fn a_final_terminator_alone_changes_no_line() {
        assert_eq!(differ("a\nb", "a\nb\n"), None);
        assert_eq!(differ("a\nb\n", "a\nb"), None);
    }

    #[test]
    fn appended_lines_differ_at_the_line_after_the_old_last() {
        assert_eq!(differ("a\nb", "a\nb\nc"), Some(3));
        assert_eq!(differ("a\nb\n", "a\nb\nc\n"), Some(3));
        assert_eq!(differ("# A\n\ntext\n", "# A\n\ntext\n\nmore\n"), Some(4));
    }

    #[test]
    fn removed_last_lines_differ_at_the_line_after_the_new_last() {
        assert_eq!(differ("a\nb\nc\n", "a\nb\n"), Some(3));
        assert_eq!(differ("a\nb\nc", "a\nb"), Some(3));
    }

    #[test]
    fn an_empty_text_and_a_filled_one_differ_at_line_1() {
        assert_eq!(differ("", "x\n"), Some(1));
        assert_eq!(differ("x\n", ""), Some(1));
    }

    proptest! {
        /// Every line before the first differing line is equal in both
        /// texts, that line differs or one text has ended there, and
        /// texts with the same lines have none. The alphabet is small
        /// so that shared prefixes and equal texts are common.
        #[test]
        fn the_first_differing_line_is_the_first_line_not_equal_in_both(
            old in "[ab\n]{0,12}",
            new in "[ab\n]{0,12}",
        ) {
            let (old, new) = (
                TextStore::from_bytes(old.as_bytes()),
                TextStore::from_bytes(new.as_bytes()),
            );
            let (old_lines, new_lines) = (lines(&old), lines(&new));
            match first_differing_line(&old, &new) {
                None => prop_assert_eq!(&old_lines, &new_lines),
                Some(line) => {
                    prop_assert!(line >= 1);
                    for n in 0..line - 1 {
                        prop_assert!(n < old_lines.len() && n < new_lines.len(), "line {}", n + 1);
                        prop_assert_eq!(old_lines[n], new_lines[n], "line {}", n + 1);
                    }
                    let at = line - 1;
                    match (old_lines.get(at), new_lines.get(at)) {
                        (Some(a), Some(b)) => prop_assert_ne!(a, b),
                        (None, None) => prop_assert!(false, "both texts ended before line {}", line),
                        _ => {}
                    }
                }
            }
        }

        /// A text and itself have no differing line.
        #[test]
        fn a_text_and_itself_have_no_differing_line(text in "[ab\n]{0,16}") {
            prop_assert_eq!(differ(&text, &text), None);
        }
    }
}
