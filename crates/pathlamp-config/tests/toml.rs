//! Applying TOML text to the options, and finding the file.

use std::cell::RefCell;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use pathlamp_config::{FileLayer, Options, Source, System, config_file};
use proptest::prelude::*;
use serde_json::json;

#[test]
fn a_top_level_key_and_a_table_both_set_a_dotted_option() {
    let mut options = Options::builtin();
    let issues = options.apply_toml(
        "view.wrap = false\n[tui]\nbreadcrumbs = false\n",
        FileLayer::User,
        Path::new("c.toml"),
    );
    assert_eq!(issues, []);
    assert_eq!(options.get("view.wrap").unwrap(), &json!(false));
    assert_eq!(options.get("tui.breadcrumbs").unwrap(), &json!(false));
}

#[test]
fn invalid_toml_changes_nothing_and_reports_its_line() {
    let mut options = Options::builtin();
    let issues = options.apply_toml(
        "view.wrap = false\n\ntui.breadcrumbs = = 1\n",
        FileLayer::User,
        Path::new("c.toml"),
    );
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert_eq!(issues[0].line, 3);
    assert_eq!(options.get("view.wrap").unwrap(), &json!(true));
}

#[test]
fn a_schema_invalid_value_affects_only_its_option() {
    let mut options = Options::builtin();
    let issues = options.apply_toml(
        "tui.breadcrumbs = \"yes\"\nview.wrap = false\n",
        FileLayer::User,
        Path::new("c.toml"),
    );
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert_eq!(issues[0].line, 1);
    assert!(issues[0].message.contains("tui.breadcrumbs"));
    assert_eq!(options.get("tui.breadcrumbs").unwrap(), &json!(true));
    assert_eq!(options.get("view.wrap").unwrap(), &json!(false));
}

#[test]
fn an_unknown_option_is_reported_with_its_line_and_the_rest_applies() {
    let mut options = Options::builtin();
    let issues = options.apply_toml(
        "view.wrap = false\n[nope]\nthing = 1\n",
        FileLayer::User,
        Path::new("c.toml"),
    );
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert_eq!(issues[0].line, 3);
    assert!(issues[0].message.contains("nope.thing"));
    assert_eq!(options.get("view.wrap").unwrap(), &json!(false));
}

#[test]
fn a_misspelt_option_is_reported_with_its_line_and_the_one_meant() {
    let mut options = Options::builtin();
    let issues = options.apply_toml(
        "view.wrap = false\nview.line_number = true\n[search]\nCase = \"smart\"\n",
        FileLayer::User,
        Path::new("c.toml"),
    );
    assert_eq!(
        issues
            .iter()
            .map(|i| (i.line, i.message.as_str()))
            .collect::<Vec<_>>(),
        [
            (
                2,
                "no option `view.line_number`; did you mean `view.line_numbers`?"
            ),
            (4, "no option `search.Case`; did you mean `search.case`?"),
        ]
    );
    assert_eq!(options.get("view.wrap").unwrap(), &json!(false));
    assert_eq!(options.get("view.line_numbers").unwrap(), &json!(false));
}

#[test]
fn a_file_with_problems_on_several_lines_reports_them_in_line_order() {
    let mut options = Options::builtin();
    let issues = options.apply_toml(
        "[search]\nwrapp = true\n\n\nCase = \"smart\"\n\n\n\nzzz = 2\n",
        FileLayer::User,
        Path::new("c.toml"),
    );
    assert_eq!(
        issues.iter().map(|i| i.line).collect::<Vec<_>>(),
        [2, 5, 9],
        "{issues:?}"
    );
}

#[test]
fn an_option_given_without_its_table_is_reported_with_the_one_meant() {
    let mut options = Options::builtin();
    let issues = options.apply_toml(
        "line_numbers = true\n",
        FileLayer::User,
        Path::new("c.toml"),
    );
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert_eq!(
        issues[0].message,
        "no option `line_numbers`; did you mean `view.line_numbers`?"
    );
}

#[test]
fn a_name_with_nothing_close_is_reported_without_a_hint() {
    let mut options = Options::builtin();
    let issues = options.apply_toml("zzz.qqq = 1\n", FileLayer::User, Path::new("c.toml"));
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert_eq!(issues[0].message, "no option `zzz.qqq`");
}

