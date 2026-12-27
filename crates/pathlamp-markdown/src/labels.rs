//! White space at the edge of a footnote's label.
//!
//! comrak normalises the label of a reference when it numbers it, and once
//! more when it comes by it again, as it does in a definition that refers to
//! itself. White space other than the blank, the tab and the line end becomes
//! a blank the first time, which is cut off an edge the second time; comrak
//! then panics, as it finds no footnote of that label. So it is given other
//! characters for such white space, each as long as what it stands for, and
//! they are put back in what it reads.

/// What stands for the white space at the edges of the labels.
#[derive(Default)]
pub(crate) struct StandIns(Vec<(char, char)>);

impl StandIns {
    /// `text` as comrak can read it, byte for byte, and what stands in it for
    /// what; `None` if no footnote's definition has such a label.
    pub(crate) fn read(_text: &str) -> Option<(String, StandIns)> {
        None
    }

    /// Puts back in `text` what is written.
    pub(crate) fn put_back(&self, text: String) -> String {
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_odd_space_at_an_edge_is_another_character_as_long_and_is_put_back() {
        for (md, edges) in [
            ("[^\u{c}]:", 1),
            ("a\n> [^\u{b}\u{a0}k\u{3000}]: b [^\u{b}\u{a0}k\u{3000}]", 6),
            // A reference may have blanks, and one is not in a definition.
            (
                "[^k\u{a0}]: b\u{a0} [\u{a0}c] [^ \u{a0}k\u{a0} \n]\u{a0}",
                3,
            ),
            ("[^\u{a0}[^k]: [^\u{a0}[^k]", 2),
        ] {
            let (read, stand_ins) = StandIns::read(md).expect(md);
            assert_eq!(read.len(), md.len(), "{md:?}");
            let other = read.char_indices().zip(md.char_indices());
            let other: Vec<_> = other.filter(|(read, written)| read != written).collect();
            assert_eq!(other.len(), edges, "{md:?}: {read:?}");
            for ((at, read), (written_at, written)) in other {
                assert_eq!(at, written_at, "{md:?}");
                assert!(written.is_whitespace() && !read.is_whitespace(), "{md:?}");
            }
            assert_eq!(stand_ins.put_back(read), md);
        }
    }
}
