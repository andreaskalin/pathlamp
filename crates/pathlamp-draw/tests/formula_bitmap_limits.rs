//! What a formula's bitmap may be, whatever the terminal says of its cells and
//! however long the formula is, and that nothing is taken for one that is not
//! made (markdown 6, formula-bitmaps).
//!
//! Counts only, no times: the memory that the test's own thread has.

#![cfg(feature = "pictures")]

mod bitmap_common;

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use bitmap_common::{INK, WIDE, bitmap, look, made, pixels, set, set_in_line, size_in};
use pathlamp_draw::{MAX_BITMAP_SIDE, NotDrawn, formula_bitmap, formula_line_bitmap};
use proptest::prelude::*;

/// A global allocator that knows, per thread, the bytes there are and the most
/// there were.
struct Counting;

thread_local! {
    static NOW: Cell<isize> = const { Cell::new(0) };
    static MOST: Cell<isize> = const { Cell::new(0) };
}

fn count(bytes: isize) {
    let _ = NOW.try_with(|now| {
        now.set(now.get() + bytes);
        let _ = MOST.try_with(|most| most.set(most.get().max(now.get())));
    });
}

// SAFETY: every call is passed to `System` unchanged; the counters are
// const-initialised thread locals without a destructor, which neither
// allocate nor panic (`try_with`).
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count(layout.size() as isize);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        count(-(layout.size() as isize));
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        count(layout.size() as isize);
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        count(new_size as isize - layout.size() as isize);
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// The most bytes that `f` had at once, and what it gives.
fn most<T>(f: impl FnOnce() -> T) -> (isize, T) {
    let before = NOW.get();
    MOST.set(before);
    let given = f();
    (MOST.get() - before, given)
}

const SIDE: usize = MAX_BITMAP_SIDE as usize;

/// Far more than a formula takes that is not painted, far less than a bitmap
/// over the limit.
const LITTLE: isize = 2 << 20;

#[test]
fn a_formula_over_the_limit_is_too_large_at_any_width_and_takes_no_memory() {
    // The limit is 109 em of these cells, and twice that at half the size.
    for tex in [
        r"\rule{300em}{1em}",
        r"\rule{1em}{300em}",
        r"\rule{900em}{900em}",
        r"x\hspace{500em}x",
    ] {
        let set = set(tex);
        for cols in [0, 1, 10, 100, 205, 300, 1_000, usize::MAX] {
            let (bytes, given) = most(|| formula_bitmap(&set, look((20, 40), INK), cols));
            assert_eq!(given, Err(NotDrawn::TooLarge), "{tex} in {cols} columns");
            assert!(bytes < LITTLE, "{bytes} bytes: {tex} in {cols} columns");
        }
    }
}

/// No picture of whole cells is within the limit.
#[test]
fn a_cell_over_the_limit_is_refused_and_takes_no_memory() {
    let set = set("x + y");
    for cell in [
        (u16::MAX, u16::MAX),
        (u16::MAX, 17),
        (9, u16::MAX),
        (4_097, 40),
        (20, 4_097),
    ] {
        let (bytes, given) = most(|| formula_bitmap(&set, look(cell, INK), 80));
        assert_eq!(given, Err(NotDrawn::TooLarge), "{cell:?}");
        assert!(bytes < LITTLE, "{bytes} bytes: {cell:?}");
    }
}

/// The counting itself: a bitmap that is made has its pixels in memory.
#[test]
fn a_formula_just_within_the_limit_is_made() {
    let set = set(r"\rule{105em}{1em}");
    let (bytes, given) = most(|| formula_bitmap(&set, look((20, 40), INK), WIDE));
    let given = given.unwrap();
    let (width, height) = size_in(&given, (20, 40));
    assert!((3_900..=SIDE).contains(&width), "{width}");
    assert!(bytes > (width * height) as isize, "{bytes} bytes");
}

/// 8 to 64 pixels an em, in cells of any size that has room for one.
#[test]
fn letters_are_of_8_to_64_pixels_whatever_the_cell() {
    for (cell, em) in [
        ((1, 1), 8.0),
        ((1, 17), 15.98),
        ((9, 1), 8.0),
        ((3, 5), 8.0),
        ((4, 10), 9.4),
        ((30, 60), 56.4),
        ((40, 70), 64.0),
        ((100, 200), 64.0),
        ((4_096, 20), 18.8),
        ((9, 4_096), 64.0),
    ] {
        let pixels = pixels(r"\rule{4em}{3em}", cell, WIDE);
        assert!(pixels.width <= SIDE && pixels.height <= SIDE, "{cell:?}");
        let ink = pixels.ink().unwrap();
        for (found, right) in [(ink.width(), 4.0 * em), (ink.height(), 3.0 * em)] {
            // An em of 15.98 or 56.4 may be made a whole number.
            let off = (found as f64 - right).abs();
            assert!(off <= 1.0 + right * 0.03, "{found}, not {right}: {cell:?}");
        }
    }
}

