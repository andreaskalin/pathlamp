//! The form in which a path is shown, copied and given to other programs.
//!
//! `std::fs::canonicalize` gives a path on Windows the extended form,
//! `\\?\C:\work\a.md`, which people do not write and some programs do not
//! take. [`canonicalize`] gives the plain form, `C:\work\a.md`, where it
//! names the same file, and the extended one elsewhere.

use std::ffi::OsString;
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
        // The root of a share may end in the separator, as a drive's does.
        let names = share
            .strip_suffix('\\')
            .filter(|root| root.matches('\\').count() == 1);
        (format!(r"\\{share}"), names.unwrap_or(share))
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
pub(crate) fn is_literal(name: &str) -> bool {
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

/// What a program wrote, as an argument, a variable or a path to give to
/// another: any bytes on a Unix; on Windows only UTF-8, `None` for what
/// is not.
pub fn os_string(bytes: Vec<u8>) -> Option<OsString> {
    #[cfg(unix)]
    return Some(std::os::unix::ffi::OsStringExt::from_vec(bytes));
    #[cfg(not(unix))]
    return String::from_utf8(bytes).ok().map(OsString::from);
}

/// `std::fs::canonicalize` with its result in the plain form
/// ([`plain_on`]). A path that is not text is left as it is.
pub fn canonicalize(path: impl AsRef<Path>) -> io::Result<PathBuf> {
    std::fs::canonicalize(path).map(plain).map(one_slash)
}

/// The canonical `path` with one slash before it. POSIX lets a system
/// give two slashes a meaning of their own, and musl's `realpath` keeps
/// them; no Unix we run on gives them one, and `//x` and `/x` are to be
/// one document. On Windows two begin a server's name, and stay.
fn one_slash(path: PathBuf) -> PathBuf {
    if cfg!(unix) && path.as_os_str().as_encoded_bytes().starts_with(b"//") {
        // The components have one root, however it was written.
        path.components().collect()
    } else {
        path
    }
}

/// The extended form of the absolute Windows path `path`; `None` for a
/// plain path that would name another file in it.
fn extended(path: &str) -> Option<String> {
    if path.starts_with(EXTENDED) {
        return Some(path.to_owned());
    }
    let rest = match path.strip_prefix(r"\\") {
        Some(share) => format!(r"UNC\{share}"),
        None => path.to_owned(),
    };
    (plain_of(&rest)? == path).then(|| format!("{EXTENDED}{rest}"))
}

/// The directory `dir` in the form that names a file whatever name is
/// joined to it: the extended one of an absolute path on Windows, where
/// `C:\proj` with `aux.md` or `a.` after it may be another file. What
/// has no such form, and every path elsewhere, is given as it is.
///
/// A listing and a walk read this form and give what they find through
/// [`plain`].
pub fn literal(dir: &Path) -> PathBuf {
    literal_on(current_os(), dir)
}

/// [`literal`] on `os`.
pub fn literal_on(os: Os, dir: &Path) -> PathBuf {
    let literal = match os {
        Os::Windows => dir.to_str().and_then(extended),
        Os::Unix | Os::MacOs => None,
    };
    literal.map_or_else(|| dir.to_path_buf(), PathBuf::from)
}

/// `path`, found in a [`literal`] directory, in the form [`canonicalize`]
/// gives. Nothing is looked up.
pub fn plain(path: PathBuf) -> PathBuf {
    match (current_os(), path.to_str()) {
        (Os::Windows, Some(text)) => plain_on(Os::Windows, text).into(),
        _ => path,
    }
}

/// The rest of `path` below the directory `dir`, empty for `dir` itself;
/// `None` when `path` is outside it. It is `Path::strip_prefix`, but on
/// Windows a path in the extended form is also below a directory in the
/// plain one, and the other way round: [`canonicalize`] leaves `aux.md`
/// the extended form in a project that has the plain one. There a rest
/// with a `..` in it is outside too.
///
/// Both are to be canonical: nothing is looked up, and no link followed.
pub fn below<'a>(path: &'a Path, dir: &Path) -> Option<&'a Path> {
    below_on(current_os(), path, dir)
}

/// [`below`] on `os`.
pub fn below_on<'a>(os: Os, path: &'a Path, dir: &Path) -> Option<&'a Path> {
    let rest = path.strip_prefix(dir).ok();
    if os != Os::Windows {
        return rest;
    }
    rest.or_else(|| below_extended(path.to_str()?, dir.to_str()?).map(Path::new))
        .filter(|rest| {
            let mut names = rest
                .as_os_str()
                .as_encoded_bytes()
                .split(|byte| matches!(byte, b'\\' | b'/'));
            names.all(|name| name != b"..")
        })
}

