//! Many rules with wildcards, matched with a path in a time that their
//! length bounds and with no memory to speak of.
//!
//! What the `ignore` crate makes of many such rules, or of some with a
//! `?` or a class after a star, is an automaton that grows while it
//! matches: hundreds of megabytes, and a third of a second for a name.
//! Here nothing is made. [`Wildcards::decide`] goes through the parts of a
//! rule once and keeps the set of all places of the path that the parts
//! so far can end at, one bit for each place, so that a part costs a few
//! operations for every 64 bytes of the path.
//!
//! What a rule means is still the crate's to say: `globset`, on which it
//! stands, makes a regular expression of each, in a few forms, and that
//! is what is read here.

use std::path::{MAIN_SEPARATOR, Path};

use globset::{Glob, GlobBuilder};

use super::Decision;

/// Places of a [`Name`], one bit for each: place `n` is before byte `n`.
type Places = Vec<u64>;

/// A path as rules are matched with it.
pub(super) struct Name {
    bytes: Vec<u8>,
    /// How many words a set of places has.
    words: usize,
    /// What is no slash.
    others: Places,
    /// The places after a slash.
    after_slash: Places,
    /// The bytes that there are, each once and in order.
    distinct: Vec<u8>,
    /// For each number `n` up to that of `distinct`, the places of the
    /// first `n` of them: a set for each range is the difference of two.
    of_first: Vec<u64>,
}

impl Name {
    /// That of the path `below` the directory of an ignore file.
    pub(super) fn new(below: &Path) -> Name {
        let mut bytes = below.as_os_str().as_encoded_bytes().to_vec();
        if MAIN_SEPARATOR != '/' {
            for byte in &mut bytes {
                if char::from(*byte) == MAIN_SEPARATOR {
                    *byte = b'/';
                }
            }
        }
        let mut distinct = bytes.clone();
        distinct.sort_unstable();
        distinct.dedup();
        let words = bytes.len() / 64 + 1;
        let mut name = Name {
            words,
            others: vec![0; words],
            after_slash: vec![0; words],
            of_first: vec![0; words * (distinct.len() + 1)],
            bytes,
            distinct,
        };
        for (place, byte) in name.bytes.iter().enumerate() {
            let (word, bit) = (place / 64, 1 << (place % 64));
            let row = name.distinct.partition_point(|other| other <= byte);
            name.of_first[row * words + word] |= bit;
            if *byte == b'/' {
                name.after_slash[(place + 1) / 64] |= 1 << ((place + 1) % 64);
            } else {
                name.others[word] |= bit;
            }
        }
        for at in words..name.of_first.len() {
            name.of_first[at] |= name.of_first[at - words];
        }
        name
    }

    /// Adds the places of the bytes `first` to `last` to `places`.
    fn add(&self, places: &mut [u64], first: u8, last: u8) {
        let from = self.distinct.partition_point(|byte| *byte < first);
        let to = self.distinct.partition_point(|byte| *byte <= last);
        if from < to {
            let row = |n: usize| &self.of_first[n * self.words..][..self.words];
            for ((place, to), from) in places.iter_mut().zip(row(to)).zip(row(from)) {
                *place |= to & !from;
            }
        }
    }

