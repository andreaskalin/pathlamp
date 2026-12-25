//! The form in which a path is shown, copied and given to other programs.
//!
//! `std::fs::canonicalize` gives a path on Windows the extended form,
//! `\\?\C:\work\a.md`, which people do not write and some programs do not
//! take. [`canonicalize`] gives the plain form, `C:\work\a.md`, where it
//! names the same file, and the extended one elsewhere.

use std::io;
use std::path::{Path, PathBuf};

use crate::os::{Os, current_os};

/// What the extended form of a Windows path begins with: Windows passes
/// the rest to the file system as it is written.
const EXTENDED: &str = r"\\?\";

/// The longest plain path every Windows program can use, in UTF-16
/// units: `MAX_PATH` without the NUL.
const LONGEST: usize = 259;

/// The plain form of `path` on `os`, where it names the same file: only
/// an extended path on Windows changes. It keeps its form when it is on
/// no drive and no server, when its plain form is longer than
/// [`LONGEST`], and when Windows would read a name in it otherwise
/// ([`is_literal`]).
pub fn plain_on(os: Os, path: &str) -> String {
    if os != Os::Windows {
        return path.to_owned();
    }
    path.strip_prefix(EXTENDED)
        .and_then(plain_of)
        .filter(|plain| plain.encode_utf16().count() <= LONGEST)
        .unwrap_or_else(|| path.to_owned())
}

/// The plain form of the extended path [`EXTENDED`]`rest`, whatever its
/// length.
fn plain_of(rest: &str) -> Option<String> {
    let (plain, names) = if let Some(share) = rest.strip_prefix(r"UNC\") {
        // `\\?\...` and `\\.\...` are no paths on a server.
        if share.starts_with(r"?\") || !share.contains('\\') {
            return None;
        }
        (format!(r"\\{share}"), share)
    } else {
        let names = rest
            .strip_prefix(|c: char| c.is_ascii_alphabetic())?
            .strip_prefix(r":\")?;
        (rest.to_owned(), names)
    };
    (names.is_empty() || names.split('\\').all(is_literal)).then_some(plain)
}

/// Whether Windows takes `name`, a part of a plain path, as it is
/// written. It drops dots and spaces at the end, takes `/` for a
/// separator and `.` and `..` for directories, and gives a device for its
/// name, whatever extension follows.
fn is_literal(name: &str) -> bool {
    !name.is_empty() && !name.ends_with(['.', ' ']) && !name.contains('/') && !is_device(name)
}

/// Whether `name` is a device's, up to an extension or a colon.
fn is_device(name: &str) -> bool {
    let stem = name.split(['.', ':']).next().unwrap_or_default();
    let stem = stem.trim_end_matches(' ').to_ascii_uppercase();
    if let Some(port) = stem
        .strip_prefix("COM")
        .or_else(|| stem.strip_prefix("LPT"))
    {
        let mut port = port.chars();
        return matches!(port.next(), Some('1'..='9' | '¹' | '²' | '³')) && port.next().is_none();
    }
    ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"].contains(&stem.as_str())
}

/// `std::fs::canonicalize` with its result in the plain form
/// ([`plain_on`]). A path that is not text is left as it is.
pub fn canonicalize(path: impl AsRef<Path>) -> io::Result<PathBuf> {
    let path = std::fs::canonicalize(path)?;
    Ok(match path.to_str() {
        Some(text) => plain_on(current_os(), text).into(),
        None => path,
    })
}
