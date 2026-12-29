//! The options registry, as a library: defaults, validation by each
//! option's own schema, toggle.

use pathlamp_command::code;
use pathlamp_config::Options;
use proptest::prelude::*;
use serde_json::json;

#[test]
fn every_option_is_described_and_starts_at_its_default() {
    let options = Options::builtin();
    let list = options.list();
    assert!(!list.is_empty());
    for o in &list {
        assert!(!o.description.is_empty(), "{}", o.name);
        assert_eq!(o.value, o.default, "{}", o.name);
        assert!(o.schema.is_object(), "{}", o.name);
        assert_eq!(options.get(&o.name).unwrap(), &o.default);
    }
}

#[test]
fn the_list_is_sorted_by_name_without_duplicates() {
    let names: Vec<_> = Options::builtin()
        .list()
        .into_iter()
        .map(|o| o.name)
        .collect();
    let mut sorted = names.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(names, sorted);
}

#[test]
fn the_options_later_stories_need_exist() {
    let options = Options::builtin();
    for name in ["search.case", "tui.breadcrumbs", "view.wrap"] {
        assert!(options.get(name).is_ok(), "{name}");
    }
}

#[test]
fn set_changes_the_value_and_leaves_the_default() {
    let mut options = Options::builtin();
    options.set("tui.breadcrumbs", json!(false)).unwrap();
    assert_eq!(options.get("tui.breadcrumbs").unwrap(), &json!(false));
    let info = options
        .list()
        .into_iter()
        .find(|o| o.name == "tui.breadcrumbs")
        .unwrap();
    assert_eq!(info.default, json!(true));
    assert_eq!(info.value, json!(false));
}

#[test]
fn a_schema_invalid_value_is_rejected_and_changes_nothing() {
    let mut options = Options::builtin();
    let e = options.set("tui.breadcrumbs", json!("yes")).unwrap_err();
    assert_eq!(e.code(), code::INVALID_PARAMS);
    assert_eq!(options.get("tui.breadcrumbs").unwrap(), &json!(true));
}

#[test]
fn an_unknown_name_is_not_found() {
    let mut options = Options::builtin();
    assert_eq!(options.get("no.such").unwrap_err().code(), code::NOT_FOUND);
    assert_eq!(
        options.set("no.such", json!(1)).unwrap_err().code(),
        code::NOT_FOUND
    );
    assert_eq!(
        options.toggle("no.such").unwrap_err().code(),
        code::NOT_FOUND
    );
}

#[test]
fn toggle_flips_a_boolean_and_back() {
    let mut options = Options::builtin();
    assert!(!options.toggle("tui.breadcrumbs").unwrap());
    assert_eq!(options.get("tui.breadcrumbs").unwrap(), &json!(false));
    assert!(options.toggle("tui.breadcrumbs").unwrap());
}

#[test]
fn changes_rises_when_an_option_is_set_and_over_a_reload_and_not_when_refused() {
    let mut options = Options::builtin();
    let mut last = options.changes();
    let mut rises = |options: &Options, what: &str| {
        assert!(options.changes() > last, "{what}");
        last = options.changes();
    };
    options.set("tui.breadcrumbs", json!(false)).unwrap();
    rises(&options, "set");
    options.toggle("tui.breadcrumbs").unwrap();
    rises(&options, "toggle");
    let mut fresh = Options::builtin();
    fresh.keep_runtime_of(&options);
    rises(&fresh, "read again");
    let before = fresh.changes();
    fresh.set("tui.breadcrumbs", json!("no")).unwrap_err();
    assert_eq!(fresh.changes(), before, "refused");
}

#[test]
fn toggle_of_a_non_boolean_is_invalid_params() {
    let mut options = Options::builtin();
    let e = options.toggle("search.case").unwrap_err();
    assert_eq!(e.code(), code::INVALID_PARAMS);
}

proptest! {
    #[test]
    fn a_set_value_reads_back_or_is_rejected_unchanged(value in prop_oneof![
        any::<bool>().prop_map(|b| json!(b)),
        any::<i64>().prop_map(|n| json!(n)),
        ".*".prop_map(|s| json!(s)),
        Just(json!(null)),
    ]) {
        let mut options = Options::builtin();
        for name in ["search.case", "tui.breadcrumbs", "view.wrap"] {
            let before = options.get(name).unwrap().clone();
            match options.set(name, value.clone()) {
                Ok(()) => prop_assert_eq!(options.get(name).unwrap(), &value),
                Err(e) => {
                    prop_assert_eq!(e.code(), code::INVALID_PARAMS);
                    prop_assert_eq!(options.get(name).unwrap(), &before);
                }
            }
        }
    }
}

