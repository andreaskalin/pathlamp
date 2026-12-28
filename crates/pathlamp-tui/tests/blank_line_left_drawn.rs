//! A blank last line below a drawing: the cursor is on the drawing, and the
//! session and the view name one line (blank-last-line-after-reload).

mod draw_common;

use draw_common::{AB, drawn, fenced, settle};
use pathlamp_tui::EventLoop;
use serde_json::{Value, json};

fn ok(view: &mut EventLoop, method: &str, params: Value) -> Value {
    let session = view.session_mut();
    session.dispatch(method, params).unwrap()
}

/// The line that both name, and the cursor's row.
fn place(view: &mut EventLoop) -> (Value, Value) {
    settle(view);
    let at = ok(view, "view.cursor", json!({}));
    let session = ok(view, "session.info", json!({}))["location"]["pos"]["line"].clone();
    assert_eq!(session, at["line"]);
    (session, at["index"].clone())
}

#[test]
fn a_blank_last_line_below_a_drawing_is_on_the_drawing() {
    let text = format!("one\n\n{}\n\n", fenced(AB));
    let lines = text.lines().count();
    let mut v = drawn(&text);
    let info = ok(&mut v.view, "doc.info", json!({}));
    let path = info["path"].clone();
    ok(
        &mut v.view,
        "nav.goto",
        json!({ "path": path, "line": lines }),
    );
    let gone = place(&mut v.view);
    assert!(gone.0.as_u64() >= Some(3), "{gone:?}");
    ok(&mut v.view, "doc.reload", json!({ "path": path }));
    assert_eq!(place(&mut v.view), gone, "the same text again");
    ok(&mut v.view, "nav.goto", json!({ "path": path, "line": 1 }));
    settle(&mut v.view);
    ok(&mut v.view, "nav.back", json!({}));
    assert_eq!(place(&mut v.view), gone, "back");
}
