//! The events the session-state commands publish on the bus, observed
//! by a subscriber attached before the call.

use pathlamp_core::Session;
use serde_json::json;

fn fixture(name: &str) -> String {
    let path = format!("{}/../../fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::canonicalize(path)
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

#[test]
fn doc_open_publishes_doc_opened() {
    let mut session = Session::new();
    let rx = session.registry().bus().subscribe("doc.*");
    let path = fixture("markdown/prompt.md");
    session
        .dispatch("doc.open", json!({"path": "prompt.md"}))
        .unwrap_err();
    assert!(rx.try_recv().is_err(), "a failed open publishes nothing");
    session.dispatch("doc.open", json!({"path": path})).unwrap();
    let event = rx.try_recv().unwrap();
    assert_eq!(event.name, "doc.opened");
    assert_eq!(event.data, json!({"path": path}));
    assert!(rx.try_recv().is_err());
}

#[test]
fn doc_close_publishes_doc_closed() {
    let mut session = Session::new();
    let path = fixture("markdown/prompt.md");
    session.dispatch("doc.open", json!({"path": path})).unwrap();
    let rx = session.registry().bus().subscribe("doc.*");
    session.dispatch("doc.close", json!({})).unwrap();
    let event = rx.try_recv().unwrap();
    assert_eq!(event.name, "doc.closed");
    assert_eq!(event.data, json!({"path": path}));
    session.dispatch("doc.close", json!({})).unwrap_err();
    assert!(rx.try_recv().is_err(), "a failed close publishes nothing");
}

#[test]
fn events_carry_consecutive_seq() {
    let mut session = Session::new();
    let rx = session.registry().bus().subscribe("*");
    let path = fixture("markdown/prompt.md");
    session.dispatch("doc.open", json!({"path": path})).unwrap();
    session
        .dispatch("doc.close", json!({"path": path}))
        .unwrap();
    let seqs: Vec<u64> = rx.try_iter().map(|e| e.seq).collect();
    assert_eq!(seqs, [1, 2]);
}