#[test]
fn view_join_lines_is_a_boolean_on_by_default_and_in_effect() {
    let mut options = Options::builtin();
    assert_eq!(options.get("view.join_lines").unwrap(), &json!(true));
    assert!(!options.toggle("view.join_lines").unwrap());
    assert!(options.set("view.join_lines", json!("no")).is_err());
    let info = options
        .list()
        .into_iter()
        .find(|o| o.name == "view.join_lines")
        .unwrap();
    assert!(!info.description.contains("Not yet in effect"));
}

#[test]
fn term_mouse_is_auto_by_default_and_takes_never_and_nothing_else() {
    let mut options = Options::builtin();
    assert_eq!(options.get("term.mouse").unwrap(), &json!("auto"));
    options.set("term.mouse", json!("never")).unwrap();
    assert_eq!(options.get("term.mouse").unwrap(), &json!("never"));
    for wrong in [json!("always"), json!(false), json!(1)] {
        assert!(options.set("term.mouse", wrong.clone()).is_err(), "{wrong}");
    }
    assert_eq!(options.get("term.mouse").unwrap(), &json!("never"));
}

#[test]
fn view_code_line_numbers_is_a_boolean_off_by_default_and_toggles_back() {
    let mut options = Options::builtin();
    assert_eq!(
        options.get("view.code_line_numbers").unwrap(),
        &json!(false)
    );
    assert!(options.set("view.code_line_numbers", json!("yes")).is_err());
    assert!(options.toggle("view.code_line_numbers").unwrap());
    assert_eq!(options.get("view.code_line_numbers").unwrap(), &json!(true));
    assert!(!options.toggle("view.code_line_numbers").unwrap());
    assert_eq!(
        options.get("view.code_line_numbers").unwrap(),
        &json!(false)
    );
}

#[test]
fn view_draw_is_a_boolean_on_by_default() {
    let mut options = Options::builtin();
    assert_eq!(options.get("view.draw").unwrap(), &json!(true));
    assert!(options.set("view.draw", json!("no")).is_err());
    assert!(!options.toggle("view.draw").unwrap());
    assert_eq!(options.get("view.draw").unwrap(), &json!(false));
}

/// It is the switch of the formulas too, which have none of their own.
#[test]
fn view_draw_says_that_it_is_for_diagrams_and_formulas() {
    let options = Options::builtin();
    let listed = options.list();
    let info = listed.iter().find(|option| option.name == "view.draw");
    assert_eq!(
        info.expect("view.draw is listed").description,
        "Draw the diagrams of a markdown file as text, and its formulas as \
         pictures where the terminal can show them. The source is shown until \
         a drawing is ready, and for what cannot be drawn. false always shows \
         the source and starts no drawing."
    );
}

/// The switch of the image files alone: `view.draw` turns them off too.
#[test]
fn view_images_is_a_described_boolean_on_by_default() {
    let mut options = Options::builtin();
    let listed = options.list();
    let info = listed.iter().find(|option| option.name == "view.images");
    let info = info.expect("view.images is listed");
    assert_eq!(info.default, json!(true));
    for said in ["image files", "`view.draw`", "no image file is looked at"] {
        assert!(info.description.contains(said), "{}", info.description);
    }
    assert!(options.set("view.images", json!("no")).is_err());
    assert!(!options.toggle("view.images").unwrap());
    assert_eq!(options.get("view.images").unwrap(), &json!(false));
    assert_eq!(options.get("view.draw").unwrap(), &json!(true));
}

#[test]
fn copy_on_select_is_a_described_boolean_that_starts_off() {
    let options = Options::builtin();
    let info = options
        .list()
        .into_iter()
        .find(|o| o.name == "tui.copy_on_select")
        .expect("tui.copy_on_select is listed");
    assert_eq!(info.default, json!(false));
    assert_eq!(info.value, json!(false));
    assert!(
        info.description.contains("clipboard"),
        "{}",
        info.description
    );
    let mut options = options;
    options.set("tui.copy_on_select", json!(true)).unwrap();
    assert!(options.set("tui.copy_on_select", json!("yes")).is_err());
    assert_eq!(options.get("tui.copy_on_select").unwrap(), &json!(true));
}

