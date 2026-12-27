//! What the tests of `editorconfig` share (story
//! editorconfig-in-bounded-time): directory trees, a generator of
//! patterns that match a name about half the time, what such a pattern
//! means by the EditorConfig specification, and what `ec4rs` makes of it.
#![allow(dead_code)]

#[cfg(target_os = "linux")]
pub mod child;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use pathlamp_fs::{EditorConfig, editorconfig};

/// A directory of its own, removed when dropped.
pub struct Tree {
    pub root: PathBuf,
    _temp: tempfile::TempDir,
}

impl Tree {
    pub fn new() -> Tree {
        let temp = tempfile::Builder::new().prefix("pl-ec-").tempdir().unwrap();
        let root = pathlamp_platform::paths::canonicalize(temp.path()).unwrap();
        Tree { root, _temp: temp }
    }

    /// One with this `.editorconfig` at its top, and none above it read.
    pub fn with(sections: &str) -> Tree {
        let tree = Tree::new();
        tree.write(".editorconfig", format!("root = true\n{sections}"));
        tree
    }

    pub fn write(&self, name: &str, content: impl AsRef<[u8]>) -> PathBuf {
        let path = self.root.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, content).unwrap();
        path
    }

    /// What applies to the file `name`, which need not exist.
    pub fn look_up(&self, name: &str) -> EditorConfig {
        editorconfig(&self.root.join(name))
    }
}

/// Whether `editorconfig` applies a section `[pattern]` to `name`, a path
/// relative to the directory of the file.
pub fn applies(pattern: &str, name: &str) -> bool {
    let tree = Tree::with(&format!("[{pattern}]\ntab_width = 7\n"));
    tree.look_up(name).tab_width == Some(7)
}

/// The numbers a generator draws from a seed (splitmix64).
pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// A number from 0 to `end`, without `end`.
    pub fn below(&mut self, end: usize) -> usize {
        usize::try_from(self.next() % end as u64).unwrap()
    }

    pub fn percent(&mut self, chance: usize) -> bool {
        self.below(100) < chance
    }

    pub fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[self.below(from.len())]
    }
}

/// One part of a pattern.
#[derive(Debug, Clone, PartialEq)]
pub enum Part {
    Char(char),
    /// `/`
    Slash,
    /// `/**/`: a slash, or two with anything between them.
    Deep,
    /// `?`
    One,
    /// `*`
    Star,
    /// `**`
    Stars,
    /// `[a-c_]`, or `[!a-c_]` with `not`.
    Class {
        not: bool,
        ranges: Vec<(char, char)>,
    },
    /// `{1..9}`
    Number(i64, i64),
    /// `{a,b}`
    OneOf(Vec<Vec<Part>>),
}

/// A pattern as parts: with a slash it begins with [`Part::Slash`] or
/// [`Part::Deep`] and is for the whole path below the directory of the
/// file, and without one it is for the name in any directory below it.
#[derive(Debug, Clone)]
pub struct Pattern {
    pub parts: Vec<Part>,
    /// The first slash is left out when there is another.
    pub bare: bool,
}

/// What a name in a path is made of.
const NAME: &[char] = &[
    'a', 'b', 'c', 'm', 'x', 'A', '1', '2', '0', '7', '.', '-', '_', 'é', '木', ' ', '{', '}', ',',
    '[', ']', '!', '#', ';', '*', '?',
];
/// The same without the characters that mean something in a pattern and
/// with the usual ones more often.
const PLAIN: &[char] = &[
    'a', 'a', 'b', 'b', 'c', 'x', 'm', '1', '2', '3', '0', '.', '.', '-', '_', 'é',
];

/// A path of one to three names.
pub fn some_path(rng: &mut Rng) -> String {
    let names: Vec<String> = (0..=rng.below(3))
        .map(|_| {
            loop {
                let from = if rng.percent(80) { PLAIN } else { NAME };
                let len = 1 + rng.below(6);
                let name: String = (0..len).map(|_| rng.pick(from)).collect();
                // Windows has no such names, and `.` and `..` are none.
                let ends = [' ', '.'];
                if !name.starts_with(' ')
                    && !name.ends_with(ends)
                    && !(cfg!(windows) && name.contains(['*', '?']))
                {
                    break name;
                }
            }
        })
        .collect();
    names.join("/")
}

