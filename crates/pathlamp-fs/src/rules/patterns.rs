//! The rules of an ignore file as git reads them, and which is the last
//! for a path.
//!
//! Rules and names are bytes, in whatever encoding: a `?` and a class are
//! for one of them. A rule without a wildcard is looked up. One with a
//! wildcard is matched, in a time that its length and the path's bound:
//! [`Patterns::decide`] goes through its parts once and keeps the set of
//! all places of the path that the parts so far can end at, one bit for
//! each place, so that a part costs a few operations for every 64 bytes.

use std::cell::OnceCell;
use std::collections::HashMap;
use std::path::{MAIN_SEPARATOR, Path};

use super::Decision;

/// The lines of the ignore file `text` that may be rules. A byte order
/// mark at the start is none of the text, a line ends at a NUL, and a
/// carriage return and the spaces at the end that no backslash escapes
/// are none of the line.
pub(super) fn lines(text: &[u8]) -> impl Iterator<Item = &[u8]> {
    let text = text.strip_prefix(b"\xef\xbb\xbf").unwrap_or(text);
    text.split(|byte| *byte == b'\n')
        .map(|line| {
            let line = line.strip_suffix(b"\r").unwrap_or(line);
            let line = line.split(|byte| *byte == 0).next().unwrap_or(line);
            without_spaces_at_the_end(line)
        })
        .filter(|line| !line.is_empty() && !line.starts_with(b"#"))
}

fn without_spaces_at_the_end(line: &[u8]) -> &[u8] {
    let spaces = line.iter().rev().take_while(|byte| **byte == b' ').count();
    let end = line.len() - spaces;
    let backslashes = line[..end].iter().rev().take_while(|byte| **byte == b'\\');
    let is_escaped = spaces > 0 && backslashes.count() % 2 == 1;
    &line[..end + usize::from(is_escaped)]
}

/// A rule as its line has it.
pub(super) struct Rule<'a> {
    /// Whether it is an exception, after a `!`.
    keep: bool,
    /// Whether it is for directories only, before a `/` at the end.
    only_directories: bool,
    /// Whether it is for the path below the ignore file, as it has a `/`
    /// elsewhere, and not for the last name of it.
    whole: bool,
    pattern: &'a [u8],
}

impl Rule<'_> {
    /// The rule in `line`, one of [`lines`].
    pub(super) fn of(line: &[u8]) -> Rule<'_> {
        let rest = line.strip_prefix(b"!");
        let keep = rest.is_some();
        let pattern = rest.unwrap_or(line);
        let rest = pattern.strip_suffix(b"/");
        let only_directories = rest.is_some();
        let pattern = rest.unwrap_or(pattern);
        Rule {
            keep,
            only_directories,
            whole: pattern.contains(&b'/'),
            pattern: pattern.strip_prefix(b"/").unwrap_or(pattern),
        }
    }

    /// Whether it has a wildcard that is not escaped.
    pub(super) fn has_wildcard(&self) -> bool {
        self.plain().is_none()
    }

    /// The name or the path it is for, when it has no wildcard: what is
    /// after each backslash.
    fn plain(&self) -> Option<Vec<u8>> {
        let mut plain = Vec::with_capacity(self.pattern.len());
        let mut rest = self.pattern.iter();
        while let Some(byte) = rest.next() {
            match byte {
                b'*' | b'?' | b'[' => return None,
                // Nothing is after the last: the rule is for no name, as
                // no name has a NUL.
                b'\\' => plain.push(rest.next().copied().unwrap_or(0)),
                _ => plain.push(*byte),
            }
        }
        Some(plain)
    }
}

/// Places of a [`Name`], one bit for each: place `n` is before byte `n`.
type Places = Vec<u64>;

/// What is asked about: a path with `/` between its names, and the last
/// name of it.
pub(crate) struct Asked {
    path: Vec<u8>,
    /// Where its last name begins.
    last: usize,
    /// The last name and the whole path as rules with wildcards are
    /// matched with them, for all ignore files, once one is.
    name: OnceCell<Name>,
    whole: OnceCell<Name>,
}

