//! Guards for the places in one-line JSON whose records changed order: the
//! records that stayed in order, and the one that was moved, are found
//! (typed-place-after-resize, release 2).

use pathlamp_nav::re_anchor;
use pathlamp_text::TextStore;

fn store(text: &str) -> TextStore {
    TextStore::from_bytes(text.as_bytes())
}

/// Record `n`, longer than two blocks of text that occurs once.
fn record(n: usize) -> String {
    let words: Vec<String> = (0..12)
        .map(|k| format!("{:x}", (n * 7919 + k) * 104_729))
        .collect();
    format!(
        "{{\"id\":{n},\"name\":\"user {n}\",\"text\":\"{}\"}}",
        words.join("-")
    )
}

fn line(order: &[usize]) -> String {
    let records: Vec<String> = order.iter().map(|&n| record(n)).collect();
    format!("{{\"rows\":[{}]}}\n", records.join(","))
}

/// The middle of each of `records` is found in the line in the order `new`.
fn assert_found(new: &[usize], records: impl IntoIterator<Item = usize>) {
    let old: Vec<usize> = (0..100).collect();
    let (old, new) = (line(&old), line(new));
    for n in records {
        let at = |text: &str| text.find(&record(n)).unwrap() + 60;
        let (found, _) = re_anchor(&store(&old), &store(&new), &[], &[], at(&old));
        assert_eq!(found, at(&new), "record {n}");
    }
}

#[test]
fn records_that_stayed_in_order_are_found_when_others_changed_places() {
    // Every tenth record is moved to the end, the last one first.
    let kept = |n: &usize| n % 10 != 5;
    let mut new: Vec<usize> = (0..100).filter(kept).collect();
    new.extend((0..100).rev().filter(|n| !kept(n)));
    assert_found(&new, (0..100).filter(kept));
}

#[test]
fn records_beside_a_moved_one_are_found_and_so_is_that_one() {
    let mut new: Vec<usize> = (0..100).filter(|&n| n != 40).collect();
    new.push(40);
    assert_found(&new, [0, 20, 39, 40, 41, 42, 70, 99]);
}
