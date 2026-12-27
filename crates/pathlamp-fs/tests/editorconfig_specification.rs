//! What a pattern of an `.editorconfig` is for, by the EditorConfig
//! specification, also where `ec4rs` had it otherwise.

mod editorconfig_common;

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
