//! What `tests/hyperlink.rs` leaves open about hyperlinks: how a link
//! target becomes a candidate URI (`hyperlink::candidate`), and the
//! details of the wire form every URI is given before it is written.
//!
//! * A target with a scheme is a candidate as it stands; whether it may
//!   be a hyperlink is decided when it is written.
//! * Any other target is a path: percent-decoded as `fs.resolve` decodes
//!   it, its `#fragment` dropped, joined to the document's directory,
//!   and made a `file://HOST/PATH` URI. A target that names no file (an
//!   anchor, a network-path reference, the empty string) and a path that
//!   cannot be made absolute are no candidate.
//! * On the wire the scheme is in lower case, `http`, `https` and `file`
//!   are followed by `//` and something more, a `%` that does not start
//!   an escape is `%25`, and the limit of `MAX_URI_BYTES` is on the
//!   encoded URI.

use std::path::Path;

use pathlamp_term::hyperlink::{MAX_URI_BYTES, candidate, hostname};
use pathlamp_term::{Caps, Overrides, detect, sgr};
use pathlamp_theme::Style;

fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            osc8: Some(true),
            ..Overrides::default()
        },
    )
    .caps
}

/// The line of one unstyled run `text` linked to `uri`.
fn linked(uri: &str) -> String {
    sgr::line_linked(&[("text", Style::default(), Some(uri))], &caps())
}

fn in_docs(target: &str) -> Option<String> {
    candidate(target, Path::new("/home/u/my docs"), "box")
}

#[test]
fn a_target_with_a_scheme_is_a_candidate_as_it_stands() {
    for target in [
        "https://example.com/x?a=b#c",
        "mailto:me@example.com",
        "javascript:alert(1)",
        "file:///etc/hosts",
    ] {
        assert_eq!(in_docs(target).as_deref(), Some(target));
    }
}

#[test]
fn a_relative_path_is_a_file_uri_under_the_directory_of_the_document() {
    assert_eq!(
        in_docs("notes/\u{e5} b.md").as_deref(),
        Some("file://box/home/u/my%20docs/notes/%C3%A5%20b.md")
    );
}

#[test]
fn an_absolute_path_is_a_file_uri_of_its_own() {
    assert_eq!(
        in_docs("/srv/x y.md").as_deref(),
        Some("file://box/srv/x%20y.md")
    );
}

#[test]
fn a_percent_escape_in_a_path_is_decoded_before_it_is_encoded() {
    assert_eq!(
        in_docs("notes/a%20b.md").as_deref(),
        Some("file://box/home/u/my%20docs/notes/a%20b.md")
    );
    // Not UTF-8 once decoded: the path is the target as written.
    assert_eq!(
        in_docs("a%FFb.md").as_deref(),
        Some("file://box/home/u/my%20docs/a%25FFb.md")
    );
}

#[test]
fn the_fragment_of_a_path_is_dropped() {
    assert_eq!(
        in_docs("notes/a.md#section").as_deref(),
        Some("file://box/home/u/my%20docs/notes/a.md")
    );
}

#[test]
fn a_leading_dot_is_dropped_and_dot_dot_is_kept() {
    assert_eq!(
        in_docs("./a.md").as_deref(),
        Some("file://box/home/u/my%20docs/a.md")
    );
    assert_eq!(
        in_docs("../a.md").as_deref(),
        Some("file://box/home/u/my%20docs/../a.md")
    );
}

#[test]
fn a_colon_after_something_that_is_no_scheme_is_part_of_a_path() {
    // A scheme starts with a letter and has letters, digits, `+`, `-`
    // and `.` only: none of these has one.
    for (target, path) in [
        ("notes/a:b.md", "notes/a%3Ab.md"),
        ("1http://x", "1http%3A/x"),
        ("ht tp://x", "ht%20tp%3A/x"),
        (":x", "%3Ax"),
        ("-a:b", "-a%3Ab"),
        ("a_b:c", "a_b%3Ac"),
    ] {
        assert_eq!(
            in_docs(target),
            Some(format!("file://box/home/u/my%20docs/{path}")),
            "{target:?}"
        );
    }
}