#[test]
fn source_long_line_threshold_is_bytes_defaulting_to_20_000_and_at_least_1() {
    let mut options = Options::builtin();
    assert_eq!(
        options.get("source.long_line_threshold").unwrap(),
        &json!(20_000)
    );
    let info = options
        .list()
        .into_iter()
        .find(|o| o.name == "source.long_line_threshold")
        .unwrap();
    assert!(info.description.contains("bytes"));
    assert_eq!(info.schema["minimum"], json!(1));
    options.set("source.long_line_threshold", json!(1)).unwrap();
    options
        .set("source.long_line_threshold", json!(5_000_000))
        .unwrap();
    for bad in [json!(0), json!(-5), json!(1.5), json!("1000"), json!(null)] {
        let error = options
            .set("source.long_line_threshold", bad.clone())
            .unwrap_err();
        assert_eq!(error.kind(), "config.invalid_value", "{bad}");
    }
    assert_eq!(
        options.get("source.long_line_threshold").unwrap(),
        &json!(5_000_000)
    );
}

#[test]
fn tabs_width_is_an_integer_from_1_to_16_defaulting_to_4() {
    let mut options = Options::builtin();
    assert_eq!(options.get("tabs.width").unwrap(), &json!(4));
    let info = options
        .list()
        .into_iter()
        .find(|o| o.name == "tabs.width")
        .unwrap();
    assert!(info.description.contains(".editorconfig"));
    assert_eq!(info.schema["type"], json!("integer"));
    assert_eq!(info.schema["minimum"], json!(1));
    assert_eq!(info.schema["maximum"], json!(16));
    for good in [1, 8, 16] {
        options.set("tabs.width", json!(good)).unwrap();
        assert_eq!(options.get("tabs.width").unwrap(), &json!(good));
    }
    for bad in [
        json!(0),
        json!(17),
        json!(-1),
        json!(2.5),
        json!("8"),
        json!(null),
    ] {
        let error = options.set("tabs.width", bad.clone()).unwrap_err();
        assert_eq!(error.kind(), "config.invalid_value", "{bad}");
    }
    assert_eq!(options.get("tabs.width").unwrap(), &json!(16));
}

#[test]
fn hooks_rate_limit_is_runs_a_second_defaulting_to_20_and_at_least_1() {
    let mut options = Options::builtin();
    assert_eq!(options.get("hooks.rate_limit").unwrap(), &json!(20));
    assert_eq!(pathlamp_config::DEFAULT_HOOK_RATE_LIMIT, 20);
    let info = options
        .list()
        .into_iter()
        .find(|o| o.name == "hooks.rate_limit")
        .unwrap();
    assert!(info.description.contains("second"));
    assert_eq!(info.schema["minimum"], json!(1));
    options.set("hooks.rate_limit", json!(2)).unwrap();
    for bad in [json!(0), json!(-1), json!(1.5), json!("2")] {
        let error = options.set("hooks.rate_limit", bad.clone()).unwrap_err();
        assert_eq!(error.kind(), "config.invalid_value", "{bad}");
    }
    assert_eq!(options.get("hooks.rate_limit").unwrap(), &json!(2));
}

#[test]
fn git_marks_is_a_described_boolean_on_by_default_and_toggles_back() {
    let mut options = Options::builtin();
    assert_eq!(options.get("git.marks").unwrap(), &json!(true));
    assert!(options.set("git.marks", json!("no")).is_err());
    assert!(!options.toggle("git.marks").unwrap());
    assert_eq!(options.get("git.marks").unwrap(), &json!(false));
    assert!(options.toggle("git.marks").unwrap());
    let info = options
        .list()
        .into_iter()
        .find(|o| o.name == "git.marks")
        .unwrap();
    assert!(!info.description.is_empty());
    assert!(!info.description.contains("Not yet in effect"));
}

#[test]
fn view_title_is_a_described_boolean_on_by_default_and_toggles_back() {
    let mut options = Options::builtin();
    assert_eq!(options.get("view.title").unwrap(), &json!(true));
    assert!(options.set("view.title", json!("no")).is_err());
    assert!(!options.toggle("view.title").unwrap());
    assert_eq!(options.get("view.title").unwrap(), &json!(false));
    assert!(options.toggle("view.title").unwrap());
    let info = options
        .list()
        .into_iter()
        .find(|o| o.name == "view.title")
        .unwrap();
    assert!(info.description.contains("title"), "{}", info.description);
    assert!(!info.description.contains("Not yet in effect"));
}

