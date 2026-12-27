//! A pipe in a session that does not stream (`pathlamp run`, `render`):
//! it is read to its end, once (story process-substitution-opens).
#![cfg(unix)]

mod common;
mod typed_pipes_common;

use serde_json::{Value, json};
use typed_pipes_common::*;

/// `script` run by `bash`, which must succeed: what it printed.
#[track_caller]
fn printed(place: &Place, script: &str) -> String {
    let (code, out, err) = place.bash(script, "");
    assert_eq!(code, Some(0), "{script}: {out}{err}");
    out
}

#[track_caller]
fn answer(place: &Place, script: &str) -> Value {
    serde_json::from_str(&printed(place, script)).unwrap()
}

/// More than a pipe holds and than one read takes, so that what is cut
/// short shows. 40 000 lines of ten bytes.
const LONG: &str =
    "<(n=100000; while [ $n -lt 140000 ]; do printf 'row%s\\n' $n; n=$((n+1)); done)";

#[test]
fn run_doc_open_and_nav_goto_of_a_substitution_open_it() {
    let place = Place::new();
    for method in ["doc.open", "nav.goto"] {
        let script = format!("exec \"$P\" run {method} path=<(printf '# Head\\n\\nwords\\n')");
        let opened = answer(&place, &script);
        let path = opened["path"].as_str().unwrap();
        assert!(path.starts_with("/dev/fd/"), "{method}: {opened}");
    }
    let opened = answer(
        &place,
        "exec \"$P\" run doc.open path=<(printf '# Head\\n')",
    );
    assert_eq!(opened["kind"], "markdown", "{opened}");
}

#[test]
fn run_doc_open_reads_a_substitution_to_its_end() {
    let place = Place::new();
    let opened = answer(&place, &format!("exec \"$P\" run doc.open path={LONG}"));
    assert_eq!(opened["blocks"], 40_000, "{opened}");
}

/// In colour the file is opened, not only parsed.
#[test]
fn render_in_colour_reads_a_substitution() {
    let place = Place::new();
    let script = "exec \"$P\" --color always render <(printf '# Head\\n\\nwords\\n')";
    let out = printed(&place, script);
    assert!(out.contains("words"), "{out}");
}

/// The requests of `run --batch`, and the answers by their number.
#[track_caller]
fn batch(place: &Place, before: &str, requests: &[(&str, Value)]) -> Vec<Value> {
    let input: String = requests
        .iter()
        .enumerate()
        .map(|(id, (method, params))| {
            json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string()
                + "\n"
        })
        .collect();
    let script = format!("{before}exec \"$P\" run --batch");
    let (_, out, err) = place.bash(&script, &input);
    let answers: Vec<Value> = out
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(answers.len(), requests.len(), "{out}{err}");
    answers
}

#[test]
fn a_substitution_opened_in_a_batch_is_the_current_document() {
    let place = Place::new();
    let path = "/dev/fd/7";
    let answers = batch(
        &place,
        "exec 7< <(printf '# Head\\n\\nwords\\n'); ",
        &[
            ("doc.open", json!({ "path": path })),
            ("doc.text", json!({})),
            ("doc.open", json!({ "path": path })),
            ("doc.info", json!({ "path": path })),
            ("bookmark.set", json!({"name": "a", "path": path})),
        ],
    );
    assert_eq!(answers[0]["result"]["path"], path, "{}", answers[0]);
    assert_eq!(answers[1]["result"]["text"], "# Head\n\nwords\n");
    assert_eq!(answers[2]["result"]["path"], path, "{}", answers[2]);
    assert_eq!(answers[3]["result"]["path"], path, "{}", answers[3]);
    assert_error(&answers[4]["error"], 1003, "doc.not_a_file");
}

/// `/proc` is Linux only.
fn names_of_stdin() -> &'static [&'static str] {
    const NAMES: [&str; 3] = ["/dev/stdin", "/dev/fd/0", "/proc/self/fd/0"];
    if cfg!(target_os = "linux") {
        &NAMES
    } else {
        &NAMES[..2]
    }
}

#[test]
fn run_takes_the_other_names_of_standard_input_for_dash() {
    let place = Place::new();
    for name in names_of_stdin() {
        for method in ["doc.open", "nav.goto"] {
            let script = format!("exec \"$P\" run {method} path={name}");
            let (code, out, err) = place.bash(&script, "# Head\n\nwords\n");
            assert_eq!(code, Some(0), "{script}: {err}");
            let opened: Value = serde_json::from_str(&out).unwrap();
            assert_eq!(opened["path"], "-", "{script}: {opened}");
        }
        let script = format!("exec \"$P\" run doc.parse path={name}");
        let (code, out, err) = place.bash(&script, "# Head\n\nwords\n");
        assert_eq!(code, Some(0), "{script}: {err}");
        let parsed: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(parsed["document"]["path"], "-", "{script}");
        assert_eq!(parsed["document"]["kind"], "markdown", "{script}");
    }
}

/// Standard input holds the requests, so no command reads it as a
/// document, by whichever name: the requests after it are answered.
#[test]
fn in_a_batch_the_other_names_of_standard_input_are_refused_as_dash_is() {
    let place = Place::new();
    for name in names_of_stdin() {
        for method in ["doc.open", "doc.parse", "nav.goto"] {
            let answers = batch(
                &place,
                "",
                &[(method, json!({ "path": name })), ("rpc.ping", json!({}))],
            );
            let error = &answers[0]["error"];
            assert_error(error, 1003, "doc.unreadable");
            assert_eq!(
                error["message"], "cannot read stdin: standard input holds the requests",
                "{method} {name}"
            );
            assert_eq!(answers[1]["result"], json!({}), "{method} {name}");
        }
    }
}