#[test]
fn a_drive_letter_and_a_name_with_a_line_number_read_as_a_scheme() {
    // Both have the form of a scheme and so stand as they are; neither
    // is one a hyperlink may have, so they are written as plain text.
    for target in ["C:\\path\\a.md", "file.md:12", "a+b-c.d:e"] {
        assert_eq!(in_docs(target).as_deref(), Some(target));
        assert_eq!(linked(target), "text", "{target:?}");
    }
}

#[test]
fn a_target_that_names_no_file_is_no_candidate() {
    for target in ["", "#section", "//example.com/x"] {
        assert_eq!(in_docs(target), None, "{target:?}");
    }
}

#[test]
fn a_relative_path_without_an_absolute_directory_is_no_candidate() {
    assert_eq!(candidate("a.md", Path::new("docs"), "box"), None);
    assert_eq!(candidate("a.md", Path::new(""), "box"), None);
}

#[test]
fn the_host_name_is_the_platform_s_and_does_not_change() {
    assert_eq!(hostname(), pathlamp_platform::host::hostname());
    assert!(std::ptr::eq(hostname(), hostname()));
}

#[test]
fn the_scheme_is_written_in_lower_case() {
    assert_eq!(
        linked("HTTPS://Example.com/X"),
        "\x1b]8;;https://Example.com/X\x1b\\text\x1b]8;;\x1b\\"
    );
    assert_eq!(
        linked("MailTo:Me@example.com"),
        "\x1b]8;;mailto:Me@example.com\x1b\\text\x1b]8;;\x1b\\"
    );
}

#[test]
fn a_hierarchical_scheme_without_an_authority_is_plain_text() {
    for uri in [
        "https:example.com",
        "http:/example.com",
        "file:/etc/hosts",
        "https://",
        "http://",
        "file://",
        "mailto:",
    ] {
        assert_eq!(linked(uri), "text", "{uri:?}");
    }
}

#[test]
fn a_percent_sign_that_starts_no_escape_is_encoded() {
    assert!(linked("https://e.com/100%").contains(";;https://e.com/100%25\x1b\\"));
    assert!(linked("https://e.com/%zz%4").contains(";;https://e.com/%25zz%254\x1b\\"));
    assert!(linked("https://e.com/%c3%A5").contains(";;https://e.com/%c3%A5\x1b\\"));
}

#[test]
fn the_length_limit_is_on_the_encoded_uri() {
    let prefix = "https://e.com/";
    let at = format!("{prefix}{}", "a".repeat(MAX_URI_BYTES - prefix.len()));
    assert_eq!(at.len(), MAX_URI_BYTES);
    assert!(linked(&at).contains(&format!("\x1b]8;;{at}\x1b\\")));
    let over = format!("{at}a");
    assert_eq!(linked(&over), "text");
    // 300 characters, 600 bytes, 1800 bytes encoded: over with the prefix
    // only once encoded twice as long.
    let short = format!("{prefix}{}", "\u{e5}".repeat(300));
    assert!(linked(&short).contains("\x1b]8;;https://e.com/%C3%A5"));
    let long = format!("{prefix}{}", "\u{e5}".repeat(340));
    assert!(long.len() < MAX_URI_BYTES);
    assert_eq!(linked(&long), "text");
}

#[test]
fn a_styled_link_has_its_hyperlink_inside_its_style() {
    let bold = Style {
        bold: true,
        ..Style::default()
    };
    let out = sgr::line_linked(&[("docs", bold, Some("https://e.com/"))], &caps());
    assert_eq!(
        out,
        "\x1b[1m\x1b]8;;https://e.com/\x1b\\docs\x1b]8;;\x1b\\\x1b[0m"
    );
}

#[test]
fn an_escaped_hash_sign_is_part_of_the_name() {
    assert_eq!(
        in_docs("c%23/a.md#my%23part").as_deref(),
        Some("file://box/home/u/my%20docs/c%23/a.md")
    );
}
