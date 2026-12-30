//! JSON that is safe to write to a terminal.

/// The finished JSON text `json` with each [`is_unsafe`](crate::is_unsafe)
/// character written as a `\uXXXX` escape, one above U+FFFF as a surrogate
/// pair; a line feed or a tab between values stays. In a JSON text every
/// other such character is inside a string, so a JSON reader gets the same
/// value, and escaping twice is escaping once.
///
/// Not written yet: the text is returned as it is.
pub fn escape_json(json: &str) -> String {
    json.to_owned()
}
