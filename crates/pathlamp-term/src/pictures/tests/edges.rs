//! The engine at its exact edges.

use std::hash::{BuildHasher, RandomState};

use super::*;

/// One turn, at the time the session is at.
fn turn(session: &mut Session) -> String {
    let mut out = Vec::new();
    let now = session.now;
    session.engine.send(&mut out, &|| now).unwrap();
    String::from_utf8(out).unwrap()
}

/// The first turn of a picture of fifteen whole chunks and a second one of
/// `rest` bytes at column `x`.
fn first_turn(rest: usize, x: u16) -> usize {
    let mut session = Session::new();
    let first = placed(&picture(4, 2, 15 * CHUNK), 4, 2);
    let mut second = placed(&picture(4, 2, rest), 4, 2);
    (second.x, second.y) = (x, 5);
    session.show(&[first, second]);
    turn(&mut session).len()
}

#[test]
fn a_turn_may_write_the_whole_of_its_64_kib() {
    // The lengths go by four, as base64 does, and the column's digits fill
    // in between.
    let exact = (1..CHUNK).step_by(3).any(|rest| {
        [0, 10, 100, 1000]
            .iter()
            .any(|x| first_turn(rest, *x) == TURN_BYTES)
    });
    assert!(exact, "no turn of just {TURN_BYTES} bytes");
}

/// A transfer that was cut off begins again after a pause, which only what
/// cuts within it makes longer.
#[test]
fn a_frame_that_erases_the_screen_as_the_pause_ends_does_not_lengthen_it() {
    let mut session = Session::new();
    let photo = placed(&picture(4, 2, 100_000), 4, 2);
    session.show(std::slice::from_ref(&photo));
    turn(&mut session);
    session.show(&[]);
    session.now += PAUSE;
    let erased = Painted {
        shown: vec![photo],
        cleared: true,
        run: Vec::new(),
    };
    let cell = session.caps.cell_size;
    session.engine.frame(erased, cell, session.now);
    let sent = turn(&mut session);
    assert_eq!(count(&sent, "t"), 1, "{sent:?}");
}

/// Which is not the same as the one that was sent first.
#[test]
fn what_was_shown_the_longest_ago_goes_first_when_there_is_no_room() {
    let mut session = Session::new();
    // Two of them fit, and three do not.
    let [first, second, third] = [0, 1, 2].map(|n| placed(&picture(400, 200, 100 + n), 400, 200));
    for shown in [&first, &second, &first, &third] {
        session.show(std::slice::from_ref(shown));
        session.send();
    }
    let held = session.engine.ids();
    assert!(held.contains(&first.picture.id()), "shown after the second");
    assert!(!held.contains(&second.picture.id()));
    assert!(held.contains(&third.picture.id()));
}

/// Each is its own in a hash map or set, which a frame looks its
/// placements up in.
#[test]
fn two_pictures_do_not_hash_alike() {
    let hasher = RandomState::new();
    let [one, other] = [0, 1].map(|_| picture(4, 2, 100));
    assert_ne!(hasher.hash_one(&one), hasher.hash_one(&other));
    assert_eq!(hasher.hash_one(&one), hasher.hash_one(one.clone()));
}
