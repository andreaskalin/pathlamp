//! What it costs to find a place again in a long line whose records are in
//! another order (typed-place-after-resize, release 2): the comparison of
//! two lines grows with their length, not with its square.
//!
//! The budgets are for a debug build on a slow machine.

#[path = "../../../test-support/in_turns.rs"]
mod in_turns;
#[path = "../../../test-support/thread_time.rs"]
mod thread_time;

use in_turns::in_turns;
use std::time::Duration;
use thread_time::thread_time;

use pathlamp_nav::re_anchor;
use pathlamp_text::TextStore;

fn store(text: &str) -> TextStore {
    TextStore::from_bytes(text.as_bytes())
}

/// Numbers that look random, the same ones in each run.
struct Numbers(u64);

impl Numbers {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, end: usize) -> usize {
        usize::try_from(self.next() >> 32).unwrap() % end
    }
}

/// `count` records of almost 90 bytes, in the order of their ids.
fn records(count: usize) -> Vec<String> {
    let mut numbers = Numbers(0x0123_4567_89ab);
    (0..count)
        .map(|id| {
            let (user, token) = (numbers.below(100_000), [numbers.next(), numbers.next()]);
            let token = format!("{:016x}{:016x}", token[0], token[1]);
            format!("{{\"id\":{id},\"name\":\"user{user}\",\"token\":\"{token}\",\"active\":true}}")
        })
        .collect()
}

fn line(records: &[String]) -> String {
    format!("{{\"rows\":[{}]}}\n", records.join(","))
}

fn shuffled(mut records: Vec<String>) -> Vec<String> {
    let mut numbers = Numbers(0x00ba_9876_5432);
    for last in (1..records.len()).rev() {
        records.swap(last, numbers.below(last + 1));
    }
    records
}

fn sorted_by_name(mut records: Vec<String>) -> Vec<String> {
    records.sort_by_key(|record| record[record.find("name").unwrap()..].to_owned());
    records
}

/// How long it takes to find the middle of the line again.
fn assert_found_within(budget: Duration, what: &str, old: &[String], new: &[String]) {
    let (old, new) = (store(&line(old)), store(&line(new)));
    let length = old.text().len();
    let round = || {
        let (_, took) = thread_time(|| re_anchor(&old, &new, &[], &[], length / 2));
        println!("{what}, a line of {length} bytes: {} ms", took.as_millis());
        [took]
    };
    in_turns(1, round, |&[took]| took < budget)
        .unwrap_or_else(|[took]| panic!("{what}, {length} bytes: {took:?}"));
}

#[test]
fn a_place_among_shuffled_records_is_found_within_a_budget() {
    let old = records(2400);
    let new = shuffled(old.clone());
    assert_found_within(Duration::from_secs(2), "shuffled", &old, &new);
}

#[test]
fn a_place_among_records_sorted_by_another_key_is_found_within_a_budget() {
    let old = records(2400);
    let new = sorted_by_name(old.clone());
    assert_found_within(Duration::from_secs(2), "sorted by name", &old, &new);
}

/// Three times the length: three times the work, not more.
#[test]
fn a_place_in_a_longer_line_of_shuffled_records_is_found_within_a_budget() {
    let old = records(7200);
    let new = shuffled(old.clone());
    assert_found_within(Duration::from_secs(4), "shuffled", &old, &new);
}
