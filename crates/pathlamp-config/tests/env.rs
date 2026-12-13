//! The `PATHLAMP` environment variable and `--set` assignments.

use pathlamp_config::{Options, Source};
use proptest::prelude::*;
use serde_json::json;

fn value(options: &Options, name: &str) -> serde_json::Value {
    options.get(name).unwrap().clone()
}

#[test]
fn the_six_flags_have_their_registered_options_with_defaults() {
    let options = Options::builtin();
    assert_eq!(value(&options, "view.line_numbers"), json!(false));
    assert_eq!(value(&options, "view.wrap"), json!(true));
    assert_eq!(value(&options, "search.case"), json!("smart"));
    assert_eq!(value(&options, "view.raw_control"), json!(false));
    assert_eq!(value(&options, "term.quit_if_one_screen"), json!(false));
    assert_eq!(value(&options, "term.alternate_screen"), json!(true));
}

#[test]
fn each_flag_sets_its_option_from_the_environment() {
    for (flag, name, expected) in [
        ("-N", "view.line_numbers", json!(true)),
        ("-S", "view.wrap", json!(false)),
        ("-i", "search.case", json!("smart")),
        ("-R", "view.raw_control", json!(true)),
        ("-F", "term.quit_if_one_screen", json!(true)),
        ("-X", "term.alternate_screen", json!(false)),
    ] {
        let mut options = Options::builtin();
        assert_eq!(
            options.apply_env_flags(flag),
            Vec::<String>::new(),
            "{flag}"
        );
        assert_eq!(value(&options, name), expected, "{flag}");
        assert_eq!(
            options.source(name).unwrap(),
            &Source::Environment,
            "{flag}"
        );
        assert_eq!(Source::Environment.layer_name(), "environment");
    }
}

#[test]
fn a_cluster_and_separate_words_are_the_same() {
    let mut a = Options::builtin();
    let mut b = Options::builtin();
    assert_eq!(a.apply_env_flags("-NS"), Vec::<String>::new());
    assert_eq!(b.apply_env_flags("  -N \t -S "), Vec::<String>::new());
    for options in [&a, &b] {
        assert_eq!(value(options, "view.line_numbers"), json!(true));
        assert_eq!(value(options, "view.wrap"), json!(false));
    }
}

#[test]
fn empty_and_blank_values_change_nothing() {
    for text in ["", "  \t "] {
        let mut options = Options::builtin();
        assert_eq!(options.apply_env_flags(text), Vec::<String>::new());
        assert_eq!(options.source("view.wrap").unwrap(), &Source::BuiltIn);
    }
}

#[test]
fn an_unrecognised_flag_is_reported_once_and_the_rest_applies() {
    let mut options = Options::builtin();
    let issues = options.apply_env_flags("-NZ -Z -SZ");
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert!(issues[0].contains("-Z"), "{issues:?}");
    assert_eq!(value(&options, "view.line_numbers"), json!(true));
    assert_eq!(value(&options, "view.wrap"), json!(false));
}

#[test]
fn words_that_are_not_short_flags_are_reported_once_each() {
    let mut options = Options::builtin();
    let issues = options.apply_env_flags("foo --long foo -1 - -N");
    assert_eq!(issues.len(), 4, "{issues:?}");
    for word in ["foo", "--long", "-1", "-"] {
        assert_eq!(
            issues
                .iter()
                .filter(|m| m.contains(&format!("`{word}`")))
                .count(),
            1,
            "{word}: {issues:?}"
        );
    }
    assert_eq!(value(&options, "view.line_numbers"), json!(true));
}

#[test]
fn a_set_assignment_parses_json_and_falls_back_to_a_string() {
    let mut options = Options::builtin();
    options.apply_assignment("view.wrap=false").unwrap();
    options.apply_assignment("search.case=sensitive").unwrap();
    assert_eq!(value(&options, "view.wrap"), json!(false));
    assert_eq!(value(&options, "search.case"), json!("sensitive"));
    assert_eq!(options.source("view.wrap").unwrap(), &Source::CommandLine);
    assert_eq!(Source::CommandLine.layer_name(), "command-line");
}

#[test]
fn a_bad_assignment_is_an_error_and_changes_nothing() {
    let mut options = Options::builtin();
    for bad in [
        "view.wrap",
        "=true",
        "nope=1",
        "view.wrap=3",
        "search.case=loud",
    ] {
        assert!(options.apply_assignment(bad).is_err(), "{bad}");
    }
    assert_eq!(options.source("view.wrap").unwrap(), &Source::BuiltIn);
    assert_eq!(value(&options, "search.case"), json!("smart"));
}

proptest! {
    #[test]
    fn any_value_never_panics_and_reports_each_distinct_problem_once(text in "\\PC{0,40}") {
        let mut options = Options::builtin();
        let issues = options.apply_env_flags(&text);
        let mut unique = issues.clone();
        unique.sort();
        unique.dedup();
        prop_assert_eq!(unique.len(), issues.len());
    }
}

#[test]
fn an_assignment_to_a_misspelt_option_names_the_one_meant() {
    let mut options = Options::builtin();
    let error = options
        .apply_assignment("view.line_number=true")
        .unwrap_err();
    assert_eq!(
        error,
        "no option `view.line_number`; did you mean `view.line_numbers`?"
    );
    assert_eq!(value(&options, "view.line_numbers"), json!(false));
}
