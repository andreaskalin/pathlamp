//! Closing an event connection ends its forwarders. The only test of
//! its binary, because it counts the process's threads.

#![cfg(unix)]

mod forwarders_common;

use forwarders_common::{Served, settled_count, thread_count_or_skip};
use serde_json::json;

#[test]
fn a_subscriber_that_disconnects_leaves_no_thread_once_the_server_has_shut_down() {
    // Before the server too: its accepting thread ends with the shutdown.
    let Some(before) = thread_count_or_skip() else {
        return;
    };
    let mut served = Served::bind("teardown");
    let mut client = served.client();
    client.call(
        1,
        "events.subscribe",
        json!({"patterns": ["never.published"]}),
    );
    client.disconnect();
    served.server.shutdown();
    assert_eq!(
        settled_count(before),
        before,
        "threads after the shutdown, against before the server"
    );
}
