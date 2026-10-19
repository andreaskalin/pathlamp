//! The less flags on the command line: `-N -S -i -R -F -X`, each standing
//! for the assignment its `CODELESS` letter stands for, as a black box.
//! The user's real configuration is never read: HOME and
//! XDG_CONFIG_HOME point into a scratch directory.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use serde_json::{Value, json};

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("codeless-pager-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("xdg/codeless")).unwrap();
    dir
}

/// `codeless ARGS`, in `dir`, with `env` over a clean environment.
fn codeless(dir: &Path, env: &[(&str, &str)], args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_codeless"))
        .args(args)
        .env("HOME", dir)
        .env("XDG_CONFIG_HOME", dir.join("xdg"))
        .env_remove("CODELESS_CONFIG")
        .env_remove("CODELESS")
        .envs(env.iter().copied())
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

/// The value of the option `name` for `codeless ARGS... run config.get`.
fn option(dir: &Path, env: &[(&str, &str)], flags: &[&str], name: &str) -> Value {
    let mut args = flags.to_vec();
    let name = format!("name={name}");
    args.extend(["run", "config.get", &name]);
    let output = codeless(dir, env, &args);
    assert_eq!(output.status.code(), Some(0), "{flags:?}: {output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn each_flag_sets_the_option_its_codeless_letter_sets() {
    let dir = scratch("each");
    for (flag, name, value) in [
        ("-N", "view.line_numbers", json!(true)),
        ("-S", "view.wrap", json!(false)),
        ("-i", "search.case", json!("smart")),
        ("-R", "view.raw_control", json!(true)),
        ("-F", "term.quit_if_one_screen", json!(true)),
        ("-X", "term.alternate_screen", json!(false)),
    ] {
        assert_eq!(option(&dir, &[], &[flag], name), value, "{flag}");
    }
}

#[test]
fn a_cluster_is_split_into_its_flags() {
    let dir = scratch("cluster");
    let flags = ["-FX"];
    assert_eq!(
        option(&dir, &[], &flags, "term.quit_if_one_screen"),
        json!(true)
    );
    assert_eq!(
        option(&dir, &[], &flags, "term.alternate_screen"),
        json!(false)
    );
}

#[test]
fn a_flag_is_accepted_after_the_command_too() {
    let dir = scratch("after");
    let output = codeless(&dir, &[], &["run", "config.get", "name=view.wrap", "-S"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(
        serde_json::from_slice::<Value>(&output.stdout).unwrap(),
        json!(false)
    );
}

#[test]
fn a_flag_is_accepted_before_and_after_a_file() {
    let dir = scratch("file");
    let file = dir.join("a.txt");
    fs::write(&file, "a\n").unwrap();
    let file = file.to_str().unwrap();
    // Not on a terminal: the plain rendering, whatever the flags.
    for args in [["-N", file], [file, "-N"]] {
        let output = codeless(&dir, &[], &args);
        assert_eq!(output.status.code(), Some(0), "{args:?}: {output:?}");
        assert_eq!(output.stdout, b"a\n", "{args:?}");
    }
}

#[test]
fn a_flag_wins_over_codeless_and_over_set() {
    let dir = scratch("wins");
    // The flags are the command-line layer: over CODELESS (which they
    // add to) and over a --set before them.
    let env = [("CODELESS", "-N")];
    assert_eq!(
        option(&dir, &env, &["-S"], "view.line_numbers"),
        json!(true)
    );
    assert_eq!(option(&dir, &env, &["-S"], "view.wrap"), json!(false));
    assert_eq!(
        option(&dir, &[], &["--set", "view.wrap=true", "-S"], "view.wrap"),
        json!(false)
    );
}

#[test]
fn the_help_lists_each_flag_with_the_option_it_sets() {
    let dir = scratch("help");
    let output = codeless(&dir, &[], &["--help"]);
    assert_eq!(output.status.code(), Some(0));
    let help = String::from_utf8(output.stdout).unwrap();
    for (flag, name) in [
        ("-N", "view.line_numbers"),
        ("-S", "view.wrap"),
        ("-i", "search.case"),
        ("-R", "view.raw_control"),
        ("-F", "term.quit_if_one_screen"),
        ("-X", "term.alternate_screen"),
    ] {
        let line = help
            .lines()
            .find(|line| line.trim_start().starts_with(flag))
            .unwrap_or_else(|| panic!("no help for {flag}:\n{help}"));
        assert!(line.contains(name), "{flag}: no {name} in {line:?}");
    }
}