    /// Goes from each place in `now` over any bytes but a slash.
    fn pass_others(&self, now: &mut [u64]) {
        let mut carry = false;
        for (now, others) in now.iter_mut().zip(&self.others) {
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

    /// Whether the end of the name is one of the places `now`.
    fn has_end(&self, now: &[u64]) -> bool {
        let end = self.bytes.len();
        now[end / 64] >> (end % 64) & 1 == 1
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

/// One part of a rule.
#[derive(Debug, Clone, Copy)]
enum Part {
    Byte(u8),
    /// `?`: a byte that is no slash.
    One,
    /// `*`
    Star,
    /// The start of `**/`: nothing, or whatever ends with a slash.
    Directories,
    /// The end of `/**`: whatever there is.
    All,
    /// A class of those from `from` to `to` of the ranges, or `not` them.
    Class {
        from: usize,
        to: usize,
        not: bool,
    },
    /// The `{`, a `,` and the `}` of alternatives.
    Open,
    Or,
    Close,
}

struct Rule {
    /// Where its parts begin and end.
    from: usize,
    to: usize,
    keep: bool,
    only_directories: bool,
}

/// What gives the regular expression of a pattern: [`Glob::regex`].
pub(super) type RegexOf = fn(&Glob) -> &str;

/// Rules of an ignore file, one after the other.
#[derive(Default)]
pub(super) struct Wildcards {
    rules: Vec<Rule>,
    parts: Vec<Part>,
    ranges: Vec<(u8, u8)>,
}

impl Wildcards {
    /// Adds the rule `line`, which is not empty and no comment, when it is
    /// a pattern, as `GitignoreBuilder::add_line` does. It is read from the
    /// regular expression that `regex` gives of the pattern, and false is
    /// that this has a form that is not known here: nothing is added then.
    pub(super) fn add_rule(&mut self, line: &str, regex: RegexOf) -> bool {
        let mut line = if line.ends_with("\\ ") {
            line
        } else {
            line.trim_end()
        };
        let mut keep = false;
        // Whether it is for the whole path, and not for its last name.
        let mut whole = false;
        if line.starts_with("\\!") || line.starts_with("\\#") {
            line = &line[1..];
        } else {
            if let Some(rest) = line.strip_prefix('!') {
                keep = true;
                line = rest;
            }
            if let Some(rest) = line.strip_prefix('/') {
                whole = true;
                line = rest;
            }
        }
        let only_directories = line.ends_with('/');
        if let Some(rest) = line.strip_suffix('/') {
            // The slash is one, escaped or not.
            line = rest.strip_suffix('\\').unwrap_or(rest);
        }
        let mut glob = line.to_owned();
        if !whole && !glob.contains('/') && glob != "**" {
            glob.insert_str(0, "**/");
        }
        if glob.ends_with("/**") {
            // For what is in the directory, and not for that itself.
            glob.push_str("/*");
        }
        let Ok(glob) = GlobBuilder::new(&glob)
            .literal_separator(true)
            .backslash_escape(true)
            .allow_unclosed_class(true)
            .build()
        else {
            return true;
        };
        let (from, ranges) = (self.parts.len(), self.ranges.len());
        if !self.read(regex(&glob)) {
            self.parts.truncate(from);
            self.ranges.truncate(ranges);
            return false;
        }
        self.rules.push(Rule {
            from,
            to: self.parts.len(),
            keep,
            only_directories,
        });
        true
    }

    /// Adds the parts of `regex`, which `globset` has made of a pattern, and
    /// says whether all of it is of a form that is known here.
    fn read(&mut self, regex: &str) -> bool {
        let anchored = regex
            .strip_prefix("(?-u)^")
            .and_then(|regex| regex.strip_suffix('$'));
        let Some(mut rest) = anchored else {
            return false;
        };
        // How many groups are open.
        let mut depth = 0;
        while !rest.is_empty() {
            // The longer of two forms that begin alike is the first.
            const FORMS: [(&str, &[Part]); 8] = [
                ("(?:/?|.*/)", &[Part::Directories]),
                ("(?:/|/.*/)", &[Part::Byte(b'/'), Part::Directories]),
                ("(?:", &[Part::Open]),
                ("|", &[Part::Or]),
                (")", &[Part::Close]),
                ("[^/]*", &[Part::Star]),
                ("[^/]", &[Part::One]),
                (".*", &[Part::All]),
            ];
            let form = FORMS.iter().find(|(form, _)| rest.starts_with(form));
            if let Some((form, parts)) = form {
                match parts[0] {
                    Part::Open => depth += 1,
                    Part::Or | Part::Close if depth == 0 => return false,
                    Part::Close => depth -= 1,
                    _ => {}
                }
                self.parts.extend_from_slice(parts);
                rest = &rest[form.len()..];
            } else if let Some(class) = rest.strip_prefix('[') {
                let Some(after) = self.read_class(class) else {
                    return false;
                };
                rest = after;
            } else {
                let Some((byte, after)) = literal(rest) else {
                    return false;
                };
                self.parts.push(Part::Byte(byte));
                rest = after;
            }
        }
        depth == 0
    }

    /// Reads the class that `rest` is in, after its bracket, and gives
    /// what comes after it; nothing when it is of no form that is known.
    fn read_class<'a>(&mut self, rest: &'a str) -> Option<&'a str> {
        let from = self.ranges.len();
        let not = rest.starts_with('^');
        let mut rest = rest.strip_prefix('^').unwrap_or(rest);
        let after = loop {
            let (first, after) = literal(rest)?;
            let (last, after) = match after.strip_prefix('-') {
                Some(after) => literal(after)?,
                None => (first, after),
            };
            if last < first {
                return None;
            }
            self.ranges.push((first, last));
            if let Some(after) = after.strip_prefix(']') {
                break after;
            }
            rest = after;
        };
        let to = self.ranges.len();
        self.parts.push(Part::Class { from, to, not });
        Some(after)
    }

    /// What the last rule for `name` says, if there is one.
    pub(super) fn decide(&self, name: &Name, is_dir: bool) -> Option<Decision> {
        let mut scratch = Scratch::default();
        self.rules
            .iter()
            .rev()
            .filter(|rule| is_dir || !rule.only_directories)
            .find(|rule| self.is_for(&self.parts[rule.from..rule.to], name, &mut scratch))
            .map(|rule| {
                if rule.keep {
                    Decision::Keep
                } else {
                    Decision::LeaveOut
                }
            })
    }

    fn is_for(&self, parts: &[Part], name: &Name, scratch: &mut Scratch) -> bool {
        // Most rules are known not to match by how the name ends.
        for (part, byte) in parts.iter().rev().zip(name.bytes.iter().rev()) {
            match part {
                Part::Byte(expected) if expected == byte => {}
                Part::Byte(_) => return false,
                _ => break,
            }
        }
        let Scratch { now, class, open } = scratch;
        now.clear();
        now.resize(name.words, 0);
        now[0] = 1;
        open.clear();
        for part in parts {
            match *part {
                Part::Byte(byte) => {
                    class.clear();
                    class.resize(name.words, 0);
                    name.add(class, byte, byte);
                    step(now, class);
                }
                Part::One => step(now, &name.others),
                Part::Star => name.pass_others(now),
                Part::Directories => name.pass_all(now, |word| name.after_slash[word]),
                Part::All => name.pass_all(now, |_| u64::MAX),
                Part::Class { from, to, not } => {
                    class.clear();
                    class.resize(name.words, 0);
                    for (first, last) in &self.ranges[from..to] {
                        name.add(class, *first, *last);
                    }
                    if not {
                        // No place at the end or after it has a byte.
                        let end = name.bytes.len();
                        class.iter_mut().for_each(|places| *places = !*places);
                        class[end / 64] &= (1 << (end % 64)) - 1;
                    }
                    step(now, class);
                }
                // The places before it, and those after an alternative.
                Part::Open => open.push((now.clone(), vec![0; name.words])),
                Part::Or => {
                    if let Some((before, after)) = open.last_mut() {
                        unite(after, now);
                        now.copy_from_slice(before);
                    }
                }
                Part::Close => {
                    if let Some((_, after)) = open.pop() {
                        unite(now, &after);
                    }
                }
            }
            if open.is_empty() && now.iter().all(|places| *places == 0) {
                return false;
            }
        }
        name.has_end(now)
    }
}

/// What matching a rule needs, kept for the next.
#[derive(Default)]
struct Scratch {
    now: Places,
    class: Places,
    open: Vec<(Places, Places)>,
}

fn unite(places: &mut [u64], more: &[u64]) {
    for (place, more) in places.iter_mut().zip(more) {
        *place |= more;
    }
}

/// What has a meaning of its own in a regular expression, so that
/// `globset` writes it after a backslash.
const META: &[u8] = b"\\.+*?()|[]{}^$#&-~";

/// The byte that the regular expression `rest` begins with, and what comes
/// after it; nothing when that is no byte in the way `globset` writes one.
fn literal(rest: &str) -> Option<(u8, &str)> {
    let byte = *rest.as_bytes().first()?;
    if byte != b'\\' {
        return (byte.is_ascii() && !META.contains(&byte)).then(|| (byte, &rest[1..]));
    }
    let escaped = *rest.as_bytes().get(1)?;
    if META.contains(&escaped) {
        return Some((escaped, &rest[2..]));
    }
    // One that is not ASCII, by its number.
    let (hex, after) = rest.strip_prefix("\\x")?.split_at_checked(2)?;
    let is_hex = hex.bytes().all(|digit| digit.is_ascii_hexdigit());
    let byte = u8::from_str_radix(hex, 16).ok().filter(|_| is_hex)?;
    Some((byte, after))
}

#[cfg(test)]
mod tests {
    use ignore::Match;
    use ignore::gitignore::GitignoreBuilder;
    use proptest::prelude::*;

    use super::*;

    /// What the crate says, of the rules that it takes.
    fn crate_decides(lines: &[String], path: &str, is_dir: bool) -> Option<Decision> {
        let mut builder = GitignoreBuilder::new("/r");
        for line in lines {
            let _ = builder.add_line(None, line);
        }
        let rules = builder.build().unwrap();
        match rules.matched(Path::new("/r").join(path), is_dir) {
            Match::None => None,
            Match::Ignore(_) => Some(Decision::LeaveOut),
            Match::Whitelist(_) => Some(Decision::Keep),
        }
    }

    fn decides(lines: &[String], path: &str, is_dir: bool) -> Option<Decision> {
        let mut rules = Wildcards::default();
        for line in lines {
            if !line.starts_with('#') && !line.trim_end().is_empty() {
                assert!(rules.add_rule(line, Glob::regex), "{line}");
            }
        }
        rules.decide(&Name::new(Path::new(path)), is_dir)
    }

    /// Lines of every part that the syntax has, in any order.
    fn line() -> impl Strategy<Value = String> {
        let part = prop::sample::select(vec![
            "*", "*", "*", "**", "**/", "/**", "/**/", "?", "a", "a", "b", "é", ".", ".a", "/",
            "\\", "\\.", "\\*", "[ab]", "[!a]", "[^b]", "[a-c]", "[é]", "[à-ü]", "[!é]", "[]a]",
            "[a-]", "[.-/]", "[\\]", "[", "]", "{a,b}", "{a*,?b}", "{", "}", ",", "!", "#", " ",
            "\\ ", "-", "+", "$", "(", "|", "\n",
        ]);
        let any = prop::collection::vec(part, 1..9).prop_map(|parts| parts.concat());
        let start = prop::sample::select(vec!["", "", "", "!", "/", "!/", "\\!", "\\#", "**/"]);
        (start, any).prop_map(|(start, any)| format!("{start}{any}").replace('\n', "x"))
    }

    /// Names of the characters that the rules are about; some longer than
    /// the 64 places of a word.
    fn path() -> impl Strategy<Value = String> {
        let c = prop::sample::select(vec![
            "a", "a", "b", "é", "à", ".", ".a", "*", "\\", "[", "]", "{", "}", ",", "!", "#", " ",
            "-", "x", "+", "$", "(", "|",
        ]);
        let name = prop_oneof![
            8 => prop::collection::vec(c.clone(), 1..6),
            1 => prop::collection::vec(c, 40..90),
        ]
        .prop_map(|parts| parts.concat())
        .prop_filter("a name", |name| name != "." && name != "..");
        prop::collection::vec(name, 1..4).prop_map(|names| names.join("/"))
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(512))]

        /// Each rule by itself, and all together, for a file and a
        /// directory.
        #[test]
        fn what_is_decided_is_what_the_crate_decides(
            lines in prop::collection::vec(line(), 1..5),
            paths in prop::collection::vec(path(), 1..8),
        ) {
            for path in &paths {
                for is_dir in [false, true] {
                    for some in lines.chunks(1).chain([&lines[..]]) {
                        prop_assert_eq!(
                            decides(some, path, is_dir),
                            crate_decides(some, path, is_dir),
                            "{:?} for {:?}", some, path
                        );
                    }
                }
            }
        }
    }