/// A pattern made from the path `name` by putting other parts in the
/// place of its characters, and about every other time with a mistake.
pub fn pattern_for(name: &str, rng: &mut Rng) -> Pattern {
    loop {
        let whole = rng.percent(50);
        let text: Vec<char> = if whole {
            format!("/{name}").chars().collect()
        } else {
            name.rsplit('/').next().unwrap().chars().collect()
        };
        let mut parts = parts_for(&text, whole, 2, rng);
        if rng.percent(60) {
            spoil(&mut parts, rng);
        }
        let bare = rng.percent(50);
        if well_formed(&parts, whole) {
            return Pattern { parts, bare };
        }
    }
}

fn parts_for(text: &[char], top: bool, depth: usize, rng: &mut Rng) -> Vec<Part> {
    let mut parts = Vec::new();
    let mut at = 0;
    while at < text.len() {
        let c = text[at];
        let segment = text[at..].iter().take_while(|c| **c != '/').count();
        if c == '/' {
            let next = text[at + 1..].iter().position(|c| *c == '/');
            match next {
                Some(names) if top && rng.percent(25) => {
                    parts.push(Part::Deep);
                    at += names + 2;
                }
                _ => {
                    parts.push(if top && rng.percent(15) {
                        Part::Deep
                    } else {
                        Part::Slash
                    });
                    at += 1;
                }
            }
            continue;
        }
        match rng.below(100) {
            0..60 => {
                let digits = text[at..].iter().take_while(|c| c.is_ascii_digit()).count();
                let minus = usize::from(at > 0 && text[at - 1] == '-');
                if digits > 0 && rng.percent(40) {
                    let number: i64 = text[at..at + digits]
                        .iter()
                        .collect::<String>()
                        .parse()
                        .unwrap();
                    let below = i64::try_from(rng.below(12)).unwrap();
                    let above = i64::try_from(rng.below(12)).unwrap();
                    if minus == 1 && parts.last() == Some(&Part::Char('-')) && rng.percent(50) {
                        parts.pop();
                        parts.push(Part::Number(-number - below, -number + above));
                    } else {
                        parts.push(Part::Number(number - below, number + above));
                    }
                    at += digits;
                } else {
                    parts.push(Part::Char(c));
                    at += 1;
                }
            }
            60..70 => {
                parts.push(Part::One);
                at += 1;
            }
            70..80 => {
                parts.push(Part::Star);
                at += rng.below(segment + 1);
            }
            80..83 if top || depth == 2 => {
                parts.push(Part::Stars);
                at += rng.below(text.len() - at + 1);
            }
            83..92 => {
                let not = rng.percent(35);
                let mut ranges = if not { vec![] } else { vec![(c, c)] };
                for _ in 0..=rng.below(3) {
                    let range = if rng.percent(40) {
                        rng.pick(&[('a', 'c'), ('0', '4'), ('m', 'z'), ('a', 'z')])
                    } else {
                        let c = rng.pick(NAME);
                        (c, c)
                    };
                    ranges.push(range);
                }
                parts.push(Part::Class { not, ranges });
                at += 1;
            }
            _ if depth > 0 => {
                let mut long = 1 + rng.below((text.len() - at).min(5));
                // An alternative does not end with a slash.
                while text[at + long - 1] == '/' {
                    long -= 1;
                }
                let mut options = vec![parts_for(&text[at..at + long], false, depth - 1, rng)];
                for _ in 0..=rng.below(2) {
                    let other: Vec<char> = (0..rng.below(4)).map(|_| rng.pick(PLAIN)).collect();
                    let place = rng.below(options.len() + 1);
                    options.insert(place, parts_for(&other, false, depth - 1, rng));
                }
                parts.push(Part::OneOf(options));
                at += long;
            }
            _ => {
                parts.push(Part::Char(c));
                at += 1;
            }
        }
    }
    parts
}

