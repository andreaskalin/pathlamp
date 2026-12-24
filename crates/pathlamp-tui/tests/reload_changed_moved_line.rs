//! A reload after a function was renamed and an import added above it, as
//! an agent edits, keeps the cursor and a mark on their characters of that
//! line (changed-line-with-new-number, release 2).

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;

use column_motions_common::*;
use mouse_common::file;
use mouse_select_common::{ok, selecting_path};
use serde_json::json;

const OLD: &str = "\
use std::fmt;

/// The price of all of them.
fn total(price: u32, count: u32) -> u32 {
    price * count
}
";

#[test]
fn the_cursor_and_a_mark_stay_in_a_renamed_function_below_a_new_import() {
    let new = OLD
        .replacen("use std::fmt;\n", "use std::fmt;\nuse std::io;\n", 1)
        .replacen("fn total(", "fn sum(", 1);
    let (_tmp, path) = file("a.rs", OLD);
    let mut view = selecting_path(&path, 60, 14);
    column_on(&mut view);
    // On `count: u32`.
    place(
        &mut view,
        4,
        OLD.lines().nth(3).unwrap().find("count").unwrap() + 1,
    );
    ok(&mut view, "mark.set", json!({ "name": "a" }));

    std::fs::write(&path, &new).unwrap();
    let stage = ok(&mut view, "doc.reload", json!({ "path": path }))["stage"].clone();

    let cursor = report(&mut view)["offset"].clone();
    let mark = ok(&mut view, "mark.get", json!({ "name": "a" }))["pos"]["offset"].clone();
    let wanted = json!(new.find("count: u32").unwrap());
    assert_eq!(
        (cursor, mark, stage),
        (wanted.clone(), wanted, json!("text")),
        "(the cursor, the mark, the stage)"
    );
}
