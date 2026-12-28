//! What two hundred formulas add to the first frame of a document (markdown
//! 6, mathematics): next to nothing, on a terminal that shows them as
//! pictures too, since the frame waits for none of them.
//!
//! The bound is a ratio of two times of the same thread on the CPU, measured
//! in turns, so it holds on a slow or a loaded machine. A timing test, so its
//! file name ends in `_budget` and it runs alone in `cargo xtask ci`.

#![cfg(feature = "pictures")]

mod no_watch;

#[path = "../../../test-support/in_turns.rs"]
mod in_turns;
#[path = "../../../test-support/thread_time.rs"]
mod thread_time;

use std::path::Path;
use std::time::Duration;

use in_turns::in_turns;
use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, CellSize, Images, Overrides, detect};
use pathlamp_tui::{Client, EventLoop, Size, Viewing};
use thread_time::thread_time;

const FORMULAS: usize = 200;

/// The first frame on a terminal with pictures takes at most this many times
/// that on one without.
const BOUND: u32 = 3;

fn caps(pictures: bool) -> Caps {
    let plain = detect(&|_| None, &Overrides::default()).caps;
    if !pictures {
        return plain;
    }
    Caps {
        images: Images::Kitty,
        cell_size: Some(CellSize {
            width: 9,
            height: 17,
        }),
        ..plain
    }
}

/// The time to open the file at `path` and draw the first frame, on a
/// terminal with pictures or without.
fn first_frame(path: &Path, pictures: bool) -> Duration {
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    session.set_cache_dir(None);
    no_watch::unwatched(&mut session);
    let size = Size {
        width: 100,
        height: 40,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(caps(pictures)), size);
    let ((), took) = thread_time(|| {
        view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
        view.draw().unwrap();
    });
    let bytes = &view.front_end().redraws()[0].bytes;
    let text = String::from_utf8_lossy(bytes);
    assert!(text.contains("frac"), "the source is in the first frame");
    took
}

#[test]
fn the_first_frame_of_two_hundred_formulas_comes_as_soon_as_one_without() {
    let dir = tempfile::tempdir().unwrap();
    let one = |n: usize| format!("```math\n\\frac{{a_{{{n}}} + b}}{{c}}\n```\n\n");
    let text: String = (0..FORMULAS).map(one).collect();
    let path = dir.path().join("doc.md");
    std::fs::write(&path, text).unwrap();
    let round = || {
        let times = [true, false].map(|pictures| first_frame(&path, pictures));
        println!("with pictures {:?}, without {:?}", times[0], times[1]);
        times
    };
    let holds = |&[with, without]: &[Duration; 2]| with <= BOUND * without;
    if let Err([with, without]) = in_turns(3, round, holds) {
        panic!("{with:?}, more than {BOUND} times {without:?}");
    }
}