/// The rest of `path` below `dir`, both compared in the extended form.
fn below_extended<'a>(path: &'a str, dir: &str) -> Option<&'a str> {
    let dir = extended(dir)?;
    let whole = extended(path)?;
    // The root of a drive ends in the separator, any other directory not.
    let rest = whole.strip_prefix(dir.strip_suffix('\\').unwrap_or(&dir))?;
    if rest.is_empty() {
        return Some("");
    }
    // The two forms of a path have the same end.
    let rest = rest.strip_prefix('\\')?;
    path.get(path.len() - rest.len()..)
}

/// The relative `path` in the canonical directory `dir`, in the form
/// [`canonicalize`] gives a file there, whether or not it exists. On
/// Windows `/` in `path` becomes `\`, and `.` and `..` are applied to the
/// text, as Windows does itself; elsewhere it is `Path::join`.
pub fn join(dir: &Path, path: &str) -> PathBuf {
    join_on(current_os(), dir, path)
}

/// [`join`] on `os`.
pub fn join_on(os: Os, dir: &Path, path: &str) -> PathBuf {
    let joined = match os {
        // Off Windows `Path::join` takes a path on a server for a name.
        Os::Windows if !cfg!(windows) && path.replace('/', r"\").starts_with(r"\\") => {
            return path.into();
        }
        Os::Windows => dir.to_str().and_then(|dir| join_extended(dir, path)),
        Os::Unix | Os::MacOs => None,
    };
    joined.map_or_else(|| dir.join(path), |path| plain_on(os, &path).into())
}

