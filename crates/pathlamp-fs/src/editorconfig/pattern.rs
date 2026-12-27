//! The name of a section, matched with a path.
//!
//! Whoever wrote the file decides what is in the pattern, so nothing is
//! tried and taken back, and nothing calls itself. [`Pattern::is_for`]
//! goes through the parts once and keeps the set of all places of the
//! path that the parts so far can end at, one bit for each place, so
//! that a part costs a few operations for every 64 characters of the
//! path. An open brace keeps two such sets on a stack of its own.
//!
//! Where the EditorConfig specification does not say what is meant, this
//! is what the library `ec4rs` made of it, which pathlamp used before.

use std::cell::OnceCell;
use std::path::{Component, Path};

/// Places of a [`Name`], one bit for each.
type Places = Vec<u64>;

/// The path of a file below the directory of an `.editorconfig`, as a
/// pattern is matched with it.
///
/// It is written `/a/b.rs`, and place `n` is before character `n`. After
/// every slash there is a mark, which is no character: a place before a
/// mark says that the pattern had a slash last, and so may have another
/// for the same one. That is what lets `a/**/b` be for `a/b`, and `*/b`
/// not be for `b`, where the star is for nothing.
pub(super) struct Name {
    /// How many words a set of places has.
    words: usize,
    end: usize,
    slashes: Places,
    marks: Places,
    /// What is neither a slash nor a mark.
    others: Places,
    /// The other characters, each once and in order.
    chars: Vec<char>,
    /// For each number `n` up to that of `chars`, the places of the
    /// first `n` of them: a set for each range is the difference of two.
    of_first: Vec<u64>,
    /// Found out for the first number in a pattern.
    digits: OnceCell<Digits>,
}

/// Where the digits of a [`Name`] are, as numbers are looked for.
struct Digits {
    /// For each `n` up to 10, how many of the characters of the name are
    /// before the digit `n`.
    before: [usize; 11],
    /// The places after a digit other than zero.
    after_one: Places,
    zeros: Places,
    signs: Places,
    /// The places that 1, 2, 4, 8 and 16 digits come after, each with a
    /// word more, in which there are none.
    runs: [Places; 5],
}

impl Name {
    /// That of the relative path `below`.
    pub(super) fn new(below: &Path) -> Name {
        let mut text = Vec::new();
        for component in below.components() {
            let name = match component {
                Component::Normal(name) => name.to_string_lossy(),
                Component::ParentDir => "..".into(),
                _ => continue,
            };
            // The characters of a name; `None` twice is slash and mark.
            text.extend([None, None]);
            text.extend(name.chars().map(Some));
        }
        let mut chars: Vec<char> = text.iter().copied().flatten().collect();
        chars.sort_unstable();
        chars.dedup();
        let end = text.len();
        let words = end / 64 + 1;
        let mut name = Name {
            words,
            end,
            slashes: vec![0; words],
            marks: vec![0; words],
            others: vec![0; words],
            of_first: vec![0; words * (chars.len() + 1)],
            chars,
            digits: OnceCell::new(),
        };
        let mut slash = true;
        for (place, c) in text.into_iter().enumerate() {
            let (word, bit) = (place / 64, 1 << (place % 64));
            if let Some(c) = c {
                name.others[word] |= bit;
                let row = name.count(|other| other <= c);
                name.of_first[row * words + word] |= bit;
            } else {
                let which = if slash {
                    &mut name.slashes
                } else {
                    &mut name.marks
                };
                which[word] |= bit;
                slash = !slash;
            }
        }
        for at in words..name.of_first.len() {
            name.of_first[at] |= name.of_first[at - words];
        }
        name
    }

    /// How many of the characters are `below` something.
    fn count(&self, below: impl Fn(char) -> bool) -> usize {
        self.chars.partition_point(|c| below(*c))
    }

    /// The places of the first `n` characters.
    fn row(&self, n: usize) -> &[u64] {
        &self.of_first[n * self.words..][..self.words]
    }

    /// Adds the places of the characters `first` to `last` to `places`.
    fn add(&self, places: &mut [u64], first: char, last: char) {
        let (from, to) = (self.count(|c| c < first), self.count(|c| c <= last));
        if from < to {
            let (from, to) = (self.row(from), self.row(to));
            for ((place, to), from) in places.iter_mut().zip(to).zip(from) {
                *place |= to & !from;
            }
        }
    }

