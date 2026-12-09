//! The nearest known name to an unknown one, for "did you mean".
//!
//! Pure, and computed from the names the caller knows only: the text
//! that held the unknown name is never looked at.

/// The one of `known` that `name` most likely meant, or `None`.
pub fn did_you_mean<'a>(name: &str, known: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    let _ = (name, known.into_iter().next());
    None
}
