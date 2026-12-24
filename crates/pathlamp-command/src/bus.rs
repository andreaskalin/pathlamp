//! The in-process event bus.
//!
//! **How a handler reaches it.** The [`Registry`](crate::Registry) owns
//! one [`Bus`]; [`Registry::bus`](crate::Registry::bus) lends it out.
//! `Bus` is a cheap `Clone + Send + Sync` handle, so a registration
//! function clones it into the closure of each handler that publishes
//! (`let bus = registry.bus().clone();`). That keeps the one-state-slot
//! rule of `register_with_state` intact, needs no new handler kind, and
//! keeps this crate free of I/O.
//!
//! `seq` starts at [`FIRST_SEQ`] and increases by exactly one per
//! published event, whether or not anyone subscribes. Delivery is to
//! every subscriber whose pattern matches, in subscription order, over
//! a channel bounded to [`MAX_QUEUED_EVENTS`]. A subscription taken out
//! with [`Bus::subscribe_with_handle`] is removed at once by
//! [`Bus::unsubscribe`], which drops its sender, so its receiver ends
//! without waiting for an event; besides that, a subscriber whose
//! receiver was dropped is forgotten on the next publish. There is no
//! back-pressure: while a subscriber's queue is full its further events
//! are dropped (the newest, so the queue keeps the oldest unread ones),
//! it stays subscribed, and it detects the loss from the gap in `seq`.

use std::sync::mpsc::{Receiver, Sender, SyncSender, TrySendError, channel, sync_channel};
use std::sync::{Arc, Mutex, MutexGuard};

use serde_json::Value;

/// The `seq` of the first event of a session.
pub const FIRST_SEQ: u64 = 1;

/// The most events a subscription queues.
pub const MAX_QUEUED_EVENTS: usize = 1024;

/// One published event.
#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    /// Past tense and namespaced like commands: `doc.opened`.
    pub name: String,
    /// Increases by one per event in a session.
    pub seq: u64,
    pub data: Value,
}

enum Queue {
    Bounded(SyncSender<Event>),
    Unbounded(Sender<Event>),
}

impl Queue {
    /// Whether the receiver still exists. A full bounded queue drops
    /// the event and still counts as existing.
    fn deliver(&self, event: Event) -> bool {
        match self {
            Queue::Bounded(s) => !matches!(s.try_send(event), Err(TrySendError::Disconnected(_))),
            Queue::Unbounded(s) => s.send(event).is_ok(),
        }
    }
}

struct Subscriber {
    id: SubscriptionId,
    pattern: String,
    queue: Queue,
}

struct Inner {
    next_seq: u64,
    /// The id the next subscription gets; ids are never reused.
    next_id: u64,
    subscribers: Vec<Subscriber>,
}

/// Names one subscription made with
/// [`subscribe_with_handle`](Bus::subscribe_with_handle), to take it
/// out again with [`unsubscribe`](Bus::unsubscribe).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SubscriptionId(u64);

/// A handle to the event bus; clones share it.
#[derive(Clone)]
pub struct Bus {
    inner: Arc<Mutex<Inner>>,
}

impl Default for Bus {
    fn default() -> Self {
        Bus {
            inner: Arc::new(Mutex::new(Inner {
                next_seq: FIRST_SEQ,
                next_id: 0,
                subscribers: Vec::new(),
            })),
        }
    }
}

impl Bus {
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        // A poisoned bus is still consistent: no method leaves it half-updated.
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Publishes an event and returns its `seq`. Never fails and never
    /// blocks: a subscriber whose receiver is gone is forgotten, and one
    /// whose queue holds [`MAX_QUEUED_EVENTS`] misses this event.
    pub fn publish(&self, name: &str, data: Value) -> u64 {
        let mut inner = self.lock();
        let seq = inner.next_seq;
        inner.next_seq += 1;
        let event = Event {
            name: name.to_string(),
            seq,
            data,
        };
        // A bounded queue that is full drops this (the newest) event for
        // that subscriber, and publishing never waits.
        inner
            .subscribers
            .retain(|s| !matches(&s.pattern, name) || s.queue.deliver(event.clone()));
        seq
    }

