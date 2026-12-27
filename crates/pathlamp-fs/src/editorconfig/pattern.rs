//! The name of a section, matched with a path.

use std::path::Path;

/// The path of a file below the directory of an `.editorconfig`, as a
/// pattern is matched with it.
pub(super) struct Name;

impl Name {
    /// That of the relative path `below`.
    pub(super) fn new(_below: &Path) -> Name {
        Name
    }
}

/// The name of a section, read.
pub(super) struct Pattern;

impl Pattern {
    /// Reads `text`, what is between the brackets of a header.
    pub(super) fn new(_text: &str) -> Pattern {
        Pattern
    }

    /// Whether the section is for the file `name`.
    pub(super) fn is_for(&self, _name: &Name) -> bool {
        false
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
