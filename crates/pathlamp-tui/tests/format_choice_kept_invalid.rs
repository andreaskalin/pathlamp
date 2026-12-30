//! The choice kept for a file of data (markdown 6, format-choice-kept;
//! P122) that cannot be shown formatted when one comes back to it: it is
//! shown as written with the reason, by `view.info` and the message line,
//! the choice holds, and the file is formatted when it can be.
//!
//! A line of a JSON Lines file that is not valid is shown behind `!` and
//! does not keep the file from being formatted (`format_jsonl.rs`), so
//! `invalid` is for JSON and XML.

mod choice_common;
mod written_common;

use choice_common::*;
use pathlamp_term::ColorDepth;
use pathlamp_tui::Size;
use serde_json::{Value, json};
use written_common::{Viewer, read_whole, viewer_in};

const RECORDS: usize = 40;

/// Over [`JOB_BYTES`], for a plan made by a job.
const MANY: usize = 9000;

/// Wide, so that the whole message fits on the status line.
const WIDE: Size = Size {
    width: 140,
    height: 20,
};

const OFF: [&str; 2] = ["never", "minified"];

fn viewer(data: Data, text: &str, auto: &str) -> Viewer {
    viewer_of(data, text, WIDE, &[("format.auto", json!(auto))])
}

/// The file with something wrong on line 4.
fn broken(data: Data, records: usize) -> String {
    let good = data.written(2);
    let bad = match data {
        Data::Json => good.replace(":2,", ":oops,"),
        Data::Xml => good.replace("</name>", "</other>"),
        Data::JsonLines => unreachable!("a line that is not valid is shown"),
    };
    let text = data.text(records).replacen(&good, &bad, 1);
    assert_ne!(text, data.text(records));
    text
}

/// The file with a line of over 64 KiB, the default of `format.max_line`.
fn too_long(data: Data) -> String {
    let label = format!("item 2{}", "x".repeat(70_000));
    data.text(RECORDS).replacen("item 2", &label, 1)
}

/// The ways the text of a file changes while another is shown.
#[derive(Clone, Copy, Debug)]
enum Behind {
    Reloaded,
    Closed,
}

/// Leaves the file, has `text` written to it, and comes back.
fn change(v: &mut Viewer, data: Data, text: &str, behind: Behind) {
    let (doc, other) = (v.path(&data.name()), v.path("other.md"));
    v.ok("doc.open", json!({"path": other}));
    if let Behind::Closed = behind {
        v.ok("doc.close", json!({"path": doc}));
    }
    v.write_file(&data.name(), text);
    if let Behind::Reloaded = behind {
        v.ok("doc.reload", json!({"path": doc}));
        read_whole(&mut v.view);
    }
    v.ok("nav.back", json!({}));
}

/// The file is shown as written, and `reason` and the words of `message`
/// say why.
#[track_caller]
fn assert_held_back(v: &mut Viewer, data: Data, reason: &str, message: &str, what: &str) {
    let status = v.status();
    assert_eq!(v.format(), data.held_back(reason), "{what}");
    assert!(status.contains(message), "{what}: {status}");
    let body = v.body();
    assert!(has_row(&body, &data.written(1)), "{what}: {body:#?}");
}

fn invalid(data: Data) -> &'static str {
    match data {
        Data::Json => "not formatted: invalid JSON at 4:",
        _ => "not formatted: invalid XML at 4:",
    }
}

const TOO_LONG: &str = "not formatted: a line of ";

/// Broken while the reader was away, and mended while the file is shown.
#[test]
fn a_file_that_became_invalid_says_why_and_is_formatted_when_it_is_valid() {
    for data in [Data::Json, Data::Xml] {
        for auto in OFF {
            for behind in [Behind::Reloaded, Behind::Closed] {
                let what = format!("{data:?} at {auto}, {behind:?}");
                let good = data.text(RECORDS);
                let mut v = viewer(data, &good, auto);
                choose(&mut v, true);
                change(&mut v, data, &broken(data, RECORDS), behind);
                assert_held_back(&mut v, data, "invalid", invalid(data), &what);
                v.write_file(&data.name(), &good);
                v.ok("doc.reload", json!({}));
                assert_shown(&mut v, data, true, 1, &what);
            }
        }
    }
}

