//! A request over the socket and `keys.feed` get the finished answer,
//! never an unfinished one (keys-never-wait-for-a-search, release 2), as
//! before the search had a worker: guards. Whether the loop waits for the
//! search of such a request or holds the request back is not said here:
//! the search is released by another thread, as soon as the turn that took
//! the request is over, or shortly after when the turn waits for it.

mod search_held_common;

use std::sync::mpsc::{self, TryRecvError};
use std::time::Duration;

use pathlamp_tui::Event;
use search_held_common::*;
use serde_json::{Value, json};

/// How long a turn that waits for a held search is left to wait.
const TURN: Duration = Duration::from_millis(300);

/// Gives `line` to the loop with the search held, and returns its answer
/// line.
fn answered(view: &mut Viewer, line: &Value) -> Value {
    let gate = view.gate();
    let at = gate.arrived();
    view.close();
    let (over, turned) = mpsc::channel::<()>();
    let releaser = std::thread::spawn(move || {
        // It may be that no search comes to the gate: the turn is over then.
        while !gate.reaches(at + 1, Duration::from_millis(5)) {
            if turned.try_recv() != Err(TryRecvError::Empty) {
                gate.open();
                return;
            }
        }
        let _over_or_waiting = turned.recv_timeout(TURN);
        gate.open();
    });
    let (reply, answer) = mpsc::channel();
    view.send(Event::Line {
        line: line.to_string(),
        reply,
    });
    over.send(()).ok();
    releaser.join().unwrap();
    view.settle();
    let line = answer
        .recv_timeout(DEADLINE)
        .expect("the request is answered");
    serde_json::from_str(&line).unwrap()
}

fn request(id: u32, method: &str, params: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })
}

#[test]
fn a_request_gets_the_finished_answer() {
    let mut view = Viewer::held(TEXT);
    let start = request(1, "search.start", json!({ "pattern": "beta" }));
    let found = answered(&mut view, &start);
    assert_eq!(found["result"]["match"]["start"]["line"], 2, "{found}");
    assert_eq!(found["result"]["location"]["pos"]["line"], 2, "{found}");

    let update = request(2, "search.update", json!({ "pattern": "again" }));
    let found = answered(&mut view, &update);
    assert_eq!(found["result"]["match"]["start"]["line"], 6, "{found}");

    let next = request(3, "search.next", json!({}));
    let found = answered(&mut view, &next);
    assert_eq!(found["result"]["pos"]["line"], 6, "{found}");
    assert_eq!(found["result"]["wrapped"], true, "{found}");
}

#[test]
fn a_batch_is_answered_whole_with_each_command_after_the_one_before() {
    let mut view = Viewer::held(TEXT);
    let batch = json!([
        request(1, "search.start", json!({ "pattern": "beta" })),
        request(2, "search.accept", json!({})),
        request(3, "search.next", json!({})),
        request(4, "session.info", json!({})),
    ]);
    let answers = answered(&mut view, &batch);
    assert_eq!(answers[1]["result"]["pos"]["line"], 2, "{answers}");
    assert_eq!(answers[2]["result"]["pos"]["line"], 3, "{answers}");
    assert_eq!(
        answers[3]["result"]["location"]["pos"]["line"], 3,
        "{answers}"
    );
}

#[test]
fn keys_fed_by_a_request_end_as_an_instant_search_would() {
    let mut twin = Viewer::instant(TEXT);
    let keys = "/ b e t a enter n j";
    twin.run("keys.feed", json!({ "keys": keys }));
    let wanted = twin.seen();
    assert_eq!(twin.line(), 4, "the fixture");

    let mut view = Viewer::held(TEXT);
    let answer = answered(&mut view, &request(1, "keys.feed", json!({ "keys": keys })));
    assert!(answer.get("error").is_none(), "{answer}");
    view.settle();
    assert_eq!(view.seen(), wanted);
}
