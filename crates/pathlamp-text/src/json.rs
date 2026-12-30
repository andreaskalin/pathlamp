//! JSON that is safe to write to a terminal.

use std::fmt::Write;

use crate::is_unsafe;

/// The finished JSON text `json` with each [`is_unsafe`]
/// character written as a `\uXXXX` escape, one above U+FFFF as a surrogate
/// pair; a line feed or a tab between values stays. A carriage return
/// between values, which JSON allows and serde_json never writes, must not be
/// there: every other such character is inside a string then, so a JSON
/// reader gets the same value, and escaping twice is escaping once.
pub fn escape_json(json: &str) -> String {
    // Most lines are long and have nothing to escape: printable ASCII is
    // passed over first, and such a line is only copied.
    let escaped = |c: char| !matches!(c, ' '..='~' | '\n' | '\t') && is_unsafe(c);
    let Some(first) = json.find(escaped) else {
        return json.to_owned();
    };
    let mut out = String::with_capacity(json.len() + 16);
    out.push_str(&json[..first]);
    for c in json[first..].chars() {
        if escaped(c) {
            for unit in c.encode_utf16(&mut [0; 2]) {
                write!(out, "\\u{unit:04x}").expect("a String takes any text");
            }
        } else {
            out.push(c);
        }
    }
    out
}
