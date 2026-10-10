//! Terminal hyperlinks (OSC 8).

use std::path::Path;

/// The `file://HOST/PATH` URI of the absolute `path` on `host`,
/// percent-encoded.
pub fn file_uri(_host: &str, _path: &Path) -> String {
    String::new()
}
