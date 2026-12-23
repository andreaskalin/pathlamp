//! Whether a location is a place in the document the session has open,
//! and the calls the tests of that share.

// Each test that uses this uses a part of it.
#![allow(dead_code)]

use pathlamp_core::Session;
use pathlamp_text::{PosSpec, TextStore};
use serde_json::{Value, json};

pub fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

pub fn current(session: &mut Session) -> Value {
    call(session, "session.info", json!({}))["location"].clone()
}

/// The locations `nav.history` lists, the oldest first.
pub fn entries(session: &mut Session) -> Vec<Value> {
    call(session, "nav.history", json!({}))["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["location"].clone())
        .collect()
}

/// What is wrong with `location` as a place in the open document it
/// names: a line past the last, an offset, line and column that are not
/// one position of the text, or a view whose top line is past the last.
/// `None` when nothing is, or when the document is not open: there is no
/// text to compare with.
pub fn outside(session: &mut Session, location: &Value) -> Option<String> {
    let path = location["path"].as_str()?;
    let listed = call(session, "doc.list", json!({}));
    let open = listed["documents"].as_array().unwrap();
    if !open.iter().any(|d| d["path"] == path) {
        return None;
    }
    let text = call(session, "doc.text", json!({ "path": path }));
    let text = TextStore::from_bytes(text["text"].as_str().unwrap().as_bytes());
    let lines = text.line_count();
    let number = |v: &Value| usize::try_from(v.as_u64().unwrap()).unwrap();
    let pos = &location["pos"];
    let spec = PosSpec {
        offset: Some(number(&pos["offset"])),
        line: Some(number(&pos["line"])),
        col: Some(number(&pos["col"])),
    };
    if number(&pos["line"]) > lines || text.resolve(&spec).is_err() {
        return Some(format!("{pos} is no place in {lines} lines: {location}"));
    }
    let top_line = &location["view"]["top_line"];
    if !top_line.is_null() && number(top_line) > lines {
        return Some(format!("top line {top_line} of {lines}: {location}"));
    }
    None
}

/// The current location and every history entry are within their
/// documents.
pub fn assert_all_within(session: &mut Session) {
    let at = current(session);
    assert_eq!(outside(session, &at), None, "the current location");
    for (index, entry) in entries(session).iter().enumerate() {
        assert_eq!(outside(session, entry), None, "history entry {index}");
    }
}