    /// Goes from each place in `now` over any characters but a slash.
    fn pass_others(&self, now: &mut [u64]) {
        let mut carry = false;
        for (i, now) in now.iter_mut().enumerate() {
            // The sum carries from a place to the end of its run, and
            // turns over every bit on the way but those of other places.
            let others = self.others[i];
            let (sum, over) = (*now & others).overflowing_add(others);
            let (sum, over_too) = sum.overflowing_add(u64::from(carry));
            carry = over || over_too;
            // A place before a mark does not stay one.
            *now = (*now | sum ^ others) & !self.marks[i];
        }
    }

    /// Goes from the first place in `now` over any characters.
    fn pass_all(&self, now: &mut [u64]) {
        let mut begun = false;
        for word in now.iter_mut() {
            *word = match (begun, *word) {
                (true, _) => u64::MAX,
                (false, 0) => 0,
                (false, places) => u64::MAX << places.trailing_zeros(),
            };
            begun |= *word != 0;
        }
    }

    fn digits(&self) -> &Digits {
        self.digits.get_or_init(|| {
            let mut after_one = vec![u64::MAX; self.words];
            step(&mut after_one, &self.places_of('1', '9'));
            let mut run = self.places_of('0', '9');
            run.push(0);
            let mut long = 1;
            let runs = std::array::from_fn(|_| {
                let shorter = run.clone();
                for i in 0..self.words {
                    run[i] &= shorter[i] >> long | shorter[i + 1] << (64 - long);
                }
                long *= 2;
                shorter
            });
            Digits {
                before: std::array::from_fn(|n| self.count(|c| c < digit(n as u64))),
                after_one,
                zeros: self.places_of('0', '0'),
                signs: self.places_of('-', '-'),
                runs,
            }
        })
    }

    /// The places after a number from `low` to `high` at one of `now`.
    ///
    /// A number has no zero before it, and no other digit than a zero
    /// but when it has a sign. Its digits may go on after it.
    fn pass_number(&self, now: &[u64], low: i64, high: i64) -> Places {
        let digits = self.digits();
        let pass_signed = || {
            let mut starts = now.to_vec();
            step(&mut starts, &digits.signs);
            self.pass_digits(starts, high.min(0).unsigned_abs(), low.unsigned_abs())
        };
        if high < 0 {
            return pass_signed();
        }
        let starts = (now.iter().zip(&digits.after_one)).map(|(now, after_one)| now & !after_one);
        let low_digits = low.max(0).unsigned_abs();
        let mut ends = self.pass_digits(starts.collect(), low_digits, high.unsigned_abs());
        if low <= 0 {
            unite(&mut ends, &pass_signed());
        }
        ends
    }

    /// The places after a number from `low` to `high` without a sign at one
    /// of `starts`.
    fn pass_digits(&self, mut starts: Places, low: u64, high: u64) -> Places {
        if starts.iter().all(|starts| *starts == 0) {
            return starts;
        }
        if high < 10 {
            step(&mut starts, &self.places_of(digit(low), digit(high)));
            return starts;
        }
        let long = |number: u64| number.checked_ilog10().map_or(1, |tens| tens as usize + 1);
        let (short, long) = (long(low), long(high));
        let words = self.words;
        let mut ends = vec![0; words];
        // First what is on the wrong side of the one limit and on the right
        // side of the other, and then the ones at `starts` that are right.
        let mut from_low = self.below(low, false);
        let mut to_high = self.below(high, true);
        {
            let zeros = &self.digits().zeros[..words];
            let (from_low, to_high) = (&mut from_low[..words], &mut to_high[..words]);
            let starts = &mut starts[..words];
            for i in 0..words {
                from_low[i] = starts[i] & !from_low[i];
                // What is longer than `low` begins with no zero.
                starts[i] &= !zeros[i];
                to_high[i] &= starts[i];
            }
        }
        if short == long {
            for (to_high, from_low) in to_high.iter_mut().zip(&from_low) {
                *to_high &= from_low;
            }
            self.pass_run(&mut to_high, long, &mut ends);
            return ends;
        }
        // All between the two, first those one digit longer than `low`. Each
        // time what is there goes on by one digit more than it has.
        if let Some(more) = (long - short).checked_sub(2) {
            self.pass_run(&mut starts, short + 1, &mut ends);
            let (mut passed, mut next) = (0, 1);
            while passed < more {
                next = next.min(more - passed);
                starts.copy_from_slice(&ends);
                self.pass_run(&mut starts, next, &mut ends);
                passed += next;
                next *= 2;
            }
        }
        self.pass_run(&mut from_low, short, &mut ends);
        self.pass_run(&mut to_high, long, &mut ends);
        ends
    }

