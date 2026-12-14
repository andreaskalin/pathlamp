//! Terminal hyperlinks on the virtual client: a link span in the view
//! becomes an OSC 8 hyperlink when `caps.osc8` is set, and plain text
//! when it is not; a link that wraps over rows is closed at the end of
//! each row; nothing but the document's own links ever becomes one.
//!
//! What the story leaves open, and these tests choose (see also
//! `pathlamp-term/tests/hyperlink.rs`): the parameters field is empty;
//! only `http`, `https`, `file` and `mailto` become hyperlinks, so a
//! link to a `#section` or a footnote does not; a relative link target
//! becomes `file://HOST/` plus the absolute path, resolved against the
//! directory of the document.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc;

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, ColorDepth, Overrides, UnderlineStyle, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use proptest::prelude::*;
use serde_json::json;

fn caps(osc8: bool) -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(ColorDepth::Rgb),
            italic: Some(true),
            underline: Some(UnderlineStyle::Single),
            osc8: Some(osc8),
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

/// A directory of its own, with a space and a non-ASCII character in
/// its name.
fn directory() -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix("pathlamp hl \u{e5} ")
        .tempdir()
        .unwrap()
}

fn viewing_file(
    name: &str,
    text: &str,
    width: u16,
    osc8: bool,
) -> (EventLoop, PathBuf, tempfile::TempDir) {
    let tmp = directory();
    // The directory is reached through a link, as `/var` is a link to
    // `/private/var` on macOS.
    std::fs::create_dir(tmp.path().join("files")).unwrap();
    link(&tmp.path().join("files"), &tmp.path().join("via"));
    // The viewer reports canonical paths; so does the expected value.
    let via = tmp.path().join("via").canonicalize().unwrap();
    let (view, path) = viewing_in(&via, name, text, width, osc8);
    (view, path, tmp)
}

#[cfg(unix)]
fn link(target: &Path, at: &Path) {
    std::os::unix::fs::symlink(target, at).unwrap();
}

#[cfg(not(unix))]
fn link(target: &Path, at: &Path) {
    let _ = (target, at);
}

fn viewing_in(dir: &Path, name: &str, text: &str, width: u16, osc8: bool) -> (EventLoop, PathBuf) {
    let path = dir.join(name);
    std::fs::write(&path, text).unwrap();
    (opened(&path, width, osc8), path)
}

/// A loop showing the file at `path`, which is not written: a view
/// already watching it would see a rewrite and reload.
fn opened(path: &Path, width: u16, osc8: bool) -> EventLoop {
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let size = Size { width, height: 8 };
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps(osc8)), size);
    event_loop
        .open(path.to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    event_loop.draw().unwrap();
    event_loop
}

fn viewing(text: &str, width: u16, osc8: bool) -> (EventLoop, tempfile::TempDir) {
    let (view, _, tmp) = viewing_file("doc.md", text, width, osc8);
    (view, tmp)
}

fn scroll(event_loop: &mut EventLoop, count: i64) {
    event_loop
        .sender()
        .send(Event::Command {
            method: "view.scroll".into(),
            params: json!({"unit": "line", "count": count}),
            reply: None::<mpsc::Sender<_>>,
        })
        .unwrap();
    event_loop.turn().unwrap();
}

/// The bytes of every redraw so far, as text.
fn redraws(event_loop: &EventLoop) -> Vec<String> {
    event_loop
        .front_end()
        .redraws()
        .iter()
        .map(|redraw| String::from_utf8(redraw.bytes.clone()).unwrap())
        .collect()
}

fn hostname() -> String {
    let output = Command::new("hostname").output().unwrap();
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

/// `path` as the path part of a `file://` URI: everything but the
/// unreserved characters and `/` percent-encoded, in upper-case hex.
fn encoded(path: &Path) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    for byte in path.to_str().unwrap().bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~/".contains(&byte) {
            out.push(char::from(byte));
        } else {
            write!(out, "%{byte:02X}").unwrap();
        }
    }
    out
}

/// One hyperlink found in a byte stream.
#[derive(Debug, PartialEq, Eq)]
struct Found {
    uri: String,
    text: String,
}