#[test]
fn a_commented_out_option_is_not_reported() {
    let mut options = Options::builtin();
    let issues = options.apply_toml(
        "# view.line_number = true\nview.wrap = false # view.line_number = 1\n",
        FileLayer::User,
        Path::new("c.toml"),
    );
    assert_eq!(issues, []);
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
        ("PATHLAMP_CONFIG", "/env.toml"),
        ("XDG_CONFIG_HOME", "/xdg"),
        ("HOME", "/home/u"),
    ];
    assert_eq!(
        config_file(System::Unix, Some(Path::new("/flag.toml")), env(&all)),
        Some(PathBuf::from("/flag.toml"))
    );
    assert_eq!(
        config_file(System::Unix, None, env(&all)),
        Some(PathBuf::from("/env.toml"))
    );
    assert_eq!(
        config_file(System::Unix, None, env(&all[1..])),
        Some(PathBuf::from("/xdg/pathlamp/config.toml"))
    );
    assert_eq!(
        config_file(System::Unix, None, env(&all[2..])),
        Some(PathBuf::from("/home/u/.config/pathlamp/config.toml"))
    );
    assert_eq!(config_file(System::Unix, None, env(&[])), None);
}

#[test]
fn empty_and_relative_xdg_values_are_ignored() {
    let pairs = [("XDG_CONFIG_HOME", ""), ("HOME", "/home/u")];
    assert_eq!(
        config_file(System::Unix, None, env(&pairs)),
        Some(PathBuf::from("/home/u/.config/pathlamp/config.toml"))
    );
    let pairs = [("XDG_CONFIG_HOME", "rel"), ("HOME", "/home/u")];
    assert_eq!(
        config_file(System::Unix, None, env(&pairs)),
        Some(PathBuf::from("/home/u/.config/pathlamp/config.toml"))
    );
}

/// An `APPDATA` as Windows sets it.
const APPDATA: &str = r"C:\Users\u\AppData\Roaming";

/// The configuration file under the directory `base`.
fn under(base: &str) -> Option<PathBuf> {
    Some(Path::new(base).join("pathlamp").join("config.toml"))
}

/// The choice with no flag, and the variables it asked for.
fn chosen(system: System, pairs: &[(&str, &str)]) -> (Option<PathBuf>, Vec<String>) {
    let asked = RefCell::new(Vec::new());
    let path = config_file(system, None, |name| {
        asked.borrow_mut().push(name.to_owned());
        env(pairs)(name)
    });
    (path, asked.into_inner())
}

#[test]
fn on_windows_the_file_is_under_appdata_and_home_is_not_asked() {
    let (path, asked) = chosen(
        System::Windows,
        &[("HOME", r"C:\Users\u"), ("APPDATA", APPDATA)],
    );
    assert_eq!(path, under(APPDATA));
    assert!(!asked.iter().any(|name| name == "HOME"), "{asked:?}");
}

#[test]
fn on_windows_the_flag_beats_the_environment_beats_xdg_beats_appdata() {
    let all = [
        ("PATHLAMP_CONFIG", r"C:\env.toml"),
        ("XDG_CONFIG_HOME", r"D:\xdg"),
        ("APPDATA", APPDATA),
        ("HOME", r"C:\Users\u"),
    ];
    let flag = Path::new(r"C:\flag.toml");
    assert_eq!(
        config_file(System::Windows, Some(flag), env(&all)),
        Some(flag.to_path_buf())
    );
    assert_eq!(
        chosen(System::Windows, &all).0,
        Some(PathBuf::from(r"C:\env.toml"))
    );
    assert_eq!(chosen(System::Windows, &all[1..]).0, under(r"D:\xdg"));
    assert_eq!(chosen(System::Windows, &all[2..]).0, under(APPDATA));
    assert_eq!(chosen(System::Windows, &all[3..]).0, None);
}

#[test]
fn on_other_systems_appdata_is_not_asked() {
    let (path, asked) = chosen(System::Unix, &[("APPDATA", APPDATA), ("HOME", "/home/u")]);
    assert_eq!(path, under("/home/u/.config"));
    assert!(!asked.iter().any(|name| name == "APPDATA"), "{asked:?}");
    let (path, asked) = chosen(System::Unix, &[("APPDATA", "/appdata")]);
    assert_eq!(path, None);
    assert!(!asked.iter().any(|name| name == "APPDATA"), "{asked:?}");
}

/// Absolute is what the system asked about calls absolute, wherever
/// this test runs.
#[test]
fn on_windows_a_drive_or_a_share_makes_xdg_config_home_and_appdata_absolute() {
    for base in [r"D:\dir", "D:/dir", r"\\server\share\dir"] {
        for name in ["XDG_CONFIG_HOME", "APPDATA"] {
            assert_eq!(
                chosen(System::Windows, &[(name, base)]).0,
                under(base),
                "{name}={base:?}"
            );
        }
    }
}

/// `/dir` and `\dir` are on whatever drive is current, and `C:dir` in
/// whatever directory is current there.
const NOT_ABSOLUTE_ON_WINDOWS: [&str; 5] = ["", "Roaming", "/dir", r"\dir", "C:dir"];

