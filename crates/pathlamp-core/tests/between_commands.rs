//! The client catches up between the commands of one request
//! (`Session::set_between_commands`): before each request of a batch but
//! the first, and not for a request alone, which the client's loop
//! catches up with. What a client's view makes of it is tested in
//! `pathlamp-tui`.

use std::cell::Cell;

use pathlamp_core::Session;
use pathlamp_core::wire::handle_line;
use serde_json::json;

thread_local! {
    /// How often the client caught up on this test's thread.
    static CALLS: Cell<usize> = const { Cell::new(0) };
}

fn calls(line: &str) -> usize {
    let mut session = Session::new();
    session.set_between_commands(|_| CALLS.with(|calls| calls.set(calls.get() + 1)));
    CALLS.with(|calls| calls.set(0));
    handle_line(&mut session, line);
    CALLS.with(Cell::get)
}

#[test]
fn a_client_catches_up_between_the_requests_of_a_batch() {
    let ping = json!({"jsonrpc": "2.0", "id": 1, "method": "rpc.ping"});
    assert_eq!(calls(&json!([ping, ping, ping]).to_string()), 2);
}

#[test]
fn a_request_alone_leaves_the_catching_up_to_the_loop() {
    let ping = json!({"jsonrpc": "2.0", "id": 1, "method": "rpc.ping"});
    assert_eq!(calls(&ping.to_string()), 0);
    assert_eq!(calls(&json!([ping]).to_string()), 0);
}
