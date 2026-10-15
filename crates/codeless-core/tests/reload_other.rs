//! Reloading a document that is not the current one leaves the current
//! location exactly as it was.

use std::fs;

use codeless_core::Session;
use serde_json::{Value, json};

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

#[test]
fn reloading_another_document_keeps_the_current_line_and_column() {
    let dir = fs::canonicalize(std::env::temp_dir())
        .unwrap()
        .join(format!("codeless-reload-other-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let (b, a) = (dir.join("b.md"), dir.join("a.md"));
    fs::write(&b, "# B\n").unwrap();
    fs::write(&a, "# A\n\nsome words in a line\n\nand another line\n").unwrap();
    let mut session = Session::new();
    call(&mut session, "doc.open", json!({"path": b}));
    call(&mut session, "doc.open", json!({"path": a}));
    call(&mut session, "nav.update", json!({"line": 3, "col": 6}));
    let pos = |session: &mut Session| {
        let info = call(session, "session.info", json!({}));
        (info["current"].clone(), info["location"]["pos"].clone())
    };
    let before = pos(&mut session);
    assert_eq!(before.1["col"], 6, "{before:?}");
    fs::write(&b, "# B\n\nchanged\n").unwrap();
    call(&mut session, "doc.reload", json!({"path": b}));
    assert_eq!(pos(&mut session), before);
}
