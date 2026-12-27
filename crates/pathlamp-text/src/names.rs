//! Where names stand alone on a line, for many names at once.

use std::cmp::Reverse;
use std::collections::VecDeque;
use std::ops::Range;

/// A name to look for on a line, and the column (from 1, in scalar values)
/// from which its place is wanted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sought<'a> {
    pub name: &'a str,
    pub from: usize,
}

/// A place on a line: its byte offset in the line, and its 1-based column
/// in scalar values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    pub offset: usize,
    pub col: usize,
}

/// Where each of `sought` stands alone in `line`, in their order: the first
/// place at or after the column asked for, else the first of all. A name
/// stands alone when it is not part of a longer identifier: where it starts
/// or ends with a letter, a digit or `_`, the character beside it is none
/// of them. An empty name is nowhere.
///
/// The line, which may be a whole file, is gone through once, however many
/// names there are, however long they are and however they overlap.
pub fn places_alone(line: &str, sought: &[Sought<'_>]) -> Vec<Option<Place>> {
    let mut search = Search::new(line, sought);
    let mut begins = [false; 256];
    for name in &search.names {
        begins[usize::from(name.name.as_bytes()[0])] = true;
    }
    // Where the line is read to, and whether an identifier goes on there.
    let (mut at, mut inside) = (0, false);
    while search.left > 0 {
        if search.finder.at == ROOT {
            // Most of a line is no beginning of a name.
            let rest = &line.as_bytes()[at..];
            let Some(skipped) = rest.iter().position(|&byte| begins[usize::from(byte)]) else {
                break;
            };
            at += skipped;
            inside = line[..at].chars().next_back().is_some_and(is_part);
        }
        let next = line[at..].chars().next();
        if let Some(mark) = mark(inside, next) {
            search.finder.step(mark);
            search.take_found(at);
        }
        let Some(next) = next else {
            break;
        };
        inside = is_part(next);
        let end = at + next.len_utf8();
        for &byte in &line.as_bytes()[at..end] {
            search.finder.step(byte);
        }
        search.take_found(end);
        at = end;
    }
    search.places()
}

/// The names that are looked for on a line, and what is found.
struct Search<'a> {
    line: &'a str,
    sought: &'a [Sought<'a>],
    finder: Finder,
    /// By their numbers in the finder.
    names: Vec<Name<'a>>,
    /// How many of them want a place still.
    left: usize,
    places: Vec<Option<Place>>,
    /// The end of the last name found.
    last: Place,
}

/// A name that is looked for.
struct Name<'a> {
    name: &'a str,
    /// How many characters it has.
    chars: usize,
    /// Which of those sought want a place of it still, the one with the
    /// lowest column last.
    wanted: Vec<usize>,
    /// Its first place on the line.
    first: Option<Place>,
}