impl Asked {
    pub(crate) fn new(path: &Path) -> Asked {
        let path = bytes_of(path);
        let last = path.iter().rposition(|byte| *byte == b'/');
        Asked {
            last: last.map_or(0, |slash| slash + 1),
            path,
            name: OnceCell::new(),
            whole: OnceCell::new(),
        }
    }

    /// Where what is below `dir`, which has the form of [`bytes_of`], begins
    /// in the path.
    fn below(&self, dir: &[u8]) -> usize {
        let below = self.path.strip_prefix(dir).unwrap_or(&self.path);
        self.path.len() - below.strip_prefix(b"/").unwrap_or(below).len()
    }
}

/// The bytes of `path`, with `/` between its names on every system.
pub(super) fn bytes_of(path: &Path) -> Vec<u8> {
    let mut bytes = path.as_os_str().as_encoded_bytes().to_vec();
    if MAIN_SEPARATOR != '/' {
        for byte in &mut bytes {
            if char::from(*byte) == MAIN_SEPARATOR {
                *byte = b'/';
            }
        }
    }
    bytes
}

/// A name or a path as wildcards are matched with it, from one of its
/// places to its end. A set of places that is matched begins with the word which that
/// place is in, the `first`: what is before costs nothing.
struct Name {
    /// How many bytes it has.
    length: usize,
    /// How many words a set of places has.
    words: usize,
    /// What is no slash.
    others: Places,
    /// The places after a slash.
    after_slash: Places,
    /// The bytes that there are, each once and in order.
    distinct: Vec<u8>,
    /// The places of each byte of `distinct`.
    of_each: Vec<u64>,
    /// For each number `n` up to that of `distinct`, the places of the
    /// first `n` of them: a set for each range is the difference of two.
    of_first: Vec<u64>,
}

impl Name {
    fn new(bytes: &[u8]) -> Name {
        let mut distinct = bytes.to_vec();
        distinct.sort_unstable();
        distinct.dedup();
        let words = bytes.len() / 64 + 1;
        let mut name = Name {
            length: bytes.len(),
            words,
            others: vec![0; words],
            after_slash: vec![0; words],
            of_each: vec![0; words * distinct.len()],
            of_first: vec![0; words],
            distinct,
        };
        for (place, byte) in bytes.iter().enumerate() {
            let (word, bit) = (place / 64, 1 << (place % 64));
            let row = name.distinct.partition_point(|other| other < byte);
            name.of_each[row * words + word] |= bit;
            if *byte == b'/' {
                name.after_slash[(place + 1) / 64] |= 1 << ((place + 1) % 64);
            } else {
                name.others[word] |= bit;
            }
        }
        for at in 0..name.of_each.len() {
            name.of_first.push(name.of_first[at] | name.of_each[at]);
        }
        name
    }

    /// The places of `byte`, when there are any.
    fn of(&self, byte: u8, first: usize) -> Option<&[u64]> {
        let row = self.distinct.binary_search(&byte).ok()?;
        Some(&self.of_each[row * self.words..][first..self.words])
    }

    /// Adds the places of the bytes of `range` to `places`.
    fn add(&self, places: &mut [u64], range: (u8, u8), first: usize) {
        let from = self.distinct.partition_point(|byte| *byte < range.0);
        let to = self.distinct.partition_point(|byte| *byte <= range.1);
        if from < to {
            let row = |n: usize| &self.of_first[n * self.words..][first..self.words];
            for ((place, to), from) in places.iter_mut().zip(row(to)).zip(row(from)) {
                *place |= to & !from;
            }
        }
    }

    /// Goes from each place in `now` over any bytes but a slash.
    fn pass_others(&self, now: &mut [u64], first: usize) {
        let mut carry = false;
        for (now, others) in now.iter_mut().zip(&self.others[first..]) {
            // The sum carries from a place to the end of its run, and
            // turns over every bit on the way but those of other places.
            let (sum, over) = (*now & others).overflowing_add(*others);
            let (sum, over_too) = sum.overflowing_add(u64::from(carry));
            carry = over || over_too;
            *now |= sum ^ others;
        }
    }

    /// Adds to `now` those `of` the places that come after its first.
    fn pass_all(&self, now: &mut [u64], of: impl Fn(usize) -> u64) {
        let mut begun = false;
        for (word, now) in now.iter_mut().enumerate() {
            let after = match (begun, *now) {
                (true, _) => u64::MAX,
                (false, 0) => 0,
                (false, places) => u64::MAX << places.trailing_zeros(),
            };
            begun |= after != 0;
            *now |= after & of(word);
        }
    }

