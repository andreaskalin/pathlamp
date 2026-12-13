//! OSC 8 hyperlinks written by `pathlamp-term`: `Frame::put_link` and
//! `sgr::line_linked` wrap a run in `ESC ] 8 ; ; URI ESC \` and
//! `ESC ] 8 ; ; ESC \` when `caps.osc8` is set, and write the plain run
//! when it is not. The URI is checked and encoded here, the last line of
//! defence: a viewed file must never be able to end the sequence early,
//! inject another or leave a hyperlink open.
//!
//! Decisions the tests pin (the story is silent on them):
//!
//! * the parameters field is always empty (no `id=`);
//! * only the schemes `http`, `https`, `file` and `mailto` become
//!   hyperlinks; any other URI (`javascript:`, `data:`, an unknown
//!   scheme, a relative reference, an anchor) is written as plain text;
//! * a URI of more than 2000 bytes is written as plain text, never cut;
//! * the URI is ASCII on the wire: every byte outside the printable
//!   ASCII range, and the space, is percent-encoded (or the link is
//!   plain text).

use std::path::Path;

use pathlamp_term::frame::{self, Frame};
use pathlamp_term::hyperlink::file_uri;
use pathlamp_term::{Caps, Overrides, detect, sgr};
use pathlamp_theme::Style;
use proptest::prelude::*;

