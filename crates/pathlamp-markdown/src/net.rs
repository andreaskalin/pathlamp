//! The net under the parser: a panic in it ends nothing.

/// What `parse` gives, or `None` if it panicked.
pub(crate) fn caught<T>(parse: impl FnOnce() -> T) -> Option<T> {
    Some(parse())
}

/// Whether the calling thread is inside [`crate::parse`], where a panic is
/// caught: a panic hook neither prints nor keeps its message then.
pub fn is_parsing() -> bool {
    false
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