/// Mended while the reader was away again.
#[test]
fn a_file_that_became_valid_meanwhile_is_formatted() {
    for data in [Data::Json, Data::Xml] {
        for auto in OFF {
            for behind in [Behind::Reloaded, Behind::Closed] {
                let what = format!("{data:?} at {auto}, {behind:?}");
                let good = data.text(RECORDS);
                let mut v = viewer(data, &good, auto);
                choose(&mut v, true);
                change(&mut v, data, &broken(data, RECORDS), behind);
                change(&mut v, data, &good, behind);
                assert_shown(&mut v, data, true, 1, &what);
            }
        }
    }
}

/// `=` on a file that is not valid is a choice as well.
#[test]
fn a_choice_made_while_the_file_was_invalid_holds() {
    for data in [Data::Json, Data::Xml] {
        let bad = broken(data, RECORDS);
        let mut v = viewer(data, &bad, "never");
        assert_eq!(choose(&mut v, true)["reason"], "invalid");
        for way in ways() {
            walk(&mut v, &data.name(), &way.steps);
            assert_held_back(&mut v, data, "invalid", invalid(data), way.name);
            let doc = v.path(&data.name());
            v.ok("doc.open", json!({"path": doc}));
        }
        change(&mut v, data, &data.text(RECORDS), Behind::Reloaded);
        assert_shown(&mut v, data, true, 1, "mended");
    }
}

/// The message is there after the key that closes the help, which clears
/// the message line.
#[test]
fn the_reason_is_said_after_the_help_is_closed_by_its_key() {
    let data = Data::Json;
    let mut v = viewer(data, &broken(data, RECORDS), "never");
    v.press(&["=", "f1"]);
    assert!(!v.status().contains("not formatted"), "{}", v.status());
    v.press(&["q"]);
    assert_held_back(&mut v, data, "invalid", invalid(data), "the help");
}

#[test]
fn a_file_that_got_a_line_too_long_says_why_and_is_formatted_when_it_has_none() {
    for data in KINDS {
        for auto in OFF {
            for behind in [Behind::Reloaded, Behind::Closed] {
                let what = format!("{data:?} at {auto}, {behind:?}");
                let good = data.text(RECORDS);
                let mut v = viewer(data, &good, auto);
                choose(&mut v, true);
                change(&mut v, data, &too_long(data), behind);
                assert_held_back(&mut v, data, "too_long", TOO_LONG, &what);
                v.write_file(&data.name(), &good);
                v.ok("doc.reload", json!({}));
                assert_shown(&mut v, data, true, 1, &what);
                change(&mut v, data, &too_long(data), behind);
                change(&mut v, data, &good, behind);
                assert_shown(&mut v, data, true, 1, &what);
            }
        }
    }
}

/// The job finds that the file is not valid.
#[test]
fn a_large_file_that_became_invalid_says_why_when_its_job_ends() {
    for data in [Data::Json, Data::Xml] {
        for behind in [Behind::Reloaded, Behind::Closed] {
            let what = format!("{data:?}, {behind:?}");
            let good = data.text(MANY);
            let bad = broken(data, MANY);
            assert!(bad.len() > JOB_BYTES);
            // Without colours, which would take most of the time.
            let files = [(&*data.name(), &*good), ("other.md", "# Other\n")];
            let options = [("format.auto", json!("never"))];
            let mut v = viewer_in(ColorDepth::None, &files, WIDE, &options);
            choose(&mut v, true);
            v.settle();
            assert_eq!(v.format(), data.formatted(), "{what}");
            change(&mut v, data, &bad, behind);
            v.settle();
            assert_held_back(&mut v, data, "invalid", invalid(data), &what);
            v.write_file(&data.name(), &good);
            v.ok("doc.reload", json!({}));
            v.settle();
            assert_shown(&mut v, data, true, 1, &what);
        }
    }
}

/// Chosen as written there is nothing to give a reason for, whatever the
/// text is and whatever `format.auto` says.
#[test]
fn a_file_chosen_as_written_gives_no_reason() {
    for (data, text) in [
        (Data::Json, broken(Data::Json, RECORDS)),
        (Data::Xml, broken(Data::Xml, RECORDS)),
        (Data::JsonLines, too_long(Data::JsonLines)),
    ] {
        for behind in [Behind::Reloaded, Behind::Closed] {
            let what = format!("{data:?}, {behind:?}");
            let mut v = viewer(data, &data.text(RECORDS), "always");
            let answer: Value = choose(&mut v, false);
            assert_eq!(answer, data.as_written(), "{what}");
            change(&mut v, data, &text, behind);
            assert_shown(&mut v, data, false, 1, &what);
            let status = v.status();
            assert!(!status.contains("formatted"), "{what}: {status}");
        }
    }
}
