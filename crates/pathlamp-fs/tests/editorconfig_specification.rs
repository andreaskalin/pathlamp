//! What a pattern of an `.editorconfig` is for, by the EditorConfig
//! specification, also where `ec4rs` had it otherwise.

mod editorconfig_common;

use std::collections::BTreeSet;

use editorconfig_common::{Rng, Tree, applies, ec4rs_applies, settled_pattern_for, some_path};
use proptest::prelude::*;

/// `pattern` is for each of the paths `yes` and for none of `no`.
#[track_caller]
fn is_for(pattern: &str, yes: &[&str], no: &[&str]) {
    for name in yes {
        assert!(applies(pattern, name), "[{pattern}] is for {name:?}");
    }
    for name in no {
        assert!(!applies(pattern, name), "[{pattern}] is not for {name:?}");
    }
}

#[test]
fn a_number_with_a_zero_inside_it_is_in_a_range() {
    is_for(
        "v{100..120}.txt",
        &["v100.txt", "v101.txt", "v109.txt", "v110.txt", "v120.txt"],
        &["v99.txt", "v121.txt", "v1.txt", "v1010.txt"],
    );
    is_for("{1..3000}", &["1001", "2050", "3000"], &["3001", "0"]);
}

#[test]
fn a_hyphen_before_a_range_is_a_hyphen() {
    is_for(
        "part-{1..3}.md",
        &["part-1.md", "part-3.md"],
        &["part-4.md", "part1.md", "part--1.md"],
    );
    is_for("*{1..3}", &["a-2", "a2"], &["a-4"]);
}

#[test]
fn a_class_of_one_character_can_be_negated() {
    is_for("[!a]", &["b", "é"], &["a", "bb"]);
    is_for("x.[!o]", &["x.c", "x.h"], &["x.o"]);
}

#[test]
fn a_question_mark_is_for_one_character_whatever_its_bytes() {
    is_for("?.md", &["é.md", "木.md", "a.md"], &["éé.md", ".md"]);
    is_for("??", &["éa", "木é"], &["é", "木"]);
}

#[test]
fn a_directory_can_be_a_star_a_question_mark_a_class_or_a_range() {
    is_for(
        "src/*/x.rs",
        &["src/a/x.rs", "src/long.name/x.rs"],
        &["src/x.rs", "src/a/b/x.rs"],
    );
    is_for("*/a", &["b/a"], &["a", "b/b/a"]);
    is_for("v?/a", &["v1/a"], &["v/a", "v12/a"]);
    is_for("v[12]/a", &["v1/a", "v2/a"], &["v3/a"]);
    is_for("v[!12]/a", &["v3/a"], &["v1/a"]);
    is_for("v{1..3}/a", &["v2/a"], &["v4/a"]);
}

#[test]
fn each_place_of_a_star_and_each_alternative_is_tried() {
    is_for("x*y**z", &["xay/by/cz", "xyz", "xy/z"], &["xa/yz"]);
    is_for("ca*{ab,b}", &["cab", "caab", "cacb"], &["cb", "ca"]);
    is_for("{a*,b}", &["a", "ac", "b"], &["bc", "c"]);
    is_for("{b,a*}", &["a", "ac", "b"], &["bc", "c"]);
    is_for("/*b**", &["b", "ab/c", "abc"], &["a/b", "ac"]);
}

#[test]
fn a_slash_is_not_passed_over_after_two_stars() {
    is_for("/b*2**", &["b2", "b12/c"], &["b/2c/d", "b/2"]);
}

#[test]
fn a_byte_order_mark_before_the_first_section_means_nothing() {
    let tree = Tree::new();
    tree.write(".editorconfig", "\u{feff}[*]\ntab_width = 7\n");
    assert_eq!(tree.look_up("a.rs").tab_width, Some(7));
}

fn cases() -> ProptestConfig {
    ProptestConfig {
        cases: 3000,
        failure_persistence: None,
        ..ProptestConfig::default()
    }
}

proptest! {
    #![proptest_config(cases())]

    #[test]
    fn a_pattern_is_for_what_its_parts_say(seed in any::<u64>()) {
        let mut rng = Rng(seed);
        let name = some_path(&mut rng);
        let (pattern, means) = settled_pattern_for(&name, &mut rng);
        let text = pattern.text();
        prop_assert_eq!(applies(&text, &name), means, "[{}] and {:?}", text, name);
    }
}

#[test]
fn guard_the_generated_patterns_are_for_about_half_of_the_names() {
    let (mut yes, mut same) = (0, 0);
    let all = 4000;
    for seed in 0..all {
        let mut rng = Rng(seed);
        let name = some_path(&mut rng);
        let (pattern, means) = settled_pattern_for(&name, &mut rng);
        yes += u64::from(means);
        same += u64::from(ec4rs_applies(&pattern.text(), &name) == means);
    }
    let percent = |count: u64| count * 100 / all;
    assert!((35..=65).contains(&percent(yes)), "{yes} of {all}");
    // `ec4rs` agrees but for the cases above.
    assert!(percent(same) >= 85, "{same} of {all}");
}

