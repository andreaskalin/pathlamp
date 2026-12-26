//! What a frame writes for the pictures it shows. That every byte follows
//! the rules for the protocol is checked by [`crate::bench`] with each
//! frame and turn.

use pathlamp_term::pictures::{Next, Picture, Placement};
use pathlamp_term::{CellSize, Images};
use pathlamp_theme::Style;

use crate::bench::{
    Bench, CELL, actions, caps, expected, graphics, part, picture, picture_for, text, whole,
};

// New, moved, cut and gone.

#[test]
fn a_new_picture_is_placed_once_it_is_sent() {
    let mut bench = Bench::new();
    let diagram = picture(20, 10, 6000);
    let frame = bench.show(&[whole(&diagram, 4, 3)]);
    assert_eq!(actions(&frame), "", "{frame:?}");
    assert_eq!(bench.terminal.shown(), []);
    let (turn, _) = bench.send();
    assert_eq!(actions(&turn), "tp", "{turn:?}");
    bench.shows(&[whole(&diagram, 4, 3)]);
}

#[test]
fn a_moved_picture_is_deleted_and_then_placed_and_not_sent_again() {
    let mut bench = Bench::new();
    let diagram = picture(20, 10, 6000);
    bench.show_and_send(&[whole(&diagram, 4, 3)]);
    let frame = bench.show(&[whole(&diagram, 4, 2)]);
    assert_eq!(actions(&frame), "dp", "{frame:?}");
    bench.shows(&[whole(&diagram, 4, 2)]);
}

/// The bytes themselves, once: the cell, the part in pixels and its size
/// in cells.
#[test]
fn a_placement_has_the_part_in_pixels_and_in_cells() {
    let mut bench = Bench::new();
    let diagram = picture(20, 10, 6000);
    bench.show_and_send(&[whole(&diagram, 4, 3)]);
    let frame = bench.show(&[part(&diagram, (6, 0), (2, 3), (15, 7))]);
    let (before, command) = frame.rsplit_once("\x1b_G").expect("a command");
    assert!(before.ends_with("\x1b[1;7H"), "{frame:?}");
    let keys: Vec<&str> = command.split_once('\x1b').unwrap().0.split(',').collect();
    for key in [
        "a=p", "x=20", "y=60", "w=150", "h=140", "c=15", "r=7", "C=1", "q=2",
    ] {
        assert!(keys.contains(&key), "no {key} in {keys:?}");
    }
}

#[test]
fn a_picture_cut_at_any_side_shows_that_part() {
    let mut bench = Bench::new();
    let diagram = picture(20, 10, 6000);
    bench.show_and_send(&[whole(&diagram, 4, 3)]);
    for cut in [
        part(&diagram, (4, 0), (0, 4), (20, 6)),   // the top
        part(&diagram, (4, 20), (0, 0), (20, 4)),  // the bottom
        part(&diagram, (0, 3), (7, 0), (13, 10)),  // the left
        part(&diagram, (70, 3), (0, 0), (10, 10)), // the right
        part(&diagram, (0, 0), (5, 2), (10, 6)),   // all of them
        part(&diagram, (0, 0), (19, 9), (1, 1)),   // the last cell
    ] {
        let frame = bench.show(std::slice::from_ref(&cut));
        assert_eq!(actions(&frame), "dp", "{cut:?}");
        bench.shows(&[cut]);
    }
}

#[test]
fn a_picture_that_is_gone_is_deleted_and_placed_again_without_being_sent() {
    let mut bench = Bench::new();
    let diagram = picture(20, 10, 6000);
    bench.show_and_send(&[whole(&diagram, 4, 3)]);
    assert_eq!(actions(&bench.show(&[])), "d");
    assert_eq!(bench.terminal.shown(), []);
    assert_eq!(actions(&bench.show(&[whole(&diagram, 4, 5)])), "p");
    bench.shows(&[whole(&diagram, 4, 5)]);
}

#[test]
fn a_frame_that_gives_no_list_shows_no_picture() {
    let mut bench = Bench::new();
    let diagram = picture(20, 10, 6000);
    bench.show_and_send(&[whole(&diagram, 4, 3)]);
    bench.frame(|frame| text(frame, "no pictures here"));
    assert_eq!(bench.terminal.shown(), []);
}

