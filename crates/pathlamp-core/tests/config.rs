//! `config.get`, `config.set`, `config.toggle` and `config.list` through
//! the dispatcher.

use pathlamp_command::code;
use pathlamp_core::Session;
use serde_json::{Value, json};

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn code_of(session: &mut Session, method: &str, params: Value) -> i32 {
    session.dispatch(method, params).unwrap_err().code()
}

#[test]
fn list_reports_every_option_at_its_default_with_a_description() {
    let mut session = Session::new();
    let list = call(&mut session, "config.list", json!({}));
    let options = list["options"].as_array().unwrap();
    assert!(!options.is_empty());
    for o in options {
        assert!(!o["description"].as_str().unwrap().is_empty(), "{o}");
        assert_eq!(o["value"], o["default"], "{o}");
        assert!(o["schema"].is_object(), "{o}");
    }
}

#[test]
fn get_returns_the_default_before_any_set() {
    let mut session = Session::new();
    let got = call(
        &mut session,
        "config.get",
        json!({"name": "tui.breadcrumbs"}),
    );
    assert_eq!(got, json!(true));
}

#[test]
fn set_then_get_returns_the_new_value() {
    let mut session = Session::new();
    call(
        &mut session,
        "config.set",
        json!({"name": "view.wrap", "value": false}),
    );
    assert_eq!(
        call(&mut session, "config.get", json!({"name": "view.wrap"})),
        json!(false)
    );
    let list = call(&mut session, "config.list", json!({}));
    let wrap = list["options"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["name"] == "view.wrap")
        .unwrap();
    assert_eq!(
        (&wrap["value"], &wrap["default"]),
        (&json!(false), &json!(true))
    );
}

#[test]
fn set_with_a_schema_invalid_value_is_rejected_and_changes_nothing() {
    let mut session = Session::new();
    let params = json!({"name": "view.wrap", "value": "yes"});
    assert_eq!(
        code_of(&mut session, "config.set", params),
        code::INVALID_PARAMS
    );
    assert_eq!(
        call(&mut session, "config.get", json!({"name": "view.wrap"})),
        json!(true)
    );
}

#[test]
fn an_unknown_option_is_1001_for_get_set_and_toggle() {
    let mut session = Session::new();
    let name = json!({"name": "no.such"});
    assert_eq!(
        code_of(&mut session, "config.get", name.clone()),
        code::NOT_FOUND
    );
    assert_eq!(
        code_of(&mut session, "config.toggle", name),
        code::NOT_FOUND
    );
    let set = json!({"name": "no.such", "value": 1});
    assert_eq!(code_of(&mut session, "config.set", set), code::NOT_FOUND);
}

fn error_of(session: &mut Session, method: &str, params: Value) -> pathlamp_command::Error {
    session.dispatch(method, params).unwrap_err()
}

#[test]
fn set_of_a_misspelt_option_is_1001_and_says_which_was_meant() {
    let mut session = Session::new();
    let params = json!({"name": "view.line_number", "value": true});
    let error = error_of(&mut session, "config.set", params);
    assert_eq!(error.code(), code::NOT_FOUND);
    assert_eq!(error.kind(), "config.unknown_option");
    assert_eq!(
        error.data("did_you_mean"),
        Some(&json!("view.line_numbers"))
    );
    assert_eq!(
        call(
            &mut session,
            "config.get",
            json!({"name": "view.line_numbers"})
        ),
        json!(false)
    );
}

#[test]
fn get_of_a_misspelt_option_says_which_was_meant_and_a_far_name_says_nothing() {
    let mut session = Session::new();
    let near = error_of(&mut session, "config.get", json!({"name": "view.wrpa"}));
    assert_eq!(near.data("did_you_mean"), Some(&json!("view.wrap")));
    let far = error_of(&mut session, "config.get", json!({"name": "no.such"}));
    assert_eq!(far.code(), code::NOT_FOUND);
    assert_eq!(far.data("did_you_mean"), None);
}

