//! After a formatting job was cancelled or failed, what the reader or
//! another client does anew starts one more, and its rows come (P128):
//! a reload of a changed file, closing and opening the file, another
//! `format.max_line`.

mod formatting_word_common;

use std::path::Path;

use formatting_word_common::*;
use pathlamp_tui::EventLoop;
use serde_json::json;

/// `anew` starts exactly one more job, whose rows are shown.
fn starts_one_more(anew: impl Fn(&mut EventLoop, &Path)) {
    for end in [End::Cancel, End::Fail] {
        for auto in [true, false] {
            let (_tmp, path) = project("big.json", &large_json());
            let mut view = ended(&path, auto, end);
            let case = format!("{end:?}, auto {auto}");
            turn_often(&mut view);
            assert_eq!(formatting_jobs(&mut view).len(), 1, "{case}: before");
            anew(&mut view, &path);
            assert_eq!(formatting_jobs(&mut view).len(), 2, "{case}");
            settle(&mut view, "doc.format");
            turn_often(&mut view);
            assert_eq!(formatting_jobs(&mut view).len(), 2, "{case}: after");
            let format = ok(&mut view, "view.info", json!({}))["format"].clone();
            assert_eq!(format["formatted"], json!(true), "{case}: {format}");
            let row = status(&mut view);
            assert!(row.contains("formatted"), "{case}: {row:?}");
            assert!(!row.contains("formatting"), "{case}: {row:?}");
        }
    }
}

#[test]
fn a_reload_of_a_changed_file_starts_one_more() {
    starts_one_more(|view, path| {
        std::fs::write(path, format!("{}\n", large_json())).unwrap();
        ok(view, "doc.reload", json!({}));
        read_whole(view);
    });
}

#[test]
fn closing_and_opening_the_file_starts_one_more() {
    starts_one_more(|view, path| {
        let other = path.with_file_name("other.md");
        ok(view, "doc.open", json!({"path": other}));
        ok(view, "doc.close", json!({"path": path}));
        ok(view, "doc.open", json!({"path": path}));
        read_whole(view);
    });
}

#[test]
fn another_max_line_starts_one_more() {
    starts_one_more(|view, _| {
        ok(
            view,
            "config.set",
            json!({"name": "format.max_line", "value": 2_097_152}),
        );
    });
}
