//! The last line of a file that ends without a line break keeps its place
//! when text is added after it (release 2, reanchor-twin-below). The line
//! itself is unchanged; only its ending is new. Found by the review of
//! 2026-12-19: the text added ends with the same line, and the place went
//! to the new end.

use pathlamp_nav::re_anchor;
use pathlamp_text::TextStore;

/// The 1-based line `offset` of `old` is on in `new`.
fn line_in_new(old: &str, new: &str, offset: usize) -> usize {
    let (found, _) = re_anchor(
        &TextStore::from_bytes(old.as_bytes()),
        &TextStore::from_bytes(new.as_bytes()),
        &[],
        &[],
        offset,
    );
    new[..found].matches('\n').count() + 1
}

/// Every place of the last line of `old`, its end included, stays on its
/// line number in `old` followed by `added`.
fn the_last_line_stays(old: &str, added: &str) {
    assert!(!old.ends_with('\n'), "the premise: no final line break");
    let start = old.rfind('\n').map_or(0, |at| at + 1);
    let last = old[start..].trim_end_matches('\r');
    let new = format!("{old}{added}");
    assert!(
        new.ends_with(last),
        "the premise: {new:?} ends with the same line"
    );
    let line = old.matches('\n').count() + 1;
    for offset in start..=old.len() {
        assert_eq!(
            line_in_new(old, &new, offset),
            line,
            "offset {offset} of {old:?} in {new:?}"
        );
    }
}

#[test]
fn the_end_of_a_function_stays_when_one_like_it_is_appended() {
    let function = |name: &str| format!("function {name}() {{\n  {name}x();\n  return 1;\n}}");
    the_last_line_stays(&function("a"), &format!("\n\n{}", function("b")));
}

#[test]
fn the_last_line_of_a_log_stays_when_more_is_appended() {
    the_last_line_stays("start\nwork 1\ntick\nwork 2\ntick", "\nwork 3\ntick");
    the_last_line_stays("tick", "\ntick");
    the_last_line_stays("a\ntick\ntick", "\ntick\ntick");
}

#[test]
fn crlf_is_no_different() {
    the_last_line_stays("a\r\nwork 1\r\ntick", "\r\nwork 2\r\ntick");
}

#[test]
fn text_added_with_a_final_line_break_is_no_different() {
    let (old, new) = ("a\nwork 1\ntick", "a\nwork 1\ntick\nwork 2\ntick\n");
    assert_eq!(line_in_new(old, new, old.len() - 4), 3);
}

/// The other way: what was appended is taken away again.
#[test]
fn a_line_stays_when_what_follows_it_and_its_ending_are_removed() {
    let (old, new) = ("a\nwork 1\ntick\nwork 2\ntick", "a\nwork 1\ntick");
    let first = old.find("tick").unwrap();
    assert_eq!(line_in_new(old, new, first), 3);
}

/// A last line that got longer is another line; its place is still on it.
#[test]
fn a_last_line_that_grows_is_still_the_place() {
    let (old, new) = ("a\nb\ntic", "a\nb\ntick\nc\ntick");
    assert_eq!(line_in_new(old, new, old.len() - 3), 3);
}