    /// Whether the end of the path is one of the places `now`.
    fn has_end(&self, now: &[u64], first: usize) -> bool {
        now[self.length / 64 - first] >> (self.length % 64) & 1 == 1
    }
}

/// Goes from each of the places `now` that is one `of` to the next.
fn step(now: &mut [u64], of: &[u64]) {
    let mut carry = 0;
    for (now, of) in now.iter_mut().zip(of) {
        let here = *now & of;
        *now = here << 1 | carry;
        carry = here >> 63;
    }
}

/// One part of a rule with wildcards.
#[derive(Debug, Clone, Copy)]
enum Part {
    Byte(u8),
    /// `?`: a byte that is no slash.
    One,
    /// `*`: any bytes but a slash.
    Star,
    /// `**/`: nothing, or whatever ends with a slash.
    Directories,
    /// `**` at the end: whatever there is.
    All,
    /// A class of those from `from` to `to` of the ranges, or `not` them,
    /// but never a slash.
    Class {
        from: usize,
        to: usize,
        not: bool,
    },
}

/// A rule with wildcards.
struct Wildcards {
    /// Its number in the file, by which the last is known.
    at: usize,
    keep: bool,
    only_directories: bool,
    whole: bool,
    /// Where its parts begin and end.
    from: usize,
    to: usize,
    /// The fewest bytes it is for.
    least: usize,
}

/// The last rule for a name, by its number, and whether it is an
/// exception.
type Verdict = Option<(usize, bool)>;

/// The last plain rule for a name, of those for any file, and of those
/// for directories only.
#[derive(Default)]
struct Last {
    any: Verdict,
    directory: Verdict,
}

type Plain = HashMap<Vec<u8>, Last>;

/// The rules of an ignore file.
#[derive(Default)]
pub(super) struct Patterns {
    count: usize,
    /// Those without a wildcard, by the last name and by the path that
    /// they are for.
    names: Plain,
    paths: Plain,
    wildcards: Vec<Wildcards>,
    parts: Vec<Part>,
    ranges: Vec<(u8, u8)>,
}

impl Patterns {
    pub(super) fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// Adds `rule` after the others.
    pub(super) fn add(&mut self, rule: &Rule<'_>) {
        let at = self.count;
        self.count += 1;
        if let Some(plain) = rule.plain() {
            let rules = match rule.whole {
                true => &mut self.paths,
                false => &mut self.names,
            };
            let last = rules.entry(plain).or_default();
            let last = match rule.only_directories {
                true => &mut last.directory,
                false => &mut last.any,
            };
            *last = Some((at, rule.keep));
            return;
        }
        let (from, ranges) = (self.parts.len(), self.ranges.len());
        if self.read(rule).is_none() {
            self.parts.truncate(from);
            self.ranges.truncate(ranges);
            return;
        }
        let one = |part: &&Part| matches!(part, Part::Byte(_) | Part::One | Part::Class { .. });
        self.wildcards.push(Wildcards {
            at,
            keep: rule.keep,
            only_directories: rule.only_directories,
            whole: rule.whole,
            from,
            to: self.parts.len(),
            least: self.parts[from..].iter().filter(one).count(),
        });
    }

    /// Adds the parts of `rule`; nothing when it is for no name, as a
    /// class has no end.
    fn read(&mut self, rule: &Rule<'_>) -> Option<()> {
        let (pattern, from) = (rule.pattern, self.parts.len());
        let mut at = 0;
        while let Some(byte) = pattern.get(at) {
            at += 1;
            let part = match byte {
                b'\\' => {
                    at += 1;
                    Part::Byte(*pattern.get(at - 1)?)
                }
                b'?' => Part::One,
                b'[' => self.read_class(pattern, &mut at)?,
                b'*' => {
                    let first = at - 1;
                    while pattern.get(at) == Some(&b'*') {
                        at += 1;
                    }
                    let begins = first == 0 || pattern[first - 1] == b'/';
                    if !rule.whole || at - first == 1 || !begins {
                        Part::Star
                    } else {
                        match &pattern[at..] {
                            [] | [b'\\', b'/', ..] => Part::All,
                            [b'/', ..] => {
                                at += 1;
                                Part::Directories
                            }
                            _ => Part::Star,
                        }
                    }
                }
                _ => Part::Byte(*byte),
            };
            // Many `**/` in a row are one.
            let is_again = matches!(part, Part::Directories)
                && self.parts.len() > from
                && matches!(self.parts.last(), Some(Part::Directories));
            if !is_again {
                self.parts.push(part);
            }
        }
        Some(())
    }