/// Puts a mistake into `parts`.
fn spoil(parts: &mut Vec<Part>, rng: &mut Rng) {
    let at = rng.below(parts.len());
    match &mut parts[at] {
        Part::Number(low, high) => {
            let wide = *high - *low + 1;
            (*low, *high) = (*low + wide, *high + wide);
        }
        Part::Class { not, .. } => *not = !*not,
        Part::OneOf(options) => {
            let option = rng.below(options.len());
            options[option].push(Part::Char(rng.pick(PLAIN)));
        }
        part @ (Part::Char(_) | Part::One) => *part = Part::Char(rng.pick(PLAIN)),
        Part::Slash | Part::Deep | Part::Star | Part::Stars => {
            parts.insert(at + 1, Part::Char(rng.pick(PLAIN)));
        }
    }
}

/// Whether what is written of `parts` reads as those parts, and as what
/// the specification says something about.
fn well_formed(parts: &[Part], whole: bool) -> bool {
    let slash = |part: &Part| matches!(part, Part::Slash | Part::Deep);
    let begins = parts.first().is_some_and(slash);
    let last = parts.last().is_some_and(|last| !slash(last));
    begins == whole
        && reads_as_written(parts)
        && last
        && (whole || !has_slash(parts))
        && !(parts.len() <= 2 && parts.last().is_some_and(may_be_empty))
}

/// Whether no two parts beside each other, in an alternative either, are
/// written as something else.
fn reads_as_written(parts: &[Part]) -> bool {
    let starry = |part: &Part| matches!(part, Part::Star | Part::Stars);
    let slash = |part: &Part| matches!(part, Part::Slash | Part::Deep);
    let pairs = parts.windows(2).all(|pair| {
        let (a, b) = (&pair[0], &pair[1]);
        !(starry(a) && starry(b)
            || slash(a) && slash(b)
            || slash(a) && *b == Part::Stars
            || *a == Part::Stars && slash(b)
            // An alternative that is empty is not beside a slash.
            || slash(a) && may_be_empty(b)
            || may_be_empty(a) && slash(b))
    });
    pairs
        && parts.iter().all(|part| match part {
            Part::OneOf(options) => options.iter().all(|option| reads_as_written(option)),
            _ => true,
        })
}

fn may_be_empty(part: &Part) -> bool {
    matches!(part, Part::OneOf(options) if options.iter().any(|option| option.iter().all(|part| {
        matches!(part, Part::Star | Part::Stars) || may_be_empty(part)
    })))
}

fn has_slash(parts: &[Part]) -> bool {
    parts.iter().any(|part| match part {
        Part::Slash | Part::Deep => true,
        Part::OneOf(options) => options.iter().any(|option| has_slash(option)),
        _ => false,
    })
}

impl Pattern {
    /// The pattern as it is written between `[` and `]`.
    pub fn text(&self) -> String {
        let mut text = String::new();
        write(&self.parts, &mut text);
        match text.strip_prefix('/') {
            Some(rest) if self.bare && rest.contains('/') => rest.to_owned(),
            _ => text,
        }
    }

    /// Whether the pattern is for the path `name` by the specification;
    /// nothing where that leaves open what is meant.
    pub fn means(&self, name: &str) -> Option<bool> {
        let readings = [(false, false), (false, true), (true, false), (true, true)];
        let mut answers = readings.map(|(not_takes_slash, whole_numbers)| {
            Reading {
                text: format!("/{name}").chars().collect(),
                not_takes_slash,
                whole_numbers,
            }
            .is_match(&self.parts)
        });
        answers.sort_unstable();
        (answers[0] == answers[3]).then_some(answers[0])
    }
}

fn write(parts: &[Part], text: &mut String) {
    let escaped = |c: char, text: &mut String| {
        if "\\*?[]{},!-".contains(c) {
            text.push('\\');
        }
        text.push(c);
    };
    for part in parts {
        match part {
            // Nothing is special about these two outside of brackets.
            Part::Char(c @ ('-' | '!')) => text.push(*c),
            Part::Char(c) => escaped(*c, text),
            Part::Slash => text.push('/'),
            Part::Deep => text.push_str("/**/"),
            Part::One => text.push('?'),
            Part::Star => text.push('*'),
            Part::Stars => text.push_str("**"),
            Part::Class { not, ranges } => {
                text.push_str(if *not { "[!" } else { "[" });
                for (first, last) in ranges {
                    escaped(*first, text);
                    if first != last {
                        text.push('-');
                        escaped(*last, text);
                    }
                }
                text.push(']');
            }
            Part::Number(low, high) => text.push_str(&format!("{{{low}..{high}}}")),
            Part::OneOf(options) => {
                for (i, option) in options.iter().enumerate() {
                    text.push(if i == 0 { '{' } else { ',' });
                    write(option, text);
                }
                text.push('}');
            }
        }
    }
}

