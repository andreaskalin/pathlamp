//! White space at the edge of a footnote's label.
//!
//! comrak normalises the label of a reference when it numbers it, and once
//! more when it comes by it again, as it does in a definition that refers to
//! itself. White space other than the blank, the tab and the line end becomes
//! a blank the first time, which is cut off an edge the second time; comrak
//! then panics, as it finds no footnote of that label. So it is given other
//! characters for such white space, each as long as what it stands for, and
//! they are put back in what it reads.

use std::collections::HashSet;
use std::ops::RangeInclusive;

/// What stands for the white space at the edges of the labels.
#[derive(Default)]
pub(crate) struct StandIns(Vec<(char, char)>);

impl StandIns {
    /// `text` as comrak can read it, byte for byte, and what stands in it for
    /// what; `None` if no footnote's definition has such a label.
    ///
    /// Without such a definition no reference goes wrong either. With one,
    /// the labels of the references get the stand-ins too, so that they
    /// refer to it as before.
    pub(crate) fn read(text: &str) -> Option<(String, StandIns)> {
        if !is_defined(text) {
            return None;
        }
        let mut stand_ins = StandIns::default();
        let mut free = Free::beside(text);
        let mut read = String::with_capacity(text.len());
        for part in text.split_inclusive(']') {
            let last = part.rfind(OPEN).filter(|_| part.ends_with(']'));
            let Some(last) = last else {
                read.push_str(part);
                continue;
            };
            let label = last + OPEN.len();
            let after = label + part[label..part.len() - 1].trim_end().len();
            let mut leads = false;
            for (at, c) in part.char_indices() {
                leads = part[..at].ends_with(OPEN) || leads && c.is_whitespace();
                read.push(if is_odd(c) && (leads || at >= after) {
                    stand_ins.of(c, &mut free)?
                } else {
                    c
                });
            }
        }
        Some((read, stand_ins))
    }

    /// What stands for `space`.
    fn of(&mut self, space: char, free: &mut Free) -> Option<char> {
        if let Some((stand_in, _)) = self.0.iter().find(|(_, written)| *written == space) {
            return Some(*stand_in);
        }
        let stand_in = free.next(space.len_utf8())?;
        self.0.push((stand_in, space));
        Some(stand_in)
    }

    /// Puts back in `text` what is written.
    pub(crate) fn put_back(&self, text: String) -> String {
        if self.0.is_empty() {
            return text;
        }
        let written = |c| self.0.iter().find(|(stand_in, _)| *stand_in == c);
        text.chars()
            .map(|c| written(c).map_or(c, |(_, space)| *space))
            .collect()
    }
}

const OPEN: &str = "[^";

/// White space that comrak makes a blank of but does not cut off.
fn is_odd(c: char) -> bool {
    c.is_whitespace() && !BLANKS.contains(&c)
}

/// The white space that no label of a definition has.
const BLANKS: [char; 4] = [' ', '\t', '\n', '\r'];

/// Whether `text` may have a definition whose label has odd white space at an
/// edge.
fn is_defined(text: &str) -> bool {
    if !text.contains(OPEN) {
        return false;
    }
    let mut parts = text.split(']').peekable();
    while let Some(part) = parts.next() {
        if !parts.peek().is_some_and(|next| next.starts_with(':')) {
            continue;
        }
        let word = part.rsplit(BLANKS).next().unwrap_or(part);
        let mut labels = word.split(OPEN).skip(1).peekable();
        if labels.peek().is_some() && word.ends_with(is_odd)
            || labels.any(|label| label.starts_with(is_odd))
        {
            return true;
        }
    }
    false
}

/// The characters that can be stand-ins, by their length, unless they are
/// white space: no punctuation, and of no use in a text.
const UNUSUAL: [RangeInclusive<char>; 3] = [
    '\u{1}'..='\u{1f}',
    '\u{80}'..='\u{9f}',
    '\u{e000}'..='\u{f8ff}',
];

/// The unusual characters that can still be taken.
struct Free {
    taken: HashSet<char>,
}

impl Free {
    /// Those that `text` does not have, not as an entity either.
    fn beside(text: &str) -> Free {
        let entities = text.split("&#").skip(1).filter_map(|entity| {
            let (digits, radix) = match entity.strip_prefix(['x', 'X']) {
                Some(digits) => (digits, 16),
                None => (entity, 10),
            };
            let end = digits.find(|c: char| !c.is_digit(radix));
            let code = u32::from_str_radix(&digits[..end.unwrap_or(digits.len())], radix);
            code.ok().and_then(char::from_u32)
        });
        Free {
            taken: text.chars().chain(entities).collect(),
        }
    }

    /// One of `len` bytes, taken now.
    fn next(&mut self, len: usize) -> Option<char> {
        let mut unusual = UNUSUAL.get(len - 1)?.clone();
        unusual.find(|&c| !c.is_whitespace() && self.taken.insert(c))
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
                "[^k\u{a0}]: b\u{a0} [\u{a0}c] [^ k\u{a0} \n]\u{a0} [^\u{a0}k]",
                2,
            ),
            // The label of a reference has no bracket in it.
            ("[^\u{a0}[^k]: [^\u{a0}[^k]", 1),
            // White space of another kind, or of another number, and capitals.
            (
                "[^\u{a0}k l]: b\n[^\u{a0}Ka]: [^\u{2003}\u{a0}kA][^\u{a0}k]",
                3,
            ),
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

    #[test]
    fn a_definition_is_at_the_start_of_a_line_behind_marks_of_containers_and_others() {
        for before in [
            "",
            "a\n",
            "a\r",
            "\u{feff}",
            " > - + * 1. 23) \t",
            "a\n>>[^b]:[^c]: ",
        ] {
            let md = format!("{before}[^\u{a0}k]: b");
            assert!(StandIns::read(&md).is_some(), "{md:?}");
        }
        for before in [
            "a", "a ", "`", "> a ", "| ", "\\", "[^b] ", "[^b c]: ", "[^",
        ] {
            let md = format!("{before}[^\u{a0}k]: b");
            assert!(StandIns::read(&md).is_none(), "{md:?}");
        }
    }

    #[test]
    fn a_stand_in_is_not_in_the_text_not_as_an_entity_either() {
        let md =
            "\u{1}&#2;&#x0003;&#X4;&#0005;&#x6 &#x;&#99999999999;[^\u{c}\u{a0}]:\u{80}&#129;\u{7}";
        let (read, stand_ins) = StandIns::read(md).unwrap();
        assert!(read.contains("[^\u{8}\u{82}]:"), "{read:?}");
        assert_eq!(stand_ins.put_back(read), md);
    }

    /// The net has such a text then.
    #[test]
    fn a_text_with_every_unusual_character_is_left_as_it_is() {
        let all: String = UNUSUAL[0].clone().collect();
        assert!(StandIns::read(&format!("{all}[^\u{c}]:")).is_none());
    }
}
