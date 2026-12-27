//! The formulas of a long document come together, not one by one (markdown 6,
//! formula-bitmaps): each time that one comes is a layout of the document
//! while the reader reads.
//!
//! What is counted is turns, not time; but a job is as long as some time, so
//! the machine's load is in it.

#![cfg(feature = "pictures")]

mod formula_pictures_common;

use formula_pictures_common::{Client, SMALL, many};

#[test]
fn two_hundred_formulas_come_in_ten_turns_at_the_most() {
    let mut client = Client::of(&many(200), Some(SMALL));
    client.on_screen = (1..=20).map(|n| format!("b{n}")).collect();
    let (mut turns, mut there) = (Vec::new(), 0);
    client.ask();
    while there < 200 {
        client.wait();
        let (drawn, _) = client.ask();
        if drawn.len() > there {
            there = drawn.len();
            turns.push(there);
        }
    }
    println!("drawn after each turn: {turns:?}");
    assert!(turns.len() <= 10, "drawn after each turn: {turns:?}");
    client.assert_right();
}
