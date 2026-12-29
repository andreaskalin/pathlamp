//! After a formatting job was cancelled or failed, the first press of
//! `=` tries again (P128), as `view.format enabled=true` does.

mod formatting_word_common;

use formatting_word_common::*;
use pathlamp_tui::EventLoop;
use serde_json::json;

fn starts_one_more(anew: impl Fn(&mut EventLoop)) {
    for end in [End::Cancel, End::Fail] {
        for auto in [true, false] {
            let (_tmp, path) = project("big.json", &large_json());
            let mut view = ended(&path, auto, end);
            let case = format!("{end:?}, auto {auto}");
            turn_often(&mut view);
            assert_eq!(formatting_jobs(&mut view).len(), 1, "{case}: before");
            anew(&mut view);
            assert_eq!(formatting_jobs(&mut view).len(), 2, "{case}");
            settle(&mut view, "doc.format");
            let format = ok(&mut view, "view.info", json!({}))["format"].clone();
            assert_eq!(format["formatted"], json!(true), "{case}: {format}");
            let row = status(&mut view);
            assert!(row.contains("formatted"), "{case}: {row:?}");
        }
    }
}

#[test]
fn the_first_press_of_the_key_tries_again() {
    starts_one_more(|view| key(view, "="));
}

#[test]
fn view_format_enabled_tries_again() {
    starts_one_more(|view| {
        ok(view, "view.format", json!({"enabled": true}));
    });
}
