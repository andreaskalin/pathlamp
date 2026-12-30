//! Terminal hyperlinks (OSC 8).
//!
//! A hyperlink is `ESC ] 8 ; ; URI ESC \`, the text, and
//! `ESC ] 8 ; ; ESC \`. [`enclose`] is the only place that writes one,
//! and it writes the three as one string: there is no way to write an
//! opener without its closer. It is what [`crate::frame::Frame::put_link`]
//! and [`crate::sgr::line_linked`] write their text through.
//!
//! The URI comes from a viewed file, so every byte of it is taken to be
//! hostile until [`wire_on`] has made its wire form, or refused:
//!
//! * the scheme is one of `http`, `https`, `file` and `mailto`, written
//!   in lower case; the first three are followed by `//` and something
//!   more, `mailto:` by something. Anything else (`javascript:`, an
//!   unknown scheme, a relative reference, an anchor, nothing) is no
//!   hyperlink;
//! * on Windows `file` is not one of them: a terminal there opens what
//!   is clicked through the shell, which may run a program or contact a
//!   server. A link to a file is text there, and is followed inside
//!   pathlamp;
//! * what follows is printable ASCII (0x21 to 0x7E) only: every other
//!   byte of its UTF-8, the space and every control character among
//!   them, is percent-encoded in upper-case hex. A `%` stays when two
//!   hex digits follow it, so an escape is not encoded twice, and is
//!   `%25` otherwise. Neither the escape character nor the bell can
//!   therefore be in it, and the sequence ends where [`enclose`] ends it;
//! * the wire form is at most [`MAX_URI_BYTES`] long. A longer one is no
//!   hyperlink; it is never cut;
//! * the parameters field is always empty.
//!
//! Where there is no hyperlink the text is written as it is, and so it
//! is when `caps.osc8` is not set: then no byte of an OSC 8 is written.
//!
//! [`candidate`] and [`file_uri`] make the URI of a link target for the
//! callers that know the document; what they return is still only a
//! candidate, checked like any other when it is written.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use pathlamp_platform::os::{Os, current_os};

use crate::Caps;

/// The longest URI, in bytes as written, that becomes a hyperlink.
/// Terminals differ in what they take: VTE and iTerm2 stop at 2083
/// bytes, and a sequence cut short would leave the hyperlink open.
pub const MAX_URI_BYTES: usize = 2000;

/// The schemes a hyperlink may have, in the lower case they are written
/// in, and whether `//` must follow the colon. `file` is none on Windows.
const SCHEMES: [(&str, bool); 4] = [
    ("http", true),
    ("https", true),
    ("file", true),
    ("mailto", false),
];

/// Ends a hyperlink: an OSC 8 with no URI.
const CLOSER: &str = "\x1b]8;;\x1b\\";

/// `text` as a hyperlink to `uri`: opener, text and closer in one. The
/// text alone when there is no `uri`, when `caps.osc8` is not set, or
/// when the URI may not be a hyperlink (see the module documentation).
/// `text` is written as it is given: the caller has sanitised it.
pub(crate) fn enclose(text: &str, uri: Option<&str>, caps: &Caps) -> String {
    match uri
        .filter(|_| caps.osc8)
        .and_then(|uri| wire_on(current_os(), uri))
    {
        Some(uri) => format!("\x1b]8;;{uri}\x1b\\{text}{CLOSER}"),
        None => text.to_owned(),
    }
}

/// The wire form of `uri` on `os`, or `None` when it may not be a
/// hyperlink there; see the module documentation. What is returned is
/// printable ASCII.
pub fn wire_on(os: Os, uri: &str) -> Option<String> {
    // Encoding never shortens: what is too long now stays too long.
    if uri.len() > MAX_URI_BYTES {
        return None;
    }
    let (scheme, rest) = uri.split_once(':')?;
    let (scheme, hierarchical) = SCHEMES
        .iter()
        .find(|(known, _)| known.eq_ignore_ascii_case(scheme))?;
    if os == Os::Windows && *scheme == "file" {
        return None;
    }
    let (separator, rest) = if *hierarchical {
        ("://", rest.strip_prefix("//")?)
    } else {
        (":", rest)
    };
    if rest.is_empty() {
        return None;
    }
    let mut wire = format!("{scheme}{separator}");
    let bytes = rest.as_bytes();
    for (at, &byte) in bytes.iter().enumerate() {
        let escape = byte == b'%'
            && bytes
                .get(at + 1..at + 3)
                .is_some_and(|hex| hex.iter().all(u8::is_ascii_hexdigit));
        if escape || (byte != b'%' && byte.is_ascii_graphic()) {
            wire.push(char::from(byte));
        } else {
            push_encoded(&mut wire, byte);
        }
    }
    (wire.len() <= MAX_URI_BYTES).then_some(wire)
}

