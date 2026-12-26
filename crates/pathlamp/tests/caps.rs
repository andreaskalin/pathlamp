//! `term.caps` and `pathlamp caps`, as black boxes with a controlled
//! environment.

mod common;

use std::process::Output;

use serde_json::Value;

fn pathlamp(env: &[(&str, &str)], args: &[&str]) -> Output {
    common::pathlamp()
        .args(args)
        .env_clear()
        .envs(env.iter().copied())
        .output()
        .unwrap()
}

fn stdout(output: &Output) -> String {
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout.clone()).unwrap()
}

#[test]
fn run_term_caps_returns_json_with_every_field_and_its_source() {
    let output = pathlamp(&[("TERM", "xterm-256color")], &["run", "term.caps"]);
    let json: Value = serde_json::from_str(&stdout(&output)).unwrap();
    let fields = [
        "color",
        "italic",
        "underline",
        "strikethrough",
        "mouse",
        "alternate_screen",
        "bracketed_paste",
        "osc52",
        "osc8",
        "unicode",
        "keyboard",
        "synchronized_output",
        "multiplexer",
        "locale",
        "glyphs",
        "background",
        "title",
        "images",
        "cell_size",
    ];
    for field in fields {
        assert!(json["caps"].get(field).is_some(), "caps.{field}");
        let source = json["sources"][field].as_str().unwrap();
        assert!(["override", "env", "default"].contains(&source), "{field}");
    }
    assert_eq!(json["caps"]["color"], "256");
    assert_eq!(json["sources"]["color"], "env");
}

#[test]
fn term_caps_is_in_the_result_schema_of_discovery() {
    let output = pathlamp(&[], &["run", "rpc.discover"]);
    let json: Value = serde_json::from_str(&stdout(&output)).unwrap();
    let method = json["methods"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["name"] == "term.caps")
        .expect("term.caps is described");
    assert!(!method["description"].as_str().unwrap().is_empty());
    let schema = method["result"]["schema"].to_string();
    assert!(schema.contains("synchronized_output"), "{schema}");
}

#[test]
fn term_caps_works_in_a_batch() {
    use std::io::Write;
    use std::process::Stdio;
    let mut child = common::pathlamp()
        .args(["run", "--batch"])
        .env_clear()
        .env("TERM", "linux")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"term.caps\"}\n")
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let json: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(json["result"]["caps"]["color"], "16");
}

#[test]
fn caps_on_kitty_without_colorterm_shows_rgb_from_env() {
    let output = pathlamp(&[("TERM", "xterm-kitty"), ("COLORTERM", "")], &["caps"]);
    let text = stdout(&output);
    assert!(text.lines().any(|l| l == "color: rgb (env)"), "{text}");
}

#[test]
fn caps_prints_one_line_per_field() {
    let text = stdout(&pathlamp(&[("TERM", "dumb")], &["caps"]));
    assert_eq!(text.lines().count(), 19, "{text}");
    assert!(text.lines().any(|l| l == "italic: false (env)"), "{text}");
    assert!(text.lines().any(|l| l == "title: false (env)"), "{text}");
    assert!(text.lines().any(|l| l == "locale:  (default)"), "{text}");
    assert!(
        text.lines().any(|l| l == "images: none (default)"),
        "{text}"
    );
    assert!(
        text.lines()
            .any(|l| l.starts_with("cell_size: ") && l.ends_with(" (default)")),
        "{text}"
    );
}

#[test]
fn the_color_flag_overrides_term_and_colorterm() {
    let env = [("TERM", "xterm-kitty"), ("COLORTERM", "truecolor")];
    for argv in [["--color=16", "caps"], ["caps", "--color=16"]] {
        let text = stdout(&pathlamp(&env, &argv));
        assert!(text.lines().any(|l| l == "color: 16 (override)"), "{text}");
    }
    let json = stdout(&pathlamp(&env, &["--color", "16", "run", "term.caps"]));
    let json: Value = serde_json::from_str(&json).unwrap();
    assert_eq!(json["sources"]["color"], "override");
}

#[test]
fn no_color_reports_none_whatever_the_term() {
    let text = stdout(&pathlamp(
        &[("NO_COLOR", "1"), ("TERM", "xterm-kitty")],
        &["caps"],
    ));
    assert!(text.lines().any(|l| l == "color: none (env)"), "{text}");
}

#[test]
fn a_bad_color_value_is_a_usage_error() {
    let output = pathlamp(&[], &["--color=8", "caps"]);
    assert_eq!(output.status.code(), Some(2));
}

fn glyphs_line(env: &[(&str, &str)], args: &[&str]) -> String {
    let text = stdout(&pathlamp(env, args));
    text.lines()
        .find(|l| l.starts_with("glyphs: "))
        .unwrap_or_else(|| panic!("no glyphs line in {text}"))
        .to_string()
}

#[test]
fn glyphs_follow_the_locale_and_term() {
    let cases = [
        (("C", "xterm-256color"), "glyphs: ascii (env)"),
        (("en_US.UTF-8", "xterm-256color"), "glyphs: unicode (env)"),
        (("en_US.UTF-8", "linux"), "glyphs: ascii (env)"),
        (("en_US.UTF-8", "vt100"), "glyphs: ascii (env)"),
    ];
    for ((lang, term), line) in cases {
        let env = [("LANG", lang), ("TERM", term)];
        assert_eq!(glyphs_line(&env, &["caps"]), line, "{lang} {term}");
    }
}

#[test]
fn the_glyphs_flag_overrides_the_derivation() {
    let env = [("LANG", "C"), ("TERM", "linux")];
    for argv in [["--glyphs=basic", "caps"], ["caps", "--glyphs=basic"]] {
        assert_eq!(glyphs_line(&env, &argv), "glyphs: basic (override)");
    }
    let json = stdout(&pathlamp(&env, &["--glyphs", "basic", "run", "term.caps"]));
    let json: Value = serde_json::from_str(&json).unwrap();
    assert_eq!(json["caps"]["glyphs"], "basic");
    assert_eq!(json["sources"]["glyphs"], "override");
}

#[test]
fn a_bad_glyphs_value_is_a_usage_error() {
    let output = pathlamp(&[], &["--glyphs=fancy", "caps"]);
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn the_background_is_dark_by_default_and_the_flag_overrides_it() {
    let env = [("TERM", "xterm-256color")];
    let json: Value =
        serde_json::from_str(&stdout(&pathlamp(&env, &["run", "term.caps"]))).unwrap();
    assert_eq!(json["caps"]["background"], "dark");
    assert_eq!(json["sources"]["background"], "default");

    let args = ["--background=light", "run", "term.caps"];
    let json: Value = serde_json::from_str(&stdout(&pathlamp(&env, &args))).unwrap();
    assert_eq!(json["caps"]["background"], "light");
    assert_eq!(json["sources"]["background"], "override");

    let output = pathlamp(&env, &["--background=grey", "run", "term.caps"]);
    assert!(!output.status.success());
}

/// Only the terminal's replies show pictures, and `run` asks nothing:
/// the environment of kitty itself shows none.
#[test]
fn without_a_reply_there_are_no_pictures_and_no_cell_size() {
    let env = [("TERM", "xterm-kitty"), ("KITTY_WINDOW_ID", "1")];
    let json: Value =
        serde_json::from_str(&stdout(&pathlamp(&env, &["run", "term.caps"]))).unwrap();
    assert_eq!(json["caps"]["images"], "none");
    assert_eq!(json["caps"]["cell_size"], Value::Null);
    assert_eq!(json["sources"]["images"], "default");
    assert_eq!(json["sources"]["cell_size"], "default");
}