    /// Whether the regular expression `regex` is understood.
    fn understood(regex: &str) -> bool {
        Wildcards::default().read(regex)
    }

    #[test]
    fn guard_what_globset_makes_of_a_pattern_is_understood() {
        for glob in [
            "a",
            "**/a",
            "a/**/b",
            "a/**",
            "**",
            "*.r[a-z]?",
            "[!a]",
            "[]-a]",
            "{a,b{c,*}}",
            "a.b+c$(d)|^e#f&g~h-i j",
            "\\*\\?\\[\\{",
            "é[à-ü]",
            "a\\\\b",
            "[*?{(|.^$]",
        ] {
            let made = GlobBuilder::new(glob)
                .literal_separator(true)
                .backslash_escape(true)
                .allow_unclosed_class(true)
                .build()
                .unwrap();
            assert!(understood(made.regex()), "{glob}: {}", made.regex());
        }
    }

    /// Another version of the library may write a pattern another way.
    #[test]
    fn a_form_that_is_not_known_is_not_taken_for_its_bytes() {
        for form in [
            "a+",
            "a?",
            "a*",
            "a{2}",
            "(?:a)?",
            "(?:a)*",
            "(a)",
            "(?i:a)",
            "(?P<n>a)",
            ".",
            "a.b",
            ".+",
            ".*?",
            "\\w",
            "\\bfoo",
            "\\d",
            "\\p{L}",
            "\\x{e9}",
            "é",
            "^a",
            "a$b",
            "[a&&b]",
            "[[:alpha:]]",
            "[\\w]",
            "[a",
            "[^/]+",
            "[^/]*?",
            "(?:a",
            "a)",
            "a|b",
        ] {
            assert!(!understood(&format!("(?-u)^{form}$")), "{form}");
        }
        for regex in ["(?-u)^a", "a$", "(?-u)a$", "(?i-u)^a$", "a"] {
            assert!(!understood(regex), "{regex}");
        }
    }

    /// Those that the names above hardly match.
    #[test]
    fn long_names_are_matched_over_the_words() {
        let long = "a".repeat(200);
        for (rule, matches) in [
            (format!("*{}", "?".repeat(200)), true),
            (format!("*{}", "?".repeat(201)), false),
            (format!("{}*", "[!b]".repeat(200)), true),
            (format!("*b*{long}"), false),
            (format!("{{b,{long}}}"), true),
            ("*a*a*a*a".to_owned(), true),
        ] {
            let lines = [rule];
            let decision = matches.then_some(Decision::LeaveOut);
            for path in [long.clone(), format!("d/{long}")] {
                assert_eq!(decides(&lines, &path, false), decision, "{lines:?}");
                assert_eq!(crate_decides(&lines, &path, false), decision, "{lines:?}");
            }
        }
    }
}
