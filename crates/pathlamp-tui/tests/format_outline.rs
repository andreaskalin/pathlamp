//! The contents pane of a formatted one-line JSON file (code 6,
//! format-outline): it lists the keys, follows the cursor, and
//! `view.goto target=heading direction=next` goes to the next key's row.
//! The outline is the same whether the view is formatted or not.
//!
//! The viewer is 60 columns by 20 rows with the pane open.

mod mouse_common;

use mouse_common::*;
use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_tui::{Client, EventLoop, Size, Viewing};
use serde_json::json;

const TEXT: &str = r#"{"alpha":{"first":1,"second":[1,2,3]},"beta":{"inner":"a fairly long string value to give the row some width"},"gamma":true}"#;

fn viewer() -> (EventLoop, tempfile::TempDir) {
    let (dir, path) = file("data.json", TEXT);
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let size = Size {
        width: 60,
        height: 20,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(caps(false)), size);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    ok(&mut view, "pane.open", json!({"name": "toc"}));
    ok(&mut view, "view.format", json!({"enabled": true}));
    view.draw().unwrap();
    (view, dir)
}

fn pane_rows(view: &mut EventLoop) -> Vec<String> {
    screen(view)
        .iter()
        .filter_map(|row| row.split_once('│').map(|(pane, _)| pane.trim().to_owned()))
        .collect()
}

fn selected(view: &mut EventLoop) -> Vec<String> {
    pane_rows(view)
        .iter()
        .filter_map(|row| row.strip_prefix('>'))
        .map(|name| {
            name.trim_start_matches(|c: char| !c.is_alphanumeric())
                .to_owned()
        })
        .collect()
}

fn goto_next(view: &mut EventLoop) {
    ok(
        view,
        "view.goto",
        json!({"target": "heading", "direction": "next"}),
    );
    view.draw().unwrap();
}

fn cursor_row(view: &mut EventLoop) -> u64 {
    ok(view, "view.cursor", json!({}))["index"]
        .as_u64()
        .unwrap()
}

#[test]
fn the_pane_lists_the_keys_of_a_formatted_one_line_file() {
    let (mut view, _dir) = viewer();
    assert_eq!(
        ok(&mut view, "view.info", json!({}))["format"]["formatted"],
        json!(true)
    );
    let rows = pane_rows(&mut view).join("\n");
    for key in ["alpha", "first", "second", "beta", "inner", "gamma"] {
        assert!(rows.contains(key), "{key} in\n{rows}");
    }
}

#[test]
fn the_outline_is_the_same_formatted_or_not() {
    let (mut view, _dir) = viewer();
    let formatted = ok(&mut view, "doc.outline", json!({}));
    assert!(!formatted["headings"].as_array().unwrap().is_empty());
    ok(&mut view, "view.format", json!({"enabled": false}));
    assert_eq!(ok(&mut view, "doc.outline", json!({})), formatted);
}

#[test]
fn heading_motion_steps_from_key_to_key_and_the_selection_follows() {
    let (mut view, _dir) = viewer();
    assert_eq!(selected(&mut view), ["alpha"]);
    let mut rows = vec![cursor_row(&mut view)];
    for expected in ["first", "second", "beta", "inner", "gamma"] {
        goto_next(&mut view);
        assert_eq!(selected(&mut view), [expected]);
        rows.push(cursor_row(&mut view));
    }
    assert!(rows.windows(2).all(|w| w[0] < w[1]), "{rows:?}");
    let shown = screen(&mut view);
    assert!(shown.iter().any(|r| r.contains("\"gamma\"")), "{shown:?}");
}