#[test]
fn toggle_flips_a_boolean_and_a_second_call_flips_it_back() {
    let mut session = Session::new();
    let name = json!({"name": "tui.breadcrumbs"});
    assert_eq!(
        call(&mut session, "config.toggle", name.clone()),
        json!(false)
    );
    assert_eq!(call(&mut session, "config.get", name.clone()), json!(false));
    assert_eq!(call(&mut session, "config.toggle", name), json!(true));
}

#[test]
fn toggle_of_a_non_boolean_option_is_invalid_params() {
    let mut session = Session::new();
    let name = json!({"name": "search.case"});
    assert_eq!(
        code_of(&mut session, "config.toggle", name),
        code::INVALID_PARAMS
    );
}

mod files {
    use std::fs;
    use std::path::Path;

    use pathlamp_core::Session;
    use pathlamp_core::config_files::{ConfigSpec, load};
    use serde_json::json;

    /// A fresh scratch directory for one test.
    fn scratch(name: &str) -> (tempfile::TempDir, std::path::PathBuf) {
        let temp = tempfile::Builder::new()
            .prefix(&format!("pathlamp-config-{name}-"))
            .tempdir()
            .unwrap();
        let dir = temp.path().to_owned();
        (temp, dir)
    }

    fn session_with(path: &Path) -> Session {
        Session::with_config(
            &[],
            load(ConfigSpec {
                file: Some(path.to_path_buf()),
                profiles: Vec::new(),
                ..ConfigSpec::default()
            }),
        )
    }

    #[test]
    fn a_missing_file_is_not_an_error() {
        let (_dir, dir) = scratch("missing");
        let session = session_with(&dir.join("absent.toml"));
        assert!(session.config_issues().is_empty());
    }

    #[test]
    fn a_valid_file_sets_the_option_it_names() {
        let (_dir, dir) = scratch("valid");
        let path = dir.join("c.toml");
        fs::write(&path, "[view]\nwrap = false\n").unwrap();
        let mut session = session_with(&path);
        assert_eq!(
            super::call(&mut session, "config.get", json!({"name": "view.wrap"})),
            json!(false)
        );
        assert!(session.config_issues().is_empty());
    }

    #[test]
    fn invalid_toml_is_recorded_with_file_and_line_and_defaults_stay() {
        let (_dir, dir) = scratch("invalid");
        let path = dir.join("c.toml");
        fs::write(&path, "view.wrap = false\nbroken = = \n").unwrap();
        let mut session = session_with(&path);
        let issues = session.config_issues();
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].file, path);
        assert_eq!(issues[0].line, Some(2));
        assert_eq!(
            super::call(&mut session, "config.get", json!({"name": "view.wrap"})),
            json!(true)
        );
    }

    #[test]
    fn a_schema_invalid_value_leaves_its_neighbours_in_effect() {
        let (_dir, dir) = scratch("schema");
        let path = dir.join("c.toml");
        fs::write(&path, "tui.breadcrumbs = 3\nview.wrap = false\n").unwrap();
        let mut session = session_with(&path);
        assert_eq!(session.config_issues().len(), 1);
        assert_eq!(
            super::call(&mut session, "config.get", json!({"name": "view.wrap"})),
            json!(false)
        );
        assert_eq!(
            super::call(
                &mut session,
                "config.get",
                json!({"name": "tui.breadcrumbs"})
            ),
            json!(true)
        );
    }

    #[test]
    fn an_unreadable_file_is_recorded_and_startup_proceeds() {
        let (_dir, dir) = scratch("unreadable");
        let session = session_with(&dir);
        assert_eq!(session.config_issues().len(), 1);
        assert_eq!(session.config_issues()[0].line, None);
    }
}

mod profiles {
    use std::fs;
    use std::path::Path;

    use pathlamp_core::Session;
    use pathlamp_core::config_files::{ConfigSpec, load};
    use serde_json::{Value, json};

    use super::call;

    /// A configuration directory with `config.toml`; returns it.
    fn dir(name: &str) -> (tempfile::TempDir, std::path::PathBuf) {
        let temp = tempfile::Builder::new()
            .prefix(&format!("pathlamp-prof-{name}-"))
            .tempdir()
            .unwrap();
        let dir = temp.path().to_owned();
        fs::create_dir_all(dir.join("profiles")).unwrap();
        (temp, dir)
    }

