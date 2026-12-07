//! The history pane's cursor row, drawn (tui 12's surviving mutant in
//! `history::draw`): the `cursor.line` overlay (bold) is on the row the
//! pane's cursor is on and on no other, whatever entry is current (`*`).
//!
//! The fixture is the history pane's: `f1.txt` .. `f5.txt`, the session
//! at the last; the viewer is 80 columns by 15 rows, the pane takes 31
//! columns for its rows.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

use codeless_core::Session;
use codeless_layout::Glyphs;
use codeless_term::{Caps, Overrides, detect};
use codeless_tui::view::{render_screen, text_lines};
use codeless_tui::{Client, Event, EventLoop, Size, Viewing};
use ratatui::style::Modifier;
use serde_json::{Value, json};

const SIZE: Size = Size {
    width: 80,
    height: 15,
};

fn caps() -> Caps {
    detect(&|_| None, &Overrides::default()).caps
}

fn viewing() -> EventLoop {
    static RUNS: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "codeless-tui-history-cursor-{}-{}",
        std::process::id(),
        RUNS.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let text: String = (1..=60).map(|n| format!("row {n}\n")).collect();
    let paths: Vec<PathBuf> = (1..=5)
        .map(|n| {
            let path = dir.join(format!("f{n}.txt"));
            std::fs::write(&path, &text).unwrap();
            path
        })
        .collect();
    let session = Session::with_extensions(&[codeless_tui::register]);
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps()), SIZE);
    event_loop
        .open(paths[0].to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    event_loop.draw().unwrap();
    for (n, path) in paths.iter().enumerate() {
        let line = 10 * (n + 1);
        if n > 0 {
            ok(
                &mut event_loop,
                "nav.goto",
                json!({"path": path, "line": line}),
            );
        }
        ok(
            &mut event_loop,
            "nav.update",
            json!({"line": line, "top_line": line - 1}),
        );
    }
    event_loop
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
    // A collected job (the implicit links of a markdown document) is a
    // turn of its own, ahead of the command.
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

/// The pane's rows as `(text, bold)`: the 31 columns below the title,
/// each with whether every one of its cells is bold, and whether any.
fn drawn(event_loop: &mut EventLoop) -> Vec<(String, bool, bool)> {
    let screen = render_screen(event_loop.view_mut(), SIZE);
    text_lines(&screen.buffer)
        .iter()
        .enumerate()
        .filter(|(_, row)| row.contains(".txt:"))
        .map(|(y, row)| {
            let y = u16::try_from(y).unwrap();
            let bold: Vec<bool> = (0..31)
                .map(|x| screen.buffer[(x, y)].modifier.contains(Modifier::BOLD))
                .collect();
            (
                row.chars()
                    .take(31)
                    .collect::<String>()
                    .trim_end()
                    .to_owned(),
                bold.iter().all(|&b| b),
                bold.iter().any(|&b| b),
            )
        })
        .collect()
}

#[test]
fn only_the_cursor_row_has_the_overlay_over_its_whole_room() {
    let mut view = viewing();
    ok(&mut view, "pane.toggle", json!({"name": "history"}));
    ok(&mut view, "pane.move", json!({"index": 1}));
    let shown = drawn(&mut view);
    let texts: Vec<&str> = shown.iter().map(|row| row.0.as_str()).collect();
    assert_eq!(
        texts,
        [
            " f1.txt:10",
            " f2.txt:20",
            " f3.txt:30",
            " f4.txt:40",
            "*f5.txt:50"
        ]
    );
    let whole: Vec<bool> = shown.iter().map(|row| row.1).collect();
    let any: Vec<bool> = shown.iter().map(|row| row.2).collect();
    assert_eq!(whole, [false, true, false, false, false], "{shown:?}");
    assert_eq!(any, whole, "no other row is partly overlaid: {shown:?}");
}

#[test]
fn the_overlay_follows_the_cursor_to_the_current_entry() {
    let mut view = viewing();
    ok(&mut view, "pane.toggle", json!({"name": "history"}));
    let whole: Vec<bool> = drawn(&mut view).iter().map(|row| row.1).collect();
    assert_eq!(whole, [false, false, false, false, true]);
}
