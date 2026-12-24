//! What already gives the same in one request, or one call, as one by
//! one (release 2, reload-then-command), so that the rule made for the
//! rest keeps it: a pane opened and closed between view commands, keys
//! fed in one call, and requests queued for one turn of the loop, as a
//! client that does not wait for its answers sends them.

mod one_request_common;

use std::sync::mpsc;

use one_request_common::*;
use pathlamp_tui::Event;
use serde_json::{Value, json};

/// A pane takes columns from the document: what comes after it is done
/// in the layout it left.
#[test]
fn a_view_command_after_a_pane_opens_or_closes_works_in_its_width() {
    let open = ("pane.open", json!({"name": "toc"}));
    let close = ("pane.close", json!({"name": "toc"}));
    let bottom = ("view.goto", json!({"target": "bottom"}));
    assert_all_as_one_by_one(
        &reading(),
        None,
        [bottom, scroll_page()].map(|view| vec![open.clone(), view.clone(), close.clone(), view]),
    );
}

/// The keys of one `keys.feed` call, and the same keys a call each: the
/// screen, the session's place and what it kept of places.
#[test]
fn keys_fed_in_one_call_count_as_the_keys_one_by_one() {
    for keys in [
        "space m a g space m b",
        "j j m a space ' a",
        "space / p a r a enter n",
        "space b j m a",
    ] {
        let documents = documents();
        let fed = |calls: &[&str]| {
            let mut viewer = Viewer::new(&documents, &text());
            let commands: Vec<Command> = calls
                .iter()
                .map(|keys| ("keys.feed", json!({ "keys": keys })))
                .collect();
            let answers = viewer.run(&commands, &vec![1; commands.len()]);
            let dispatched: Vec<Value> = answers
                .iter()
                .flat_map(|answer| answer["result"]["dispatched"].as_array().unwrap().clone())
                .collect();
            (dispatched, viewer.state())
        };
        let one_by_one: Vec<&str> = keys.split(' ').collect();
        assert_eq!(fed(&[keys]), fed(&one_by_one), "{keys}");
    }
}

#[test]
fn keys_fed_after_a_reload_in_one_request_work_on_the_new_text() {
    assert_all_as_one_by_one(
        &reading(),
        Some(&changed()),
        [vec![
            ("doc.reload", json!({})),
            ("keys.feed", json!({"keys": "space m a"})),
        ]],
    );
}

#[test]
fn requests_queued_for_one_turn_are_answered_as_one_by_one() {
    let commands = [
        scroll_page(),
        ("search.start", json!({"pattern": "para"})),
        ("search.accept", json!({})),
        ("doc.reload", json!({})),
        ("view.goto", json!({"target": "line", "value": 40})),
        ("view.cursor", json!({})),
    ];
    let documents = documents();
    let mut alone = Viewer::new(&documents, &text());
    alone.write(&changed());
    let wanted = (
        alone.run(&commands, &vec![1; commands.len()]),
        alone.state(),
    );
    drop(alone);

    let mut queued = Viewer::new(&documents, &text());
    queued.write(&changed());
    let replies: Vec<_> = commands
        .iter()
        .enumerate()
        .map(|(id, command)| {
            let (reply, answer) = mpsc::channel();
            let line = queued.request(id, command).to_string();
            queued
                .view
                .sender()
                .send(Event::Line { line, reply })
                .unwrap();
            answer
        })
        .collect();
    queued.view.turn().unwrap();
    let answers: Vec<Value> = replies
        .iter()
        .map(|answer| serde_json::from_str(&answer.try_recv().unwrap()).unwrap())
        .collect();
    assert_eq!((answers, queued.state()), wanted);
}
