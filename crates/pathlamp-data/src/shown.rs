//! The rows of a plan as text.

use std::ops::Range;

use crate::Plan;

/// The rows of the text as the view shows them at an unlimited width,
/// cut to `range`, one per line.
pub fn shown(_text: &str, _plan: &Plan, _range: Range<usize>) -> String {
    String::new()
}