    /// Adds to `to` the places after `long` digits, from 1 to 19, at one of
    /// `from`, of which it keeps those.
    fn pass_run(&self, from: &mut [u64], long: usize, to: &mut [u64]) {
        let words = self.words;
        let (from, to) = (&mut from[..words], &mut to[..words]);
        // Two runs that may lie over each other.
        let which = long.ilog2();
        let rest = long - (1 << which);
        let run = &self.digits().runs[which as usize][..=words];
        for i in 0..words {
            from[i] &= run[i];
        }
        if rest > 0 {
            for i in 0..words {
                from[i] &= run[i] >> rest | run[i + 1] << (64 - rest);
            }
        }
        to[0] |= from[0] << long;
        for i in 1..words {
            to[i] |= from[i] << long | from[i - 1] >> (64 - long);
        }
    }

    /// The places at which as many digits as `limit` has, if they are
    /// there, are below it, or with `or_same` the same.
    fn below(&self, mut limit: u64, or_same: bool) -> Places {
        // From the last digit to the first, for the digits from there on.
        let mut below = vec![if or_same { u64::MAX } else { 0 }; self.words + 1];
        let before = &self.digits().before;
        loop {
            let digit = (limit % 10) as usize;
            let (less, up_to) = (self.row(before[digit]), self.row(before[digit + 1]));
            let below = &mut below[..=self.words];
            for i in 0..self.words {
                let next = below[i] >> 1 | below[i + 1] << 63;
                below[i] = less[i] | up_to[i] & next;
            }
            limit /= 10;
            if limit == 0 {
                break;
            }
        }
        below
    }

    fn places_of(&self, first: char, last: char) -> Places {
        let mut places = vec![0; self.words];
        self.add(&mut places, first, last);
        places
    }
}

/// The digit `n`, or for 10 the character after the last digit.
fn digit(n: u64) -> char {
    char::from(b'0' + n as u8)
}

/// Goes from each of the places `at` that is one `of` to the next.
fn step(at: &mut [u64], of: &[u64]) {
    let mut carry = 0;
    for (at, of) in at.iter_mut().zip(of) {
        let here = *at & of;
        *at = here << 1 | carry;
        carry = here >> 63;
    }
}

fn unite(places: &mut [u64], more: &[u64]) {
    for (place, more) in places.iter_mut().zip(more) {
        *place |= more;
    }
}

/// One part of a pattern.
#[derive(Debug, Clone, Copy)]
enum Part {
    Char(char),
    /// `/`
    Slash,
    /// `?`
    One,
    /// `*`
    Star,
    /// `**`
    Stars,
    /// `[a-c]` with these of the ranges of the pattern, or `[!a-c]`.
    Class {
        from: usize,
        to: usize,
        not: bool,
    },
    /// `{1..9}`, the lower first.
    Number(i64, i64),
    /// The `{` of alternatives.
    Open,
    /// A `,`, which outside of alternatives is that character.
    Or,
    /// The `}` of alternatives.
    Close,
}

/// The name of a section, read.
pub(super) struct Pattern {
    parts: Vec<Part>,
    ranges: Vec<(char, char)>,
    /// Whether it is for the whole path, and not for its end after any
    /// slash.
    whole: bool,
}

type Chars<'a> = std::iter::Peekable<std::str::Chars<'a>>;

impl Pattern {
    /// Reads `text`, what is between the brackets of a header. There is
    /// nothing that cannot be read: what is not closed is as written.
    pub(super) fn new(text: &str) -> Pattern {
        let mut pattern = Pattern {
            parts: Vec::new(),
            ranges: Vec::new(),
            whole: text.contains('/'),
        };
        // The braces that are open: the part, and whether it has a comma.
        let mut open: Vec<(usize, bool)> = Vec::new();
        // A slash is one wherever it is.
        for (i, segment) in text.split('/').enumerate() {
            if i > 0 {
                pattern.parts.push(Part::Slash);
            }
            pattern.read_segment(segment, &mut open);
        }
        for (at, _) in open {
            pattern.parts[at] = Part::Char('{');
        }
        // What a directory has in it: `a/` is `a/*`.
        let is_slash = |part: &Part| matches!(part, Part::Slash);
        if pattern.parts.last().is_some_and(is_slash) && !pattern.parts.iter().all(is_slash) {
            pattern.parts.push(Part::Star);
        }
        pattern
    }

