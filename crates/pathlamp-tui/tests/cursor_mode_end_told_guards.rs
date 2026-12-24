//! The ends of the cursor mode that the session hears of in time already
//! (release 2, cursor-mode-end-told).

mod mouse_common;
mod mouse_select_common;
mod prompt_keeps_column_common;

use mouse_select_common::*;
use prompt_keeps_column_common::{place, position, run};
use serde_json::{Value, json};

mod cursor_mode_end_told_common;
use cursor_mode_end_told_common::*;

fn at(col: u64) -> Value {
    json!({ "line": 3, "col": col, "offset": 7 + col })
}

fn cursor() -> Command {
    ("view.cursor", json!({ "line": 3, "col": 5 }))
}

#[test]
fn view_column_off_leaves_the_session_at_the_start_of_the_line() {
    for together in [true, false] {
        let (mut view, _dir) = in_the_mode(&[]);
        let answers = run(
            &mut view,
            &[
                cursor(),
                ("view.column", json!({ "enabled": false })),
                ("session.info", json!({})),
            ],
            together,
        );
        assert_eq!(position(&answers[2]), at(1), "one request {together}");
    }
}

/// A jump records where the reader was, the column with it.
#[test]
fn back_after_a_jump_from_the_mode_has_the_column() {
    for together in [true, false] {
        let (mut view, dir) = in_the_mode(&[]);
        let path = dir.path().join("a.md");
        let ways: [Command; 4] = [
            ("nav.goto", json!({ "path": dir.path().join("other.md") })),
            ("nav.goto", json!({ "path": path, "line": 8 })),
            ("help.open", json!({})),
            ("pane.open", json!({ "name": "dir" })),
        ];
        for way in ways {
            ok(&mut view, "view.column", json!({ "enabled": true }));
            let answers = run(
                &mut view,
                &[
                    cursor(),
                    way.clone(),
                    ("nav.back", json!({})),
                    ("session.info", json!({})),
                ],
                together,
            );
            assert_eq!(
                position(&answers[3]),
                at(5),
                "{}, one request {together}",
                way.0
            );
            if way.0 == "pane.open" {
                ok(&mut view, "pane.close", json!({ "name": "dir" }));
            }
        }
    }
}

#[test]
fn the_search_prompt_keeps_the_mode_and_the_column() {
    let (mut view, _dir) = in_the_mode(&[]);
    ok(&mut view, "view.cursor", cursor().1);
    key(&mut view, "/");
    key(&mut view, "esc");
    assert_eq!(place(&mut view), at(5));
}
