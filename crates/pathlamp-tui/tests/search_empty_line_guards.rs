//! What is right already around Enter on an empty search line
//! (`search_empty_line.rs`), and is to stay so.

mod mouse_common;
mod mouse_select_common;

use mouse_select_common::*;
use pathlamp_tui::EventLoop;
use serde_json::json;
use tempfile::TempDir;

/// Forty lines, `needle` on lines 5, 15, 25 and 35.
fn text() -> String {
    (1..=40)
        .map(|n| match n {
            5 | 15 | 25 | 35 => format!("row {n} needle\n"),
            _ => format!("row {n}\n"),
        })
        .collect()
}

/// A viewer that has searched for `needle` with `/`, the cursor then on
/// line 22.
fn searched() -> (EventLoop, TempDir) {
    let (mut view, dir) = selecting_wide(&text(), "a.txt");
    key(&mut view, "/");
    ok(
        &mut view,
        "prompt.edit",
        json!({ "action": "insert", "text": "needle" }),
    );
    key(&mut view, "enter");
    ok(&mut view, "view.cursor", json!({ "line": 22 }));
    (view, dir)
}

fn line(view: &mut EventLoop) -> u64 {
    ok(view, "session.info", json!({}))["location"]["pos"]["line"]
        .as_u64()
        .unwrap()
}

#[test]
fn backspace_on_an_empty_line_leaves_the_prompt_open_and_moves_nothing() {
    for how in ["/", "?"] {
        let (mut view, _dir) = searched();
        key(&mut view, how);

        key(&mut view, "backspace");

        let last = screen(&mut view).pop().unwrap();
        assert!(last.trim_start().starts_with(how), "{last:?}");
        assert_eq!(line(&mut view), 22, "{how}");
        ok(&mut view, "prompt.abort", json!({}));
    }
}

#[test]
fn escape_on_an_empty_line_goes_nowhere_and_keeps_the_direction_of_n() {
    for how in ["/", "?"] {
        let (mut view, _dir) = searched();
        let before = ok(&mut view, "nav.history", json!({}));
        key(&mut view, how);

        key(&mut view, "esc");

        assert_eq!(line(&mut view), 22, "{how}");
        assert_eq!(ok(&mut view, "nav.history", json!({})), before, "{how}");
        key(&mut view, "n");
        assert_eq!(line(&mut view), 25, "{how}");
    }
}

#[test]
fn prompt_accept_on_an_empty_line_with_no_search_before_closes_the_prompt() {
    let (mut view, _dir) = selecting_wide(&text(), "a.txt");
    ok(&mut view, "view.cursor", json!({ "line": 22 }));
    ok(&mut view, "prompt.open", json!({ "kind": "search" }));

    // Whether it answers with the error of `search.next` is not fixed.
    let _ = dispatch(&mut view, "prompt.accept", json!({}));

    assert!(dispatch(&mut view, "prompt.abort", json!({})).is_err());
    assert!(dispatch(&mut view, "search.abort", json!({})).is_err());
    assert_eq!(line(&mut view), 22);
}

/// The message that an empty line with no search before is to show.
#[test]
fn n_with_no_search_before_says_so_on_the_status_line() {
    let (mut view, _dir) = selecting_wide(&text(), "a.txt");

    key(&mut view, "n");

    let said = screen(&mut view).pop().unwrap();
    assert!(
        said.contains("no pattern has been searched for"),
        "{said:?}"
    );
}
