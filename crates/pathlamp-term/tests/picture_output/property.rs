//! After any sequence of frames, clears, turns of sending and restores,
//! the terminal shows what the last frame showed of the pictures that
//! have been sent, and nothing after a restore.

use std::time::Duration;

use pathlamp_term::pictures::{Next, Picture, Placement};
use proptest::prelude::*;

use crate::bench::{Bench, expected, part, picture, text};
use crate::terminal::Shown;

/// The size in cells of every picture.
const COLS: u16 = 12;
const ROWS: u16 = 6;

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
        text: Option<String>,
        /// None: the frame gives no list.
        shown: Option<Vec<Part>>,
    },
    /// The pictures of the frame before, all moved.
    Scroll(u16),
    /// A turn, to a terminal that takes this long for a byte.
    Send(Duration),
    Pass(Duration),
    Restore,
}

fn any_part() -> impl Strategy<Value = Part> {
    (0..4usize, 0..COLS, 0..ROWS).prop_flat_map(|(picture, left, top)| {
        (1..=COLS - left, 1..=ROWS - top, 0..60u16, 0..18u16).prop_map(move |(cols, rows, x, y)| {
            Part {
                picture,
                at: (x, y),
                from: (left, top),
                size: (cols, rows),
            }
        })
    })
}

fn any_step() -> impl Strategy<Value = Step> {
    let frame = (
        prop::bool::weighted(0.15),
        prop::option::of("[a-z]{1,8}"),
        prop::option::weighted(0.9, prop::collection::vec(any_part(), 0..4)),
    )
        .prop_map(|(clear, text, shown)| Step::Frame { clear, text, shown });
    prop_oneof![
        4 => frame,
        2 => (0..18u16).prop_map(Step::Scroll),
        8 => prop::sample::select(vec![0, 500, 5000])
            .prop_map(|nanos| Step::Send(Duration::from_nanos(nanos))),
        1 => (0..150u64).prop_map(|millis| Step::Pass(Duration::from_millis(millis))),
        1 => Just(Step::Restore),
    ]
}

/// From one chunk to several turns.
fn pictures() -> Vec<Picture> {
    [500, 3000, 9000, 150_000]
        .map(|length| picture(COLS, ROWS, length))
        .to_vec()
}

/// The placements of `parts`, without the same one twice.
fn placements(pictures: &[Picture], parts: &[Part]) -> Vec<Placement> {
    let mut placements: Vec<Placement> = Vec::new();
    for p in parts {
        let placement = part(&pictures[p.picture], p.at, p.from, p.size);
        if !placements.contains(&placement) {
            placements.push(placement);
        }
    }
    placements
}

/// Those of `shown` whose picture the terminal has.
fn sent(bench: &Bench, shown: &[Placement]) -> Vec<Shown> {
    let mut sent = expected(shown);
    sent.retain(|shown| bench.terminal.has_fingerprint(shown.picture));
    sent
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(200))]

    #[test]
    fn the_terminal_shows_the_last_frame_and_nothing_after_a_restore(
        steps in prop::collection::vec(any_step(), 1..30),
    ) {
        let pictures = pictures();
        let mut bench = Bench::new();
        let mut shown: Vec<Placement> = Vec::new();
        for step in steps {
            // A picture whole at the end of a turn may be placed in the
            // next, if that is wanted at once.
            let mut settled = true;
            match step {
                Step::Frame { clear, text: line, shown: parts } => {
                    shown = placements(&pictures, parts.as_deref().unwrap_or_default());
                    bench.frame(|frame| {
                        if clear {
                            frame.clear()?;
                        }
                        if let Some(line) = &line {
                            text(frame, line)?;
                        }
                        match parts {
                            Some(_) => frame.pictures(&shown),
                            None => Ok(()),
                        }
                    });
                }
                Step::Scroll(y) => {
                    for placement in &mut shown {
                        placement.y = (placement.y + y) % 18;
                    }
                    // Two may have come to the same place.
                    let mut unique: Vec<Placement> = Vec::new();
                    for placement in shown.drain(..) {
                        if !unique.contains(&placement) {
                            unique.push(placement);
                        }
                    }
                    shown = unique;
                    bench.show(&shown);
                }
                Step::Send(per_byte) => {
                    bench.per_byte = per_byte;
                    settled = bench.send().1 != Next::Now;
                    bench.per_byte = Duration::ZERO;
                }
                Step::Pass(time) => bench.pass(time),
                Step::Restore => {
                    bench.restore();
                    prop_assert!(bench.terminal.is_clean());
                    shown.clear();
                }
            }
            let (is, should) = (bench.terminal.shown(), sent(&bench, &shown));
            if settled {
                prop_assert_eq!(is, should);
            } else {
                prop_assert!(is.iter().all(|one| should.contains(one)));
            }
        }
        bench.send_all();
        prop_assert_eq!(bench.terminal.shown(), expected(&shown));
        bench.restore();
        prop_assert!(bench.terminal.is_clean());
    }
}
