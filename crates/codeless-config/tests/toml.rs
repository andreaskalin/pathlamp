//! Applying TOML text to the options, and finding the file.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use codeless_config::{Options, config_file};
use proptest::prelude::*;
use serde_json::json;

#[test]
fn a_top_level_key_and_a_table_both_set_a_dotted_option() {
    let mut options = Options::builtin();
    let issues = options.apply_toml("view.wrap = false\n[tui]\nbreadcrumbs = false\n");
    assert_eq!(issues, []);
    assert_eq!(options.get("view.wrap").unwrap(), &json!(false));
    assert_eq!(options.get("tui.breadcrumbs").unwrap(), &json!(false));
}

#[test]
fn invalid_toml_changes_nothing_and_reports_its_line() {
    let mut options = Options::builtin();
    let issues = options.apply_toml("view.wrap = false\n\ntui.breadcrumbs = = 1\n");
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert_eq!(issues[0].line, 3);
    assert_eq!(options.get("view.wrap").unwrap(), &json!(true));
}

#[test]
fn a_schema_invalid_value_affects_only_its_option() {
    let mut options = Options::builtin();
    let issues = options.apply_toml("tui.breadcrumbs = \"yes\"\nview.wrap = false\n");
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert_eq!(issues[0].line, 1);
    assert!(issues[0].message.contains("tui.breadcrumbs"));
    assert_eq!(options.get("tui.breadcrumbs").unwrap(), &json!(true));
    assert_eq!(options.get("view.wrap").unwrap(), &json!(false));
}

#[test]
fn an_unknown_option_is_reported_with_its_line_and_the_rest_applies() {
    let mut options = Options::builtin();
    let issues = options.apply_toml("view.wrap = false\n[nope]\nthing = 1\n");
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert_eq!(issues[0].line, 3);
    assert!(issues[0].message.contains("nope.thing"));
    assert_eq!(options.get("view.wrap").unwrap(), &json!(false));
}

fn env<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<OsString> + 'a {
    move |name| {
        pairs
            .iter()
            .find(|(k, _)| *k == name)
            .map(|(_, v)| OsString::from(v))
    }
}

#[test]
fn the_flag_beats_the_environment_beats_xdg_beats_home() {
    let all = [
        ("CODELESS_CONFIG", "/env.toml"),
        ("XDG_CONFIG_HOME", "/xdg"),
        ("HOME", "/home/u"),
    ];
    assert_eq!(
        config_file(Some(Path::new("/flag.toml")), env(&all)),
        Some(PathBuf::from("/flag.toml"))
    );
    assert_eq!(
        config_file(None, env(&all)),
        Some(PathBuf::from("/env.toml"))
    );
    assert_eq!(
        config_file(None, env(&all[1..])),
        Some(PathBuf::from("/xdg/codeless/config.toml"))
    );
    assert_eq!(
        config_file(None, env(&all[2..])),
        Some(PathBuf::from("/home/u/.config/codeless/config.toml"))
    );
    assert_eq!(config_file(None, env(&[])), None);
}

#[test]
fn empty_and_relative_xdg_values_are_ignored() {
    let pairs = [("XDG_CONFIG_HOME", ""), ("HOME", "/home/u")];
    assert_eq!(
        config_file(None, env(&pairs)),
        Some(PathBuf::from("/home/u/.config/codeless/config.toml"))
    );
    let pairs = [("XDG_CONFIG_HOME", "rel"), ("HOME", "/home/u")];
    assert_eq!(
        config_file(None, env(&pairs)),
        Some(PathBuf::from("/home/u/.config/codeless/config.toml"))
    );
}

proptest! {
    #[test]
    fn arbitrary_text_never_panics_and_never_breaks_the_defaults(text in "\\PC{0,200}") {
        let mut options = Options::builtin();
        let _ = options.apply_toml(&text);
        for o in options.list() {
            prop_assert!(options.set(&o.name, o.value.clone()).is_ok());
        }
    }
}