impl<'a> Search<'a> {
    fn new(line: &'a str, sought: &'a [Sought<'a>]) -> Search<'a> {
        let mut order: Vec<usize> = (0..sought.len())
            .filter(|&one| !sought[one].name.is_empty())
            .collect();
        order.sort_unstable_by_key(|&one| (sought[one].name, Reverse(sought[one].from)));
        let names: Vec<Name<'_>> = order
            .chunk_by(|&one, &other| sought[one].name == sought[other].name)
            .map(|wanted| Name {
                name: sought[wanted[0]].name,
                chars: sought[wanted[0]].name.chars().count(),
                wanted: wanted.to_vec(),
                first: None,
            })
            .collect();
        Search {
            line,
            sought,
            finder: Finder::new(names.iter().map(|name| name.name)),
            left: names.len(),
            names,
            places: vec![None; sought.len()],
            last: Place { offset: 0, col: 1 },
        }
    }

    /// Notes the names that the finder has found to end at byte `end`.
    fn take_found(&mut self, end: usize) {
        while let Some(found) = self.finder.found() {
            self.last = Place {
                offset: end,
                col: self.last.col + self.line[self.last.offset..end].chars().count(),
            };
            let name = &mut self.names[found];
            let place = Place {
                offset: end - name.name.len(),
                col: self.last.col - name.chars,
            };
            name.first.get_or_insert(place);
            let reached = |one: &mut usize| self.sought[*one].from <= place.col;
            while let Some(one) = name.wanted.pop_if(reached) {
                self.places[one] = Some(place);
            }
            if name.wanted.is_empty() {
                self.finder.forget(found);
                self.left -= 1;
            }
        }
    }

    /// The places, when the line has no more names.
    fn places(mut self) -> Vec<Option<Place>> {
        for name in self.names {
            for one in name.wanted {
                self.places[one] = name.first;
            }
        }
        self.places
    }
}

/// Whether `c` is a part of an identifier.
fn is_part(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The mark before an identifier, and the one after it. No UTF-8 text has
/// either byte. With both, a name is in the line just where it stands
/// alone.
const STARTS: u8 = 0xFF;
const ENDS: u8 = 0xFE;

/// The mark before `next`, or at the end of the text, where an identifier
/// goes on when it is `inside`.
fn mark(inside: bool, next: Option<char>) -> Option<u8> {
    match (inside, next.is_some_and(is_part)) {
        (false, true) => Some(STARTS),
        (true, false) => Some(ENDS),
        _ => None,
    }
}

/// The bytes of `name` and its marks.
fn marked(name: &str) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(name.len() + 2);
    let mut inside = false;
    for c in name.chars() {
        bytes.extend(mark(inside, Some(c)));
        bytes.extend(c.encode_utf8(&mut [0; 4]).bytes());
        inside = is_part(c);
    }
    bytes.extend(mark(inside, None));
    bytes
}

/// Finds many names in one pass over a line, as Aho and Corasick do: a
/// tree of the marked names, where each node knows the longest other one
/// that the text read so far ends with too.
struct Finder {
    /// The root first, and the children of one beside each other.
    nodes: Vec<Node>,
    /// The byte that leads to each node; those of the children of one are
    /// in order.
    bytes: Vec<u8>,
    /// The node where each name ends.
    ends: Vec<usize>,
    /// The longest beginning of a name that the text read so far ends with.
    at: usize,
    /// The node from which the next name that ends here is looked for.
    next: usize,
}

struct Node {
    children: Range<usize>,
    /// The longest other node that the text of this one ends with.
    shorter: usize,
    /// The longest of those that may have a name, the root for none.
    shorter_name: usize,
    /// The number of the name that ends here, until it is forgotten.
    name: Option<usize>,
}

const ROOT: usize = 0;

impl Finder {
    /// For `names`, each there once and none empty, numbered in order.
    fn new<'a>(names: impl Iterator<Item = &'a str>) -> Finder {
        let mut names: Vec<(Vec<u8>, usize)> = names.map(marked).zip(0..).collect();
        names.sort_unstable();
        let mut finder = Finder {
            nodes: Vec::new(),
            bytes: vec![0],
            ends: vec![ROOT; names.len()],
            at: ROOT,
            next: ROOT,
        };
        // The nodes that are to be made, the shorter ones first: the names
        // that start with the text of each, its length and its parent.
        let mut to_make = VecDeque::from([(0..names.len(), 0, ROOT)]);
        while let Some((mut starting, length, parent)) = to_make.pop_front() {
            let node = finder.nodes.len();
            let (shorter, shorter_name) = finder.shorter_than(node, parent);
            let mut name = None;
            if let Some((bytes, number)) = names.get(starting.start)
                && bytes.len() == length
            {
                name = Some(*number);
                finder.ends[*number] = node;
                starting.start += 1;
            }
            let first = finder.bytes.len();
            let mut from = starting.start;
            for same in
                names[starting].chunk_by(|(one, _), (other, _)| one[length] == other[length])
            {
                finder.bytes.push(same[0].0[length]);
                to_make.push_back((from..from + same.len(), length + 1, node));
                from += same.len();
            }
            finder.nodes.push(Node {
                children: first..finder.bytes.len(),
                shorter,
                shorter_name,
                name,
            });
        }
        finder
    }

    /// What the new `node`, a child of `parent`, ends with. All shorter
    /// nodes are there.
    fn shorter_than(&self, node: usize, parent: usize) -> (usize, usize) {
        if parent == ROOT {
            return (ROOT, ROOT);
        }
        let shorter = self.after(self.nodes[parent].shorter, self.bytes[node]);
        let named = self.nodes[shorter].name.is_some();
        let shorter_name = if named {
            shorter
        } else {
            self.nodes[shorter].shorter_name
        };
        (shorter, shorter_name)
    }

    /// The longest node that the text of `node` and `byte` end with.
    fn after(&self, mut node: usize, byte: u8) -> usize {
        loop {
            let children = self.nodes[node].children.clone();
            if let Ok(child) = self.bytes[children.clone()].binary_search(&byte) {
                return children.start + child;
            }
            if node == ROOT {
                return ROOT;
            }
            node = self.nodes[node].shorter;
        }
    }

    /// Reads the next byte of the line.
    fn step(&mut self, byte: u8) {
        self.at = self.after(self.at, byte);
        self.next = self.at;
    }

    /// The next name that ends where the line is read to, the longest first.
    fn found(&mut self) -> Option<usize> {
        let mut node = self.next;
        while self.nodes[node].name.is_none() && node != ROOT {
            node = self.nodes[node].shorter_name;
        }
        // The names between are forgotten: nobody goes by them again.
        while self.next != node {
            let next = std::mem::replace(&mut self.nodes[self.next].shorter_name, node);
            self.next = next;
        }
        self.next = self.nodes[node].shorter_name;
        self.nodes[node].name
    }

    /// Finds the name with this number no more.
    fn forget(&mut self, name: usize) {
        self.nodes[self.ends[name]].name = None;
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    /// The columns of `(name, from)` in `line`, and that the offsets are
    /// those of the columns.
    #[track_caller]
    fn columns(line: &str, sought: &[(&str, usize)]) -> Vec<Option<usize>> {
        let sought: Vec<Sought<'_>> = sought
            .iter()
            .map(|&(name, from)| Sought { name, from })
            .collect();
        let places = places_alone(line, &sought);
        assert_eq!(places.len(), sought.len());
        let col = |(place, sought): (Option<Place>, &Sought<'_>)| {
            let place = place?;
            assert!(line[place.offset..].starts_with(sought.name));
            assert_eq!(line[..place.offset].chars().count() + 1, place.col);
            Some(place.col)
        };
        places.into_iter().zip(&sought).map(col).collect()
    }

    #[test]
    fn a_name_is_where_it_is_no_part_of_a_longer_one() {
        let line = "xhelp helper \u{e9}help help_ help";
        let sought = [("help", 1), ("helper", 1), ("xhelp", 1), ("hel", 1)];
        assert_eq!(columns(line, &sought), [Some(26), Some(7), Some(1), None]);
    }

    #[test]
    fn names_that_overlap_are_all_found_each_from_the_columns_asked_for() {
        let sought = [
            ("a-b", 2),
            ("a", 1),
            ("a-b-a", 1),
            ("-", 3),
            ("a-b", 1),
            ("a", 6),
            ("b-", 9),
        ];
        assert_eq!(
            columns("a-b-a-b", &sought),
            [
                Some(5),
                Some(1),
                Some(1),
                Some(4),
                Some(1),
                Some(1),
                Some(3)
            ]
        );
    }

    #[test]
    fn an_empty_name_and_no_names_are_nowhere() {
        assert_eq!(columns("a b", &[("", 1), ("b", 1)]), [None, Some(3)]);
        assert_eq!(columns("a b", &[]), []);
        assert_eq!(columns("", &[("a", 1)]), [None]);
    }

    /// By looking at each place of the line.
    fn plain(line: &str, name: &str, from: usize) -> Option<usize> {
        let part = |c: char| c.is_alphanumeric() || c == '_';
        let alone = |&(_, (at, _)): &(usize, (usize, char))| {
            line[at..].strip_prefix(name).is_some_and(|after| {
                let joined = |one: Option<char>, other: Option<char>| {
                    one.is_some_and(part) && other.is_some_and(part)
                };
                !joined(line[..at].chars().next_back(), name.chars().next())
                    && !joined(name.chars().next_back(), after.chars().next())
            })
        };
        let places = (1..).zip(line.char_indices()).filter(alone);
        let cols: Vec<usize> = places.map(|(col, _)| col).collect();
        let after = cols.iter().find(|col| **col >= from);
        after.or(cols.first()).copied()
    }

    proptest! {
        #[test]
        fn names_are_where_a_look_at_each_place_finds_them(
            line in "[ab\u{e9}\u{65e5} -]{0,40}",
            sought in proptest::collection::vec(("[ab\u{e9}\u{65e5} -]{1,5}", 1..45_usize), 0..40),
        ) {
            let sought: Vec<(&str, usize)> =
                sought.iter().map(|(name, from)| (name.as_str(), *from)).collect();
            let expected: Vec<Option<usize>> =
                sought.iter().map(|(name, from)| plain(&line, name, *from)).collect();
            prop_assert_eq!(columns(&line, &sought), expected);
        }
    }
}
