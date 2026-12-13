//! A user command's standard output: each `commands` line a command
//! string or a JSON-RPC request, checked as a socket request is; a
//! `status` message trimmed and capped; `foreground` output ignored.

use pathlamp_command::MAX_REQUEST_LINE;
use pathlamp_ext::output::{Line, Parsed, STATUS_LIMIT, cut, handling, lines, status};
use pathlamp_ext::{Mode, Stdout};
use serde_json::{Value, json};

fn command(method: &str, params: Value) -> Parsed {
    Parsed::Command {
        method: method.to_owned(),
        params,
    }
}

fn request(method: &str, params: Value) -> Parsed {
    Parsed::Request {
        method: method.to_owned(),
        params,
    }
}

fn parsed(stdout: &str) -> Vec<(usize, Parsed)> {
    lines(stdout, false)
        .into_iter()
        .map(|line| (line.number, line.parsed))
        .collect()
}

fn why(parsed: &Parsed) -> &str {
    match parsed {
        Parsed::Invalid(why) => why,
        other => panic!("not invalid: {other:?}"),
    }
}

#[test]
fn each_command_string_line_is_a_command_in_order() {
    assert_eq!(
        lines("nav.goto line=3\nnav.goto line=7 col=2\n", false),
        [
            Line {
                number: 1,
                text: "nav.goto line=3".to_owned(),
                parsed: command("nav.goto", json!({"line": 3})),
            },
            Line {
                number: 2,
                text: "nav.goto line=7 col=2".to_owned(),
                parsed: command("nav.goto", json!({"line": 7, "col": 2})),
            },
        ]
    );
}

#[test]
fn blank_lines_are_skipped_but_counted_and_line_endings_dropped() {
    assert_eq!(
        parsed("\nnav.back\r\n   \n\t\nnav.forward"),
        [
            (2, command("nav.back", json!({}))),
            (5, command("nav.forward", json!({}))),
        ]
    );
    assert_eq!(parsed(""), []);
    assert_eq!(parsed("\n\n"), []);
}

#[test]
fn a_json_rpc_request_object_is_a_request_and_its_id_is_dropped() {
    assert_eq!(
        parsed(
            "{\"jsonrpc\":\"2.0\",\"id\":7,\"method\":\"nav.goto\",\"params\":{\"line\":3}}\n\
             {\"jsonrpc\":\"2.0\",\"method\":\"nav.back\"}\n"
        ),
        [
            (1, request("nav.goto", json!({"line": 3}))),
            (2, request("nav.back", Value::Null)),
        ]
    );
}

#[test]
fn a_line_that_is_neither_is_invalid_with_why_and_the_rest_still_parse() {
    let parsed = parsed("nav.back\nthis is not a command\nnav.forward\n");
    assert_eq!(parsed[0], (1, command("nav.back", json!({}))));
    assert_eq!(parsed[1].0, 2);
    assert!(why(&parsed[1].1).contains("method"), "{:?}", parsed[1].1);
    assert_eq!(parsed[2], (3, command("nav.forward", json!({}))));
}

#[test]
fn a_json_line_must_be_one_valid_request_object() {
    for (line, expected) in [
        ("{\"jsonrpc\":\"2.0\",\"method\":", "JSON"),
        ("{\"method\":\"nav.back\"}", "jsonrpc"),
        ("{\"jsonrpc\":\"1.0\",\"method\":\"nav.back\"}", "jsonrpc"),
        ("{\"jsonrpc\":\"2.0\",\"method\":3}", "method"),
        ("{\"jsonrpc\":\"2.0\"}", "method"),
        ("[{\"jsonrpc\":\"2.0\",\"method\":\"nav.back\"}]", "batch"),
        ("[]", "batch"),
    ] {
        let parsed = parsed(line);
        assert_eq!(parsed.len(), 1, "{line}");
        let why = why(&parsed[0].1);
        assert!(why.contains(expected), "{line}: {why}");
    }
}

#[test]
fn a_line_longer_than_a_request_line_is_invalid() {
    let long = format!("nav.goto path={}", "a".repeat(MAX_REQUEST_LINE));
    let parsed = parsed(&format!("{long}\nnav.back\n"));
    assert_eq!(parsed.len(), 2);
    assert!(why(&parsed[0].1).contains("bytes"), "{:?}", parsed[0].1);
    assert_eq!(parsed[1], (2, command("nav.back", json!({}))));
}

#[test]
fn the_last_line_of_a_cut_output_is_invalid_unless_it_ended() {
    let cut_off = lines("nav.back\nnav.goto line=12", true);
    assert_eq!(cut_off[0].parsed, command("nav.back", json!({})));
    assert!(why(&cut_off[1].parsed).contains("cut"), "{cut_off:?}");
    let ended = lines("nav.back\nnav.goto line=12\n", true);
    assert_eq!(ended[1].parsed, command("nav.goto", json!({"line": 12})));
}

#[test]
fn a_status_is_the_output_trimmed() {
    assert_eq!(status("  128 words\n"), "128 words");
    assert_eq!(status("\n\n"), "");
    assert_eq!(status("two\nlines\n"), "two\nlines");
}

#[test]
fn a_status_keeps_its_first_four_kibibytes_on_a_character_boundary() {
    assert_eq!(STATUS_LIMIT, 4096);
    let long = "x".repeat(STATUS_LIMIT + 10);
    assert_eq!(status(&long).len(), STATUS_LIMIT);
    // `é` is two bytes: the one that would straddle the limit is left out.
    let wide = format!("x{}", "é".repeat(STATUS_LIMIT));
    let kept = status(&wide);
    assert_eq!(kept.len(), STATUS_LIMIT - 1);
    assert!(wide.starts_with(&kept));
}

#[test]
fn cut_keeps_whole_characters() {
    assert_eq!(cut("héllo", 2), "h");
    assert_eq!(cut("héllo", 3), "hé");
    assert_eq!(cut("héllo", 100), "héllo");
    assert_eq!(cut("", 0), "");
}

#[test]
fn a_foreground_command_s_output_is_ignored_whatever_is_declared() {
    for stdout in [Stdout::Commands, Stdout::Status, Stdout::Ignore] {
        assert_eq!(handling(Mode::Foreground, stdout), Stdout::Ignore);
        assert_eq!(handling(Mode::Async, stdout), stdout);
        assert_eq!(handling(Mode::Filter, stdout), stdout);
    }
}

#[test]
fn a_line_of_exactly_the_request_limit_is_accepted_and_one_byte_more_is_not() {
    let prefix = "nav.goto path=";
    let exact = format!("{prefix}{}", "a".repeat(MAX_REQUEST_LINE - prefix.len()));
    assert_eq!(exact.len(), MAX_REQUEST_LINE);
    let over = format!("{exact}a");
    let parsed = parsed(&format!("{exact}\n{over}\n"));
    assert_eq!(parsed.len(), 2);
    assert!(
        matches!(parsed[0].1, Parsed::Command { .. }),
        "{:?}",
        parsed[0].1
    );
    assert!(why(&parsed[1].1).contains("bytes"), "{:?}", parsed[1].1);
}