    fn read_segment(&mut self, segment: &str, open: &mut Vec<(usize, bool)>) {
        let mut chars = segment.chars().peekable();
        // Once a class has no end here, none after it has: not to look
        // again is what keeps this in proportion to the length.
        let mut classes_end = true;
        while let Some(c) = chars.next() {
            let part = match c {
                '\\' => match chars.next() {
                    Some(escaped) => Part::Char(escaped),
                    None => return,
                },
                '?' => Part::One,
                '*' => {
                    let mut stars = Part::Star;
                    while chars.next_if_eq(&'*').is_some() {
                        stars = Part::Stars;
                    }
                    stars
                }
                '[' if classes_end => {
                    let mut ahead = chars.clone();
                    match self.read_class(&mut ahead) {
                        Some(class) => {
                            chars = ahead;
                            class
                        }
                        None => {
                            classes_end = false;
                            Part::Char('[')
                        }
                    }
                }
                '{' => {
                    let mut ahead = chars.clone();
                    match read_numbers(&mut ahead) {
                        Some((a, b)) => {
                            chars = ahead;
                            Part::Number(a.min(b), a.max(b))
                        }
                        None => {
                            open.push((self.parts.len(), false));
                            Part::Open
                        }
                    }
                }
                ',' => {
                    if let Some((_, comma)) = open.last_mut() {
                        *comma = true;
                    }
                    Part::Or
                }
                '}' => match open.pop() {
                    Some((_, true)) => Part::Close,
                    Some((at, false)) => {
                        self.parts[at] = Part::Char('{');
                        Part::Char('}')
                    }
                    None => Part::Char('}'),
                },
                c => Part::Char(c),
            };
            self.parts.push(part);
        }
    }

    /// Reads a class after its `[`, when it has an end.
    fn read_class(&mut self, chars: &mut Chars<'_>) -> Option<Part> {
        let from = self.ranges.len();
        let not = chars.next_if_eq(&'!').is_some();
        // The character before, which a hyphen makes a range from.
        let mut before = None;
        loop {
            let (first, last) = match (chars.next()?, before) {
                (']', _) => break,
                ('\\', _) => {
                    let escaped = chars.next()?;
                    (escaped, escaped)
                }
                ('-', Some(first)) if chars.peek() != Some(&']') => match chars.next()? {
                    '\\' => (first, chars.next()?),
                    last => (first, last),
                },
                (c, _) => (c, c),
            };
            self.ranges.push((first, last));
            before = Some(last);
        }
        let to = self.ranges.len();
        Some(match (from == to, not) {
            (false, _) => Part::Class { from, to, not },
            (true, true) => Part::One,
            (true, false) => {
                self.parts.push(Part::Char('['));
                Part::Char(']')
            }
        })
    }

    /// Whether the section is for the file `name`.
    pub(super) fn is_for(&self, name: &Name) -> bool {
        let words = name.words;
        // The place after each slash there may be a first part at.
        let mut now = name.marks.clone();
        if self.whole {
            // After the first slash, and after its mark.
            now.fill(0);
            now[0] = 0b110;
        } else {
            step(&mut now, &name.marks);
        }
        // For each brace that is open, where it began and where the
        // alternatives so far end.
        let mut open: Vec<u64> = Vec::new();
        for part in &self.parts {
            match *part {
                Part::Char(c) => step(&mut now, &name.places_of(c, c)),
                Part::Or if open.is_empty() => step(&mut now, &name.places_of(',', ',')),
                Part::Slash => {
                    let mut after = now.clone();
                    step(&mut after, &name.slashes);
                    for ((now, after), mark) in now.iter_mut().zip(&after).zip(&name.marks) {
                        *now = *now & mark | after;
                    }
                    after.copy_from_slice(&now);
                    step(&mut after, &name.marks);
                    unite(&mut now, &after);
                }
                Part::One => step(&mut now, &name.others),
                Part::Star => name.pass_others(&mut now),
                Part::Stars => name.pass_all(&mut now),
                Part::Class { from, to, not } => {
                    let mut places = vec![0; words];
                    for &(first, last) in &self.ranges[from..to] {
                        name.add(&mut places, first, last);
                    }
                    if not {
                        for (i, place) in places.iter_mut().enumerate() {
                            *place = name.others[i] & !*place | name.slashes[i];
                        }
                    }
                    step(&mut now, &places);
                    // After a slash that was no slash of the pattern.
                    let mut after = now.clone();
                    step(&mut after, &name.marks);
                    for ((now, after), mark) in now.iter_mut().zip(&after).zip(&name.marks) {
                        *now = *now & !mark | after;
                    }
                }
                Part::Number(low, high) => now = name.pass_number(&now, low, high),
                Part::Open => {
                    open.extend_from_slice(&now);
                    open.resize(open.len() + words, 0);
                }
                Part::Or | Part::Close => {
                    let frame = open.len() - 2 * words;
                    let (began, ends) = open[frame..].split_at_mut(words);
                    unite(ends, &now);
                    if matches!(part, Part::Or) {
                        now.copy_from_slice(began);
                    } else {
                        now.copy_from_slice(ends);
                        open.truncate(frame);
                    }
                }
            }
        }
        now[name.end / 64] >> (name.end % 64) & 1 == 1
    }
}