    fn write(dir: &Path, file: &str, text: &str) {
        fs::write(dir.join(file), text).unwrap();
    }

    fn session(dir: &Path, profiles: &[&str]) -> Session {
        Session::with_config(
            &[],
            load(ConfigSpec {
                file: Some(dir.join("config.toml")),
                profiles: profiles.iter().map(|p| (*p).to_owned()).collect(),
                ..ConfigSpec::default()
            }),
        )
    }

    fn get(session: &mut Session, name: &str) -> Value {
        call(session, "config.get", json!({"name": name}))
    }

    fn source(session: &mut Session, name: &str) -> Value {
        let all = call(session, "config.sources", json!({}));
        all["sources"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["name"] == name)
            .unwrap_or_else(|| panic!("no source for {name}"))
            .clone()
    }

    #[test]
    fn base_and_profile_each_contribute_their_options() {
        let (_dir, dir) = dir("both");
        write(&dir, "base.toml", "profile = \"p\"\nview.wrap = false\n");
        write(&dir, "profiles/p.toml", "tui.breadcrumbs = false\n");
        let mut s = session(&dir, &[]);
        assert_eq!(get(&mut s, "view.wrap"), json!(false));
        assert_eq!(get(&mut s, "tui.breadcrumbs"), json!(false));
        assert!(s.config_issues().is_empty(), "{:?}", s.config_issues());
    }

    #[test]
    fn the_profile_wins_over_the_base_and_the_user_file_over_the_profile() {
        let (_dir, dir) = dir("order");
        write(&dir, "base.toml", "view.wrap = false\n");
        write(
            &dir,
            "profiles/p.toml",
            "view.wrap = true\ntui.breadcrumbs = false\n",
        );
        write(
            &dir,
            "config.toml",
            "profile = \"p\"\ntui.breadcrumbs = true\n",
        );
        let mut s = session(&dir, &[]);
        assert_eq!(get(&mut s, "view.wrap"), json!(true));
        assert_eq!(source(&mut s, "view.wrap")["layer"], "profile");
        assert_eq!(get(&mut s, "tui.breadcrumbs"), json!(true));
        assert_eq!(source(&mut s, "tui.breadcrumbs")["layer"], "user");
    }

    #[test]
    fn several_profiles_apply_in_order_and_the_flag_replaces_the_setting() {
        let (_dir, dir) = dir("several");
        write(&dir, "config.toml", "profile = \"c\"\n");
        write(&dir, "profiles/a.toml", "view.wrap = false\n");
        write(&dir, "profiles/b.toml", "view.wrap = true\n");
        write(&dir, "profiles/c.toml", "tui.breadcrumbs = false\n");
        let mut s = session(&dir, &["a", "b"]);
        assert_eq!(get(&mut s, "view.wrap"), json!(true));
        assert_eq!(get(&mut s, "tui.breadcrumbs"), json!(true));
        assert_eq!(source(&mut s, "profile")["layer"], "command-line");
        let mut s = session(&dir, &["b", "a"]);
        assert_eq!(get(&mut s, "view.wrap"), json!(false));
    }

    #[test]
    fn a_missing_requested_profile_is_an_issue_and_the_rest_applies() {
        let (_dir, dir) = dir("missing");
        write(&dir, "base.toml", "view.wrap = false\n");
        let mut s = session(&dir, &["nope"]);
        assert_eq!(s.config_issues().len(), 1);
        assert!(s.config_issues()[0].message.contains("nope"));
        assert_eq!(get(&mut s, "view.wrap"), json!(false));
    }

    #[test]
    fn a_profile_name_cannot_leave_the_profiles_directory() {
        let (_dir, dir) = dir("escape");
        write(&dir, "evil.toml", "view.wrap = false\n");
        let mut s = session(&dir, &["../evil"]);
        assert_eq!(s.config_issues().len(), 1);
        assert_eq!(get(&mut s, "view.wrap"), json!(true));
    }

