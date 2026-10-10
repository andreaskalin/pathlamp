//! Terminal hyperlinks (OSC 8).

use std::path::Path;

/// The `file://HOST/PATH` URI of the absolute `path` on `host`,
/// percent-encoded.
pub fn file_uri(_host: &str, _path: &Path) -> String {
    String::new()
}

/// The longest URI, in bytes as written, that becomes a hyperlink.
pub const MAX_URI_BYTES: usize = 2000;

/// The name of this host.
pub fn hostname() -> &'static str {
    ""
}

/// The URI a link `target` written in a document in `directory` may be
/// a hyperlink to.
pub fn candidate(_target: &str, _directory: &Path, _host: &str) -> Option<String> {
    None
}