fn caps(osc8: bool) -> Caps {
    detect(
        &|_| None,
        &Overrides {
            osc8: Some(osc8),
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

fn frame_bytes(caps: &Caps, paint: impl FnOnce(&mut Frame<'_>) -> std::io::Result<()>) -> String {
    let mut out = Vec::new();
    frame::draw(&mut out, caps, paint).unwrap();
    String::from_utf8(out).unwrap()
}

fn linked(osc8: bool, text: &str, uri: &str) -> String {
    frame_bytes(&caps(osc8), |f| {
        f.put_link(2, 1, text, &Style::default(), uri)
    })
}

/// One hyperlink found in a byte stream.
#[derive(Debug, PartialEq, Eq)]
struct Found {
    params: String,
    uri: String,
    text: String,
}

/// Every OSC 8 hyperlink in `out`, or why the stream is malformed: a
/// hyperlink opened inside another, left open at a cursor move or the
/// end of the output, an unterminated OSC, a URI that is not printable
/// ASCII, or a control character in the text of a link. The text of a
/// link is what lies between its opener and closer, SGR sequences taken
/// out.
fn hyperlinks(out: &str) -> Result<Vec<Found>, String> {
    let mut found = Vec::new();
    let mut open: Option<(String, String, String)> = None;
    let mut rest = out;
    while let Some(c) = rest.chars().next() {
        if let Some(osc) = rest.strip_prefix("\x1b]") {
            let Some(end) = osc.find("\x1b\\") else {
                return Err(format!("unterminated OSC: {rest:?}"));
            };
            let body = &osc[..end];
            rest = &osc[end + 2..];
            let Some(link) = body.strip_prefix("8;") else {
                return Err(format!("another OSC: {body:?}"));
            };
            let Some((params, uri)) = link.split_once(';') else {
                return Err(format!("OSC 8 without a URI field: {link:?}"));
            };
            if let Some(bad) = uri.bytes().find(|b| !(0x21..=0x7e).contains(b)) {
                return Err(format!("byte {bad:#x} in the URI {uri:?}"));
            }
            match (uri.is_empty(), open.take()) {
                (false, None) => open = Some((params.into(), uri.into(), String::new())),
                (false, Some(_)) => return Err("a hyperlink opened inside another".into()),
                (true, Some((params, uri, text))) => {
                    if !params.is_empty() {
                        return Err(format!("parameters {params:?}"));
                    }
                    found.push(Found { params, uri, text });
                }
                (true, None) => return Err("a closer without an opener".into()),
            }
        } else if let Some(csi) = rest.strip_prefix("\x1b[") {
            let end = csi
                .find(|c: char| c.is_ascii_alphabetic())
                .ok_or("unterminated CSI")?;
            if open.is_some() && !csi[end..].starts_with('m') {
                return Err(format!("CSI {:?} inside a hyperlink", &csi[..=end]));
            }
            rest = &csi[end + 1..];
        } else if c == '\x1b' {
            return Err(format!(
                "an escape sequence that is neither CSI nor OSC: {rest:?}"
            ));
        } else {
            if let Some((_, _, text)) = open.as_mut() {
                if c.is_control() {
                    return Err(format!("control character {c:?} in a link text"));
                }
                text.push(c);
            }
            rest = &rest[c.len_utf8()..];
        }
    }
    match open {
        None => Ok(found),
        Some(_) => Err("a hyperlink left open".into()),
    }
}

fn has_osc8(out: &str) -> bool {
    out.contains("\x1b]8")
}

// Criterion 1: the exact bytes.

#[test]
fn a_link_is_wrapped_in_an_opener_and_a_closer_byte_for_byte() {
    let out = linked(true, "docs", "https://example.com/x");
    assert!(
        out.contains("\x1b]8;;https://example.com/x\x1b\\docs\x1b]8;;\x1b\\"),
        "{out:?}"
    );
    assert_eq!(out.matches("\x1b]8").count(), 2, "{out:?}");
}

#[test]
fn a_linked_run_in_a_line_is_wrapped_byte_for_byte() {
    let runs = [
        ("see ", Style::default(), None),
        ("docs", Style::default(), Some("https://example.com/x")),
        (" now", Style::default(), None),
    ];
    let out = sgr::line_linked(&runs, &caps(true));
    assert_eq!(
        out,
        "see \x1b]8;;https://example.com/x\x1b\\docs\x1b]8;;\x1b\\ now"
    );
}

#[test]
fn http_https_file_and_mailto_become_hyperlinks() {
    for uri in [
        "http://example.com/",
        "https://example.com/a?b=c#d",
        "file://host/etc/hosts",
        "mailto:someone@example.com",
    ] {
        let out = linked(true, "t", uri);
        assert_eq!(
            hyperlinks(&out),
            Ok(vec![Found {
                params: String::new(),
                uri: uri.into(),
                text: "t".into()
            }]),
            "{out:?}"
        );
    }
}

#[test]
fn a_percent_escape_already_in_the_uri_is_not_encoded_again() {
    let out = linked(true, "t", "https://example.com/a%20b");
    assert!(
        out.contains("\x1b]8;;https://example.com/a%20b\x1b\\"),
        "{out:?}"
    );
}

#[test]
fn a_space_and_a_non_ascii_character_in_the_uri_are_percent_encoded() {
    let out = linked(true, "t", "https://example.com/a b/\u{e5}");
    assert!(
        out.contains("\x1b]8;;https://example.com/a%20b/%C3%A5\x1b\\t\x1b]8;;\x1b\\"),
        "{out:?}"
    );
}

// Criterion 2.

#[test]
fn without_osc8_a_link_is_its_text_and_no_osc_8_byte() {
    let out = linked(false, "docs", "https://example.com/x");
    assert!(out.contains("docs"));
    assert!(!has_osc8(&out), "{out:?}");
    let plain = frame_bytes(&caps(false), |f| f.put(2, 1, "docs", &Style::default()));
    assert_eq!(out, plain);
    let runs = [("docs", Style::default(), Some("https://example.com/x"))];
    assert_eq!(sgr::line_linked(&runs, &caps(false)), "docs");
}

// Criterion 3: the file URI.

#[test]
fn a_file_uri_is_percent_encoded_and_names_the_host() {
    assert_eq!(
        file_uri("box", Path::new("/abs/path with/å.md")),
        "file://box/abs/path%20with/%C3%A5.md"
    );
}

#[test]
fn a_file_uri_encodes_utf8_bytes_in_upper_case_hex() {
    assert_eq!(
        file_uri("h", Path::new("/日本/ü")),
        "file://h/%E6%97%A5%E6%9C%AC/%C3%BC"
    );
}

#[test]
fn a_file_uri_keeps_unreserved_characters_and_encodes_the_rest() {
    assert_eq!(
        file_uri("h", Path::new("/a-b_c.d~e/f")),
        "file://h/a-b_c.d~e/f"
    );
    assert_eq!(
        file_uri("h", Path::new("/a#b?c%d;e:f=g\"h<i>")),
        "file://h/a%23b%3Fc%25d%3Be%3Af%3Dg%22h%3Ci%3E"
    );
}

#[test]
fn a_file_uri_cannot_carry_a_control_byte() {
    let uri = file_uri("h", Path::new("/a\x1b]8;;x\x07b\nc\u{9c}d"));
    assert!(uri.starts_with("file://h/"), "{uri:?}");
    assert!(uri.bytes().all(|b| (0x21..=0x7e).contains(&b)), "{uri:?}");
    assert!(!uri.contains('\x1b') && !uri.contains(';'), "{uri:?}");
}

// Schemes.

#[test]
fn other_schemes_and_relative_references_are_plain_text() {
    for uri in [
        "javascript:alert(1)",
        "JavaScript:alert(1)",
        "data:text/html,<b>x</b>",
        "vbscript:x",
        "ssh://host/x",
        "gopher://x",
        "notes/a.md",
        "#section",
        "//example.com/x",
        "",
    ] {
        let out = linked(true, "text", uri);
        assert!(out.contains("text"), "{uri:?}: {out:?}");
        assert!(!has_osc8(&out), "{uri:?}: {out:?}");
    }
}

// Sanitising: the URI.

/// URIs that try to leave the sequence or to inject another.
const HOSTILE: &[&str] = &[
    "https://e.com/\x1b]8;;https://evil.example/\x1b\\x",
    "https://e.com/a\x07b",
    "https://e.com/a\x1b\\b",
    "https://e.com/a\u{9c}b",
    "https://e.com/a\u{9b}31mb",
    "https://e.com/a\u{9d}b",
    "https://e.com/a\u{90}b\u{98}c\u{9e}d\u{9f}e",
    "https://e.com/a\r\nb",
    "https://e.com/a\x00b\x7fc",
    "https://e.com/a b",
    "https://e.com/å",
    "https://e.com/\u{2028}\u{200f}",
    "https://e.com/;id=evil",
    "https://e.com/a;b:c=d",
    "https://e.com/\x1b",
    "https://e.com/\x1b\\\x1b\\",
    "file://h/a\x1b]52;c;ZXZpbA==\x07b",
];

#[test]
fn a_hostile_uri_cannot_end_the_sequence_early_or_inject_another() {
    for uri in HOSTILE {
        let out = linked(true, "text", uri);
        let links = hyperlinks(&out).unwrap_or_else(|e| panic!("{uri:?}: {e}: {out:?}"));
        assert!(links.len() <= 1, "{uri:?}: {out:?}");
        assert!(out.contains("text"), "{uri:?}: {out:?}");
        assert!(!out.contains("evil.example/\x1b"), "{uri:?}: {out:?}");
        assert!(!out.contains("\x1b]52"), "{uri:?}: {out:?}");
        for link in links {
            assert_eq!(link.params, "", "{uri:?}");
            assert_eq!(link.text, "text", "{uri:?}");
        }
    }
}

#[test]
fn a_hostile_uri_is_safe_in_a_line_too() {
    for uri in HOSTILE {
        let runs = [("text", Style::default(), Some(*uri))];
        let out = sgr::line_linked(&runs, &caps(true));
        let links = hyperlinks(&out).unwrap_or_else(|e| panic!("{uri:?}: {e}: {out:?}"));
        assert!(links.len() <= 1, "{uri:?}: {out:?}");
        assert!(out.contains("text"), "{uri:?}: {out:?}");
    }
}

#[test]
fn a_semicolon_in_the_uri_cannot_set_parameters() {
    let out = linked(true, "t", "https://e.com/;id=evil;x=y");
    for link in hyperlinks(&out).unwrap() {
        assert_eq!(link.params, "");
    }
    // The opener's parameters field is the one between the first two
    // semicolons, whatever follows.
    if has_osc8(&out) {
        assert!(out.contains("\x1b]8;;https://"), "{out:?}");
    }
}

// Sanitising: the text.

#[test]
fn the_text_of_a_link_stays_sanitised() {
    let text = "a\x1b[31mb\x07c\x1b]8;;https://evil.example/\x1b\\d\u{9b}e\r\nf\u{9c}";
    let out = linked(true, text, "https://example.com/");
    let links = hyperlinks(&out).unwrap_or_else(|e| panic!("{e}: {out:?}"));
    assert_eq!(links.len(), 1, "{out:?}");
    assert_eq!(links[0].uri, "https://example.com/");
    assert!(!links[0].text.contains('\x1b') && !links[0].text.contains('\x07'));
    assert!(!out.contains("evil.example/\x1b"), "{out:?}");
    assert!(
        !out.contains('\u{9b}') && !out.contains('\u{9c}'),
        "{out:?}"
    );
    assert_eq!(out.matches("\x1b]8").count(), 2, "{out:?}");
}

// Length.

#[test]
fn a_very_long_uri_is_plain_text_and_never_cut() {
    let uri = format!("https://example.com/{}", "a".repeat(2500));
    let out = linked(true, "text", &uri);
    assert!(out.contains("text"));
    assert!(!has_osc8(&out), "{}", out.len());
    let runs = [("text", Style::default(), Some(uri.as_str()))];
    assert!(!has_osc8(&sgr::line_linked(&runs, &caps(true))));
}

#[test]
fn a_uri_of_moderate_length_is_written_whole() {
    let uri = format!("https://example.com/{}", "a".repeat(1500));
    let out = linked(true, "text", &uri);
    assert!(
        out.contains(&format!("\x1b]8;;{uri}\x1b\\text")),
        "{}",
        out.len()
    );
}

// Every opener has its closer; nothing is left open.

#[test]
fn consecutive_links_are_each_closed_before_the_next_cursor_move() {
    let out = frame_bytes(&caps(true), |f| {
        f.put_link(0, 0, "one", &Style::default(), "https://a.example/1")?;
        f.put_link(0, 1, "two", &Style::default(), "https://a.example/1")?;
        f.put(5, 1, "plain", &Style::default())
    });
    let links = hyperlinks(&out).unwrap_or_else(|e| panic!("{e}: {out:?}"));
    assert_eq!(links.len(), 2, "{out:?}");
    assert_eq!(links[0].text, "one");
    assert_eq!(links[1].text, "two");
}

#[test]
fn a_link_is_closed_before_the_frame_ends() {
    let mut synchronised = caps(true);
    synchronised.synchronized_output = true;
    let out = frame_bytes(&synchronised, |f| {
        f.put_link(0, 0, "one", &Style::default(), "https://a.example/1")
    });
    assert_eq!(hyperlinks(&out).unwrap().len(), 1, "{out:?}");
}

fn text_strategy() -> impl Strategy<Value = String> {
    "[\\x00-\\x1f\\x7f\\u{80}-\\u{9f}a-z \\[\\];\\\\]{0,12}"
}

fn uri_strategy() -> impl Strategy<Value = String> {
    prop_oneof![
        "(https?|file|mailto|javascript|data|)(:|://)[\\x00-\\x20\\x7f\\u{80}-\\u{9f}a-z0-9/;:=%\\[\\]\\\\å日]{0,40}",
        "https://e\\.com/[\\x00-\\x20\\x7f-\\u{a0}a-z;:=\\\\\\]å]{0,3000}",
    ]
}

proptest! {
    /// Whatever the texts and URIs, a frame has well-formed hyperlinks
    /// only: each opener has its closer before the next cursor move and
    /// before the frame ends, the URI is printable ASCII, and the text
    /// between is free of controls.
    #[test]
    fn hyperlinks_are_always_closed_and_clean(
        links in prop::collection::vec((text_strategy(), uri_strategy(), any::<bool>()), 0..6),
        osc8 in any::<bool>(),
        synchronised in any::<bool>(),
    ) {
        let mut caps = caps(osc8);
        caps.synchronized_output = synchronised;
        let out = frame_bytes(&caps, |f| {
            for (i, (text, uri, linked)) in links.iter().enumerate() {
                let y = u16::try_from(i).unwrap();
                if *linked {
                    f.put_link(0, y, text, &Style::default(), uri)?;
                } else {
                    f.put(0, y, text, &Style::default())?;
                }
            }
            Ok(())
        });
        match hyperlinks(&out) {
            Err(e) => prop_assert!(false, "{}: {:?}", e, out),
            Ok(found) => {
                prop_assert!(osc8 || found.is_empty());
                prop_assert!(found.len() <= links.len());
            }
        }
        prop_assert!(osc8 || !has_osc8(&out));
    }

    /// With `osc8` off a link is exactly the plain run.
    #[test]
    fn without_osc8_a_link_is_a_plain_put(text in text_strategy(), uri in uri_strategy()) {
        let caps = caps(false);
        let linked = frame_bytes(&caps, |f| f.put_link(1, 1, &text, &Style::default(), &uri));
        let plain = frame_bytes(&caps, |f| f.put(1, 1, &text, &Style::default()));
        prop_assert_eq!(linked, plain);
    }

    /// Whatever the file URI is built from, it is printable ASCII
    /// without a semicolon, and a link made of it is well formed.
    #[test]
    fn a_file_uri_is_always_safe(path in "/[\\x00-\\x7f\\u{80}-\\u{10ffff}]{0,40}", host in "[a-z0-9.-]{1,20}") {
        let uri = file_uri(&host, Path::new(&path));
        let prefix = format!("file://{host}/");
        prop_assert!(uri.starts_with(&prefix));
        prop_assert!(uri.bytes().all(|b| (0x21..=0x7e).contains(&b)), "{:?}", uri);
        prop_assert!(!uri.contains(';'));
        let out = linked(true, "t", &uri);
        prop_assert!(hyperlinks(&out).is_ok());
        prop_assert_eq!(hyperlinks(&out).unwrap().len(), 1);
    }
}
