//! Writes that fail: the terminal takes a part of a frame or a turn and no
//! more. What comes next is read all the same, and in the end no picture
//! is left.

use std::time::Duration;

use pathlamp_term::pictures::{Next, Picture, Placement};
use pathlamp_term::{CellSize, Images};
use proptest::prelude::*;

use crate::bench::{Bench, expected, part, picture, picture_for, text, whole};

const MB: usize = 1024 * 1024;

fn set_cell(bench: &mut Bench, width: u16, height: u16) {
    bench.caps.cell_size = Some(CellSize { width, height });
    bench.terminal.set_cell((width.into(), height.into()));
}

/// The frame after a new font size is cut after `room` bytes; the next
/// frame's text must come, and nothing may be left at the end.
fn cut_after_a_new_cell_size(room: usize) -> (bool, Option<String>) {
    let mut bench = Bench::new();
    bench.show_and_send(&[whole(&picture(10, 5, 900), 0, 2)]);
    set_cell(&mut bench, 14, 28);
    bench.room = Some(room);
    let taken = bench
        .try_frame(|frame| {
            text(frame, "one")?;
            frame.pictures(&[])
        })
        .1
        .is_ok();
    bench.room = None;
    if taken {
        return (true, None);
    }
    bench.terminal.cut_off();
    let _ = bench.try_frame(|frame| {
        frame.put(0, 1, "two", &Default::default())?;
        frame.pictures(&[])
    });
    let row = bench.terminal.row(1);
    let bytes = bench.engine.restore();
    bench.terminal.feed(&bytes);
    let clean = bench.terminal.is_clean();
    if row != "two" || !clean {
        return (
            false,
            Some(format!(
                "cut after {room}: row {row:?}, clean {clean}, restore {:?}",
                String::from_utf8_lossy(&bytes)
            )),
        );
    }
    (false, None)
}

#[test]
fn a_cut_off_frame_after_a_new_cell_size_is_recovered_from() {
    let mut faults = Vec::new();
    for room in 0.. {
        let (all, fault) = cut_after_a_new_cell_size(room);
        faults.extend(fault);
        if all {
            break;
        }
    }
    assert!(
        faults.is_empty(),
        "{} cuts\n{}",
        faults.len(),
        faults.join("\n")
    );
}

