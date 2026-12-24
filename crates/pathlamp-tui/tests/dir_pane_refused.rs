//! Back from the directory pane to a file that cannot be gone back to at
//! the line left (panes-keep-match, release 2): the view and the session
//! are on one document all the same.

mod dir_pane_left_common;
mod mouse_common;
mod mouse_select_common;
mod resize_match_common;

use dir_pane_left_common::*;
use mouse_select_common::*;
use serde_json::{Value, json};

fn session_place(view: &mut pathlamp_tui::EventLoop) -> (String, Value) {
    let location = ok(view, "session.info", json!({}))["location"].clone();
    let path = location["path"].as_str().unwrap().to_owned();
    (path, location["pos"]["line"].clone())
}

/// As `nav.back` has it.
#[test]
fn a_closed_file_with_fewer_lines_is_come_back_to_on_its_last() {
    for (name, back) in WAYS {
        for mode in [true, false] {
            let (mut view, dir) = left(mode);
            let path = dir.path().join("a.txt");
            ok(&mut view, "doc.close", json!({ "path": path }));
            std::fs::write(&path, "one\ntwo\nthree\n").unwrap();
            back(&mut view);
            let (at, line) = session_place(&mut view);
            assert!(at.ends_with("a.txt"), "{name}, mode {mode}: {at}");
            assert_eq!(line, cursor(&mut view), "{name}, mode {mode}");
            assert_eq!(line, 3, "{name}, mode {mode}");
            assert_eq!(focus(&mut view), "document", "{name}, mode {mode}");
        }
    }
}

/// With nothing to go back to, the directory is what is shown: in its pane,
/// which has the focus again, or in the document's place when it is closed.
#[test]
fn a_closed_file_that_is_gone_leaves_the_reader_in_the_directory() {
    for (name, back) in WAYS {
        let (mut view, dir) = left(false);
        let path = dir.path().join("a.txt");
        ok(&mut view, "doc.close", json!({ "path": path }));
        std::fs::remove_file(&path).unwrap();
        back(&mut view);
        let (at, line) = session_place(&mut view);
        assert!(!at.ends_with("a.txt"), "{name}: {at}");
        assert_eq!(line, cursor(&mut view), "{name}");
        let shown = screen(&mut view);
        assert!(
            shown.iter().any(|row| row.contains("other.md")),
            "{name}: {shown:#?}"
        );
        if name != "pane.close" {
            assert_eq!(focus(&mut view), "dir", "{name}");
        }
    }
}

/// An editor that writes a file anew removes it for a moment.
#[test]
fn a_file_that_is_there_again_is_come_back_to_on_the_character() {
    let (mut view, dir) = left(false);
    let path = dir.path().join("a.txt");
    ok(&mut view, "doc.close", json!({ "path": path }));
    std::fs::remove_file(&path).unwrap();
    key(&mut view, "esc");
    std::fs::write(&path, text()).unwrap();
    key(&mut view, "esc");
    let wanted = text().find(NAME).expect("the character");
    assert_eq!(resize_match_common::offset(&mut view), wanted);
}
