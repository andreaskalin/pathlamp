//! A parser that panics on purpose, for the tests of what comes after.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

static ANY: AtomicBool = AtomicBool::new(false);
static MARKS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// From now on [`crate::parse`] panics where it calls the parser, on every
/// thread of the process, for each text with `mark` in it. For tests: a
/// mark that no other test uses leaves the others alone.
pub fn panic_on(mark: &str) {
    let mut marks = MARKS.lock().unwrap_or_else(PoisonError::into_inner);
    marks.push(mark.to_owned());
    ANY.store(true, Ordering::SeqCst);
}

/// Panics if a test asked for that on `text`.
pub(crate) fn check(text: &str) {
    if !ANY.load(Ordering::SeqCst) {
        return;
    }
    let forced = {
        let marks = MARKS.lock().unwrap_or_else(PoisonError::into_inner);
        marks.iter().any(|mark| text.contains(mark))
    };
    assert!(!forced, "the markdown parser panics on purpose");
}
