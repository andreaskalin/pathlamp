//! The prompt shows its cursor: the cell under it is the one cell of
//! the prompt row whose style differs from the rest, on the virtual
//! client (cells compared, not a snapshot).
//!
//! The viewer is 40 columns by 7 rows. The prompt row is the last; its
//! lead character is in column 1 and the line starts in column 2.

use std::sync::atomic::{AtomicUsize, Ordering};

use codeless_core::Session;
use codeless_layout::Glyphs;
use codeless_term::{Caps, ColorDepth, Overrides, UnderlineStyle, detect};
use codeless_theme::{Style, Theme};
use codeless_tui::{Client, EventLoop, Size, Viewing};
use serde_json::{Value, json};

const WIDTH: u16 = 40;
const HEIGHT: u16 = 7;
const PLAIN_STATUS: &str = "[classes.status]\nreverse = false\n";

fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(ColorDepth::Rgb),
            underline: Some(UnderlineStyle::Single),
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

fn viewing(theme: Option<&str>) -> EventLoop {
    static RUNS: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "codeless-tui-prompt-cursor-{}-{}",
        std::process::id(),
        RUNS.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("start.md");
    std::fs::write(&path, "# Title\n\nsome text\n").unwrap();
    let session = Session::with_extensions(&[codeless_tui::register]);
    let size = Size {
        width: WIDTH,
        height: HEIGHT,
    };
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps()), size);
    if let Some(theme) = theme {
        event_loop
            .view_mut()
            .set_theme(Theme::from_toml(theme).unwrap());
    }
    event_loop
        .open(path.to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    event_loop.draw().unwrap();
    event_loop
}

fn ok(view: &mut EventLoop, method: &str, params: Value) -> Value {
    let (reply, answer) = std::sync::mpsc::channel();
    view.sender()
        .send(codeless_tui::Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
    view.turn().unwrap();
    answer.try_recv().unwrap().unwrap()
}

fn type_and_go_back(view: &mut EventLoop, text: &str, back: usize) {
    ok(
        view,
        "prompt.edit",
        json!({"action": "insert", "text": text}),
    );
    for _ in 0..back {
        ok(
            view,
            "prompt.edit",
            json!({"action": "move_char", "direction": "back"}),
        );
    }
    view.draw().unwrap();
}

/// The styles of the cells of the prompt row from `from` to `to`
/// (columns, both included).
fn row(view: &EventLoop, from: u16, to: u16) -> Vec<Style> {
    (from..=to)
        .map(|x| view.front_end().style_at(x, HEIGHT - 1).unwrap())
        .collect()
}

/// Column `at` differs from every other cell of the line and the lead.
fn assert_only_cell_differs(view: &EventLoop, at: u16) {
    let cells = row(view, 1, 8);
    for (index, style) in cells.iter().enumerate() {
        let x = u16::try_from(index).unwrap() + 1;
        if x == at {
            assert_ne!(style, &cells[0], "column {x} is the cursor: {cells:?}");
        } else {
            assert_eq!(style, &cells[0], "column {x} is not the cursor: {cells:?}");
        }
    }
}

fn open_search(view: &mut EventLoop) {
    ok(
        view,
        "prompt.open",
        json!({"kind": "search", "direction": "forward"}),
    );
}

#[test]
fn the_cursor_on_b_is_the_one_cell_that_differs() {
    let mut view = viewing(None);
    ok(&mut view, "prompt.open", json!({"kind": "command"}));
    type_and_go_back(&mut view, "abc", 2);
    assert_only_cell_differs(&view, 3);
}

#[test]
fn the_cursor_at_the_end_is_the_blank_cell_after_the_line() {
    let mut view = viewing(None);
    ok(&mut view, "prompt.open", json!({"kind": "command"}));
    type_and_go_back(&mut view, "abc", 0);
    assert_only_cell_differs(&view, 5);
}

#[test]
fn the_search_prompt_shows_the_cursor() {
    let mut view = viewing(None);
    open_search(&mut view);
    type_and_go_back(&mut view, "abc", 2);
    assert_only_cell_differs(&view, 3);
}

#[test]
fn the_pane_prompts_show_the_cursor() {
    for kind in ["find", "filter"] {
        let mut view = viewing(None);
        ok(&mut view, "pane.open", json!({"name": "toc"}));
        ok(&mut view, "pane.focus", json!({"name": "toc"}));
        ok(&mut view, "prompt.open", json!({"kind": kind}));
        type_and_go_back(&mut view, "abc", 1);
        assert_only_cell_differs(&view, 4);
    }
}

#[test]
fn where_status_is_not_reversed_the_cursor_cell_still_differs() {
    let mut view = viewing(Some(PLAIN_STATUS));
    open_search(&mut view);
    type_and_go_back(&mut view, "abc", 2);
    assert!(!row(&view, 1, 1)[0].reverse, "the row is not reversed");
    assert_only_cell_differs(&view, 3);
    assert!(
        row(&view, 3, 3)[0].underline != codeless_theme::Underline::None,
        "the cursor cell is underlined"
    );
}

#[test]
fn where_status_is_reversed_the_cursor_cell_is_not() {
    let mut view = viewing(None);
    open_search(&mut view);
    type_and_go_back(&mut view, "abc", 2);
    assert!(row(&view, 2, 2)[0].reverse);
    assert!(!row(&view, 3, 3)[0].reverse);
}