/// The extended form of `path` in `dir`; `None` when `dir` has none, or
/// `path` begins with a separator or a drive.
fn join_extended(dir: &str, path: &str) -> Option<String> {
    if path.starts_with(['\\', '/']) || path.as_bytes().get(1) == Some(&b':') {
        return None;
    }
    let dir = extended(dir)?;
    let dir = dir[EXTENDED.len()..].trim_end_matches('\\');
    let mut names: Vec<&str> = dir.split('\\').collect();
    // The drive, or `UNC`, the server and the share: nothing is above it.
    let root = if names[0] == "UNC" { 3 } else { 1 };
    for name in path.split(['\\', '/']) {
        match name {
            "" | "." => {}
            ".." => {
                if names.len() > root {
                    names.pop();
                }
            }
            name => names.push(name),
        }
    }
    let end = if names.len() == 1 { r"\" } else { "" };
    Some(format!("{EXTENDED}{}{end}", names.join(r"\")))
}

/// The relative `path` as a user typed it in `dir`, the working
/// directory: as it is, but where Windows would take it for another file
/// or a device (`a.`, `con`) it is the path [`join`] gives.
pub fn typed(dir: &Path, path: &str) -> PathBuf {
    typed_on(current_os(), dir, path)
}

/// [`typed`] on `os`.
pub fn typed_on(os: Os, dir: &Path, path: &str) -> PathBuf {
    let file = join_on(os, dir, path);
    if os == Os::Windows && file.to_str().is_some_and(|file| file.starts_with(EXTENDED)) {
        return file;
    }
    path.into()
}

/// Whether looking at `path`, written in a file of the directory `base`,
/// would contact another server than the one `base` is on, if any. Only
/// the text is read, `/` and `\` alike and in any case. Of the paths that
/// begin with `\\?\` or `\\.\` only a drive, and the server of `base`, are
/// not. It is never so off Windows.
///
/// Where the text does not tell, the answer is true: for a device that is
/// no drive, and for a path that leaves its drive or its server with `..`.
pub fn other_server_on(os: Os, path: &Path, base: &Path) -> bool {
    if os != Os::Windows {
        return false;
    }
    match host_of(path) {
        Host::This => false,
        Host::Unknown => true,
        Host::Server(server) => match host_of(base) {
            Host::Server(own) => !server.eq_ignore_ascii_case(&own),
            Host::This | Host::Unknown => true,
        },
    }
}

/// Where a Windows path leads, by its text.
enum Host {
    /// This machine, or wherever the directory it is relative to is.
    This,
    Server(String),
    /// The text does not tell.
    Unknown,
}

fn host_of(path: &Path) -> Host {
    let text = path.to_string_lossy().replace('/', r"\");
    let device = [EXTENDED, r"\\.\", r"\??\"]
        .iter()
        .find_map(|prefix| text.strip_prefix(prefix));
    let Some(rest) = device.or_else(|| text.strip_prefix(r"\\")) else {
        return Host::This;
    };
    let mut names = rest.split('\\');
    let first = names.next().unwrap_or_default();
    let host = if device.is_none() {
        Host::Server(first.to_owned())
    } else if first.eq_ignore_ascii_case("UNC") {
        let server = names.next().unwrap_or_default();
        Host::Server(server.to_owned())
    } else if is_drive(first) {
        Host::This
    } else {
        return Host::Unknown;
    };
    let mut depth = 0;
    for name in names {
        // Windows may drop dots and spaces at the end of a name, so one of
        // nothing else is no directory to go up from.
        if !name.trim_end_matches(['.', ' ']).is_empty() {
            depth += 1;
        } else if name.starts_with("..") {
            if depth == 0 {
                return Host::Unknown;
            }
            depth -= 1;
        }
    }
    host
}

/// Whether `name` is a drive's, `C:`.
pub(crate) fn is_drive(name: &str) -> bool {
    matches!(name.as_bytes(), [letter, b':'] if letter.is_ascii_alphabetic())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rest of the Windows path `path` below `dir`.
    fn rest<'a>(path: &'a str, dir: &str) -> Option<&'a str> {
        below_on(Os::Windows, Path::new(path), Path::new(dir)).map(|rest| rest.to_str().unwrap())
    }

    #[cfg(unix)]
    #[test]
    fn a_canonical_path_begins_with_one_slash() {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;

        let one = |path: &[u8]| one_slash(OsStr::from_bytes(path).into()).into_os_string();
        for (path, expected) in [
            (&b"//tmp/x.md"[..], &b"/tmp/x.md"[..]),
            (b"//", b"/"),
            (b"//tmp/\xff", b"/tmp/\xff"),
            (b"/tmp/x.md", b"/tmp/x.md"),
            (b"/", b"/"),
        ] {
            assert_eq!(one(path).as_bytes(), expected);
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_file_named_with_two_slashes_is_the_same_file() {
        let dir = tempfile::tempdir().unwrap();
        let one = canonicalize(dir.path()).unwrap();
        let two = canonicalize(format!("/{}", one.display())).unwrap();
        assert_eq!(two.as_os_str(), one.as_os_str());
    }

    /// Windows may drop dots and spaces at the end of a name.
    #[test]
    fn a_name_of_dots_and_spaces_hides_no_way_out_of_a_drive() {
        let is_other =
            |path: &str| other_server_on(Os::Windows, Path::new(path), Path::new(r"\\corp\docs"));
        for path in [
            r"\\.\C:\.. \UNC\evil\x.md",
            r"\\.\C:\ \..\UNC\evil\x.md",
            r"\\.\UNC\corp\. \..\evil\x.md",
            r"\\corp\...\evil\x.md",
        ] {
            assert!(is_other(path), "{path}");
        }
        for path in [r"\\.\C:\a. \..\x.md", r"\\corp\docs\ \x.md"] {
            assert!(!is_other(path), "{path}");
        }
    }

    #[test]
    fn a_path_is_below_its_directory_whichever_of_them_has_the_prefix() {
        for (path, dir) in [
            (r"C:\proj\sub\a.md", r"C:\proj"),
            (r"\\?\C:\proj\sub\a.md", r"C:\proj"),
            (r"C:\proj\sub\a.md", r"\\?\C:\proj"),
            (r"\\?\C:\proj\sub\a.md", r"\\?\C:\proj"),
            (r"\\server\share\proj\sub\a.md", r"\\server\share\proj"),
            (
                r"\\?\UNC\server\share\proj\sub\a.md",
                r"\\server\share\proj",
            ),
            (
                r"\\server\share\proj\sub\a.md",
                r"\\?\UNC\server\share\proj",
            ),
        ] {
            assert_eq!(rest(path, dir), Some(r"sub\a.md"), "{path} below {dir}");
        }
    }

    #[test]
    fn a_name_only_the_extended_form_can_have_is_below_a_plain_directory() {
        assert_eq!(rest(r"\\?\C:\proj\aux.md", r"C:\proj"), Some("aux.md"));
        assert_eq!(rest(r"\\?\C:\proj\a.", r"C:\proj"), Some("a."));
        let long = "d".repeat(300);
        assert_eq!(
            rest(&format!(r"\\?\C:\proj\{long}"), r"C:\proj"),
            Some(long.as_str())
        );
    }

    #[test]
    fn a_directory_is_below_itself_with_nothing_left() {
        assert_eq!(rest(r"C:\proj", r"C:\proj"), Some(""));
        assert_eq!(rest(r"\\?\C:\proj", r"C:\proj"), Some(""));
        assert_eq!(rest(r"C:\proj", r"\\?\C:\proj"), Some(""));
    }

    #[test]
    fn everything_on_a_drive_or_a_share_is_below_its_root() {
        assert_eq!(rest(r"C:\a.md", r"C:\"), Some("a.md"));
        assert_eq!(rest(r"\\?\C:\aux.md", r"C:\"), Some("aux.md"));
        for root in [r"\\server\share", r"\\server\share\"] {
            assert_eq!(rest(r"\\?\UNC\server\share\aux", root), Some("aux"));
        }
    }

    #[test]
    fn a_sibling_whose_name_begins_the_same_is_outside() {
        for prefix in ["", EXTENDED] {
            assert_eq!(rest(&format!(r"{prefix}C:\proj2\a.md"), r"C:\proj"), None);
            assert_eq!(rest(&format!(r"{prefix}C:\proj.md"), r"C:\proj"), None);
            assert_eq!(rest(&format!(r"{prefix}C:\pro"), r"C:\proj"), None);
        }
        assert_eq!(rest(r"\\?\UNC\server\share2\a.md", r"\\server\share"), None);
        assert_eq!(rest(r"C:\proj2\a.md", r"\\?\C:\proj"), None);
    }

    #[test]
    fn another_drive_or_server_is_outside() {
        for path in [
            r"D:\proj\a.md",
            r"\\?\D:\proj\a.md",
            r"\\C\proj\a.md",
            r"\\?\UNC\C\proj\a.md",
            r"\\?\Volume{0}\proj\a.md",
            r"\\.\C:\proj\a.md",
            r"\\?\UNC\?\C:\proj\a.md",
        ] {
            assert_eq!(rest(path, r"C:\proj"), None, "{path}");
        }
        assert_eq!(rest(r"\\?\UNC\other\share\a", r"\\server\share"), None);
    }

    /// Windows takes `..` in a plain path for the directory above, and a
    /// program that gets the path without its prefix does too.
    #[test]
    fn a_path_that_goes_up_is_outside() {
        for prefix in ["", EXTENDED] {
            for rest_of in [
                r"..\secret.md",
                "..",
                r"sub\..\..\secret.md",
                "sub/../../secret.md",
                "../secret.md",
            ] {
                let path = format!(r"{prefix}C:\proj\{rest_of}");
                assert_eq!(rest(&path, r"C:\proj"), None, "{path}");
            }
        }
        assert_eq!(rest(r"\\?\C:\proj\..a", r"C:\proj"), Some("..a"));
    }

    /// `C:\proj.` is the directory `C:\proj`; `\\?\C:\proj.` is another.
    #[test]
    fn a_plain_path_windows_reads_otherwise_is_not_the_extended_one() {
        assert_eq!(rest(r"\\?\C:\proj.\a.md", r"C:\proj."), None);
        assert_eq!(rest(r"C:\proj.\a.md", r"\\?\C:\proj."), None);
        assert_eq!(rest(r"\\?\C:\a.md", "C:"), None);
    }

    #[test]
    fn off_windows_the_prefix_is_part_of_a_name() {
        let below = |path, dir| below_on(Os::Unix, Path::new(path), Path::new(dir));
        assert_eq!(
            below("/proj/sub/a.md", "/proj"),
            Some(Path::new("sub/a.md"))
        );
        assert_eq!(below("/proj2/a.md", "/proj"), None);
        assert_eq!(below(r"\\?\C:\proj\a.md", r"C:\proj"), None);
    }

    /// `path` joined to the Windows directory `dir`.
    fn joined(dir: &str, path: &str) -> String {
        let path = join_on(Os::Windows, Path::new(dir), path);
        path.to_str().unwrap().to_owned()
    }

    #[test]
    fn a_joined_path_has_the_form_the_canonical_path_has() {
        assert_eq!(joined(r"C:\work", "a.md"), r"C:\work\a.md");
        assert_eq!(joined(r"C:\", "a.md"), r"C:\a.md");
        assert_eq!(joined(r"C:\work", "aux.md"), r"\\?\C:\work\aux.md");
        assert_eq!(joined(r"\\server\share", "a."), r"\\?\UNC\server\share\a.");
        // A directory that was extended for one name in it alone.
        assert_eq!(joined(r"\\?\C:\work", "a.md"), r"C:\work\a.md");
        assert_eq!(joined(r"\\?\C:\aux", "a.md"), r"\\?\C:\aux\a.md");
        let long = "n".repeat(255);
        assert_eq!(joined(r"C:\work", &long), format!(r"\\?\C:\work\{long}"));
    }

    /// As git and a link write a path.
    #[test]
    fn a_joined_path_has_backslashes_and_no_dots() {
        assert_eq!(joined(r"C:\work", "src/main.rs"), r"C:\work\src\main.rs");
        assert_eq!(joined(r"C:\work", "./src//a.rs"), r"C:\work\src\a.rs");
        assert_eq!(joined(r"C:\work\docs", "../a.md"), r"C:\work\a.md");
        assert_eq!(joined(r"C:\work", "../../../a.md"), r"C:\a.md");
        assert_eq!(
            joined(r"\\server\share\docs", "../../../a.md"),
            r"\\server\share\a.md"
        );
    }

    #[test]
    fn off_windows_a_path_is_joined_as_it_is_written() {
        let joined = join_on(Os::Unix, Path::new("/work"), r"../src/a\b.rs");
        assert_eq!(joined, Path::new(r"/work/../src/a\b.rs"));
    }

    /// `std::fs::canonicalize` ends the root of a share so.
    #[test]
    fn the_root_of_a_share_has_a_plain_form_with_its_backslash() {
        assert_eq!(
            plain_on(Os::Windows, r"\\?\UNC\server\share\"),
            r"\\server\share\"
        );
        let deeper = r"\\?\UNC\server\share\a\";
        assert_eq!(plain_on(Os::Windows, deeper), deeper);
    }

    /// `name` found in the Windows directory `dir`, as a walk does it:
    /// what is read, and what is given for it.
    fn found(dir: &str, name: &str) -> (String, String) {
        let read = literal_on(Os::Windows, Path::new(dir));
        let read = read.to_str().unwrap();
        let end = if read.ends_with('\\') { "" } else { r"\" };
        let read = format!("{read}{end}{name}");
        let given = plain_on(Os::Windows, &read);
        (read, given)
    }

    #[test]
    fn a_file_found_in_a_plain_directory_is_read_by_its_own_name() {
        let long = "n".repeat(255);
        for name in ["a.md", "a.", "a ", "aux.md", "con", &long] {
            let (read, given) = found(r"C:\proj", name);
            assert_eq!(read, format!(r"\\?\C:\proj\{name}"));
            assert_eq!(given, joined(r"C:\proj", name), "as `join` gives it");
        }
        assert_eq!(found(r"C:\", "aux").0, r"\\?\C:\aux");
        assert_eq!(
            found(r"\\server\share\proj", "a."),
            (
                r"\\?\UNC\server\share\proj\a.".to_owned(),
                r"\\?\UNC\server\share\proj\a.".to_owned()
            )
        );
        assert_eq!(
            found(r"\\server\share\proj", "a.md").1,
            r"\\server\share\proj\a.md"
        );
    }

    #[test]
    fn a_long_directory_is_read_in_the_extended_form() {
        let dir = format!(r"C:\proj\{}\{}", "d".repeat(150), "e".repeat(150));
        let literal = literal_on(Os::Windows, Path::new(&dir));
        assert_eq!(literal.to_str(), Some(&*format!(r"\\?\{dir}")));
    }

    #[test]
    fn a_directory_without_an_extended_form_is_read_as_it_is_written() {
        for dir in [
            r"\\?\C:\proj",
            "docs",
            ".",
            "C:",
            r"C:\proj.",
            r"\\.\C:\proj",
        ] {
            let literal = literal_on(Os::Windows, Path::new(dir));
            assert_eq!(literal.to_str(), Some(dir));
        }
        let literal = literal_on(Os::Unix, Path::new(r"C:\proj"));
        assert_eq!(literal.to_str(), Some(r"C:\proj"));
    }

    #[test]
    fn a_typed_name_windows_reads_otherwise_is_the_file_in_the_directory() {
        let typed = |path| typed_on(Os::Windows, Path::new(r"C:\work\docs"), path);
        for (path, file) in [
            ("con", r"docs\con"),
            ("./nul.txt", r"docs\nul.txt"),
            ("a.", r"docs\a."),
            ("../b./c.md", r"b.\c.md"),
        ] {
            assert_eq!(
                typed(path).to_str(),
                Some(&*format!(r"\\?\C:\work\{file}")),
                "{path}"
            );
        }
        for path in ["a.md", "../a.md", "sub/a.md", ".", "", r"\a.md"] {
            assert_eq!(typed(path).to_str(), Some(path));
        }
        for path in ["con", "a.", "../a."] {
            let typed = typed_on(Os::Unix, Path::new("/work"), path);
            assert_eq!(typed.to_str(), Some(path));
        }
    }
}
