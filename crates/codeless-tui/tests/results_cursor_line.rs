//! The cursor line of a results document is drawn with the
//! `cursor.line` overlay (bold in the built-in themes), as a
//! directory's is, so the reader sees which entry `enter` opens.
//!
//! `search.tree` over a two-file project lists `crates/a/main.rs`
//! (line 1), its match (line 2), `crates/b/main.rs` (line 3) and its
//! match (line 4). The viewer is 60 columns by 8 rows.

use std::path::PathBuf;
use std::sync::mpsc;

use codeless_core::Session;
use codeless_term::{Caps, ColorDepth, Overrides, detect};
use codeless_tui::{Client, Event, EventLoop, Size};
use serde_json::{Value, json};

fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(ColorDepth::Rgb),
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

fn project() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::Builder::new()
        .prefix("codeless-tui-results-line-")
        .tempdir()
        .unwrap();
    let root = tmp.path();
    std::fs::create_dir_all(root.join(".git")).unwrap();
    for (dir, text) in [("a", "// a\nfn main() {}\n"), ("b", "fn main() {\n}\n")] {
        std::fs::create_dir_all(root.join("crates").join(dir)).unwrap();
        std::fs::write(root.join("crates").join(dir).join("main.rs"), text).unwrap();
    }
    let root = std::fs::canonicalize(root).unwrap();
    (tmp, root)
}

fn dispatch(event_loop: &mut EventLoop, method: &str, params: Value) -> Result<Value, Value> {
    let (reply, answer) = mpsc::channel();
    event_loop
        .sender()
        .send(Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
    loop {
        event_loop.turn().unwrap();
        if let Ok(result) = answer.try_recv() {
            return result.map_err(|error| serde_json::to_value(error).unwrap());
        }
    }
}

fn ok(event_loop: &mut EventLoop, method: &str, params: Value) -> Value {
    dispatch(event_loop, method, params).unwrap()
}

fn searched() -> (EventLoop, tempfile::TempDir) {
    let (tmp, root) = project();
    let session = Session::with_extensions(&[codeless_tui::register]);
    let size = Size {
        width: 60,
        height: 8,
    };
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps()), size);
    ok(
        &mut event_loop,
        "search.tree",
        json!({"pattern": "fn main", "path": root.join("crates"), "scope": "subtree"}),
    );
    loop {
        let info = ok(&mut event_loop, "doc.info", json!({}));
        if info["path"] == "results:search.tree" && info["blocks"] == 4 {
            break;
        }
    }
    event_loop.draw().unwrap();
    (event_loop, tmp)
}

/// Which of the four result lines are drawn bold, by the first cell of
/// their rows (the breadcrumbs bar is row 0).
fn bold_lines(view: &mut EventLoop) -> Vec<bool> {
    view.draw().unwrap();
    (1..=4)
        .map(|y| {
            view.front_end()
                .style_at(0, y)
                .is_some_and(|style| style.bold)
        })
        .collect()
}

#[test]
fn only_the_cursor_line_of_a_results_document_is_drawn_with_the_overlay() {
    let (mut view, _tmp) = searched();
    for (line, expected) in [
        (1, [true, false, false, false]),
        (2, [false, true, false, false]),
        (4, [false, false, false, true]),
    ] {
        ok(&mut view, "view.cursor", json!({"line": line}));
        assert_eq!(bold_lines(&mut view), expected, "cursor on line {line}");
    }
}
