//! A library that panics on purpose, for the tests of what comes after.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

static ANY: AtomicBool = AtomicBool::new(false);
static MARKS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// From now on what draws a formula or reads an image panics where it calls a
/// library, on every thread of the process: [`crate::formula_svg`] for each
/// TeX with `mark` in it, [`crate::formula_bitmap`] for each SVG, and
/// [`crate::image_bitmap`] for each file. For tests: a mark that no other test
/// uses leaves the others alone.
pub fn panic_on(mark: &str) {
    let mut marks = MARKS.lock().unwrap_or_else(PoisonError::into_inner);
    marks.push(mark.to_owned());
    ANY.store(true, Ordering::SeqCst);
}

/// Panics if a test asked for that on `text`.
#[cfg(feature = "pictures")]
pub(crate) fn check(text: &str) {
    if !ANY.load(Ordering::SeqCst) {
        return;
    }
    let forced = {
        let marks = MARKS.lock().unwrap_or_else(PoisonError::into_inner);
        marks.iter().any(|mark| text.contains(mark))
    };
    assert!(!forced, "the library of formulas panics on purpose");
}

/// The same on the bytes of a file.
#[cfg(feature = "pictures")]
pub(crate) fn check_file(bytes: &[u8]) {
    if !ANY.load(Ordering::SeqCst) {
        return;
    }
    let forced = {
        let marks = MARKS.lock().unwrap_or_else(PoisonError::into_inner);
        marks.iter().any(|mark| {
            let mut parts = bytes.windows(mark.len().max(1));
            parts.any(|part| part == mark.as_bytes())
        })
    };
    assert!(!forced, "the decoder of images panics on purpose");
}
