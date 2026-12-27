//! Formulas within each other as deep as the library reads them fit the stack
//! of a job, also in a debug build. In a file of its own: a stack that is too
//! small ends the whole program.

#![cfg(feature = "pictures")]

use pathlamp_draw::{NotDrawn, formula_svg};

/// The stack of a thread that is given no other.
const STACK: usize = 2 * 1024 * 1024;

#[test]
fn chemistry_over_arrows_in_each_other_fits_the_stack() {
    let nested = |levels: usize| {
        let (open, close) = (r"\ce{->[".repeat(levels), "] }".repeat(levels));
        formula_svg(&format!("{open}x{close}"), true).map(|_| ())
    };
    let job = std::thread::Builder::new().stack_size(STACK);
    let answers = job.spawn(move || [30, 60].map(nested)).unwrap().join();
    assert_eq!(answers.unwrap(), [Ok(()), Err(NotDrawn::Invalid)]);
}