#[test]
fn on_windows_an_empty_or_relative_appdata_counts_as_unset() {
    for value in NOT_ABSOLUTE_ON_WINDOWS {
        let pairs = [("APPDATA", value), ("HOME", r"C:\Users\u")];
        assert_eq!(chosen(System::Windows, &pairs).0, None, "{value:?}");
    }
    let pairs = [("HOME", r"C:\Users\u")];
    assert_eq!(chosen(System::Windows, &pairs).0, None);
}

#[test]
fn on_windows_an_empty_or_relative_xdg_config_home_gives_way_to_appdata() {
    for value in NOT_ABSOLUTE_ON_WINDOWS {
        let pairs = [("XDG_CONFIG_HOME", value), ("APPDATA", APPDATA)];
        assert_eq!(
            chosen(System::Windows, &pairs).0,
            under(APPDATA),
            "{value:?}"
        );
    }
}

#[test]
fn on_windows_an_empty_pathlamp_config_counts_as_unset() {
    let pairs = [("PATHLAMP_CONFIG", ""), ("APPDATA", APPDATA)];
    assert_eq!(chosen(System::Windows, &pairs).0, under(APPDATA));
}

proptest! {
    #[test]
    fn arbitrary_text_never_panics_and_never_breaks_the_defaults(text in "\\PC{0,200}") {
        let mut options = Options::builtin();
        let _ = options.apply_toml(&text, FileLayer::User, Path::new("c.toml"));
        for o in options.list() {
            prop_assert!(options.set(&o.name, o.value.clone()).is_ok());
        }
    }
}

#[test]
fn values_know_the_file_and_line_they_came_from() {
    let mut options = Options::builtin();
    let path = Path::new("/base.toml");
    options.apply_toml("\nview.wrap = false\n", FileLayer::Base, path);
    assert_eq!(
        options.source("view.wrap").unwrap(),
        &Source::File {
            layer: FileLayer::Base,
            path: path.to_path_buf(),
            line: 2
        }
    );
    assert_eq!(options.source("tui.breadcrumbs").unwrap(), &Source::BuiltIn);
}

#[test]
fn a_later_layer_wins_and_runtime_wins_over_files() {
    let mut options = Options::builtin();
    options.apply_toml("view.wrap = false\n", FileLayer::Base, Path::new("b"));
    options.apply_toml("view.wrap = true\n", FileLayer::Profile, Path::new("p"));
    assert_eq!(options.source("view.wrap").unwrap().layer_name(), "profile");
    options.set("view.wrap", json!(false)).unwrap();
    assert_eq!(options.source("view.wrap").unwrap(), &Source::Runtime);
    let mut fresh = Options::builtin();
    fresh.keep_runtime_of(&options);
    assert_eq!(fresh.get("view.wrap").unwrap(), &json!(false));
    assert_eq!(fresh.source("tui.breadcrumbs").unwrap(), &Source::BuiltIn);
}

#[test]
fn the_profile_option_takes_a_name_or_a_list_and_a_profile_file_cannot_set_it() {
    let mut options = Options::builtin();
    assert_eq!(options.profiles(), Vec::<String>::new());
    options.apply_toml("profile = \"vi\"\n", FileLayer::Base, Path::new("b"));
    assert_eq!(options.profiles(), ["vi"]);
    options.apply_toml(
        "profile = [\"a\", \"b\"]\n",
        FileLayer::User,
        Path::new("u"),
    );
    assert_eq!(options.profiles(), ["a", "b"]);
    let issues = options.apply_toml("profile = \"x\"\n", FileLayer::Profile, Path::new("p"));
    assert_eq!(issues.len(), 1);
    assert_eq!(options.profiles(), ["a", "b"]);
}

#[test]
fn the_keys_table_is_not_options_and_is_left_alone() {
    let mut options = Options::builtin();
    let issues = options.apply_toml(
        "view.wrap = false\n[keys.document]\n\"ctrl-j\" = \"view.top\"\n[keys.bogus]\nx = 1\n",
        FileLayer::User,
        Path::new("c.toml"),
    );
    assert_eq!(issues, []);
    assert_eq!(options.get("view.wrap").unwrap(), &json!(false));
}

#[test]
fn only_the_top_level_keys_table_is_reserved() {
    let mut options = Options::builtin();
    let issues = options.apply_toml("[tui.keys]\nx = 1\n", FileLayer::User, Path::new("c.toml"));
    assert_eq!(issues.len(), 1, "{issues:?}");
}

#[test]
fn the_commands_table_is_not_options_whatever_it_holds() {
    let mut options = Options::builtin();
    let issues = options.apply_toml(
        "view.wrap = false\n[commands.word_count]\nrun = \"wc\"\nmode = \"async\"\n\
         stdin = \"none\"\nstdout = \"status\"\ntimeout = \"2s\"\n[commands.Bad]\nx = 1\n",
        FileLayer::User,
        Path::new("c.toml"),
    );
    assert_eq!(issues, []);
    assert_eq!(options.get("view.wrap").unwrap(), &json!(false));
    for text in ["commands = 3\n", "[commands]\nx = \"y\"\n"] {
        let issues = options.apply_toml(text, FileLayer::User, Path::new("c.toml"));
        assert_eq!(issues, [], "{text}: the declarations' own check reports it");
    }
    let issues = options.apply_toml(
        "[tui.commands]\nx = 1\n",
        FileLayer::User,
        Path::new("c.toml"),
    );
    assert_eq!(issues.len(), 1, "only the top-level table: {issues:?}");
}