    /// How many events have been published: while it is the same, there
    /// is none to take, from any thread.
    pub fn published(&self) -> u64 {
        self.lock().next_seq - FIRST_SEQ
    }

    /// Subscribes to the events whose name [`matches`] `pattern`. Only
    /// events published after this call are received. At most
    /// [`MAX_QUEUED_EVENTS`] are queued; further ones are dropped while
    /// the queue is full.
    pub fn subscribe(&self, pattern: &str) -> Receiver<Event> {
        self.subscribe_with_handle(pattern).0
    }

    /// Like [`subscribe`](Bus::subscribe), and also returns the id that
    /// [`unsubscribe`](Bus::unsubscribe) takes the subscription out by.
    /// Every subscription has an id of its own, also two of one pattern.
    pub fn subscribe_with_handle(&self, pattern: &str) -> (Receiver<Event>, SubscriptionId) {
        let (sender, receiver) = sync_channel(MAX_QUEUED_EVENTS);
        let id = self.add(pattern, Queue::Bounded(sender));
        (receiver, id)
    }

    /// Takes the subscription `id` out at once, without waiting for a
    /// publish: its sender is dropped, so its receiver yields the events
    /// already queued and then reports the channel closed. An id already
    /// taken out is ignored.
    pub fn unsubscribe(&self, id: SubscriptionId) {
        self.lock().subscribers.retain(|s| s.id != id);
    }

    /// Like [`subscribe`](Bus::subscribe), but the queue has no bound.
    ///
    /// It exists for a consumer inside the process that the program
    /// itself guarantees to drain, and whose events must not be lost
    /// (`pathlamp render` collects every `doc.progressed` of a job it
    /// waits for). The bound protects the session from clients that stop
    /// reading; **nothing reachable from the control socket may use
    /// this**: a connection's subscription must be [`subscribe`](Bus::subscribe).
    pub fn subscribe_in_process(&self, pattern: &str) -> Receiver<Event> {
        let (sender, receiver) = channel();
        self.add(pattern, Queue::Unbounded(sender));
        receiver
    }

    fn add(&self, pattern: &str, queue: Queue) -> SubscriptionId {
        let mut inner = self.lock();
        let id = SubscriptionId(inner.next_id);
        inner.next_id += 1;
        inner.subscribers.push(Subscriber {
            id,
            pattern: pattern.to_string(),
            queue,
        });
        id
    }
}

