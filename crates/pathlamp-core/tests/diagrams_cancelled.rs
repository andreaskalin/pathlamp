//! A command that is started while the viewer draws the same diagram has a job
//! of its own (release 5, diagrams-take-little-memory): `job.cancel` of it
//! leaves the viewer's.

mod diagrams_common;

use diagrams_common::{Client, Gate, draw, small};
use pathlamp_core::jobs::handle_job;
use serde_json::{Value, json};

/// The width the viewer draws at in a view of 80 columns.
const ROOM: usize = 76;

fn params() -> Value {
    json!({"block": "b1", "width": ROOM})
}

/// What `doc.draw` answers in a session that draws nothing for itself.
fn alone() -> Value {
    draw(&mut Client::of(vec![small(1)]).session, params())
}

/// A client whose job for its one diagram is under way and held.
fn held() -> (Client, Gate) {
    let mut client = Client::of(vec![small(1)]);
    let gate = Gate::hold(&mut client.session);
    client.ask();
    gate.wait_for(1);
    (client, gate)
}

fn cancel(client: &mut Client, job: &str) {
    let params = json!({"job": job});
    client.session.dispatch("job.cancel", params).unwrap();
}

/// The command that cancels its job takes nothing from the viewer, nor from
/// the next command.
#[test]
fn a_command_that_cancels_during_the_viewers_job_takes_it_from_nobody() {
    let (mut client, gate) = held();
    let handle = client.session.dispatch("doc.draw", params()).unwrap();
    cancel(&mut client, handle_job(&handle).unwrap());
    gate.open();
    assert_eq!(client.finish().len(), 1, "the viewer has its drawing");
    assert_eq!(draw(&mut client.session, params()), alone());
}
