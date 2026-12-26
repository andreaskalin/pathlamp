//! What the choice kept for a file of data (markdown 6, format-choice-kept)
//! leaves as it was: a file nobody chose for follows `format.auto`, also
//! when that changes meanwhile, and the choice is no other viewer's.

mod choice_common;
mod written_common;

use choice_common::*;
use serde_json::json;

const RECORDS: usize = 120;

#[test]
fn a_file_without_a_choice_follows_the_option_whatever_was_shown_between() {
    for data in KINDS {
        for (auto, enabled) in [("never", false), ("minified", false), ("always", true)] {
            for way in ways() {
                let mut v = viewer_on(data, &data.text(RECORDS), auto);
                walk(&mut v, &data.name(), &way.steps);
                let what = format!("{data:?} at {auto}: {}", way.name);
                assert_shown(&mut v, data, enabled, 1, &what);
            }
        }
    }
}

#[test]
fn a_file_without_a_choice_follows_a_change_of_the_option_made_meanwhile() {
    for data in KINDS {
        for way in ways() {
            let mut v = viewer_on(data, &data.text(RECORDS), "never");
            let (last, first) = way.steps.split_last().unwrap();
            for (auto, enabled) in [("always", true), ("minified", false), ("always", true)] {
                walk(&mut v, &data.name(), first);
                v.set("format.auto", auto);
                walk(&mut v, &data.name(), std::slice::from_ref(last));
                let what = format!("{data:?} at {auto}: {}", way.name);
                assert_shown(&mut v, data, enabled, 1, &what);
                let doc = v.path(&data.name());
                v.ok("doc.open", json!({"path": doc}));
            }
        }
    }
}

/// After the way back too, and after the choice for another file.
#[test]
fn a_file_without_a_choice_follows_a_change_of_the_option_made_after() {
    let data = Data::Json;
    let mut v = viewer_on(data, &data.text(RECORDS), "never");
    v.write_file("doc.xml", &Data::Xml.text(RECORDS));
    let (doc, xml) = (v.path("doc.json"), v.path("doc.xml"));
    v.ok("doc.open", json!({"path": xml}));
    choose(&mut v, false);
    v.ok("doc.open", json!({"path": doc}));
    for (auto, enabled) in [("always", true), ("never", false), ("always", true)] {
        v.set("format.auto", auto);
        assert_shown(&mut v, data, enabled, 1, auto);
    }
}

/// It is not a choice for the next viewer, nor for one beside this.
#[test]
fn a_new_viewer_starts_as_the_option_says() {
    for data in KINDS {
        let mut first = viewer_on(data, &data.text(RECORDS), "never");
        choose(&mut first, true);
        let path = first.path(&data.name());
        let mut second = viewer_on(Data::Json, "{}\n", "never");
        second.ok("doc.open", json!({"path": path}));
        assert_shown(&mut second, data, false, 1, "beside");
        assert_shown(&mut first, data, true, 1, "the first");
    }
}