#[test]
fn an_unknown_option_close_to_a_known_one_says_which_in_its_error() {
    let options = Options::builtin();
    for error in [
        options.get("view.line_number").unwrap_err(),
        options.source("view.line_number").unwrap_err(),
        Options::builtin()
            .set("view.line_number", json!(true))
            .unwrap_err(),
        Options::builtin().toggle("view.line_number").unwrap_err(),
    ] {
        assert_eq!(error.code(), code::NOT_FOUND);
        assert_eq!(error.kind(), "config.unknown_option");
        assert_eq!(
            error.message(),
            "no option `view.line_number`; did you mean `view.line_numbers`?"
        );
        assert_eq!(
            error.data("did_you_mean"),
            Some(&json!("view.line_numbers"))
        );
    }
}

#[test]
fn an_unknown_option_with_nothing_close_has_no_did_you_mean() {
    let error = Options::builtin().get("no.such").unwrap_err();
    assert_eq!(error.message(), "no option `no.such`");
    assert_eq!(error.data("did_you_mean"), None);
}

#[test]
fn the_same_last_segment_under_another_table_is_suggested() {
    let error = Options::builtin().get("line_numbers").unwrap_err();
    assert_eq!(
        error.data("did_you_mean"),
        Some(&json!("view.line_numbers"))
    );
}

/// The optimal string alignment distance of `a` and `b`.
fn osa(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut d = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in d[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            d[i][j] = (d[i - 1][j] + 1)
                .min(d[i][j - 1] + 1)
                .min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d[i][j] = d[i][j].min(d[i - 2][j - 2] + 1);
            }
        }
    }
    d[a.len()][b.len()]
}

proptest! {
    /// For any known option and any single edit of its name that is not
    /// itself an option, the error names the original, or names nothing
    /// only because another option is as close.
    #[test]
    fn a_single_edit_of_an_option_name_suggests_it_or_is_tied(
        pick in any::<usize>(),
        kind in 0u8..4,
        at in any::<usize>(),
        with in proptest::char::range('a', 'z'),
    ) {
        let options = Options::builtin();
        let names: Vec<String> = options.list().into_iter().map(|o| o.name).collect();
        let original = &names[pick % names.len()];
        let mut chars: Vec<char> = original.chars().collect();
        let at = at % chars.len();
        match kind {
            0 => chars.insert(at, with),
            1 => {
                chars.remove(at);
            }
            2 => chars[at] = with,
            _ => {
                let first = at.min(chars.len() - 2);
                chars.swap(first, first + 1);
            }
        }
        let edited: String = chars.into_iter().collect();
        prop_assume!(!names.contains(&edited));
        let error = options.get(&edited).unwrap_err();
        match error.data("did_you_mean") {
            Some(hint) => prop_assert_eq!(hint, &json!(original)),
            None => {
                let tied = names
                    .iter()
                    .any(|other| other != original && osa(&edited, other) <= osa(&edited, original));
                prop_assert!(tied, "no hint for {edited:?} of {original:?}");
            }
        }
    }
}

#[test]
fn the_five_format_options_exist_with_their_defaults() {
    let mut options = Options::builtin();
    for (name, default) in [
        ("format.auto", json!("minified")),
        ("format.auto_min_line", json!(200)),
        ("format.copy", json!("source")),
        ("format.max_line", json!(65_536)),
        ("format.outline_depth", json!(3)),
    ] {
        assert_eq!(options.get(name).unwrap(), &default, "{name}");
        let info = options.list().into_iter().find(|o| o.name == name).unwrap();
        assert!(!info.description.is_empty(), "{name}");
    }
    for ok in ["minified", "always", "never"] {
        options.set("format.auto", json!(ok)).unwrap();
    }
    for ok in ["source", "shown"] {
        options.set("format.copy", json!(ok)).unwrap();
    }
    for (name, bad) in [
        ("format.auto", json!("sometimes")),
        ("format.copy", json!(true)),
        ("format.auto_min_line", json!(0)),
        ("format.max_line", json!(0)),
        ("format.outline_depth", json!(0)),
        ("format.outline_depth", json!(17)),
    ] {
        let error = options.set(name, bad.clone()).unwrap_err();
        assert_eq!(error.kind(), "config.invalid_value", "{name} {bad}");
    }
    options.set("format.outline_depth", json!(16)).unwrap();
    options.set("format.outline_depth", json!(1)).unwrap();
}