/// One way to read the specification where it leaves something open.
struct Reading {
    /// The path below the directory of the file, after a slash.
    text: Vec<char>,
    /// `[!a]` is also for a slash.
    not_takes_slash: bool,
    /// `{1..9}` takes all the digits there are, and -0 is no number.
    whole_numbers: bool,
}

impl Reading {
    fn is_match(&self, parts: &[Part]) -> bool {
        let starts = if has_slash(parts) {
            BTreeSet::from([0])
        } else {
            (1..=self.text.len())
                .filter(|at| self.text[at - 1] == '/')
                .collect()
        };
        self.ends(parts, starts).contains(&self.text.len())
    }

    /// Where the text that `parts` is for ends, when it starts at one of
    /// `starts`.
    fn ends(&self, parts: &[Part], starts: BTreeSet<usize>) -> BTreeSet<usize> {
        parts.iter().fold(starts, |starts, part| {
            starts
                .iter()
                .flat_map(|&at| self.ends_of(part, at))
                .collect()
        })
    }

    fn ends_of(&self, part: &Part, at: usize) -> BTreeSet<usize> {
        let one = |is: &dyn Fn(char) -> bool| {
            let next = self.text.get(at).filter(|c| is(**c));
            next.map(|_| at + 1).into_iter().collect()
        };
        let run = |is: &dyn Fn(char) -> bool| {
            let long = self.text[at..].iter().take_while(|c| is(**c)).count();
            (at..=at + long).collect()
        };
        match part {
            Part::Char(c) => one(&|next| next == *c),
            Part::Slash => one(&|next| next == '/'),
            Part::One => one(&|next| next != '/'),
            Part::Star => run(&|next| next != '/'),
            Part::Stars => run(&|_| true),
            Part::Deep => {
                let between = [Part::Slash, Part::Stars, Part::Slash];
                let mut ends = self.ends(&between, BTreeSet::from([at]));
                ends.extend(self.ends_of(&Part::Slash, at));
                ends
            }
            Part::Class { not, ranges } => one(&|next| {
                let within = ranges.iter().any(|(a, b)| (*a..=*b).contains(&next));
                within != *not && (next != '/' || self.not_takes_slash)
            }),
            Part::Number(low, high) => self.numbers(at, *low, *high),
            Part::OneOf(options) => options
                .iter()
                .flat_map(|option| self.ends(option, BTreeSet::from([at])))
                .collect(),
        }
    }

    fn numbers(&self, at: usize, low: i64, high: i64) -> BTreeSet<usize> {
        let digit = |at: usize| self.text.get(at).is_some_and(char::is_ascii_digit);
        let first = at + usize::from(self.text.get(at) == Some(&'-'));
        let long = (first..).take_while(|at| digit(*at)).count();
        (1..=long)
            .map(|digits| first + digits)
            // No number is written with a zero before it, and -0 may be one.
            .filter(|end| {
                let zero = *end == first + 1 && (first == at || !self.whole_numbers);
                self.text[first] != '0' || zero
            })
            .filter(|end| {
                let number: String = self.text[at..*end].iter().collect();
                (low..=high).contains(&number.parse().unwrap())
            })
            .filter(|end| {
                let before = first == at && at > 0 && digit(at - 1);
                !self.whole_numbers || !(digit(*end) || before)
            })
            .collect()
    }
}

/// Whether `ec4rs` applies a section with `pattern` to the path `name`.
pub fn ec4rs_applies(pattern: &str, name: &str) -> bool {
    ec4rs::Section::new(pattern).applies_to(Path::new(name))
}

/// A pattern for `name` as [`pattern_for`] makes them, about which there
/// is no doubt.
pub fn settled_pattern_for(name: &str, rng: &mut Rng) -> (Pattern, bool) {
    loop {
        let pattern = pattern_for(name, rng);
        if let Some(means) = pattern.means(name) {
            return (pattern, means);
        }
    }
}