    /// Reads the class of `pattern` after whose bracket `at` is, and goes
    /// to its end; nothing when it has none, or a name that is not known.
    fn read_class(&mut self, pattern: &[u8], at: &mut usize) -> Option<Part> {
        fn next(pattern: &[u8], at: &mut usize) -> Option<u8> {
            *at += 1;
            pattern.get(*at - 1).copied()
        }
        let from = self.ranges.len();
        let mut byte = next(pattern, at)?;
        let not = matches!(byte, b'!' | b'^');
        if not {
            byte = next(pattern, at)?;
        }
        // What a `-` makes a range from: the character before it.
        let mut before = None;
        loop {
            let rest = &pattern[*at..];
            before = match (byte, before) {
                (b'\\', _) => {
                    let escaped = next(pattern, at)?;
                    self.ranges.push((escaped, escaped));
                    Some(escaped)
                }
                (b'-', Some(first)) if rest.first().is_some_and(|byte| *byte != b']') => {
                    let mut last = next(pattern, at)?;
                    if last == b'\\' {
                        last = next(pattern, at)?;
                    }
                    // One that goes down has no character.
                    self.ranges.push((first, last));
                    None
                }
                (b'[', _) if rest.first() == Some(&b':') => {
                    let end = rest.iter().position(|byte| *byte == b']')?;
                    if end >= 2 && rest[end - 1] == b':' {
                        self.ranges.extend(named(&rest[1..end - 1])?);
                        *at += end + 1;
                    } else {
                        self.ranges.push((b'[', b'['));
                    }
                    None
                }
                _ => {
                    self.ranges.push((byte, byte));
                    Some(byte)
                }
            };
            byte = next(pattern, at)?;
            // One that is the first closes nothing.
            if byte == b']' {
                break;
            }
        }
        let to = self.ranges.len();
        Some(Part::Class { from, to, not })
    }

    /// What the last rule for what is `asked` says, if there is one. The
    /// ignore file is in `dir`, which has the form of [`bytes_of`].
    pub(super) fn decide(&self, asked: &Asked, dir: &[u8], is_dir: bool) -> Option<Decision> {
        let name = asked.last;
        let look_up = |rules: &Plain, from: usize| -> Verdict {
            if rules.is_empty() {
                return None;
            }
            let last = rules.get(&asked.path[from..])?;
            let directory = last.directory.filter(|_| is_dir);
            last.any.max(directory)
        };
        let plain = look_up(&self.names, name);
        // Only when a rule asks for it.
        let below = OnceCell::new();
        let below = || *below.get_or_init(|| asked.below(dir));
        let plain = match self.paths.is_empty() {
            true => plain,
            false => plain.max(look_up(&self.paths, below())),
        };
        let mut scratch = Scratch::default();
        let last = self
            .wildcards
            .iter()
            .rev()
            .take_while(|rule| plain.is_none_or(|(at, _)| rule.at > at))
            .filter(|rule| is_dir || !rule.only_directories)
            .find(|rule| {
                let from = if rule.whole { below() } else { name };
                let bytes = &asked.path[from..];
                let parts = &self.parts[rule.from..rule.to];
                if bytes.len() < rule.least || !has_ends(parts, bytes) {
                    return false;
                }
                let (name, from) = match rule.whole {
                    true => (asked.whole.get_or_init(|| Name::new(&asked.path)), from),
                    false => (asked.name.get_or_init(|| Name::new(bytes)), 0),
                };
                self.is_for(parts, name, from, &mut scratch)
            });
        let verdict = last.map(|rule| (rule.at, rule.keep)).or(plain);
        verdict.map(|(_, keep)| match keep {
            true => Decision::Keep,
            false => Decision::LeaveOut,
        })
    }

