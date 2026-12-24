//! What the way back from the directory pane keeps already
//! (`dir_pane_closed_file.rs` has what it does not): the character, while the
//! file is the text that was left or the session has followed it to another.

mod dir_pane_left_common;
mod mouse_common;
mod mouse_select_common;
mod resize_match_common;

use dir_pane_left_common::*;
use mouse_select_common::*;
use resize_match_common::offset;
use serde_json::json;

#[test]
fn a_file_reloaded_behind_the_directory_pane_is_come_back_to_on_the_character() {
    let new = format!("a new line\nand one more\n{}", text());
    let wanted = new.find(NAME).expect("the character");
    for (name, back) in WAYS {
        for mode in [true, false] {
            let (mut view, dir) = left(mode);
            let path = dir.path().join("a.txt");
            std::fs::write(&path, &new).unwrap();
            ok(&mut view, "doc.reload", json!({ "path": path }));
            back(&mut view);
            assert_eq!(focus(&mut view), "document", "{name}, mode {mode}");
            assert_eq!(offset(&mut view), wanted, "{name}, mode {mode}");
        }
    }
}

#[test]
fn a_closed_file_that_did_not_change_is_come_back_to_on_the_character() {
    let wanted = text().find(NAME).expect("the character");
    for (name, back) in WAYS {
        for mode in [true, false] {
            let (mut view, dir) = left(mode);
            let path = dir.path().join("a.txt");
            ok(&mut view, "doc.close", json!({ "path": path }));
            back(&mut view);
            assert_eq!(focus(&mut view), "document", "{name}, mode {mode}");
            assert_eq!(offset(&mut view), wanted, "{name}, mode {mode}");
        }
    }
}