/// Reads `1..9}`, when that is what comes.
fn read_numbers(chars: &mut Chars<'_>) -> Option<(i64, i64)> {
    let first = read_number(chars, '.')?;
    chars.next_if_eq(&'.')?;
    Some((first, read_number(chars, '}')?))
}

/// Reads a number and the character `end` after it.
fn read_number(chars: &mut Chars<'_>, end: char) -> Option<i64> {
    let mut number = String::new();
    loop {
        match chars.next()? {
            c if c.is_ascii_digit() || (c == '-' && number.is_empty()) => number.push(c),
            c if c == end => return number.parse().ok(),
            _ => return None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[track_caller]
    fn is_for(pattern: &str, yes: &[&str], no: &[&str]) {
        for (names, means) in [(yes, true), (no, false)] {
            for name in names {
                assert_eq!(matches(pattern, name), means, "[{pattern}] and {name:?}");
            }
        }
    }

    fn matches(pattern: &str, name: &str) -> bool {
        Pattern::new(pattern).is_for(&Name::new(Path::new(name)))
    }

    #[test]
    fn slashes_beside_each_other_are_one() {
        is_for("a//b", &["a/b"], &["ab", "a/x/b"]);
        is_for("//b", &["b"], &["a/b"]);
        is_for("{a,}/b", &["a/b", "b"], &["ab", "c/b"]);
        is_for("a{/,}/b", &["a/b"], &["ab"]);
        is_for("a/{**,x}/b", &["a/b", "a/x/b", "a/y/z/b"], &["ab"]);
        // A star between them is for the name of a directory.
        is_for("{*,b}/a", &["b/a", "c/a"], &["a"]);
        is_for("a/{*,x}/b", &["a/x/b", "a/c/b"], &["a/b"]);
    }

    #[test]
    fn a_slash_at_the_end_is_for_what_is_in_the_directory() {
        is_for("a/", &["a/b"], &["a", "a/b/c", "b"]);
        is_for("**/", &["b", "a/b"], &[]);
        is_for("/", &[], &["a", "a/b"]);
        is_for("//", &[], &["a", "a/b"]);
    }

    #[test]
    fn a_negated_class_is_also_for_a_slash_and_no_other_is() {
        is_for("a[!b]c", &["a/c", "axc"], &["abc"]);
        is_for("a[.-0]c", &["a.c", "a0c"], &["a/c"]);
        is_for("a[!.-0]c", &["a/c", "a1c"], &["a.c"]);
        is_for("a[!]c", &["axc"], &["a/c", "ac"]);
    }

    #[test]
    fn a_class_is_read_with_its_escapes_hyphens_and_ranges() {
        is_for("[\\]-a]", &["]", "^", "a"], &["b", "-"]);
        is_for("[a-\\]]", &["a"], &["]", "b", "-"]);
        is_for("[-a]", &["-", "a"], &["b"]);
        is_for("[a-]", &["-", "a"], &["b"]);
        is_for("[a-c-e]", &["b", "d"], &["-", "f"]);
        is_for("a[]b", &["a[]b"], &["ab"]);
        is_for("[\\]", &["[]"], &["\\"]);
        is_for("[b[a]", &["b", "[", "a"], &["ba"]);
    }

    #[test]
    fn a_number_has_all_the_digits_before_it_and_not_all_after() {
        is_for("{1..9}2", &["12"], &["2", "112"]);
        is_for("1{1..9}", &[], &["1", "11"]);
        is_for("10{1..9}", &["105"], &["15"]);
    }

    #[test]
    fn numbers_of_any_length_are_compared() {
        let edges = [
            0, 1, 2, 9, 10, 11, 19, 20, 99, 100, 101, 109, 110, 199, 200, 989, 999, 1000, 1001,
        ];
        let signed = || edges.iter().flat_map(|n| [-n, *n]);
        for low in signed() {
            for high in signed().filter(|high| low <= *high) {
                let pattern = Pattern::new(&format!("x{{{low}..{high}}}.c"));
                for number in signed() {
                    let name = format!("x{number}.c");
                    assert_eq!(
                        pattern.is_for(&Name::new(Path::new(&name))),
                        (low..=high).contains(&number),
                        "{low}..{high} and {number}"
                    );
                }
            }
        }
        let most = i64::MAX;
        let least = i64::MIN;
        let all = format!("{{{least}..{most}}}");
        let (most, least) = (most.to_string(), least.to_string());
        let above = "9223372036854775808";
        is_for(
            &all,
            &[&most, &least, "0", "-0"],
            &[above, "-9223372036854775809"],
        );
        is_for(
            "{1..9223372036854775808}",
            &["{1..9223372036854775808}"],
            &["1"],
        );
        is_for("{3..1}", &["2"], &["{3..1}", "4"]);
    }

    /// The digits of a number are looked at many at a time, whatever word
    /// of the places they are in.
    #[test]
    fn guard_long_numbers_are_compared_wherever_they_are() {
        let high = 5_050_505_050_505_050_505;
        let numbers = |limit: i64| {
            let of_each_length = (0..19).map(|zeros| 7 * 10_i64.pow(zeros));
            of_each_length.chain([limit - 1, limit, limit + 1, 2, 3, i64::MAX])
        };
        for long in 1..=19 {
            let limit = high / 10_i64.pow(19 - long);
            let from_low = Pattern::new(&format!("**x{{{limit}..{}}}y", i64::MAX));
            let to_high = Pattern::new(&format!("**x{{3..{limit}}}y"));
            let below = Pattern::new(&format!("**x{{-{limit}..-3}}y"));
            for before in 40..70 {
                let before = "0".repeat(before);
                for number in numbers(limit) {
                    let is_for = |pattern: &Pattern, sign: &str| {
                        let name = format!("{before}x{sign}{number}y");
                        pattern.is_for(&Name::new(Path::new(&name)))
                    };
                    let (up_to, from) = ((3..=limit).contains(&number), number >= limit);
                    assert_eq!(is_for(&to_high, ""), up_to, "{limit} and {number}");
                    assert_eq!(is_for(&below, "-"), up_to, "{limit} and -{number}");
                    assert_eq!(is_for(&from_low, ""), from, "{limit} and {number}");
                    assert!(!is_for(&from_low, "-"), "{limit} and -{number}");
                }
            }
        }
    }

    /// Whatever is before a name, and so wherever in a word its places
    /// are, a pattern is for it or not.
    #[test]
    fn a_match_does_not_depend_on_the_length_of_the_path() {
        let cases = [
            ("a*c", "abbbc", "abbbd"),
            ("a**c", "a/b/c", "a/b/d"),
            ("a/**/c", "a/c", "ac"),
            ("a/*/c", "a/b/c", "a/c"),
            ("a?[bc]", "axb", "a/b"),
            ("{a,ab}{c,bc}", "abc", "abbbc"),
            ("a{-120..120}b", "a-119b", "a121b"),
            ("a[!b]c", "a/c", "abc"),
        ];
        for long in 0..200 {
            let before = "d".repeat(long);
            let deep = "d/".repeat(long);
            for (pattern, yes, no) in cases {
                for before in [&before, &deep] {
                    let pattern = Pattern::new(&format!("/{before}{pattern}"));
                    let is_for = |name: &str| {
                        pattern.is_for(&Name::new(Path::new(&format!("{before}{name}"))))
                    };
                    assert!(is_for(yes), "{long} and {yes}");
                    assert!(!is_for(no), "{long} and {no}");
                }
                let name = |name: &str| format!("{before}/{name}");
                assert!(matches(&format!("**/{pattern}"), &name(yes)), "{yes}");
                assert!(!matches(&format!("**/{pattern}"), &name(no)), "{no}");
            }
        }
    }
}
