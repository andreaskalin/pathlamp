//! `doc.draw` of a diagram that the viewer draws, or has drawn, answers a
//! command as it does alone (release 5, diagrams-take-little-memory): the
//! viewer's own job may tell nothing, what a command is given may not change.
//! And ordinary diagrams look as they did. These guards pass before the story.
//!
//! And what the viewer's own job tells: nothing of the rows.

mod diagrams_common;

use std::sync::mpsc::Receiver;

use diagrams_common::{Client, Gate, document, draw, ids, sequence, small};
use pathlamp_core::Session;
use pathlamp_core::command::{Event, code};
use pathlamp_core::jobs::handle_job;
use pathlamp_layout::{Drawing, DrawnId};
use serde_json::{Value, json};

/// What `doc.draw` answers in a session that draws nothing for itself.
fn alone(source: &str, width: usize) -> Value {
    let client = Client::of(vec![source.to_owned()]);
    let mut session = client.session;
    draw(&mut session, json!({"block": "b1", "width": width}))
}

/// A client whose job for its one diagram is under way and held, and the id
/// of that job.
fn held(source: &str) -> (Client, Gate, String) {
    let mut client = Client::of(vec![source.to_owned()]);
    let gate = Gate::hold(&mut client.session);
    client.ask();
    gate.wait_for(1);
    let jobs = client.jobs();
    assert_eq!(jobs.len(), 1, "the premise");
    let job = job_id(&mut client.session, 0);
    (client, gate, job)
}

fn job_id(session: &mut Session, at: usize) -> String {
    let jobs = session.dispatch("job.list", json!({})).unwrap();
    jobs["jobs"][at]["job"].as_str().unwrap().to_owned()
}

/// The width the viewer draws at in a view of 80 columns.
const ROOM: usize = 76;

fn params() -> Value {
    json!({"block": "b1", "width": ROOM})
}

fn start(session: &mut Session, params: Value) -> String {
    let handle = session.dispatch("doc.draw", params).unwrap();
    handle_job(&handle).unwrap().to_owned()
}

fn status(session: &mut Session, job: &str) -> Value {
    session.dispatch("job.status", json!({"job": job})).unwrap()
}

/// The names and data of the events of ended jobs that have come.
fn finished(events: &Receiver<Event>) -> Vec<(String, Value)> {
    events
        .try_iter()
        .filter(|event| event.name.ends_with(".finished"))
        .map(|event| (event.name.clone(), event.data.clone()))
        .collect()
}

#[test]
fn a_command_during_the_viewers_job_has_the_whole_result() {
    let want = alone(&small(1), ROOM);
    let (mut client, gate, own) = held(&small(1));
    let events = client.session.registry().bus().subscribe("*");
    let job = start(&mut client.session, params());
    assert_eq!(status(&mut client.session, &job)["state"], "running");
    gate.open();
    assert_eq!(client.session.wait_job(&job, None).unwrap(), want);
    let status = status(&mut client.session, &job);
    assert_eq!(status["state"], "done");
    assert_eq!(status["result"], want);
    let events = finished(&events);
    let of_job: Vec<_> = events.iter().filter(|(_, d)| d["job"] == *job).collect();
    let names: Vec<&str> = of_job.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["job.finished", "doc.finished"], "{own}");
    for (name, data) in of_job {
        assert_eq!(data["result"], want, "{name}");
    }
    // And the viewer has its drawing.
    assert_eq!(client.finish().len(), 1);
}

#[test]
fn two_commands_during_the_viewers_job_have_the_whole_result() {
    let want = alone(&small(1), ROOM);
    let (mut client, gate, _) = held(&small(1));
    let first = start(&mut client.session, params());
    let second = start(&mut client.session, params());
    gate.open();
    assert_eq!(client.session.wait_job(&second, None).unwrap(), want);
    assert_eq!(client.session.wait_job(&first, None).unwrap(), want);
    for job in [first, second] {
        assert_eq!(status(&mut client.session, &job)["result"], want);
    }
}

/// The worker has ended and nobody has taken in what it left.
#[test]
fn a_command_after_the_viewers_worker_ended_has_the_whole_result() {
    let want = alone(&small(1), ROOM);
    let mut client = Client::of(vec![small(1)]);
    client.ask();
    // Waits for the worker to have ended, and collects nothing.
    client.wakes.recv().expect("the worker ends");
    assert_eq!(draw(&mut client.session, params()), want);
}