#[test]
fn only_the_placements_that_differ_are_written() {
    let mut bench = Bench::new();
    let (left, right) = (picture(10, 5, 900), picture(12, 5, 1000));
    bench.show_and_send(&[whole(&left, 0, 0), whole(&right, 30, 0)]);
    let next = [whole(&left, 0, 0), whole(&right, 30, 4)];
    assert_eq!(actions(&bench.show(&next)), "dp");
    bench.shows(&next);
    assert_eq!(actions(&bench.show(&next[1..])), "d");
    bench.shows(&next[1..]);
}

/// A scroll by which one picture leaves and the other takes its cell.
#[test]
fn every_deletion_comes_before_the_first_placement() {
    let mut bench = Bench::new();
    let (first, second) = (picture(10, 5, 900), picture(10, 5, 1000));
    bench.show_and_send(&[whole(&first, 0, 0), whole(&second, 0, 5)]);
    let next = [whole(&first, 0, 5), whole(&second, 0, 0)];
    assert_eq!(actions(&bench.show(&next)), "ddpp");
    bench.shows(&next);
}

#[test]
fn a_popup_is_cut_out_of_a_picture_that_is_sent_once() {
    let mut bench = Bench::new();
    let diagram = picture(20, 10, 6000);
    let round_a_popup: [Placement; 4] = [
        part(&diagram, (4, 3), (0, 0), (20, 2)),
        part(&diagram, (4, 5), (0, 2), (6, 5)),
        part(&diagram, (18, 5), (14, 2), (6, 5)),
        part(&diagram, (4, 10), (0, 7), (20, 3)),
    ];
    // Also when it is new.
    bench.show_and_send(&round_a_popup);
    bench.show(&[whole(&diagram, 4, 3)]);
    bench.shows(&[whole(&diagram, 4, 3)]);
    bench.show(&round_a_popup);
    bench.shows(&round_a_popup);
    // The popup is a row lower: what is above it is another part.
    let lower = [
        part(&diagram, (4, 3), (0, 0), (20, 3)),
        part(&diagram, (4, 6), (0, 3), (6, 4)),
        round_a_popup[3].clone(),
    ];
    bench.show(&lower);
    bench.shows(&lower);
    assert_eq!(bench.terminal.transfers(), 1);
}

#[test]
fn the_commands_of_a_frame_are_within_its_synchronised_update() {
    let mut bench = Bench::new();
    bench.caps.synchronized_output = true;
    let diagram = picture(20, 10, 6000);
    bench.show_and_send(&[whole(&diagram, 4, 3)]);
    let frame = bench.show(&[whole(&diagram, 4, 2)]);
    assert!(frame.starts_with("\x1b[?2026h"), "{frame:?}");
    assert!(frame.ends_with("\x1b[?2026l"), "{frame:?}");
    assert_eq!(frame.matches("\x1b[?2026").count(), 2, "{frame:?}");
    assert_eq!(actions(&frame), "dp");
}

/// `c=0` would be the whole picture, and one that is not whole cells
/// would be scaled.
#[test]
fn a_part_without_cells_or_outside_its_picture_is_not_shown() {
    let mut bench = Bench::new();
    let diagram = picture(20, 10, 6000);
    let good = whole(&diagram, 4, 3);
    let unpadded = Picture::new(crate::png::noise(33, 47, 50, 1), 33, 47);
    let shown = [
        good.clone(),
        part(&diagram, (30, 0), (0, 0), (0, 5)),
        part(&diagram, (30, 0), (0, 0), (5, 0)),
        part(&diagram, (30, 0), (18, 0), (3, 1)),
        part(&diagram, (30, 0), (0, 9), (1, 2)),
        part(&unpadded, (40, 0), (0, 0), (3, 2)),
    ];
    bench.show(&shown);
    bench.send_all();
    bench.shows(std::slice::from_ref(&good));
    bench.show(&shown[1..]);
    bench.send_all();
    bench.shows(&[]);
}

