//! `view.wrap` says why a table does not wrap (release 2,
//! wrap-too-wide-says-why): a table whose columns' minimum widths do not
//! fit the width gives `reason` `too_wide` and a message that names the
//! width and the keys the active keymap binds to `view.record` and to
//! sideways scrolling.
//!
//! The viewer is 160 columns by 40 rows: the message line has room for the
//! whole message, and the second table, of twelve columns, is too wide.

use std::sync::mpsc;

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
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

fn dir() -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix("pathlamp-tui-wrap-too-wide-")
        .tempdir()
        .unwrap()
}

fn viewing(text: &str) -> (EventLoop, tempfile::TempDir) {
    let tmp = dir();
    std::fs::write(tmp.path().join("other.md"), "# other\n\ntext\n").unwrap();
    let path = tmp.path().join("start.md");
    std::fs::write(&path, text).unwrap();
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let size = Size {
        width: 160,
        height: 40,
    };
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps()), size);
    event_loop
        .open(path.to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    event_loop.draw().unwrap();
    (event_loop, tmp)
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

| column00name | column01name | column02name | column03name | column04name | column05name | column06name | column07name | column08name | column09name | column10name | column11name |
|---|---|---|---|---|---|---|---|---|---|---|---|
| aaaaaaaaaaaa | bbbbbbbbbbbb | cccccccccccc | dddddddddddd | eeeeeeeeeeee | ffffffffffff | gggggggggggg | hhhhhhhhhhhh | iiiiiiiiiiii | jjjjjjjjjjjj | kkkkkkkkkkkk | llllllllllll |

```
let a_long_line = call(first_argument, second_argument, third_argument);
```

plain paragraph
";

const NARROW: usize = 3;
const WIDE: usize = 7;
const CODE: usize = 12;
const PLAIN: usize = 15;

fn status(view: &mut EventLoop) -> String {
    let rendered = ok(view, "view.render", json!({}));
    let lines = rendered["lines"].as_array().unwrap();
    lines.last().unwrap().as_str().unwrap().to_owned()
}

/// The message in the status row: from its first word to the end of its
/// text, without the path in front and the position behind.
fn message(row: &str) -> &str {
    let from = row.find("table too wide").expect(row);
    let to = row.find("scroll").expect(row) + "scroll".len();
    &row[from..to]
}

fn goto(view: &mut EventLoop, line: usize) {
    ok(view, "view.cursor", json!({"line": line}));
}

fn assert_too_wide(result: &Value) {
    assert_eq!(result["kind"], "table", "{result}");
    assert_eq!(result["enabled"], false, "{result}");
    assert_eq!(result["reason"], "too_wide", "{result}");
}

fn assert_no_reason(result: &Value, view: &mut EventLoop) {
    assert!(result.get("reason").is_none(), "{result}");
    let row = status(view);
    assert!(!row.contains("too wide"), "{row}");
}

#[test]
fn asking_a_too_wide_table_to_wrap_returns_the_reason() {
    let (mut view, _tmp) = viewing(TEXT);
    goto(&mut view, WIDE);
    let result = ok(&mut view, "view.wrap", json!({"enabled": true}));
    assert_too_wide(&result);
}

#[test]
fn flipping_a_too_wide_table_that_scrolls_returns_the_reason() {
    let (mut view, _tmp) = viewing(TEXT);
    goto(&mut view, WIDE);
    let result = ok(&mut view, "view.wrap", json!({}));
    assert_too_wide(&result);
}

#[test]
fn the_message_names_the_width_and_the_base_profiles_keys() {
    let (mut view, _tmp) = viewing(TEXT);
    goto(&mut view, WIDE);
    ok(&mut view, "view.wrap", json!({"enabled": true}));
    let row = status(&mut view);
    assert!(
        row.contains("table too wide to wrap at 160 columns"),
        "{row}"
    );
    assert!(row.contains("x shows a row as a record"), "{row}");
    assert!(row.contains(", and . scroll"), "{row}");
}

#[test]
fn the_message_names_the_key_keys_bind_gave_view_record() {
    let (mut view, _tmp) = viewing(TEXT);
    ok(
        &mut view,
        "keys.unbind",
        json!({"context": "document", "keys": "x"}),
    );
    ok(
        &mut view,
        "keys.bind",
        json!({"context": "document", "keys": "y", "command": "view.record"}),
    );
    goto(&mut view, WIDE);
    ok(&mut view, "view.wrap", json!({"enabled": true}));
    let row = status(&mut view);
    assert!(row.contains("y shows a row as a record"), "{row}");
    assert!(!row.contains("x shows"), "{row}");
}

#[test]
fn with_view_record_unbound_the_message_names_no_key_for_it() {
    let (mut view, _tmp) = viewing(TEXT);
    ok(
        &mut view,
        "keys.unbind",
        json!({"context": "document", "keys": "x"}),
    );
    goto(&mut view, WIDE);
    let result = ok(&mut view, "view.wrap", json!({"enabled": true}));
    assert_too_wide(&result);
    let row = status(&mut view);
    assert!(
        row.contains("table too wide to wrap at 160 columns"),
        "{row}"
    );
    assert!(!row.contains("record"), "{row}");
    assert!(row.contains(", and . scroll"), "{row}");
}

#[test]
fn a_table_that_wraps_gives_no_reason_and_no_message() {
    let (mut view, _tmp) = viewing(TEXT);
    goto(&mut view, NARROW);
    let result = ok(&mut view, "view.wrap", json!({"enabled": true}));
    assert_eq!(result["enabled"], true, "{result}");
    assert_no_reason(&result, &mut view);
}

#[test]
fn turning_wrap_off_gives_no_reason_and_no_message() {
    let (mut view, _tmp) = viewing(TEXT);
    goto(&mut view, WIDE);
    let result = ok(&mut view, "view.wrap", json!({"enabled": false}));
    assert_eq!(result["enabled"], false, "{result}");
    assert_no_reason(&result, &mut view);
}

#[test]
fn a_code_block_and_the_document_give_no_reason_and_no_message() {
    let (mut view, _tmp) = viewing(TEXT);
    goto(&mut view, CODE);
    let result = ok(&mut view, "view.wrap", json!({"enabled": true}));
    assert_eq!(result["kind"], "code", "{result}");
    assert_no_reason(&result, &mut view);
    goto(&mut view, PLAIN);
    let result = ok(&mut view, "view.wrap", json!({"enabled": true}));
    assert_eq!(result["kind"], "document", "{result}");
    assert_no_reason(&result, &mut view);
}

#[test]
fn keys_feed_w_gives_the_same_message_as_the_command() {
    let (mut by_command, _a) = viewing(TEXT);
    goto(&mut by_command, WIDE);
    ok(&mut by_command, "view.wrap", json!({"enabled": true}));
    let expected = status(&mut by_command);
    let expected = message(&expected);
    let (mut by_key, _b) = viewing(TEXT);
    goto(&mut by_key, WIDE);
    ok(&mut by_key, "keys.feed", json!({"keys": "W"}));
    let row = status(&mut by_key);
    assert_eq!(message(&row), expected);
}