fn push_encoded(out: &mut String, byte: u8) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    out.push('%');
    out.push(char::from(HEX[usize::from(byte >> 4)]));
    out.push(char::from(HEX[usize::from(byte & 0xf)]));
}

/// The name of this host, as `file://` hyperlinks name it: asked of the
/// operating system once, the first time it is needed.
pub fn hostname() -> &'static str {
    static NAME: OnceLock<String> = OnceLock::new();
    NAME.get_or_init(pathlamp_platform::host::hostname)
}

/// The `file://HOST/PATH` URI of the absolute `path` on `host`,
/// percent-encoded: of the path's bytes only the unreserved characters
/// of RFC 3986 and `/` are kept, of the host's only letters, digits,
/// `-` and `.`.
pub fn file_uri(host: &str, path: &Path) -> String {
    let mut uri = String::from("file://");
    for byte in host.bytes() {
        if byte.is_ascii_alphanumeric() || b"-.".contains(&byte) {
            uri.push(char::from(byte));
        } else {
            push_encoded(&mut uri, byte);
        }
    }
    let path = path.as_os_str().as_encoded_bytes();
    if !path.starts_with(b"/") {
        uri.push('/');
    }
    for &byte in path {
        if byte.is_ascii_alphanumeric() || b"-._~/".contains(&byte) {
            uri.push(char::from(byte));
        } else {
            push_encoded(&mut uri, byte);
        }
    }
    uri
}

/// The URI a link `target`, written in a document in `directory`, may be
/// a hyperlink to; `None` when it names nothing a terminal could open.
///
/// A target with a scheme is returned as it stands. Any other target is
/// a path, read as `fs.resolve` reads one: without its `#fragment`, and
/// then percent-decoded. A relative path is joined to `directory`; the result
/// is the [`file_uri`] of the path on `host`. An anchor (`#section`), a
/// network-path reference (`//host/path`), the empty target and a
/// relative path with a `directory` that is not absolute are `None`.
///
/// The target is not looked up: a file that does not exist has a URI
/// too. What is returned is a candidate only; whether it becomes a
/// hyperlink is decided where it is written.
pub fn candidate(target: &str, directory: &Path, host: &str) -> Option<String> {
    if has_scheme(target) {
        return Some(target.to_owned());
    }
    if target.starts_with("//") {
        return None;
    }
    // The fragment is cut from the target as written, as in a URL.
    let written = target.split_once('#').map_or(target, |(name, _)| name);
    let name = percent_decoded(written);
    let name = name.as_str();
    if name.is_empty() {
        return None;
    }
    // Collecting the components drops every `.` among them.
    let path: PathBuf = directory.join(name).components().collect();
    path.is_absolute().then(|| file_uri(host, &path))
}

/// Whether `target` starts with a URI scheme and its colon (RFC 3986:
/// a letter, then letters, digits, `+`, `-` and `.`).
fn has_scheme(target: &str) -> bool {
    target.split_once(':').is_some_and(|(scheme, _)| {
        scheme.starts_with(|c: char| c.is_ascii_alphabetic())
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
    })
}

/// `text` with its `%XX` escapes replaced by their bytes; `text` as it
/// is when the result is not UTF-8.
fn percent_decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let escaped = bytes
            .get(at + 1..at + 3)
            .filter(|_| bytes[at] == b'%')
            .and_then(|hex| std::str::from_utf8(hex).ok())
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match escaped {
            Some(byte) => {
                out.push(byte);
                at += 3;
            }
            None => {
                out.push(bytes[at]);
                at += 1;
            }
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| text.to_owned())
}