    /// Whether `parts` are for the `name` from its place `from` on.
    fn is_for(&self, parts: &[Part], name: &Name, from: usize, scratch: &mut Scratch) -> bool {
        let Scratch { now, class } = scratch;
        let first = from / 64;
        let words = name.words - first;
        now.clear();
        now.resize(words, 0);
        now[0] = 1 << (from % 64);
        for part in parts {
            match *part {
                Part::Byte(byte) => match name.of(byte, first) {
                    Some(places) => step(now, places),
                    None => return false,
                },
                Part::One => step(now, &name.others[first..]),
                Part::Star => name.pass_others(now, first),
                Part::Directories => name.pass_all(now, |word| name.after_slash[first + word]),
                Part::All => name.pass_all(now, |_| u64::MAX),
                Part::Class { from, to, not } => {
                    class.clear();
                    class.resize(words, 0);
                    for range in &self.ranges[from..to] {
                        name.add(class, *range, first);
                    }
                    for (class, others) in class.iter_mut().zip(&name.others[first..]) {
                        *class = if not { !*class } else { *class } & others;
                    }
                    step(now, class);
                }
            }
            if now.iter().all(|places| *places == 0) {
                return false;
            }
        }
        name.has_end(now, first)
    }
}

/// Whether `name` has the bytes that `parts` begin and end with. Most rules
/// are known not to match by these.
fn has_ends(parts: &[Part], name: &[u8]) -> bool {
    fn has<'a>(parts: impl Iterator<Item = &'a Part>, name: impl Iterator<Item = &'a u8>) -> bool {
        for (part, byte) in parts.zip(name) {
            match part {
                Part::Byte(expected) if expected == byte => {}
                Part::Byte(_) => return false,
                _ => break,
            }
        }
        true
    }
    has(parts.iter(), name.iter()) && has(parts.iter().rev(), name.iter().rev())
}

/// What matching a rule needs, kept for the next.
#[derive(Default)]
struct Scratch {
    now: Places,
    class: Places,
}

