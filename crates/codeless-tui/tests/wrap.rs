//! `view.wrap` on the virtual client: wrap or scroll the table or code
//! block under the cursor, per block; outside one, the document.
//!
//! The viewer is 40 columns by 40 rows, so a whole document is on screen.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

use codeless_core::Session;
use codeless_layout::Glyphs;
use codeless_term::{Caps, Overrides, detect};
use codeless_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

fn dir() -> PathBuf {
    static RUNS: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "codeless-tui-wrap-{}-{}",
        std::process::id(),
        RUNS.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn viewing(text: &str) -> EventLoop {
    let dir = dir();
    std::fs::write(dir.join("other.md"), "# other\n\ntext\n").unwrap();
    let path = dir.join("start.md");
    std::fs::write(&path, text).unwrap();
    let session = Session::with_extensions(&[codeless_tui::register]);
    let size = Size {
        width: 40,
        height: 40,
    };
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps()), size);
    event_loop
        .open(path.to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    event_loop.draw().unwrap();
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

const TEXT: &str = "\
# Title

| first | second |
|---|---|
| alpha beta gamma delta epsilon zeta | eta theta iota kappa lambda mu |

| first | second |
|---|---|
| alpha beta gamma delta epsilon zeta | eta theta iota kappa lambda mu |

```
let a_long_line = call(first_argument, second_argument, third_argument);
```

plain paragraph
";

const TABLE_ONE: usize = 3;
const TABLE_TWO: usize = 7;
const CODE: usize = 12;
const PLAIN: usize = 15;
const LINE: &str = "let a_long_line = call(first_argument, second_argument, third_argument);";

fn screen(view: &mut EventLoop) -> Vec<String> {
    ok(view, "view.render", json!({}))["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|line| line.as_str().unwrap().to_owned())
        .collect()
}

/// The screen's rows of the first and of the second table: from the
/// header to the next blank row.
fn tables(view: &mut EventLoop) -> (Vec<String>, Vec<String>) {
    let mut groups: Vec<Vec<String>> = Vec::new();
    let mut inside = false;
    for row in screen(view) {
        if row.contains("first") {
            groups.push(Vec::new());
            inside = true;
        } else if row.trim().is_empty() {
            inside = false;
        }
        if inside {
            groups.last_mut().unwrap().push(row);
        }
    }
    (groups[0].clone(), groups[1].clone())
}

fn offset(view: &mut EventLoop) -> u64 {
    ok(view, "view.info", json!({}))["hscroll"]
        .as_u64()
        .unwrap()
}

#[test]
fn wrap_false_on_a_shrunk_table_scrolls_it_sideways() {
    let mut view = viewing(TEXT);
    ok(&mut view, "view.cursor", json!({"line": TABLE_ONE}));
    let (wrapped, _) = tables(&mut view);
    assert!(wrapped.len() > 3, "wrapped to several lines: {wrapped:#?}");
    let result = ok(&mut view, "view.wrap", json!({"enabled": false}));
    assert_eq!(result["kind"], "table");
    assert_eq!(result["enabled"], false);
    let (scrolled, _) = tables(&mut view);
    assert_eq!(scrolled.len(), 3, "one line per row: {scrolled:#?}");
    assert!(
        scrolled[2].contains("alpha beta gamma delta"),
        "{scrolled:#?}"
    );
    let moved = ok(&mut view, "view.hscroll", json!({"count": 10}));
    assert_eq!(moved["offset"], 10, "it can move sideways");
}

#[test]
fn wrap_true_on_a_scrolled_code_line_wraps_it_within_the_viewport() {
    let mut view = viewing(TEXT);
    ok(&mut view, "view.cursor", json!({"line": CODE}));
    let result = ok(&mut view, "view.wrap", json!({"enabled": false}));
    assert_eq!(result["kind"], "code");
    assert!(
        screen(&mut view)
            .iter()
            .any(|l| l.contains(LINE) || l.contains("let a_long_line"))
    );
    assert!(
        ok(&mut view, "view.hscroll", json!({"count": 100}))["offset"]
            .as_u64()
            .unwrap()
            > 0
    );
    let result = ok(&mut view, "view.wrap", json!({"enabled": true}));
    assert_eq!(result["enabled"], true);
    let shown = screen(&mut view);
    assert!(shown.iter().all(|l| l.chars().count() <= 40), "{shown:#?}");
    assert!(!shown.iter().any(|l| l.contains(LINE)));
    assert!(shown.iter().any(|l| l.contains("let a_long_line")));
    assert_eq!(offset(&mut view), 0, "nothing left to scroll");
}

#[test]
fn the_override_is_per_block() {
    let mut view = viewing(TEXT);
    ok(&mut view, "view.cursor", json!({"line": TABLE_TWO}));
    let (_, second_before) = tables(&mut view);
    ok(&mut view, "view.cursor", json!({"line": TABLE_ONE}));
    let (first_before, _) = tables(&mut view);
    ok(&mut view, "view.wrap", json!({"enabled": false}));
    let (first, second) = tables(&mut view);
    assert_ne!(first, first_before);
    assert_eq!(second, second_before, "the other table is as it was");
    assert_eq!(first.len(), 3);
}

#[test]
fn scrolling_a_table_resets_the_horizontal_offset() {
    let mut view = viewing(TEXT);
    ok(&mut view, "view.cursor", json!({"line": TABLE_ONE}));
    ok(&mut view, "view.wrap", json!({"enabled": false}));
    ok(&mut view, "view.hscroll", json!({"count": 12}));
    assert_eq!(offset(&mut view), 12);
    ok(&mut view, "view.wrap", json!({"enabled": true}));
    ok(&mut view, "view.wrap", json!({"enabled": false}));
    assert_eq!(offset(&mut view), 0);
}

#[test]
fn without_enabled_it_flips_and_the_cursor_stays_in_the_block() {
    let mut view = viewing(TEXT);
    ok(&mut view, "view.cursor", json!({"line": TABLE_ONE + 2}));
    let first = ok(&mut view, "view.wrap", json!({}));
    assert_eq!(first["enabled"], false);
    let again = ok(&mut view, "view.wrap", json!({}));
    assert_eq!(again["enabled"], true);
    assert_eq!(again["block"], first["block"]);
}

#[test]
fn outside_a_table_or_code_block_it_acts_on_the_document() {
    // Release 2, wrap-long-lines: no longer error 1002 there.
    let mut view = viewing(TEXT);
    for line in [1, PLAIN] {
        ok(&mut view, "view.cursor", json!({"line": line}));
        let result = ok(&mut view, "view.wrap", json!({"enabled": false}));
        assert_eq!(result["kind"], "document", "line {line}: {result}");
        assert_eq!(result["enabled"], false, "line {line}: {result}");
        assert!(result.get("block").is_none(), "line {line}: {result}");
    }
}