/// The same for the deletion of what is too much for the store.
#[test]
fn a_cut_off_deletion_for_the_store_is_recovered_from() {
    let photo = picture(10, 5, 65 * MB);
    let mut faults = Vec::new();
    for room in [0usize, 5, 20, 27] {
        let mut bench = Bench::new();
        bench.show_and_send(&[whole(&photo, 0, 2)]);
        bench.show(&[]);
        bench.room = Some(room);
        assert!(bench.try_send().1.is_err());
        bench.room = None;
        bench.terminal.cut_off();
        let _ = bench.try_frame(|frame| frame.put(0, 1, "two", &Default::default()));
        let row = bench.terminal.row(1);
        let bytes = bench.engine.restore();
        bench.terminal.feed(&bytes);
        if row != "two" || !bench.terminal.is_clean() {
            faults.push(format!(
                "cut after {room}: row {row:?}, clean {}",
                bench.terminal.is_clean()
            ));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// Taking the terminal over again deletes the pictures, and the write
/// fails: what a normal end does then.
#[test]
fn pictures_whose_deletion_could_not_be_written_are_deleted_the_next_time() {
    let mut bench = Bench::new();
    bench.show_and_send(&[whole(&picture(10, 5, 900), 0, 2)]);
    for room in [0, 5, 20] {
        let mut taken = vec![0; room];
        let given_back = bench.engine.give_back(&mut taken.as_mut_slice());
        assert!(given_back.is_err());
        bench.terminal.feed(&taken);
        bench.terminal.cut_off();
    }
    let mut bytes = Vec::new();
    bench.engine.give_back(&mut bytes).unwrap();
    bench.terminal.feed(&bytes);
    assert!(bench.terminal.is_clean());
    assert_eq!(bench.restore(), "");
}

/// A turn fails, and the next one comes without a frame before it: it
/// sends the pictures anew, with cells of the same size, and numbers
/// their places on from where it was.
#[test]
fn a_turn_after_a_failed_one_sends_the_pictures_without_a_new_frame() {
    let mut bench = Bench::new();
    let shown = [
        whole(&picture(10, 5, 900), 0, 2),
        whole(&picture(10, 5, 901), 20, 2),
    ];
    bench.show_and_send(&shown[..1]);
    bench.show(&shown);
    bench.room = Some(10);
    assert!(bench.try_send().1.is_err());
    bench.room = None;
    bench.terminal.cut_off();
    let (bytes, next) = bench.try_send();
    assert_ne!(next.unwrap(), Next::Now);
    bench.shows(&shown);
    // The number 1 was given before, and 2 may have been.
    let bytes = String::from_utf8_lossy(&bytes);
    assert!(!bytes.contains(",p=1,"), "a number given twice");
}

#[derive(Debug, Clone)]
struct Part {
    picture: usize,
    at: (u16, u16),
    from: (u16, u16),
    size: (u16, u16),
}

#[derive(Debug, Clone)]
enum Step {
    Frame {
        clear: bool,
        list: Vec<Part>,
        cell: usize,
        images: bool,
        room: Option<usize>,
    },
    Send {
        nanos: u64,
        room: Option<usize>,
    },
    Pass(u64),
    Restore,
}

const CELLS: [(u16, u16); 4] = [(10, 20), (20, 20), (14, 28), (10, 20)];

fn a_part() -> impl Strategy<Value = Part> {
    (0..5usize, 0..12u16, 0..6u16).prop_flat_map(|(picture, l, t)| {
        (1..=12 - l, 1..=6 - t, 0..60u16, 0..18u16).prop_map(move |(c, r, x, y)| Part {
            picture,
            at: (x, y),
            from: (l, t),
            size: (c, r),
        })
    })
}

fn a_room() -> impl Strategy<Value = Option<usize>> {
    prop::option::weighted(0.15, prop_oneof![0..400usize, 0..30_000usize])
}

fn a_step() -> impl Strategy<Value = Step> {
    prop_oneof![
        5 => (prop::bool::weighted(0.1), prop::collection::vec(a_part(), 0..5),
              prop::sample::select(vec![0usize, 0, 0, 0, 1, 2]), prop::bool::weighted(0.93), a_room())
            .prop_map(|(clear, list, cell, images, room)| Step::Frame { clear, list, cell, images, room }),
        8 => (prop::sample::select(vec![0u64, 500, 5000]), a_room()).prop_map(|(nanos, room)| Step::Send { nanos, room }),
        1 => (0..150u64).prop_map(Step::Pass),
        1 => Just(Step::Restore),
    ]
}

fn can_show(p: &Placement, (w, h): (u16, u16)) -> bool {
    let (w, h) = (u32::from(w), u32::from(h));
    p.picture.width().is_multiple_of(w)
        && p.picture.height().is_multiple_of(h)
        && u32::from(p.part.x + p.part.cols) * w <= p.picture.width()
        && u32::from(p.part.y + p.part.rows) * h <= p.picture.height()
}

fn draw(bench: &mut Bench, n: usize, clear: bool, list: &[Placement]) -> bool {
    let line = format!("line {n}");
    let ok = bench
        .try_frame(|frame| {
            if clear {
                frame.clear()?;
            }
            text(frame, &line)?;
            frame.pictures(list)
        })
        .1
        .is_ok();
    if !ok {
        bench.terminal.cut_off();
    }
    ok
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(200))]

    /// As the property in [`crate::property`], with writes that fail, cells of
    /// other sizes, and terminals that stop having pictures.
    #[test]
    fn whatever_fails_the_next_frame_is_right(steps in prop::collection::vec(a_step(), 1..40)) {
        let mut pictures: Vec<Picture> = [500, 3000, 9000, 60_000].map(|l| picture(12, 6, l)).to_vec();
        pictures.push(picture_for(CellSize { width: 14, height: 28 }, 12, 6, 4000));
        let mut bench = Bench::new();
        let mut shown: Vec<Placement> = Vec::new();
        let mut n = 0;
        for step in steps {
            let mut settled = true;
            match step {
                Step::Frame { clear, list, cell, images, room } => {
                    n += 1;
                    let cell = CELLS[cell];
                    set_cell(&mut bench, cell.0, cell.1);
                    bench.caps.images = if images { Images::Kitty } else { Images::None };
                    let list: Vec<Placement> = list.iter().map(|p| part(&pictures[p.picture], p.at, p.from, p.size)).collect();
                    shown = list.iter().filter(|p| images && can_show(p, cell)).cloned().collect();
                    let mut unique: Vec<Placement> = Vec::new();
                    for p in shown.drain(..) { if !unique.contains(&p) { unique.push(p); } }
                    shown = unique;
                    bench.room = room;
                    if !draw(&mut bench, n, clear, &list) {
                        bench.room = None;
                        n += 1;
                        prop_assert!(draw(&mut bench, n, clear, &list));
                    }
                    bench.room = None;
                    prop_assert_eq!(bench.terminal.row(0), format!("line {n}"));
                }
                Step::Send { nanos, room } => {
                    bench.per_byte = Duration::from_nanos(nanos);
                    bench.room = room;
                    let mut result = bench.try_send().1;
                    bench.room = None;
                    if result.is_err() {
                        bench.terminal.cut_off();
                        result = bench.try_send().1;
                    }
                    settled = result.unwrap() != Next::Now;
                    bench.per_byte = Duration::ZERO;
                }
                Step::Pass(ms) => bench.pass(Duration::from_millis(ms)),
                Step::Restore => {
                    bench.restore();
                    prop_assert!(bench.terminal.is_clean());
                    shown.clear();
                }
            }
            prop_assert_eq!(bench.terminal.faults(), [] as [&str; 0]);
            let is = bench.terminal.shown();
            let mut should = expected(&shown);
            should.retain(|s| bench.terminal.has_fingerprint(s.picture));
            if settled { prop_assert_eq!(is, should); }
            else { prop_assert!(is.iter().all(|one| should.contains(one))); }
        }
        bench.send_all();
        prop_assert_eq!(bench.terminal.shown(), expected(&shown));
        bench.restore();
        prop_assert!(bench.terminal.is_clean());
    }
}