/// `pathlamp-term` gives no such cell, but nothing says so to this crate.
#[test]
fn a_cell_of_no_size_ends_nothing() {
    for cell in [(0, 0), (0, 17), (9, 0), (0, u16::MAX), (u16::MAX, 0)] {
        for cols in [0, 1, 80, usize::MAX] {
            let (bytes, given) = most(|| made(r"\frac{a}{b}", cell, cols));
            assert!(bytes < 16 * LITTLE, "{bytes} bytes: {cell:?}");
            let Ok(given) = given else { continue };
            let size = bitmap_common::png_pixels::size(&given.png).unwrap();
            assert!(size.0 <= SIDE && size.1 <= SIDE, "{size:?}: {cell:?}");
        }
    }
    // A picture that has a cell of one pixel is made.
    bitmap("x", (1, 1), WIDE);
}

/// It is made no smaller to fit: only the height of the row does that.
#[test]
fn a_formula_in_a_line_over_the_limit_is_too_large_and_takes_no_memory() {
    // The limit is 109 em of these cells.
    for tex in [
        r"\rule{115em}{0.5em}",
        r"\rule{900em}{0.5em}",
        r"x\hspace{500em}x",
    ] {
        let set = set_in_line(tex);
        let (bytes, given) = most(|| formula_line_bitmap(&set, look((20, 40), INK)));
        assert_eq!(given, Err(NotDrawn::TooLarge), "{tex}");
        assert!(bytes < LITTLE, "{bytes} bytes: {tex}");
    }
    let set = set_in_line(r"\rule{105em}{0.5em}");
    let given = formula_line_bitmap(&set, look((20, 40), INK)).unwrap();
    let (width, _) = size_in(&given, (20, 40));
    assert!((3_900..=SIDE).contains(&width), "{width}");
}

/// One of no size too.
#[test]
fn no_cell_makes_a_picture_in_a_line_over_the_limit_or_ends_anything() {
    let set = set_in_line("x + y");
    for cell in [
        (u16::MAX, u16::MAX),
        (u16::MAX, 17),
        (9, u16::MAX),
        (4_097, 40),
        (20, 4_097),
    ] {
        let (bytes, given) = most(|| formula_line_bitmap(&set, look(cell, INK)));
        assert_eq!(given, Err(NotDrawn::TooLarge), "{cell:?}");
        assert!(bytes < LITTLE, "{bytes} bytes: {cell:?}");
    }
    for cell in [(0, 0), (0, 17), (9, 0), (0, u16::MAX), (u16::MAX, 0)] {
        let (bytes, given) = most(|| formula_line_bitmap(&set, look(cell, INK)));
        assert!(given.is_err(), "{cell:?}");
        assert!(bytes < LITTLE, "{bytes} bytes: {cell:?}");
    }
    // Letters have 8 pixels at the least, which such a row has no room for.
    for cell in [(1, 1), (4, 4)] {
        let given = formula_line_bitmap(&set, look(cell, INK));
        assert_eq!(given, Err(NotDrawn::TooTall), "{cell:?}");
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// A picture that is made fits its columns and the limit; one that is
    /// refused for its columns fits those it needs; one that is too large is
    /// so at every width.
    #[test]
    fn every_answer_keeps_its_word(
        long in 1u32..400,
        short in 1u32..4,
        upright: bool,
        cell in (1u16..40, 1u16..80),
        cols in 1usize..500,
        other in 0usize..5_000,
    ) {
        let (wide, high) = if upright { (short, long) } else { (long, short) };
        let set = set(&format!(r"\rule{{{wide}em}}{{{high}em}}"));
        let at = |cols| formula_bitmap(&set, look(cell, INK), cols);
        let fits = |cols: usize| {
            let made = at(cols);
            let made = made.unwrap_or_else(|why| panic!("{why:?} in {cols} columns"));
            let size = size_in(&made, cell);
            assert!(usize::from(made.cols) <= cols, "{} of {cols}", made.cols);
            assert!(size.0 <= SIDE && size.1 <= SIDE, "{size:?}");
        };
        match at(cols) {
            Ok(_) => fits(cols),
            Err(NotDrawn::TooNarrow { needs }) => {
                prop_assert!(needs > cols, "{needs} for {cols}");
                fits(needs);
            }
            Err(NotDrawn::TooLarge) => {
                prop_assert_eq!(at(other), Err(NotDrawn::TooLarge), "in {} columns", other);
            }
            Err(why) => prop_assert!(false, "{why:?}"),
        }
    }
}
