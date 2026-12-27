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
use std::ops::{Range, RangeInclusive};

/// What stands for the white space at the edges of the labels.
#[derive(Default)]
pub(crate) struct StandIns(Vec<(char, char)>);

impl StandIns {
    /// `text` as comrak can read it, byte for byte, and what stands in it for
    /// what; `None` if no footnote's definition has such a label.
    ///
    /// Without such a definition no reference goes wrong either. The
    /// references to one get the stand-ins too, so that they refer to it as
    /// before. All other white space stays, since it is white space to
    /// emphasis.
    pub(crate) fn read(text: &str) -> Option<(String, StandIns)> {
        if !text.contains(OPEN) {
            return None;
        }
        let mut labels = odd_definitions(text);
        if labels.is_empty() {
            return None;
        }
        let names: HashSet<String> = labels.iter().map(|l| name(&text[l.clone()])).collect();
        labels.extend(references(text).filter(|l| names.contains(&name(&text[l.clone()]))));
        let mut odd: Vec<usize> = labels
            .into_iter()
            .flat_map(|label| odd_edges(text, label))
            .collect();
        odd.sort_unstable();
        odd.dedup();

        let mut stand_ins = StandIns::default();
        let mut free = Free::beside(text);
        let mut read = String::with_capacity(text.len());
        for at in odd {
            read.push_str(&text[read.len()..at]);
            let space = text[at..].chars().next()?;
            read.push(stand_ins.of(space, &mut free)?);
        }
        read.push_str(&text[read.len()..]);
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

/// Where the labels with odd white space at an edge are of what can be the
/// definitions of footnotes in `text`. One starts a line, behind the marks of
/// containers and other definitions; some of these are no definitions, such as
/// those in code.
fn odd_definitions(text: &str) -> Vec<Range<usize>> {
    // How long the marks are that `s` starts with: a list's has a blank.
    let marks = |s: &str| {
        let is_marker = |c: char| c.is_ascii_digit() || "-+*.)".contains(c);
        let is_mark = |c| is_marker(c) || " \t>\u{feff}".contains(c);
        let len = s.len() - s.trim_start_matches(is_mark).len();
        (!s[..len].ends_with(is_marker)).then_some(len)
    };
    let mut out = Vec::new();
    let mut start = 0;
    for line in text.split_inclusive(['\n', '\r']) {
        let end = start + line.len();
        let mut rest = line;
        while let Some(marks) = marks(rest)
            && let Some(label) = rest[marks..].strip_prefix(OPEN)
            && let Some(len) = label.find(|c| c == ']' || BLANKS.contains(&c))
            && let Some(after) = label[len..].strip_prefix("]:")
        {
            let at = end - label.len();
            if label[..len].starts_with(is_odd) || label[..len].ends_with(is_odd) {
                out.push(at..at + len);
            }
            rest = after;
        }
        start = end;
    }
    out
}

/// Where the labels are of what can be a reference to a footnote in `text`.
fn references(text: &str) -> impl Iterator<Item = Range<usize>> {
    let mut start = 0;
    text.split_inclusive(']').filter_map(move |part| {
        let open = part.rfind(OPEN).filter(|_| part.ends_with(']'));
        let label = open.map(|open| start + open + OPEN.len()..start + part.len() - 1);
        start += part.len();
        label
    })
}

/// `label` in the form that is the same for all that are one label to comrak.
fn name(label: &str) -> String {
    let mut out = String::with_capacity(label.len());
    for c in label.trim_matches(BLANKS).chars() {
        if !c.is_whitespace() {
            out.push(c);
        } else if !out.ends_with(' ') {
            out.push(' ');
        }
    }
    // By way of the capitals, `ß` is `ss`.
    out.to_uppercase().to_lowercase()
}

/// Where odd white space is at the edges of the label at `label` of `text`.
fn odd_edges(text: &str, label: Range<usize>) -> impl Iterator<Item = usize> {
    let within = &text[label.clone()];
    let first = within.len() - within.trim_start().len();
    let last = within.trim_end().len();
    let odd = within.char_indices().filter(|&(_, c)| is_odd(c));
    odd.filter(move |&(at, _)| at < first || at >= last)
        .map(move |(at, _)| label.start + at)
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
            "a", "a ", "`", "> a ", "| ", "\\", "[^b] ", "[^b c]: ", "[^", "*", "1.", "> -",
        ] {
            let md = format!("{before}[^\u{a0}k]: b");
            assert!(StandIns::read(&md).is_none(), "{md:?}");
        }
    }

    #[test]
    fn a_stand_in_is_not_in_the_text_not_as_an_entity_either() {
        let md = "\u{1}&#2;&#x0003;&#X4;&#0005;&#x6 &#x;&#99999999999;\n[^\u{c}\u{a0}]:\u{80}&#129;\u{7}";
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