/// Every OSC 8 hyperlink in `out`, or why the stream is malformed: a
/// hyperlink opened inside another, left open at a cursor move or the
/// end of the output, a parameters field that is not empty, a URI that
/// is not printable ASCII, or a control character in a link text.
fn hyperlinks(out: &str) -> Result<Vec<Found>, String> {
    let mut found = Vec::new();
    let mut open: Option<(String, String)> = None;
    let mut rest = out;
    while let Some(c) = rest.chars().next() {
        if let Some(osc) = rest.strip_prefix("\x1b]") {
            let end = osc
                .find("\x1b\\")
                .ok_or_else(|| format!("unterminated OSC: {rest:?}"))?;
            let body = &osc[..end];
            rest = &osc[end + 2..];
            let link = body
                .strip_prefix("8;")
                .ok_or_else(|| format!("another OSC: {body:?}"))?;
            let (params, uri) = link
                .split_once(';')
                .ok_or_else(|| format!("no URI field: {link:?}"))?;
            if !params.is_empty() {
                return Err(format!("parameters {params:?}"));
            }
            if let Some(bad) = uri.bytes().find(|b| !(0x21..=0x7e).contains(b)) {
                return Err(format!("byte {bad:#x} in the URI {uri:?}"));
            }
            match (uri.is_empty(), open.take()) {
                (false, None) => open = Some((uri.into(), String::new())),
                (false, Some(_)) => return Err("a hyperlink opened inside another".into()),
                (true, Some((uri, text))) => found.push(Found { uri, text }),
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
            return Err(format!("a stray escape: {rest:?}"));
        } else {
            if let Some((_, text)) = open.as_mut() {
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

/// The text of `out` without any escape sequence.
fn visible(out: &str) -> String {
    let mut text = String::new();
    let mut rest = out;
    while let Some(c) = rest.chars().next() {
        if let Some(osc) = rest.strip_prefix("\x1b]") {
            rest = osc.find("\x1b\\").map_or("", |end| &osc[end + 2..]);
        } else if let Some(csi) = rest.strip_prefix("\x1b[") {
            rest = csi
                .find(|c: char| c.is_ascii_alphabetic())
                .map_or("", |end| &csi[end + 1..]);
        } else {
            text.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    text
}

fn has_osc8(out: &str) -> bool {
    out.contains("\x1b]8")
}

// Criteria 1 and 2.

#[test]
fn a_markdown_link_is_a_hyperlink_when_osc8_is_set() {
    let (view, _tmp) = viewing("A [docs](https://example.com/x) link.\n", 40, true);
    let first = &redraws(&view)[0];
    let links = hyperlinks(first).unwrap_or_else(|e| panic!("{e}: {first:?}"));
    assert_eq!(
        links,
        vec![Found {
            uri: "https://example.com/x".into(),
            text: "docs".into()
        }]
    );
    assert!(
        first.contains("\x1b]8;;https://example.com/x\x1b\\"),
        "{first:?}"
    );
}

#[test]
fn the_same_document_without_osc8_has_the_text_and_no_osc_8_byte() {
    let text = "A [docs](https://example.com/x) link.\n";
    let dir = directory();
    let off = viewing_in(dir.path(), "doc.md", text, 40, false).0;
    let first = &redraws(&off)[0];
    assert!(!has_osc8(first), "{first:?}");
    assert!(visible(first).contains("A docs link."), "{first:?}");
    let on = viewing_in(dir.path(), "doc.md", text, 40, true).0;
    assert_eq!(visible(&redraws(&on)[0]), visible(first));
}

#[test]
fn an_autolink_and_a_mailto_link_are_hyperlinks() {
    let (view, _tmp) = viewing(
        "<https://example.com/a> and [me](mailto:me@example.com)\n",
        60,
        true,
    );
    let uris: Vec<String> = hyperlinks(&redraws(&view)[0])
        .unwrap()
        .into_iter()
        .map(|link| link.uri)
        .collect();
    assert_eq!(uris, ["https://example.com/a", "mailto:me@example.com"]);
}

#[test]
fn a_link_with_a_dangerous_scheme_is_plain_text() {
    let (view, _tmp) = viewing(
        "[a](javascript:alert(1)) [b](data:text/html,x) [c](ssh://h/x)\n",
        60,
        true,
    );
    let first = &redraws(&view)[0];
    assert!(!has_osc8(first), "{first:?}");
    assert!(visible(first).contains("a b c"), "{first:?}");
}

// Criterion 3: file links.

#[test]
fn a_relative_link_is_a_file_uri_with_the_host_and_the_encoded_absolute_path() {
    let (view, path, _tmp) = viewing_file("doc.md", "[note](<notes/\u{e5} b.md>)\n", 60, true);
    let dir = path.parent().unwrap();
    let expected = format!("file://{}{}/notes/%C3%A5%20b.md", hostname(), encoded(dir));
    let first = &redraws(&view)[0];
    let links = hyperlinks(first).unwrap_or_else(|e| panic!("{e}: {first:?}"));
    assert_eq!(
        links,
        vec![Found {
            uri: expected,
            text: "note".into()
        }]
    );
}

#[test]
fn an_absolute_path_link_is_a_file_uri_with_the_host() {
    let (view, _tmp) = viewing("[x](</srv/my docs/\u{e5}.md>)\n", 60, true);
    let links = hyperlinks(&redraws(&view)[0]).unwrap();
    assert_eq!(
        links,
        vec![Found {
            uri: format!("file://{}/srv/my%20docs/%C3%A5.md", hostname()),
            text: "x".into()
        }]
    );
}

#[test]
fn a_relative_link_without_osc8_is_plain_text() {
    let (view, _, _tmp) = viewing_file("doc.md", "[note](notes/b.md)\n", 60, false);
    let first = &redraws(&view)[0];
    assert!(!has_osc8(first), "{first:?}");
    assert!(visible(first).contains("note"));
}

// Only the document's own links.

#[test]
fn link_like_text_in_a_code_block_is_never_a_hyperlink() {
    let (view, _tmp) = viewing(
        "```\nhttps://example.com/raw and [x](https://example.com/y)\n```\n\n    https://example.com/indented\n",
        60,
        true,
    );
    let first = &redraws(&view)[0];
    assert!(!has_osc8(first), "{first:?}");
    assert!(visible(first).contains("https://example.com/raw"));
}

#[test]
fn link_like_text_in_a_text_file_is_never_a_hyperlink() {
    let (view, _, _tmp) = viewing_file(
        "doc.txt",
        "see https://example.com/raw and <https://e.com/>\n",
        60,
        true,
    );
    let first = &redraws(&view)[0];
    assert!(!has_osc8(first), "{first:?}");
    assert!(visible(first).contains("https://example.com/raw"));
}

#[test]
fn an_anchor_and_a_footnote_link_are_plain_text() {
    let (view, _tmp) = viewing(
        "# Section\n\n[up](#section) and a note[^1].\n\n[^1]: the note\n",
        60,
        true,
    );
    let first = &redraws(&view)[0];
    assert!(!has_osc8(first), "{first:?}");
}

// Sanitising.

#[test]
fn a_hostile_link_target_cannot_break_out_of_the_sequence() {
    for target in [
        "https://e.com/a\x07b",
        "https://e.com/a\x1b\\b",
        "https://e.com/a\x1b]8;;https://evil.example/\x1b\\b",
        "https://e.com/a\u{9c}b\u{9b}31m",
        "https://e.com/a;id=evil",
    ] {
        let (view, _tmp) = viewing(&format!("[text](<{target}>)\n"), 60, true);
        let first = &redraws(&view)[0];
        let links = hyperlinks(first).unwrap_or_else(|e| panic!("{target:?}: {e}: {first:?}"));
        assert!(links.len() <= 1, "{target:?}: {first:?}");
        assert!(
            !first.contains("evil.example/\x1b"),
            "{target:?}: {first:?}"
        );
        assert!(visible(first).contains("text"), "{target:?}: {first:?}");
    }
}

#[test]
fn the_text_of_a_link_with_escape_like_content_stays_sanitised() {
    let (view, _tmp) = viewing(
        "[a\x1bb\x07c \u{9b}d\u{9c}](https://example.com/)\n",
        60,
        true,
    );
    let first = &redraws(&view)[0];
    let links = hyperlinks(first).unwrap_or_else(|e| panic!("{e}: {first:?}"));
    assert_eq!(links.len(), 1, "{first:?}");
    assert_eq!(links[0].uri, "https://example.com/");
    assert!(
        !first.contains('\x07') && !first.contains('\u{9b}'),
        "{first:?}"
    );
}

// Rows.

#[test]
fn a_link_wrapped_over_two_rows_is_closed_and_reopened() {
    let (view, _tmp) = viewing(
        "[alpha beta gamma delta epsilon](https://example.com/w) tail\n",
        14,
        true,
    );
    let first = &redraws(&view)[0];
    let links = hyperlinks(first).unwrap_or_else(|e| panic!("{e}: {first:?}"));
    assert!(links.len() >= 2, "{links:?}");
    assert!(links.iter().all(|link| link.uri == "https://example.com/w"));
    let text: String = links
        .iter()
        .map(|link| link.text.trim_end())
        .collect::<Vec<_>>()
        .join(" ");
    assert_eq!(text, "alpha beta gamma delta epsilon");
}

#[test]
fn a_partial_redraw_leaves_no_hyperlink_open() {
    let text = "[one two three four five six](https://example.com/w)\n\nplain\n\n[next](https://example.com/n)\n\nmore\n\nmore\n\nmore\n\nmore\n";
    let (mut view, _tmp) = viewing(text, 12, true);
    scroll(&mut view, 1);
    scroll(&mut view, -1);
    let all = redraws(&view);
    assert!(all.len() >= 3);
    let mut seen = 0;
    for bytes in &all {
        seen += hyperlinks(bytes)
            .unwrap_or_else(|e| panic!("{e}: {bytes:?}"))
            .len();
    }
    assert!(seen >= 3, "{seen}");
}

fn word() -> impl Strategy<Value = String> {
    "[a-z]{1,9}|[\u{e5}\u{65e5}]{1,3}"
}

fn target() -> impl Strategy<Value = String> {
    prop_oneof![
        Just("https://example.com/p".to_owned()),
        Just("http://example.com/q?a=b".to_owned()),
        Just("mailto:me@example.com".to_owned()),
        Just("<notes/a b.md>".to_owned()),
        Just("<javascript:alert(1)>".to_owned()),
        Just("#section".to_owned()),
        Just("</abs/\u{e5} x.md>".to_owned()),
    ]
}

fn paragraph() -> impl Strategy<Value = String> {
    prop::collection::vec(
        prop_oneof![
            word(),
            (prop::collection::vec(word(), 1..8), target())
                .prop_map(|(words, target)| format!("[{}]({target})", words.join(" "))),
        ],
        1..24,
    )
    .prop_map(|parts| parts.join(" "))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    /// Whatever the document and the width, every redraw (the first,
    /// after scrolling down, after scrolling back) has well-formed
    /// hyperlinks only: each opener is closed before the next cursor move
    /// and the end of the frame; every URI is on the allowed schemes;
    /// and the visible text is that of the same document without OSC 8.
    #[test]
    fn hyperlinks_are_closed_before_every_row_ends_and_change_no_text(
        paragraphs in prop::collection::vec(paragraph(), 1..8),
        width in 8u16..50,
    ) {
        let text = format!(
            "[first link](https://example.com/first) {}\n",
            paragraphs.join("\n\n")
        );
        let (mut on, path, _tmp) = viewing_file("doc.md", &text, width, true);
        let mut off = opened(&path, width, false);
        for view in [&mut on, &mut off] {
            scroll(view, 1);
            scroll(view, -1);
        }
        let (on, off) = (redraws(&on), redraws(&off));
        prop_assert_eq!(on.len(), off.len());
        for (bytes, plain) in on.iter().zip(&off) {
            prop_assert!(!has_osc8(plain));
            prop_assert_eq!(visible(bytes), visible(plain));
            match hyperlinks(bytes) {
                Err(e) => prop_assert!(false, "{}: {:?}", e, bytes),
                Ok(links) => {
                    for link in links {
                        let scheme_ok = ["http://", "https://", "file://", "mailto:"]
                            .iter()
                            .any(|scheme| link.uri.starts_with(scheme));
                        prop_assert!(scheme_ok, "{:?}", link);
                    }
                }
            }
        }
        // The first link is on the first screen.
        prop_assert!(!hyperlinks(&on[0]).unwrap().is_empty());
    }
}
