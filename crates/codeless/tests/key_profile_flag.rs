//! `--keys NAME` and the key profile as an option, as a black box. The
//! user's real configuration is never read: HOME and XDG_CONFIG_HOME
//! point into a scratch directory.

mod common;

use std::fs;
use std::path::Path;
use std::process::{Output, Stdio};

use serde_json::Value;

fn scratch(name: &str) -> tempfile::TempDir {
    let dir = tempfile::Builder::new()
        .prefix(&format!("codeless-keysflag-{name}-"))
        .tempdir()
        .unwrap();
    fs::create_dir_all(dir.path().join("xdg/codeless")).unwrap();
    dir
}

fn codeless(dir: &Path, args: &[&str]) -> Output {
    common::codeless()
        .args(args)
        .env("HOME", dir)
        .env("XDG_CONFIG_HOME", dir.join("xdg"))
        .env_remove("CODELESS_CONFIG")
        .env_remove("CODELESS")
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

/// The profile origins `keys.effective` shows, and the option's value.
fn profile_of(dir: &Path, pre: &[&str]) -> (String, Value) {
    let mut args = pre.to_vec();
    args.extend(["run", "--batch"]);
    let mut child = common::codeless()
        .args(&args)
        .env("HOME", dir)
        .env("XDG_CONFIG_HOME", dir.join("xdg"))
        .env_remove("CODELESS_CONFIG")
        .env_remove("CODELESS")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    use std::io::Write;
    child
        .stdin
        .take()
        .unwrap()
        .write_all(
            br#"{"jsonrpc":"2.0","id":1,"method":"config.get","params":{"name":"keys.profile"}}
{"jsonrpc":"2.0","id":2,"method":"keys.effective","params":{"context":"document"}}
"#,
        )
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let lines: Vec<Value> = String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let option = lines[0]["result"].clone();
    let origin = lines[1]["result"]["bindings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b["origin"].as_str().unwrap())
        .find(|o| o.starts_with("profile:"))
        .unwrap()
        .to_owned();
    (origin, option)
}

#[test]
fn with_no_flag_the_profile_is_vi() {
    let tmp = scratch("none");
    let dir = tmp.path();
    assert_eq!(profile_of(dir, &[]), ("profile:vi".to_owned(), "vi".into()));
}

#[test]
fn set_keys_profile_starts_on_that_profile() {
    let tmp = scratch("set");
    let dir = tmp.path();
    assert_eq!(
        profile_of(dir, &["--set", "keys.profile=less"]),
        ("profile:less".to_owned(), "less".into())
    );
}

#[test]
fn the_keys_flag_starts_on_that_profile_and_wins_over_set_and_the_file() {
    let tmp = scratch("flag");
    let dir = tmp.path();
    assert_eq!(
        profile_of(dir, &["--keys", "less"]),
        ("profile:less".to_owned(), "less".into())
    );
    assert_eq!(
        profile_of(dir, &["--keys", "emacs", "--set", "keys.profile=less"]),
        ("profile:emacs".to_owned(), "emacs".into())
    );
    fs::write(
        dir.join("xdg/codeless/config.toml"),
        "keys.profile = \"less\"\n",
    )
    .unwrap();
    assert_eq!(
        profile_of(dir, &["--keys", "emacs"]),
        ("profile:emacs".to_owned(), "emacs".into())
    );
}

#[test]
fn the_keys_flag_takes_only_the_shipped_names() {
    let tmp = scratch("nano");
    let dir = tmp.path();
    let output = codeless(dir, &["--keys", "nano", "run", "config.list"]);
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    for name in ["vi", "emacs", "less"] {
        assert!(stderr.contains(name), "{stderr}");
    }
}

#[test]
fn a_configuration_profile_with_a_key_profile_name_points_to_the_keys_flag() {
    let tmp = scratch("hint");
    let dir = tmp.path();
    let output = codeless(dir, &["--profile", "emacs", "run", "config.list"]);
    assert_eq!(output.status.code(), Some(0));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("profile `emacs` not found"), "{stderr}");
    assert!(stderr.contains("--keys emacs"), "{stderr}");
    let output = codeless(dir, &["--profile", "other", "run", "config.list"]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("profile `other` not found"), "{stderr}");
    assert!(!stderr.contains("--keys"), "{stderr}");
}

#[test]
fn the_help_lists_keys_and_calls_profile_a_configuration_profile() {
    let tmp = scratch("help");
    let dir = tmp.path();
    let output = codeless(dir, &["--help"]);
    let help = String::from_utf8_lossy(&output.stdout).into_owned();
    assert!(help.contains("--keys"), "{help}");
    let flat = help.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(flat.contains("configuration profile"), "{flat}");
    assert!(flat.contains("not a key profile"), "{flat}");
}
