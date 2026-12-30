//! `view.format` and `=` while a large file is read (release 5,
//! large-file-parsed-beside-the-loop): the choice is kept for the document
//! that comes, as one made at any other time is (P122), and the answer names
//! the job that reads.

mod large_file_common;

use large_file_common::*;
use pathlamp_layout::Glyphs;
use pathlamp_tui::{Event, EventLoop};
use serde_json::{Value, json};
use tempfile::TempDir;

/// A viewer on `name` that is being read, which formats nothing by itself.
fn reading(name: &str, text: &str) -> (EventLoop, Held, TempDir, String) {
    let (tmp, path) = project(name, text);
    let (mut view, held) = held(&path, WIDE, Glyphs::Unicode);
    let never = json!({"name": "format.auto", "value": "never"});
    ok(&mut view, "config.set", never);
    let (job, _) = jobs(&mut view, READ).pop().expect("the job that reads");
    (view, held, tmp, job)
}

/// What `view.format` answers while `job` reads a document of `kind`.
fn pending(kind: &str, job: &str) -> Value {
    json!({
        "kind": kind, "enabled": true, "formatted": false,
        "reason": "pending", "job": job,
    })
}

/// What `view.info` says of formatting.
fn format_info(view: &mut EventLoop) -> Value {
    ok(view, "view.info", json!({}))["format"].clone()
}

/// The status line says that the file is read, and no other word.
#[track_caller]
fn says_only_reading(view: &mut EventLoop) {
    let row = status(view);
    assert!(row.contains(WORD), "{row:?}");
    for word in ["formatt", "source"] {
        assert!(!row.contains(word), "{word}: {row:?}");
    }
}

#[test]
fn json_is_shown_as_rows_when_that_was_asked_for_while_it_was_read() {
    let (mut view, held, _tmp, job) = reading("big.json", &json_text());
    let mut expected = pending("json", &job);
    assert_eq!(ok(&mut view, "view.format", json!({})), expected);
    expected.as_object_mut().unwrap().remove("job");
    assert_eq!(format_info(&mut view), expected);
    says_only_reading(&mut view);
    assert_eq!(jobs(&mut view, "doc.format"), []);
    release(&mut view, &held);
    quiet(&mut view);
    let row = status(&mut view);
    assert!(row.contains("formatted"), "{row:?}");
    assert_eq!(format_info(&mut view)["formatted"], true);
}

#[test]
fn markdown_is_shown_as_written_when_that_was_asked_for_while_it_was_read() {
    let (mut view, held, _tmp, _) = reading("big.md", &markdown());
    let answer = ok(&mut view, "view.format", json!({"enabled": false}));
    let as_written = json!({"kind": "markdown", "enabled": false, "formatted": false});
    assert_eq!(answer, as_written);
    assert_eq!(format_info(&mut view), as_written);
    says_only_reading(&mut view);
    let before = rows(&mut view);
    release(&mut view, &held);
    assert_eq!(current(&mut view), (json!("markdown"), json!(2)));
    let after = rows(&mut view);
    // But for the breadcrumbs, which have the heading now, and the status line.
    let text = 1..before.len() - 1;
    assert_eq!(after[text.clone()], before[text]);
    assert!(after.last().unwrap().contains("source"), "{after:#?}");
}

/// The text is shown as it is written, so the first `=` asks for the other
/// way, and the next one takes that back.
#[test]
fn the_key_flips_the_choice_for_the_document_that_comes() {
    for (name, text, kind) in [
        ("big.md", markdown(), "markdown"),
        ("big.json", json_text(), "json"),
    ] {
        let (mut view, held, _tmp, _) = reading(name, &text);
        for enabled in [true, false, true, false] {
            key(&mut view, "=");
            let info = format_info(&mut view);
            assert_eq!(info["kind"], kind, "{info}");
            assert_eq!(info["enabled"], enabled, "{info}");
            assert_eq!(info["formatted"], false, "{info}");
            let reason = enabled.then(|| json!("pending"));
            assert_eq!(info.get("reason"), reason.as_ref(), "{info}");
        }
        release(&mut view, &held);
        quiet(&mut view);
        let info = format_info(&mut view);
        assert_eq!(info["enabled"], false, "{name}: {info}");
        assert_eq!(info["formatted"], false, "{name}: {info}");
    }
}

/// What has one view only when it is parsed has no other meanwhile.
#[test]
fn a_table_and_source_have_only_one_view_while_they_are_read_too() {
    for (name, text) in [("big.csv", csv()), ("big.rs", source())] {
        let (mut view, held, _tmp, _) = reading(name, &text);
        for _ in 0..2 {
            let (reply, answer) = std::sync::mpsc::channel();
            let (method, params) = ("view.format".into(), json!({}));
            let command = Event::Command {
                method,
                params,
                reply: Some(reply),
            };
            view.sender().send(command).unwrap();
            view.turn().unwrap();
            let refused = answer.try_recv().unwrap().unwrap_err();
            assert_eq!(refused.kind(), "view.not_data", "{name}");
            assert_eq!(format_info(&mut view), json!(null), "{name}");
            release(&mut view, &held);
        }
    }
}