/// The characters of the class `[:name:]`, which are ASCII; nothing when
/// there is none of the name.
fn named(name: &[u8]) -> Option<&'static [(u8, u8)]> {
    Some(match name {
        b"alnum" => &[(b'0', b'9'), (b'A', b'Z'), (b'a', b'z')],
        b"alpha" => &[(b'A', b'Z'), (b'a', b'z')],
        b"blank" => &[(b' ', b' '), (b'\t', b'\t')],
        b"cntrl" => &[(0, 0x1f), (0x7f, 0x7f)],
        b"digit" => &[(b'0', b'9')],
        b"graph" => &[(b'!', b'~')],
        b"lower" => &[(b'a', b'z')],
        b"print" => &[(b' ', b'~')],
        b"punct" => &[(b'!', b'/'), (b':', b'@'), (b'[', b'`'), (b'{', b'~')],
        // To git a vertical tab and a form feed are none.
        b"space" => &[(b' ', b' '), (b'\t', b'\n'), (b'\r', b'\r')],
        b"upper" => &[(b'A', b'Z')],
        b"xdigit" => &[(b'0', b'9'), (b'A', b'F'), (b'a', b'f')],
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether the rule `line` is for the file `path`.
    fn is_for(line: &str, path: &str) -> bool {
        let mut patterns = Patterns::default();
        patterns.add(&Rule::of(line.as_bytes()));
        let asked = Asked::new(Path::new(path));
        patterns.decide(&asked, b"", false) == Some(Decision::LeaveOut)
    }

    /// A name has a word for every 64 places. By the last name and by the
    /// path.
    #[test]
    fn long_names_are_matched_over_the_words() {
        for length in [62, 63, 64, 65, 127, 128, 200] {
            let long = "a".repeat(length);
            for (rule, matches) in [
                (format!("*{}", "?".repeat(length)), true),
                (format!("*{}", "?".repeat(length + 1)), false),
                (format!("{}*", "[!b]".repeat(length)), true),
                (format!("{}[!b]", "?".repeat(length)), false),
                (format!("*b*{long}"), false),
                (format!("?{}*", &long[1..]), true),
                ("*a*a*a*a".to_owned(), true),
                ("*[[:upper:]]*".to_owned(), false),
                // Over a word that is whole between two others.
                ("a*".to_owned(), true),
                ("a*[!b]".to_owned(), true),
                ("a*b".to_owned(), false),
            ] {
                assert_eq!(is_for(&rule, &long), matches, "{rule}");
                assert_eq!(is_for(&rule, &format!("d/{long}")), matches, "{rule}");
                let below = format!("**/{rule}");
                let path = format!("{long}/{long}");
                assert_eq!(is_for(&below, &path), matches, "{below}");
            }
        }
    }

    /// The path is prepared once for the ignore files of all directories
    /// above, whatever word their part of it begins in.
    #[test]
    fn a_path_is_matched_from_any_of_its_places() {
        let path = "abc/".repeat(60) + "end";
        let asked = Asked::new(Path::new(&path));
        for depth in 0..60 {
            let decide = |rule: &str| {
                let mut patterns = Patterns::default();
                patterns.add(&Rule::of(rule.as_bytes()));
                let dir = path[..4 * depth].trim_end_matches('/');
                patterns.decide(&asked, dir.as_bytes(), false).is_some()
            };
            let left = 60 - depth;
            assert!(decide(&format!("/{}e?d", "a?c/".repeat(left))), "{depth}");
            assert!(!decide(&format!("/{}e?d", "a?c/".repeat(left + 1))));
            assert!(!decide(&format!("/{}e?d", "a?c/".repeat(left - 1))));
            assert!(decide("**/a*/e[n]d"));
            assert!(decide("**/*[!a]"));
            assert!(decide("e*"));
            assert!(!decide("a*"));
        }
    }

    /// Each class has the characters that `is` says, and no byte that is
    /// not ASCII.
    #[test]
    fn a_named_class_has_its_characters_and_no_others() {
        type Is = fn(&u8) -> bool;
        let classes: [(&str, Is); 12] = [
            ("alnum", u8::is_ascii_alphanumeric),
            ("alpha", u8::is_ascii_alphabetic),
            ("blank", |byte| b" \t".contains(byte)),
            ("cntrl", u8::is_ascii_control),
            ("digit", u8::is_ascii_digit),
            ("graph", u8::is_ascii_graphic),
            ("lower", u8::is_ascii_lowercase),
            ("print", |byte| *byte == b' ' || byte.is_ascii_graphic()),
            ("punct", u8::is_ascii_punctuation),
            ("space", |byte| b" \t\n\r".contains(byte)),
            ("upper", u8::is_ascii_uppercase),
            ("xdigit", u8::is_ascii_hexdigit),
        ];
        for (name, is) in classes {
            let ranges = named(name.as_bytes()).unwrap();
            for byte in 0..=u8::MAX {
                let has = ranges.iter().any(|(from, to)| (from..=to).contains(&&byte));
                assert_eq!(has, is(&byte), "{name}: {byte:#x}");
            }
        }
        assert!(named(b"word").is_none());
    }

    /// One place that is not carried over a word would do.
    #[test]
    fn a_name_of_64_bytes_ends_at_the_start_of_a_word() {
        let name = "a".repeat(64);
        assert!(is_for("*a", &name));
        assert!(is_for(&format!("{name}*"), &name));
        assert!(is_for(&format!("/*/{name}/**"), &format!("d/{name}/x")));
        assert!(!is_for(&format!("{name}?*"), &name));
    }

    /// Every rule that could make the time grow with the number of ways
    /// there are to match it: the steps are counted by the clock, with
    /// room for a build without optimisation on a busy machine.
    #[test]
    fn many_stars_do_not_make_the_time_grow() {
        let path = format!("{}{}", "a/".repeat(1900), "a".repeat(255));
        assert!(path.len() > 4000);
        let began = std::time::Instant::now();
        for rule in [
            format!("{}*b*", "*a".repeat(2000)),
            format!("{}*b*", "**/".repeat(1300)),
            format!("{}*b*", "**/*a".repeat(800)),
            format!("{}/*b*", "*/".repeat(1900)),
            format!("**/{}*b*", "*[!b][a-z]".repeat(400)),
        ] {
            assert!(!is_for(&rule, &path));
        }
        assert!(began.elapsed() < std::time::Duration::from_secs(5));
    }
}