#[test]
fn guard_what_is_not_closed_or_has_one_alternative_is_as_it_is_written() {
    is_for("{a}", &["{a}"], &["a"]);
    is_for("{}", &["{}"], &[]);
    is_for("a{b", &["a{b"], &["ab"]);
    is_for("a}b", &["a}b"], &["ab"]);
    is_for("{a,b", &["{a,b"], &["a", "b"]);
    is_for("[a", &["[a"], &["a"]);
    is_for("a[b/]c", &["a[b/]c"], &["abc", "a/c"]);
    is_for("a,b", &["a,b"], &["a"]);
    is_for("{3..x}", &["{3..x}"], &["3"]);
}

#[test]
fn guard_two_stars_between_slashes_are_also_for_no_directory() {
    is_for("a/**/b", &["a/b", "a/x/b", "a/x/y/b"], &["ab", "x/a/b"]);
    is_for("**/b", &["b", "x/b", "x/y/b"], &["xb"]);
    is_for("a/**", &["a/b", "a/b/c"], &["a", "b/a/c"]);
}

#[test]
fn guard_a_range_the_wrong_way_round_is_the_range() {
    is_for("{9..1}", &["1", "5", "9"], &["0", "10", "{9..1}"]);
    is_for("{5..-5}", &["-5", "0", "5"], &["-6", "6"]);
    is_for("{-1..-20}", &["-1", "-11", "-20"], &["-21", "0", "1", "-0"]);
}

#[test]
fn guard_a_number_with_a_sign_is_as_far_below_nothing() {
    is_for(
        "{-20..-3}",
        &["-20", "-3", "-10"],
        &["-21", "-2", "3", "10"],
    );
    is_for("a{-3..12}", &["a-3", "a-0", "a0", "a12"], &["a-4", "a13"]);
    is_for("a{1..12}", &["a1", "a12"], &["a-1", "a0", "a13"]);
    // A sign is for one number, and for none without digits.
    is_for("{-9..9}", &["-9"], &["-", "--9", "-x", "9-", "+9"]);
    is_for("{-9..9}{-9..9}", &["1-1", "-1-1"], &["11", "1-", "-1"]);
    is_for("a-{-9..9}", &["a-9", "a--9"], &["a-", "a---9"]);
}

#[test]
fn guard_a_number_is_not_written_with_a_zero_before_it() {
    is_for("{1..20}", &["1", "20"], &["01", "007", "020"]);
    is_for("{0..20}", &["0", "10"], &["00", "01"]);
    is_for("{-20..20}", &["-0"], &["-01", "-00", "-020"]);
    is_for("0{1..20}", &["01", "020"], &["1", "001"]);
}

#[test]
fn guard_a_number_of_more_than_64_bits_is_compared_by_its_digits() {
    let (most, least) = (i64::MAX, i64::MIN);
    let long = "1".repeat(200);
    is_for(
        &format!("x{{0..{most}}}"),
        &["x9223372036854775807", "x9223372036854775799", "x0"],
        &[
            "x9223372036854775808",
            // This one is 0 in 64 bits, and the next 1.
            "x18446744073709551616",
            "x18446744073709551617",
            &format!("x{long}"),
        ],
    );
    is_for(
        &format!("x{{{least}..-1}}"),
        &["x-9223372036854775808", "x-1"],
        &["x-9223372036854775809", "x-18446744073709551615", "x-0"],
    );
    // The digits after a number are for what comes next.
    is_for(&format!("x{{1..{most}}}*"), &[&format!("x{long}")], &["x0"]);
    is_for("x{1..9}8", &["x18"], &["x118"]);
    // What is no number of 64 bits is no range.
    let above = "{1..9223372036854775808}";
    is_for(above, &[above], &["1", "5"]);
    let below = "{-9223372036854775809..1}";
    is_for(below, &[below], &["1", "0"]);
}

/// A part of a pattern of numbers.
#[derive(Debug, Clone)]
enum Piece {
    Text(String),
    Star,
    /// As it is written, the greater first or last.
    Range(i64, i64),
    OneOf(Vec<Vec<Piece>>),
}

impl Piece {
    fn text(pieces: &[Piece]) -> String {
        let one = |piece: &Piece| match piece {
            Piece::Text(text) => text.clone(),
            Piece::Star => "*".to_owned(),
            Piece::Range(a, b) => format!("{{{a}..{b}}}"),
            Piece::OneOf(options) => {
                let options: Vec<String> = options.iter().map(|o| Piece::text(o)).collect();
                format!("{{{}}}", options.join(","))
            }
        };
        pieces.iter().map(one).collect()
    }

    /// Where in `name` what `pieces` are for ends, when it starts at `at`.
    fn ends(pieces: &[Piece], name: &str, at: usize) -> BTreeSet<usize> {
        let mut now = BTreeSet::from([at]);
        for piece in pieces {
            let from = |at: usize| -> BTreeSet<usize> {
                match piece {
                    Piece::Text(text) if name[at..].starts_with(text) => [at + text.len()].into(),
                    Piece::Text(_) => BTreeSet::new(),
                    Piece::Star => (at..=name.len()).collect(),
                    Piece::Range(a, b) => (at + 1..=name.len())
                        .filter(|end| is_number_in(&name[..at], &name[at..*end], *a, *b))
                        .collect(),
                    Piece::OneOf(options) => {
                        let ends = |option: &Vec<Piece>| Piece::ends(option, name, at);
                        options.iter().flat_map(ends).collect()
                    }
                }
            };
            now = now.into_iter().flat_map(from).collect();
        }
        now
    }
}

