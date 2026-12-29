//! The net under the libraries of formulas and images: a panic in one ends
//! nothing.

use std::cell::Cell;
#[cfg(feature = "pictures")]
use std::panic::{AssertUnwindSafe, catch_unwind};

thread_local! {
    static DRAWING: Cell<bool> = const { Cell::new(false) };
}

/// What `draw` gives, or `None` if it panicked.
///
/// It is safe to go on after that (`AssertUnwindSafe`): what a library writes
/// to is made in `draw` and dropped by the unwinding, and what it is lent
/// never changes. The one thing that outlives it is [`DRAWING`], which is set
/// back here.
#[cfg(feature = "pictures")]
pub(crate) fn caught<T>(draw: impl FnOnce() -> T) -> Option<T> {
    let around = DRAWING.replace(true);
    let drawn = catch_unwind(AssertUnwindSafe(draw));
    DRAWING.set(around);
    drawn.ok()
}

/// Whether the calling thread is inside a library that draws a formula or
/// reads an image, where
/// a panic is caught: a panic hook neither prints nor keeps its message then.
pub fn is_drawing() -> bool {
    DRAWING.get()
}
