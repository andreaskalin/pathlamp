//! Giving the terminal back: whatever was cut off, no picture is left.

use pathlamp_term::pictures::Next;

use crate::bench::{Bench, actions, graphics, part, picture, text, whole};

const KB: usize = 1024;

#[test]
fn restoring_deletes_every_picture_with_its_data() {
    let mut bench = Bench::new();
    let (left, right, before) = (
        picture(10, 5, 900),
        picture(12, 5, 1000),
        picture(12, 5, 1100),
    );
    // One that is not shown any more is still there.
    bench.show_and_send(&[whole(&before, 0, 0)]);
    bench.show_and_send(&[
        whole(&left, 0, 0),
        whole(&right, 30, 0),
        part(&right, (30, 8), (0, 1), (12, 4)),
    ]);
    assert!(bench.terminal.has(before.png()));
    let bytes = bench.restore();
    assert!(actions(&bytes).chars().all(|a| a == 'd'), "{bytes:?}");
    assert!(bench.terminal.is_clean());
    // Nothing is left to do, and nothing comes later.
    assert_eq!(bench.restore(), "");
    assert_eq!(bench.send(), (String::new(), Next::Idle));
}

#[test]
fn restoring_ends_a_picture_half_sent() {
    let mut bench = Bench::new();
    let (formula, photo) = (picture(10, 5, 900), picture(40, 20, 200 * KB));
    bench.show(&[whole(&formula, 0, 0), whole(&photo, 30, 0)]);
    assert_eq!(bench.send().1, Next::Now);
    assert!(bench.terminal.is_in_a_transfer());
    bench.restore();
    assert!(bench.terminal.is_clean());
    assert_eq!(bench.send(), (String::new(), Next::Idle));
}

#[test]
fn pictures_are_sent_again_after_a_restore() {
    let mut bench = Bench::new();
    let shown = [whole(&picture(10, 5, 900), 0, 0)];
    bench.show_and_send(&shown);
    bench.restore();
    bench.show_anew(&shown);
    bench.send_all();
    bench.shows(&shown);
}

#[test]
fn restoring_writes_nothing_when_no_picture_was_sent() {
    let mut bench = Bench::new();
    assert_eq!(bench.restore(), "");
    bench.frame(|frame| text(frame, "text"));
    bench.send();
    assert_eq!(bench.restore(), "");
    // Shown, but not one byte of it sent.
    let shown = [whole(&picture(10, 5, 900), 0, 0)];
    bench.show(&shown);
    assert_eq!(bench.restore(), "");
    // And it does write when one was.
    bench.show_and_send(&shown);
    assert_ne!(graphics(&bench.restore()), [] as [&str; 0]);
}

/// The terminal takes `room` bytes of the session and no more; how many
/// it would still have taken.
fn cut_after(room: usize) -> usize {
    let mut bench = Bench::new();
    let (formula, photo) = (picture(4, 2, 60), picture(6, 3, 7 * KB));
    bench.room = Some(room);
    let mut all_taken = true;
    for y in [0, 1] {
        let shown = [whole(&formula, 0, y), whole(&photo, 30, y)];
        all_taken = all_taken
            && bench.try_frame(|frame| frame.pictures(&shown)).1.is_ok()
            && bench.try_send().1.is_ok();
    }
    let left = bench.room.unwrap();
    assert!(all_taken || left == 0);
    bench.room = None;
    if !all_taken {
        bench.terminal.cut_off();
    }
    bench.restore();
    assert!(bench.terminal.is_clean(), "cut after {room} bytes");
    left
}

/// In a chunk, a key, a placement or a deletion.
#[test]
fn restoring_leaves_nothing_wherever_the_writing_was_cut_off() {
    let room = 100 * KB;
    let length = room - cut_after(room);
    assert!(length > 9 * KB, "{length} bytes are no session");
    for at in 0..length {
        cut_after(at);
    }
}