/// Whether `text`, which comes after `before`, is a number from `a` to `b`
/// or from `b` to `a`.
fn is_number_in(before: &str, text: &str, a: i64, b: i64) -> bool {
    let digits = text.strip_prefix('-').unwrap_or(text);
    let is_number = !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit());
    if !is_number || (digits.len() > 1 && digits.starts_with('0')) {
        return false;
    }
    // Without a sign it begins where the digits do, but for a zero.
    if digits.len() == text.len() && before.ends_with(|c| matches!(c, '1'..='9')) {
        return false;
    }
    // More digits than any number of 64 bits has.
    if digits.len() > 19 {
        return false;
    }
    let number: i128 = text.parse().unwrap();
    (i128::from(a.min(b))..=i128::from(a.max(b))).contains(&number)
}

/// A name with some numbers in it, of up to 25 digits.
fn name_with_numbers(rng: &mut Rng) -> String {
    let mut name = rng.pick(&["", "x", "-", "0"]).to_owned();
    for _ in 0..=rng.below(6) {
        let digits = [1, 1, 2, 3, 18, 19, 19, 20, 25][rng.below(9)];
        name += rng.pick(&["", "-", "-", "--"]);
        name += rng.pick(&["", "", "", "0", "922337203685477580"]);
        name.extend((0..digits).map(|_| rng.pick(&['0', '1', '1', '7', '8', '9'])));
        name += rng.pick(&["", "", "x", "_", "-", "x-"]);
    }
    name
}

/// Pieces for `name`, or for one that is near it.
fn pieces_for(name: &str, depth: usize, rng: &mut Rng) -> Vec<Piece> {
    let mut pieces = Vec::new();
    let mut at = 0;
    while at < name.len() {
        let digit = |at: &usize| name.as_bytes().get(*at).is_some_and(u8::is_ascii_digit);
        let first = at + usize::from(name[at..].starts_with('-'));
        let digits = (first..name.len()).take_while(digit).count();
        let left = name.len() - at;
        // All of the digits, or as many as a number has with others after it.
        let long = if rng.percent(80) {
            digits
        } else {
            1 + rng.below(digits.max(1))
        };
        let text = &name[at..name.len().min(first + long)];
        // Now and then a range where there is no number for it.
        let is_number = is_number_in(&name[..at], text, i64::MIN, i64::MAX);
        if digits > 0 && rng.percent(if is_number { 80 } else { 8 }) {
            let number: i128 = text[..text.len().min(21)].parse().unwrap();
            let mut far = || [0, 0, 1, 10, 1 << 20, 1 << 62][rng.below(6)];
            let (low, high) = (number - far(), number + far());
            // Now and then beside the number.
            let beside = if rng.percent(8) { high - low + 1 } else { 0 };
            let [low, high] = [low, high].map(|end| {
                let end = (end + beside).clamp(i64::MIN.into(), i64::MAX.into());
                i64::try_from(end).unwrap()
            });
            pieces.push(if rng.percent(50) {
                Piece::Range(low, high)
            } else {
                Piece::Range(high, low)
            });
            at = first + long;
        } else if depth > 0 && rng.percent(25) {
            let long = 1 + rng.below(left);
            let mut options = vec![pieces_for(&name[at..at + long], depth - 1, rng)];
            for _ in 0..=rng.below(2) {
                let other = name_with_numbers(rng);
                let other = pieces_for(&other[..other.len().min(8)], depth - 1, rng);
                options.insert(rng.below(options.len() + 1), other);
            }
            pieces.push(Piece::OneOf(options));
            at += long;
        } else if rng.percent(15) {
            // Two of them would be another part.
            if !matches!(pieces.last(), Some(Piece::Star)) {
                pieces.push(Piece::Star);
            }
            at += rng.below(left + 1);
        } else {
            let text = &name[at..=at];
            pieces.push(Piece::Text(text.to_owned()));
            at += 1;
        }
    }
    pieces
}

/// The sections for random names with several numbers are those that a
/// plain matcher takes, which reads every number at every place.
#[test]
fn guard_names_with_several_numbers_are_matched_as_a_plain_matcher_does() {
    let (mut yes, all) = (0, 6000);
    for seed in 0..all {
        let mut rng = Rng(seed);
        let name = name_with_numbers(&mut rng);
        let pieces = pieces_for(&name, 2, &mut rng);
        let pattern = Piece::text(&pieces);
        let means = Piece::ends(&pieces, &name, 0).contains(&name.len());
        yes += u64::from(means);
        assert_eq!(applies(&pattern, &name), means, "[{pattern}] and {name:?}");
    }
    let percent = yes * 100 / all;
    assert!((25..=75).contains(&percent), "{yes} of {all}");
}
