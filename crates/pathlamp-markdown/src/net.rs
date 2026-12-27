//! The net under the parser: a panic in it ends nothing.

use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind};

thread_local! {
    static PARSING: Cell<bool> = const { Cell::new(false) };
}

/// What `parse` gives, or `None` if it panicked.
///
/// It is safe to go on after that (`AssertUnwindSafe`): what a parse writes
/// to is made in it and dropped by the unwinding, comrak's arena and tree
/// too. comrak keeps nothing from one text to the next, and the text, which
/// is shared, never changes. The one thing that outlives it is [`PARSING`],
/// which is set back here.
pub(crate) fn caught<T>(parse: impl FnOnce() -> T) -> Option<T> {
    let around = PARSING.replace(true);
    let parsed = catch_unwind(AssertUnwindSafe(parse));
    PARSING.set(around);
    parsed.ok()
}

/// Whether the calling thread is inside [`crate::parse`], where a panic is
/// caught: a panic hook neither prints nor keeps its message then.
pub fn is_parsing() -> bool {
    PARSING.get()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_parse_within_another_leaves_that_one_parsing_also_after_a_panic() {
        let outer = caught(|| {
            assert_eq!(caught(is_parsing), Some(true));
            let within = is_parsing();
            let inner = caught(|| panic!("the inner parse panics"));
            (within, inner, is_parsing())
        });
        assert_eq!(outer, Some((true, None::<()>, true)));
        assert!(!is_parsing());
    }
}
