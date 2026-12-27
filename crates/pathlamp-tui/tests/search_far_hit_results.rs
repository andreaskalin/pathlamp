//! A jump from the results of a project search to a match that is off the
//! screen sideways brings it into view (release 5, search-shows-a-far-hit,
//! criterion 1): by following its entry and by `view.goto target=result`.

mod far_hit_common;
mod mouse_common;
mod mouse_select_common;

use far_hit_common::*;
use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_tui::{Client, EventLoop, Size, Viewing};
use serde_json::json;

/// A reader of the results of a project search for [`PATTERN`] in `doc`, whose
/// lines are not wrapped.
fn listed(doc: Doc) -> Reader {
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    no_watch::unwatched(&mut session);
    let size = Size {
        width: WIDTH,
        height: HEIGHT,
    };
    let (dir, path) = file(doc.name, &doc.text);
    std::fs::create_dir(dir.path().join(".git")).unwrap();
    let mut view = EventLoop::new(session, Client::new_virtual(caps(true)), size);
    let bus = view.session_mut().registry().bus();
    let finished = bus.subscribe_in_process("search.finished");
    let other = path.with_file_name("other.md");
    view.open(other.to_str().unwrap(), Glyphs::Unicode).unwrap();
    let off = json!({ "name": "view.wrap", "value": false });
    ok(&mut view, "config.set", off);
    let params = json!({ "pattern": PATTERN, "mode": "regex", "path": dir.path() });
    ok(&mut view, "search.tree", params);
    while finished.try_recv().is_err() {
        view.turn().unwrap();
    }
    ok(&mut view, "view.info", json!({}));
    Reader::new(view, doc, dir)
}

/// The documents whose lines are wider than the screen without a command.
fn wide() -> [Doc; 3] {
    let [csv, table, long, _] = documents();
    [csv, table, long]
}

#[test]
fn an_entry_followed_shows_its_match() {
    for doc in wide() {
        let name = doc.name;
        // The first entry is the file.
        for (entry, hit) in (2..).zip(HITS) {
            let mut reader = listed(doc.clone());
            reader.ok("view.cursor", json!({ "line": entry }));
            reader.key("enter");
            reader.assert_shows(hit, &format!("{name}, entry {entry}"));
        }
    }
}

#[test]
fn a_step_to_the_next_and_the_previous_result_shows_its_match() {
    for doc in wide() {
        let mut reader = listed(doc);
        for (way, hit) in [
            ("next", HITS[0]),
            ("next", HITS[1]),
            ("next", HITS[2]),
            ("prev", HITS[1]),
            ("prev", HITS[0]),
        ] {
            let params = json!({ "target": "result", "direction": way });
            reader.ok("view.goto", params);
            reader.assert_shows(hit, way);
        }
    }
}
