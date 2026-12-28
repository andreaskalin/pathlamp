//! The SVG of formulas within each other as deep as they are let be is painted
//! on far less than the stack of a job, also in a debug build. In a file of its own: a stack
//! that is too small ends the whole program.

#![cfg(feature = "pictures")]

mod bitmap_common;

use bitmap_common::{INK, WIDE, look};
use pathlamp_draw::{formula_bitmap, formula_svg};

/// A quarter of the stack of a thread that is given no other.
const STACK: usize = 512 * 1024;

/// What puts a group round what is in it.
const AROUND: [(&str, &str); 4] = [
    (r"\rotatebox{1}{", "}"),
    (r"\scalebox{0.99}{", "}"),
    (r"\reflectbox{", "}"),
    (r"\boxed{", "}"),
];

#[test]
fn whatever_is_in_each_other_is_painted_on_far_less_than_the_stack_of_a_job() {
    let deepest = || {
        let mut most = 0;
        for (open, close) in AROUND {
            let nested = |levels: usize| {
                let tex = format!("{}x{}", open.repeat(levels), close.repeat(levels));
                formula_svg(&tex, true)
            };
            let deepest = (1..=70).rev().find_map(|levels| nested(levels).ok());
            let set = deepest.unwrap_or_else(|| panic!("none is set: {open}"));
            most = most.max(set.svg.matches("</g>").count());
            formula_bitmap(&set, look((9, 17), INK), WIDE).unwrap();
        }
        most
    };
    let job = std::thread::Builder::new().stack_size(STACK);
    let groups = job.spawn(deepest).unwrap().join().unwrap();
    assert!(groups > 20, "the premise: {groups}");
}