#[test]
fn the_open_with_table_is_not_options_whatever_it_holds() {
    let mut options = Options::builtin();
    let issues = options.apply_toml(
        "view.wrap = false\n[open_with.pdf]\nrun = \"zathura\"\nmode = \"async\"\n\
         [open_with.PDF]\nx = 1\n",
        FileLayer::User,
        Path::new("c.toml"),
    );
    assert_eq!(issues, []);
    assert_eq!(options.get("view.wrap").unwrap(), &json!(false));
    let issues = options.apply_toml(
        "[tui.open_with]\nx = 1\n",
        FileLayer::User,
        Path::new("c.toml"),
    );
    assert_eq!(issues.len(), 1, "only the top-level table: {issues:?}");
}

#[test]
fn a_hook_table_under_hooks_is_not_options_and_a_plain_value_there_is() {
    let mut options = Options::builtin();
    let issues = options.apply_toml(
        "[hooks]\nrate_limit = 5\n[hooks.\"doc.opened\"]\nrun = \"x\"\nmode = \"async\"\n\
         stdin = \"none\"\nstdout = \"commands\"\ntimeout = \"2s\"\n\
         [hooks.\"no.such.event\"]\nrun = \"y\"\n[hooks.doc.closed]\nrun = \"z\"\n",
        FileLayer::User,
        Path::new("c.toml"),
    );
    assert_eq!(issues, [], "the hooks' own check reports them");
    assert_eq!(options.get("hooks.rate_limit").unwrap(), &json!(5));
    let issues = options.apply_toml("[hooks]\nx = 1\n", FileLayer::User, Path::new("c.toml"));
    assert_eq!(issues.len(), 1, "a plain value is an option: {issues:?}");
    assert!(issues[0].message.contains("hooks.x"), "{issues:?}");
}

#[test]
fn keys_profile_is_an_option_defaulting_to_vi_that_takes_the_three_names() {
    let mut options = Options::builtin();
    assert_eq!(options.get("keys.profile").unwrap(), &json!("vi"));
    for name in ["vi", "emacs", "less"] {
        options.set("keys.profile", json!(name)).unwrap();
        assert_eq!(options.get("keys.profile").unwrap(), &json!(name));
    }
    let error = options.set("keys.profile", json!("nano")).unwrap_err();
    assert_eq!(error.kind(), "config.invalid_value");
    assert_eq!(options.get("keys.profile").unwrap(), &json!("less"));
}

#[test]
fn a_plain_value_under_keys_is_an_option_and_a_sub_table_is_a_context() {
    let path = Path::new("c.toml");
    for text in [
        "keys.profile = \"emacs\"\n",
        "[keys]\nprofile = \"emacs\"\n[keys.document]\nj = \"view.top\"\n",
        "[keys.document]\nj = \"view.top\"\n[keys]\nprofile = \"emacs\"\n",
    ] {
        let mut options = Options::builtin();
        let issues = options.apply_toml(text, FileLayer::User, path);
        assert_eq!(issues, [], "{text}");
        assert_eq!(options.get("keys.profile").unwrap(), &json!("emacs"));
        assert_eq!(
            options.source("keys.profile").unwrap(),
            &Source::File {
                layer: FileLayer::User,
                path: path.to_path_buf(),
                line: text.lines().position(|l| l.contains("profile")).unwrap() + 1,
            }
        );
    }
}

#[test]
fn an_unknown_key_profile_in_a_file_is_reported_with_its_line_and_the_default_stays() {
    let mut options = Options::builtin();
    let issues = options.apply_toml(
        "view.wrap = false\n[keys]\nprofile = \"nano\"\n",
        FileLayer::User,
        Path::new("c.toml"),
    );
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert_eq!(issues[0].line, 3);
    assert!(issues[0].message.contains("keys.profile"), "{issues:?}");
    assert_eq!(options.get("keys.profile").unwrap(), &json!("vi"));
    assert_eq!(options.get("view.wrap").unwrap(), &json!(false));
}

#[test]
fn an_unknown_plain_value_under_keys_is_no_option() {
    let mut options = Options::builtin();
    let issues = options.apply_toml("[keys]\nnonsense = 1\n", FileLayer::User, Path::new("c"));
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert!(issues[0].message.contains("keys.nonsense"), "{issues:?}");
}