/// The font became larger: the client has made a new picture.
#[test]
fn after_a_new_cell_size_the_new_picture_is_sent_and_the_old_one_deleted() {
    let mut bench = Bench::new();
    let old = picture(20, 10, 6000);
    bench.show_and_send(&[whole(&old, 4, 3)]);
    let larger = CellSize {
        width: 14,
        height: 28,
    };
    bench.caps.cell_size = Some(larger);
    bench.terminal.set_cell((14, 28));
    let new = picture_for(larger, 15, 8, 7000);
    let shown = [part(&new, (4, 3), (0, 1), (15, 7))];
    bench.show(&shown);
    assert_eq!(bench.terminal.shown(), [], "the old one is still shown");
    bench.send_all();
    bench.shows(&shown);
    assert!(!bench.terminal.has(old.png()), "its data is still there");
}

#[test]
fn after_a_clear_the_pictures_are_sent_again() {
    let mut bench = Bench::new();
    let (left, right) = (picture(10, 5, 900), picture(12, 5, 1000));
    let shown = [whole(&left, 0, 0), whole(&right, 30, 0)];
    bench.show_and_send(&shown);
    bench.show_anew(&shown);
    bench.send_all();
    bench.shows(&shown);
    // Also one that the frame with the clear did not show.
    bench.show_anew(&shown[..1]);
    bench.send_all();
    bench.show(&shown);
    bench.send_all();
    bench.shows(&shown);
}

// The same pictures.

#[test]
fn a_frame_with_the_same_pictures_writes_nothing_about_them() {
    let mut bench = Bench::new();
    let (left, right) = (picture(10, 5, 900), picture(12, 5, 1000));
    let shown = [
        whole(&left, 0, 0),
        whole(&right, 30, 0),
        part(&right, (30, 8), (0, 1), (12, 4)),
    ];
    bench.show_and_send(&shown);
    let commands = bench.terminal.commands().len();
    bench.show(&shown);
    // In another order, from pictures cloned anew, and with other text.
    let mut other = shown.clone();
    other.reverse();
    bench.frame(|frame| {
        frame.pictures(&other)?;
        text(frame, "a status line")
    });
    assert_eq!(bench.terminal.commands().len(), commands);
    bench.shows(&shown);
}

// No pictures.

/// Everything a session does, with the bytes of it.
fn session(bench: &mut Bench) -> String {
    let diagram = picture(20, 10, 100_000);
    let mut bytes = String::new();
    for y in [3, 2, 2] {
        bytes += &bench.frame(|frame| {
            frame.put(0, 0, "text", &Style::default())?;
            frame.pictures(&[whole(&diagram, 4, y)])
        });
        bytes += &bench.send().0;
    }
    bytes += &bench.show_anew(&[whole(&diagram, 4, 3)]);
    bytes += &bench.send().0;
    bytes += &bench.show(&[]);
    bytes + &bench.restore()
}

#[test]
fn without_images_or_a_cell_size_not_one_byte_of_the_protocol_is_written() {
    // The same session where there are pictures, so that this says
    // something.
    let with = session(&mut Bench::new());
    assert!(!graphics(&with).is_empty(), "{with:?}");
    for (images, cell_size) in [
        (Images::None, None),
        (Images::None, Some(CELL)),
        (Images::Kitty, None),
    ] {
        let mut bench = Bench::new();
        bench.caps = caps(images, cell_size);
        let bytes = session(&mut bench);
        assert!(!bytes.contains("\x1b_"), "{images:?} {cell_size:?}");
        bench.show(&[whole(&picture(20, 10, 6000), 4, 3)]);
        assert_eq!(bench.send(), (String::new(), Next::Idle));
    }
}

#[test]
fn a_placement_is_that_of_its_picture_and_not_of_one_that_looks_the_same() {
    let mut bench = Bench::new();
    // Two pictures of the same bytes: one is shown and then the other.
    let (one, other) = (picture(10, 5, 900), picture(10, 5, 900));
    bench.show_and_send(&[whole(&one, 0, 0)]);
    bench.show_and_send(&[whole(&other, 0, 0)]);
    let both = [whole(&one, 0, 0), whole(&other, 20, 0)];
    bench.show(&both);
    assert_eq!(bench.terminal.shown(), expected(&both));
}