    #[test]
    fn sources_name_the_file_and_line_or_built_in() {
        let (_dir, dir) = dir("sources");
        write(&dir, "base.toml", "\nview.wrap = false\n");
        let mut s = session(&dir, &[]);
        let wrap = source(&mut s, "view.wrap");
        assert_eq!(wrap["layer"], "base");
        assert_eq!(wrap["file"], dir.join("base.toml").to_str().unwrap());
        assert_eq!(wrap["line"], 2);
        let other = source(&mut s, "tui.breadcrumbs");
        assert_eq!(other["layer"], "built-in");
        assert!(other.get("file").is_none());
    }

    #[test]
    fn sources_list_every_option_that_config_list_reports() {
        let mut s = Session::new();
        let list = call(&mut s, "config.list", json!({}));
        let sources = call(&mut s, "config.sources", json!({}));
        let names = |v: &Value, key: &str| -> Vec<Value> {
            v[key]
                .as_array()
                .unwrap()
                .iter()
                .map(|e| e["name"].clone())
                .collect()
        };
        assert_eq!(names(&list, "options"), names(&sources, "sources"));
    }

    #[test]
    fn reload_picks_up_an_edited_file() {
        let (_dir, dir) = dir("reload");
        write(&dir, "base.toml", "view.wrap = false\n");
        let mut s = session(&dir, &[]);
        write(
            &dir,
            "base.toml",
            "view.wrap = true\ntui.breadcrumbs = false\n",
        );
        let result = call(&mut s, "config.reload", json!({}));
        assert_eq!(result["failures"], json!([]));
        assert_eq!(get(&mut s, "view.wrap"), json!(true));
        assert_eq!(get(&mut s, "tui.breadcrumbs"), json!(false));
    }

    #[test]
    fn a_file_that_turns_invalid_falls_back_a_layer_and_others_stay() {
        let (_dir, dir) = dir("broken");
        write(
            &dir,
            "base.toml",
            "view.wrap = false\ntui.breadcrumbs = false\n",
        );
        write(&dir, "config.toml", "view.wrap = true\n");
        let mut s = session(&dir, &[]);
        assert_eq!(get(&mut s, "view.wrap"), json!(true));
        write(&dir, "config.toml", "view.wrap = = true\n");
        let result = call(&mut s, "config.reload", json!({}));
        let failures = result["failures"].as_array().unwrap();
        assert_eq!(failures.len(), 1);
        assert_eq!(
            failures[0]["file"],
            dir.join("config.toml").to_str().unwrap()
        );
        assert_eq!(failures[0]["line"], 1);
        assert_eq!(get(&mut s, "view.wrap"), json!(false));
        assert_eq!(get(&mut s, "tui.breadcrumbs"), json!(false));
        assert_eq!(s.config_issues().len(), 1);
    }

    #[test]
    fn runtime_values_win_and_survive_a_reload() {
        let (_dir, dir) = dir("runtime");
        write(&dir, "base.toml", "view.wrap = false\n");
        let mut s = session(&dir, &[]);
        call(
            &mut s,
            "config.set",
            json!({"name": "view.wrap", "value": true}),
        );
        assert_eq!(source(&mut s, "view.wrap")["layer"], "runtime");
        call(&mut s, "config.reload", json!({}));
        assert_eq!(get(&mut s, "view.wrap"), json!(true));
        assert_eq!(source(&mut s, "view.wrap")["layer"], "runtime");
    }
}

mod environment_and_settings {
    use std::fs;
    use std::sync::{Arc, Mutex};

    use pathlamp_core::Session;
    use pathlamp_core::config_files::{ConfigSpec, Environment, load};
    use serde_json::{Value, json};

    use super::call;

    fn fixed(value: &str) -> Environment {
        let value = value.to_owned();
        Arc::new(move || Some(value.clone()))
    }

    fn session(spec: ConfigSpec) -> Session {
        Session::with_config(&[], load(spec))
    }