/// Whether event `name` matches `pattern`: an exact name, or a glob in
/// which `*` stands for any run of characters (dots included), so
/// `doc.*` matches `doc.opened` and `*` matches everything.
pub fn matches(pattern: &str, name: &str) -> bool {
    let mut parts = pattern.split('*');
    let first = parts.next().unwrap_or("");
    let Some(mut rest) = name.strip_prefix(first) else {
        return false;
    };
    let mut parts: Vec<&str> = parts.collect();
    let Some(last) = parts.pop() else {
        return rest.is_empty();
    };
    for part in parts {
        match rest.find(part) {
            Some(i) => rest = &rest[i + part.len()..],
            None => return false,
        }
    }
    rest.ends_with(last)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use serde_json::json;

    #[test]
    fn seq_increases_by_one_per_event() {
        let bus = Bus::new();
        let rx = bus.subscribe("*");
        for _ in 0..3 {
            bus.publish("doc.opened", json!({}));
        }
        let seqs: Vec<u64> = rx.try_iter().map(|e| e.seq).collect();
        assert_eq!(seqs, [FIRST_SEQ, FIRST_SEQ + 1, FIRST_SEQ + 2]);
    }

    #[test]
    fn seq_counts_events_nobody_received() {
        let bus = Bus::new();
        assert_eq!(bus.publish("a.b", json!(null)), FIRST_SEQ);
        assert_eq!(bus.publish("a.b", json!(null)), FIRST_SEQ + 1);
    }

    #[test]
    fn published_counts_every_event_whether_received_or_not() {
        let bus = Bus::new();
        assert_eq!(bus.published(), 0);
        bus.publish("a.b", json!(null));
        let _received = bus.subscribe("*");
        bus.clone().publish("a.b", json!(null));
        assert_eq!(bus.published(), 2);
    }

    #[test]
    fn a_glob_subscriber_gets_matching_names_only() {
        let bus = Bus::new();
        let rx = bus.subscribe("doc.*");
        bus.publish("doc.opened", json!({"path": "/a"}));
        bus.publish("nav.moved", json!({}));
        let got: Vec<Event> = rx.try_iter().collect();
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].name, "doc.opened");
        assert_eq!(got[0].data, json!({"path": "/a"}));
    }

    #[test]
    fn an_exact_subscriber_gets_only_that_name() {
        let bus = Bus::new();
        let rx = bus.subscribe("doc.opened");
        bus.publish("doc.closed", json!({}));
        bus.publish("doc.opened", json!({}));
        let names: Vec<String> = rx.try_iter().map(|e| e.name).collect();
        assert_eq!(names, ["doc.opened"]);
    }

    #[test]
    fn subscribers_fan_out_with_the_same_seq() {
        let bus = Bus::new();
        let a = bus.subscribe("doc.*");
        let b = bus.subscribe("doc.opened");
        bus.publish("doc.opened", json!({}));
        assert_eq!(a.try_recv().unwrap(), b.try_recv().unwrap());
    }

    #[test]
    fn a_dropped_receiver_neither_fails_publish_nor_receives() {
        let bus = Bus::new();
        let gone = bus.subscribe("*");
        let kept = bus.subscribe("*");
        drop(gone);
        bus.publish("doc.opened", json!({}));
        bus.publish("doc.closed", json!({}));
        assert_eq!(kept.try_iter().count(), 2);
        assert_eq!(bus.lock().subscribers.len(), 1);
    }

    #[test]
    fn an_unsubscribed_subscription_is_gone_at_once_without_a_publish() {
        let bus = Bus::new();
        let (_rx, id) = bus.subscribe_with_handle("*");
        assert_eq!(bus.lock().subscribers.len(), 1);
        bus.unsubscribe(id);
        assert_eq!(bus.lock().subscribers.len(), 0);
    }

    #[test]
    fn an_unsubscribed_receiver_yields_the_queued_events_then_reports_closed() {
        use std::sync::mpsc::TryRecvError;
        let bus = Bus::new();
        let (rx, id) = bus.subscribe_with_handle("*");
        bus.publish("doc.opened", json!({}));
        bus.publish("doc.closed", json!({}));
        bus.unsubscribe(id);
        assert_eq!(rx.try_recv().unwrap().name, "doc.opened");
        assert_eq!(rx.try_recv().unwrap().name, "doc.closed");
        assert_eq!(rx.try_recv(), Err(TryRecvError::Disconnected));
    }

    #[test]
    fn unsubscribing_one_subscription_leaves_the_others_receiving() {
        let bus = Bus::new();
        let plain = bus.subscribe("*");
        let (first, first_id) = bus.subscribe_with_handle("doc.*");
        let (second, _second_id) = bus.subscribe_with_handle("doc.*");
        bus.unsubscribe(first_id);
        assert_eq!(bus.lock().subscribers.len(), 2);
        bus.publish("doc.opened", json!({}));
        assert_eq!(plain.try_iter().count(), 1);
        assert_eq!(second.try_iter().count(), 1);
        assert_eq!(first.try_iter().count(), 0);
        // Taking it out again changes nothing.
        bus.unsubscribe(first_id);
        assert_eq!(bus.lock().subscribers.len(), 2);
        bus.publish("doc.closed", json!({}));
        assert_eq!(plain.try_iter().count(), 1);
        assert_eq!(second.try_iter().count(), 1);
    }

    #[test]
    fn a_dropped_receiver_with_a_handle_is_still_forgotten_on_publish() {
        let bus = Bus::new();
        let (gone, _id) = bus.subscribe_with_handle("*");
        let kept = bus.subscribe("*");
        drop(gone);
        bus.publish("doc.opened", json!({}));
        assert_eq!(kept.try_iter().count(), 1);
        assert_eq!(bus.lock().subscribers.len(), 1);
    }

    #[test]
    fn clones_share_one_bus() {
        let bus = Bus::new();
        let rx = bus.subscribe("*");
        let other = bus.clone();
        bus.publish("a.b", json!(null));
        assert_eq!(other.publish("a.c", json!(null)), FIRST_SEQ + 1);
        assert_eq!(rx.try_iter().count(), 2);
    }

    #[test]
    fn a_stalled_subscriber_holds_at_most_the_bound_and_sees_a_gap() {
        let bus = Bus::new();
        let rx = bus.subscribe("*");
        let started = std::time::Instant::now();
        for _ in 0..10_000 {
            bus.publish("a.b", json!(null));
        }
        assert!(started.elapsed() < std::time::Duration::from_secs(5));
        let seqs: Vec<u64> = rx.try_iter().map(|e| e.seq).collect();
        assert_eq!(seqs.len(), MAX_QUEUED_EVENTS);
        // The newest are dropped: the queue holds the first events.
        assert_eq!(seqs[0], FIRST_SEQ);
        // Reading made room, so the next event arrives, after a gap.
        let next = bus.publish("a.b", json!(null));
        assert_eq!(next, FIRST_SEQ + 10_000);
        assert_eq!(rx.try_recv().unwrap().seq, next);
        assert!(next > seqs[seqs.len() - 1] + 1);
    }

    #[test]
    fn an_in_process_subscriber_keeps_every_event_where_a_bounded_one_drops() {
        let bus = Bus::new();
        let bounded = bus.subscribe("*");
        let in_process = bus.subscribe_in_process("*");
        for _ in 0..10_000 {
            bus.publish("a.b", json!(null));
        }
        assert_eq!(bounded.try_iter().count(), MAX_QUEUED_EVENTS);
        let seqs: Vec<u64> = in_process.try_iter().map(|e| e.seq).collect();
        assert_eq!(seqs.len(), 10_000);
        assert!(seqs.windows(2).all(|w| w[1] == w[0] + 1));
        drop(in_process);
        bus.publish("a.b", json!(null));
        assert_eq!(bus.lock().subscribers.len(), 1);
    }

    #[test]
    fn a_full_subscriber_does_not_starve_another() {
        let bus = Bus::new();
        let _stalled = bus.subscribe("*");
        let reading = bus.subscribe("*");
        for _ in 0..(MAX_QUEUED_EVENTS * 2) {
            bus.publish("a.b", json!(null));
            assert!(reading.try_recv().is_ok());
        }
    }

    #[test]
    fn a_full_subscriber_stays_subscribed() {
        let bus = Bus::new();
        let _rx = bus.subscribe("*");
        for _ in 0..(MAX_QUEUED_EVENTS + 5) {
            bus.publish("a.b", json!(null));
        }
        assert_eq!(bus.lock().subscribers.len(), 1);
    }

    #[test]
    fn glob_forms() {
        assert!(matches("doc.opened", "doc.opened"));
        assert!(!matches("doc.opened", "doc.opened2"));
        assert!(matches("*", "anything.at.all"));
        assert!(matches("doc.*", "doc.opened"));
        assert!(!matches("doc.*", "docs.opened"));
        assert!(matches("*.opened", "doc.opened"));
        assert!(matches("d*.o*d", "doc.opened"));
        assert!(!matches("*.opened", "doc.closed"));
        assert!(matches("a*b*c", "aXbYc"));
        assert!(!matches("a*b*c", "acb"));
        assert!(matches("doc.*", "doc."));
    }

    proptest! {
        #[test]
        fn suffix_star_agrees_with_prefix_check(
            name in "[a-z]{1,6}(\\.[a-z]{1,6}){0,2}",
            cut in 0usize..20,
            other in "[a-z]{1,6}(\\.[a-z]{1,6}){0,2}",
        ) {
            let cut = cut.min(name.len());
            let pattern = format!("{}*", &name[..cut]);
            prop_assert!(matches(&pattern, &name));
            prop_assert_eq!(matches(&pattern, &other), other.starts_with(&name[..cut]));
        }
    }
}
