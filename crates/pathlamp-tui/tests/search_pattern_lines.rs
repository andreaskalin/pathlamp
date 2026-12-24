//! At `/` and in `search.start mode=regex`: a `{` that begins no
//! repetition is text, and a match stays within its line. The rules are
//! tested whole in `pathlamp-search`.

mod mouse_common;
mod mouse_select_common;
mod search_pattern_common;

use search_pattern_common::*;
use serde_json::json;

const TEXT: &str = "row one\nfoo\nbar\nfoo bar\nfn main() {}\nsay {x} now\n";

#[test]
fn search_start_with_a_regex_reads_a_brace_as_text_and_stays_in_the_line() {
    for (pattern, lines) in [
        ("{x}", &[6][..]),
        (r"foo\s+bar", &[4]),
        ("foo[^x]bar", &[4]),
    ] {
        let (mut view, _dir) = selecting_wide(TEXT, "a.txt");

        let started = dispatch(
            &mut view,
            "search.start",
            json!({ "pattern": pattern, "mode": "regex" }),
        );

        assert!(started.is_ok(), "{pattern}: {started:?}");
        assert_eq!(matched(&mut view), lines, "{pattern}");
    }
}

#[test]
fn a_pattern_at_the_prompt_reads_a_brace_as_text_and_stays_in_the_line() {
    for (pattern, lines) in [
        ("f. main() {", &[5][..]),
        ("s.y {x}", &[6]),
        (r"foo\s+bar", &[4]),
        ("foo[^x]bar", &[4]),
    ] {
        let (mut view, _dir) = selecting_wide(TEXT, "a.txt");
        key(&mut view, "/");
        typed(&mut view, pattern);

        assert_eq!(matched(&mut view), lines, "{pattern}");
        key(&mut view, "enter");
        assert!(prompt_is_closed(&mut view), "{pattern}");
        assert_eq!(line(&mut view), lines[0], "{pattern}");
    }
}