#[test]
fn a_command_after_the_viewers_job_has_the_whole_result() {
    let want = alone(&small(1), ROOM);
    let mut client = Client::of(vec![small(1)]);
    client.finish();
    assert_eq!(draw(&mut client.session, params()), want);
    assert_eq!(draw(&mut client.session, params()), want);
}

/// With no room for any drawing the viewer keeps none, and after a reload
/// without the diagram and with it again there is nothing kept of it either.
#[test]
fn a_command_has_the_whole_result_of_what_the_viewer_dropped() {
    let want = alone(&small(1), ROOM);
    let mut client = Client::of(vec![small(1)]);
    client.finish();
    client.session.limit_diagrams(0, 0);
    client.finish();
    assert_eq!(draw(&mut client.session, params()), want);
    client.reload(vec![small(2)]);
    client.finish();
    client.reload(vec![small(1)]);
    assert_eq!(draw(&mut client.session, params()), want);
    client.finish();
    assert_eq!(draw(&mut client.session, params()), want);
}

#[test]
fn a_command_at_a_width_too_narrow_says_the_width_the_viewer_uses() {
    let wide = sequence(8, 1, 1);
    let want = alone(&wide, 20);
    assert_eq!(want["reason"], "too_narrow", "the premise");
    let mut client = Client::of(vec![wide]);
    client.width = 24;
    client.finish();
    let got = draw(&mut client.session, json!({"block": "b1", "width": 20}));
    assert_eq!(got, want);
}

#[test]
fn a_command_that_cancels_the_viewers_job_has_it_cancelled() {
    let (mut client, gate, _) = held(&small(1));
    let job = start(&mut client.session, params());
    client
        .session
        .dispatch("job.cancel", json!({"job": job}))
        .unwrap();
    assert_eq!(status(&mut client.session, &job)["state"], "cancelled");
    let error = client.session.wait_job(&job, None).unwrap_err();
    assert_eq!(error.code(), code::CANCELLED);
    gate.open();
    client.finish();
}

/// The viewer's drawings are the library's, for each kind.
#[test]
fn ordinary_diagrams_are_drawn_as_they_were() {
    let sources = vec![
        "flowchart TD\n    a[Alpha] -->|then| b[Beta]\n".to_owned(),
        "sequenceDiagram\n    r->>v: open\n    v-->>r: page\n".to_owned(),
        "classDiagram\n    Shape <|-- Square : extends\n".to_owned(),
        "stateDiagram-v2\n    [*] --> Idle\n".to_owned(),
        "erDiagram\n    AUTHOR ||--o{ BOOK : writes\n".to_owned(),
        "gantt\n    dateFormat YYYY-MM-DD\n    Dig :g1, 2026-03-02, 4d\n".to_owned(),
    ];
    let mut client = Client::of(sources);
    client.on_screen = ids(1, 6);
    let drawn = client.finish();
    assert_eq!(drawn.len(), 6, "{}", document(&client.sources));
    client.assert_right(&drawn);
}

/// The rows of a drawing that the viewer asked for are in the drawings it is
/// given, and nowhere else: not in the job, not in its events.
#[test]
fn the_viewers_own_job_tells_nothing_of_the_rows() {
    let mut client = Client::of(vec![small(1), small(2)]);
    let events = client.session.registry().bus().subscribe("*");
    let drawn = client.finish();
    assert!(
        matches!(drawn.get(&DrawnId::from("b1")), Some(Drawing::Text(_))),
        "the premise"
    );
    let events = finished(&events);
    assert_eq!(events.len(), 4, "job.finished and doc.finished of both");
    let names: Vec<&str> = events.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(
        names,
        [
            "job.finished",
            "doc.finished",
            "job.finished",
            "doc.finished"
        ]
    );
    for (name, data) in &events {
        assert_eq!(data["state"], "done", "{name}");
        assert_eq!(data["result"].get("rows"), None, "{name}: {data}");
    }
    for at in 0..2 {
        let job = job_id(&mut client.session, at);
        let status = status(&mut client.session, &job);
        assert_eq!(status["result"].get("rows"), None, "{status}");
    }
}
