//! `events.unsubscribe` ends the thread that forwarded the events,
//! without an event of the pattern being published. The only test of
//! its binary, because it counts the process's threads.

#![cfg(unix)]

mod forwarders_common;

use forwarders_common::{Served, settled_count, thread_count_or_skip};
use serde_json::json;

#[test]
fn thirty_subscribe_and_unsubscribe_cycles_leave_no_thread_behind() {
    if thread_count_or_skip().is_none() {
        return;
    }
    let served = Served::bind("unsub");
    let mut client = served.client();
    // Once a reply has come, the connection's thread runs.
    client.call(1, "rpc.ping", json!({}));
    let before = thread_count_or_skip().unwrap();
    let patterns = json!({"patterns": ["never.published"]});
    for cycle in 0..30 {
        client.call(2 + 2 * cycle, "events.subscribe", patterns.clone());
        client.call(3 + 2 * cycle, "events.unsubscribe", patterns.clone());
    }
    assert_eq!(
        settled_count(before),
        before,
        "threads after thirty cycles, against before them"
    );
    client.disconnect();
}
