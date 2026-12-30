//! A formatting job that has ended and the options `format.*`: a turn of
//! the loop starts no other, also when nothing waits for the job, and
//! another value of `format.auto` or `format.auto_min_line` starts one.

mod formatting_word_common;

use formatting_word_common::*;
use pathlamp_tui::EventLoop;
use serde_json::{Value, json};

fn set(view: &mut EventLoop, name: &str, value: Value) {
    ok(view, "config.set", json!({"name": name, "value": value}));
}

/// Over 256 KiB of JSON in short lines: `format.auto` asks a job what it
/// is, and shows it as written meanwhile.
fn large_indented_json() -> String {
    let items: Vec<String> = (0..9_000)
        .map(|n| format!("  {{\"id\": {n}, \"label\": \"item {n}\"}}"))
        .collect();
    format!("[\n{}\n]\n", items.join(",\n"))
}

#[test]
fn an_ended_job_that_nothing_waits_for_is_not_started_again() {
    let (_tmp, path) = project("big.json", &large_indented_json());
    for end in [End::Cancel, End::Fail] {
        let mut view = ended(&path, true, end);
        turn_often(&mut view);
        let jobs = formatting_jobs(&mut view);
        assert_eq!(jobs.len(), 1, "{end:?}: {jobs:?}");
    }
}

#[test]
fn another_value_of_format_auto_or_its_line_starts_one_more() {
    let (_tmp, path) = project("big.json", &large_json());
    for (name, value) in [
        ("format.auto", json!("always")),
        ("format.auto_min_line", json!(300)),
    ] {
        for auto in [true, false] {
            let mut view = ended(&path, auto, End::Cancel);
            set(&mut view, "view.line_numbers", json!(true));
            turn_often(&mut view);
            let jobs = formatting_jobs(&mut view);
            assert_eq!(jobs.len(), 1, "{name}, auto {auto}: {jobs:?}");
            set(&mut view, name, value.clone());
            turn_often(&mut view);
            settle(&mut view, "doc.format");
            let jobs = formatting_jobs(&mut view);
            assert_eq!(jobs.len(), 2, "{name}, auto {auto}: {jobs:?}");
            let row = status(&mut view);
            assert!(row.contains("formatted"), "{name}, auto {auto}: {row:?}");
        }
    }
}

#[test]
fn format_auto_never_after_an_ended_job_holds_over_a_reload() {
    let (_tmp, path) = project("big.json", &large_json());
    let mut view = ended(&path, true, End::Cancel);
    set(&mut view, "format.auto", json!("never"));
    std::fs::write(&path, format!("{}\n", large_json())).unwrap();
    ok(&mut view, "doc.reload", json!({}));
    read_whole(&mut view);
    turn_often(&mut view);
    let jobs = formatting_jobs(&mut view);
    assert_eq!(jobs.len(), 1, "{jobs:?}");
}

#[test]
fn view_info_says_that_formatting_is_off_after_an_ended_job() {
    let (_tmp, path) = project("big.json", &large_json());
    for auto in [true, false] {
        let mut view = ended(&path, auto, End::Cancel);
        let format = ok(&mut view, "view.info", json!({}))["format"].clone();
        assert_eq!(
            format,
            json!({"kind": "json", "enabled": false, "formatted": false}),
            "auto {auto}"
        );
    }
}
