//! What is not asked again when the index is ready: a question a
//! script asked, and a list that was complete: see `list_fill_common`.

mod list_fill_common;

use std::sync::mpsc;

use list_fill_common::*;
use pathlamp_tui::Event;
use serde_json::{Value, json};

const ASKS: [(&str, &str); 4] = [
    ("sym.callers", "helper"),
    ("sym.callees", "main"),
    ("sym.references", "helper"),
    ("sym.definition", "main"),
];

/// The list a script's question made current stays as it was answered:
/// the answer said `complete` false, once.
#[track_caller]
fn answered_once(command: &str, name: &str, answer: &Value, f: &mut Fixture, shown: &Reply) {
    assert_eq!(answer["complete"], false, "{command}: {answer}");
    let shown = lines_of(&answered(shown));
    assert_eq!(f.current(), format!("results:{command}:{name}"));
    assert_eq!(f.lines(), shown, "{command}");
}

#[test]
fn what_a_script_asks_is_answered_once() {
    for (command, name) in ASKS {
        let mut f = two_open();
        let before = f.history_len();
        let answer = f.later(command, json!({"name": name}));
        let shown = f.later("doc.text", json!({}));
        f.until_indexed();
        answered_once(command, name, &answered(&answer), &mut f, &shown);
        assert_eq!(f.history_len(), before + 1, "{command}");
    }
}

/// As `pathlamp ctl` sends it: one line of the protocol.
#[test]
fn what_a_line_of_the_protocol_asks_is_answered_once() {
    for (command, name) in ASKS {
        let mut f = two_open();
        let (reply, answer) = mpsc::channel();
        let line = json!({"jsonrpc": "2.0", "id": 1, "method": command, "params": {"name": name}});
        f.view
            .sender()
            .send(Event::Line {
                line: line.to_string(),
                reply,
            })
            .unwrap();
        let shown = f.later("doc.text", json!({}));
        f.until_indexed();
        let response: Value = serde_json::from_str(&answer.try_recv().unwrap()).unwrap();
        answered_once(command, name, &response["result"], &mut f, &shown);
    }
}

#[test]
fn a_list_asked_with_the_index_there_is_left_alone_by_a_later_index() {
    let mut f = two_open();
    let root = f.dir.to_str().unwrap().to_owned();
    f.later("sym.index", json!({"path": root}));
    f.until_indexed();
    f.command("sym.references name=helper");
    f.keys(&["j"]);
    let before = f.lines();
    let at = f.here();
    let history = f.history_len();
    f.later("sym.index", json!({"path": root, "rebuild": true}));
    f.until_indexed();
    assert_eq!(f.lines(), before);
    assert_eq!(f.here(), at);
    assert_eq!(f.history_len(), history);
}