    fn get(session: &mut Session, name: &str) -> Value {
        call(session, "config.get", json!({"name": name}))
    }

    fn layer(session: &mut Session, name: &str) -> Value {
        let all = call(session, "config.sources", json!({}));
        all["sources"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["name"] == name)
            .unwrap()["layer"]
            .clone()
    }

    #[test]
    fn a_flag_in_the_environment_sets_its_option_and_names_its_layer() {
        let mut s = session(ConfigSpec {
            environment: Some(fixed("-NS")),
            ..ConfigSpec::default()
        });
        assert_eq!(get(&mut s, "view.line_numbers"), json!(true));
        assert_eq!(get(&mut s, "view.wrap"), json!(false));
        assert_eq!(layer(&mut s, "view.line_numbers"), "environment");
        assert_eq!(layer(&mut s, "view.raw_control"), "built-in");
        assert!(s.config_issues().is_empty());
    }

    #[test]
    fn the_environment_wins_over_a_file_and_loses_to_the_command_line() {
        let temp = tempfile::Builder::new()
            .prefix("pathlamp-env-")
            .tempdir()
            .unwrap();
        let dir = temp.path().to_owned();
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("config.toml");
        fs::write(&file, "view.wrap = true\nview.line_numbers = false\n").unwrap();
        let mut spec = ConfigSpec {
            file: Some(file),
            environment: Some(fixed("-NS")),
            ..ConfigSpec::default()
        };
        let mut s = session(spec.clone());
        assert_eq!(get(&mut s, "view.wrap"), json!(false));
        assert_eq!(layer(&mut s, "view.wrap"), "environment");
        spec.settings = vec!["view.wrap=true".to_owned()];
        let mut s = session(spec);
        assert_eq!(get(&mut s, "view.wrap"), json!(true));
        assert_eq!(layer(&mut s, "view.wrap"), "command-line");
        assert_eq!(layer(&mut s, "view.line_numbers"), "environment");
    }

    #[test]
    fn an_unknown_flag_is_one_issue_naming_codeless_and_the_rest_applies() {
        let mut s = session(ConfigSpec {
            environment: Some(fixed("-NZ -Z")),
            ..ConfigSpec::default()
        });
        let issues = s.config_issues();
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].line, None);
        assert!(
            issues[0].to_string().starts_with("CODELESS: "),
            "{}",
            issues[0]
        );
        assert!(issues[0].message.contains("-Z"));
        assert_eq!(get(&mut s, "view.line_numbers"), json!(true));
    }

    #[test]
    fn a_bad_set_is_an_issue_and_startup_proceeds() {
        let mut s = session(ConfigSpec {
            settings: vec![
                "view.wrap=3".into(),
                "nope=1".into(),
                "view.line_numbers=true".into(),
            ],
            ..ConfigSpec::default()
        });
        let issues = s.config_issues();
        assert_eq!(issues.len(), 2, "{issues:?}");
        assert!(
            issues[0].to_string().starts_with("--set: "),
            "{}",
            issues[0]
        );
        assert_eq!(get(&mut s, "view.wrap"), json!(true));
        assert_eq!(get(&mut s, "view.line_numbers"), json!(true));
    }

    #[test]
    fn reload_reads_the_environment_again_and_reports_its_problems() {
        let current = Arc::new(Mutex::new(String::from("-N")));
        let shared = Arc::clone(&current);
        let mut s = session(ConfigSpec {
            environment: Some(Arc::new(move || Some(shared.lock().unwrap().clone()))),
            ..ConfigSpec::default()
        });
        assert_eq!(get(&mut s, "view.line_numbers"), json!(true));
        *current.lock().unwrap() = "-SZ".to_owned();
        let reloaded = call(&mut s, "config.reload", json!({}));
        let failures = reloaded["failures"].as_array().unwrap();
        assert_eq!(failures.len(), 1, "{failures:?}");
        assert_eq!(failures[0]["file"], "CODELESS");
        assert_eq!(get(&mut s, "view.line_numbers"), json!(false));
        assert_eq!(get(&mut s, "view.wrap"), json!(false));
    }
}
