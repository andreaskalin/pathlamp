//! Where a path leads when a program looks at it, found out without such
//! a look: on Windows a symbolic link or a junction may lead to a server,
//! which a look at anything behind it contacts.

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use crate::os::Os;
use crate::paths;

/// What is at a path, a symbolic link not followed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Node {
    Directory,
    /// A regular file.
    File,
    /// A symbolic link or a junction, and what is written in it.
    Link(PathBuf),
    /// A pipe, a socket, a device.
    Other,
}

/// What is at `path` on the disk, a link at its end not followed. The error
/// is [`io::ErrorKind::PermissionDenied`] only when `path` itself may not be
/// looked at, not when it is a link that may not be read.
pub fn node(path: &Path) -> io::Result<Node> {
    let metadata = std::fs::symlink_metadata(path)?;
    Ok(if metadata.is_symlink() {
        Node::Link(
            std::fs::read_link(path).map_err(|error| match error.kind() {
                io::ErrorKind::PermissionDenied => io::Error::other(error),
                _ => error,
            })?,
        )
    } else if metadata.is_dir() {
        Node::Directory
    } else if metadata.is_file() {
        Node::File
    } else {
        Node::Other
    })
}

/// Where a path leads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Leads {
    /// Nowhere: a part of it is not there.
    Nowhere,
    /// To this computer, or to the server that the base is on.
    Here,
    /// Elsewhere, or nobody can tell: it is not to be looked at unless the
    /// reader asks for it.
    Away(Why),
}

/// Why a path is said to lead away.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Why {
    /// It leads to another server, or to a device.
    Elsewhere,
    /// Where it leads cannot be told: a link that cannot be read, or whose
    /// text says it in no way that is sure, or too many links.
    Untold,
    /// The system does not let a part of it be looked at.
    Unseen,
}

impl Leads {
    /// Why it leads away, when it does.
    pub fn away(self) -> Option<Why> {
        match self {
            Leads::Away(why) => Some(why),
            Leads::Nowhere | Leads::Here => None,
        }
    }
}

impl fmt::Display for Why {
    /// To go after "it", or after the name of the file.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Why::Elsewhere => "leads to another server or to a device",
            Why::Untold => "may lead away, and pathlamp cannot tell where it leads",
            Why::Unseen => "goes through a part that could not be looked at",
        })
    }
}

/// The links that are gone through before it is said that nobody can tell.
const MOST_LINKS: usize = 40;

/// Where `path` leads on `os`, for a reader whose own directory is the
/// canonical `base`. `node` says what one path is, a link at its end not
/// followed, and is all that looks at the disk. It is never asked for a
/// path with a link before its end, and never off Windows.
///
/// The parts that `path` shares with `base` are not looked at. A `path`
/// that is not absolute leads nobody can tell where.
pub fn leads_on(
    os: Os,
    path: &Path,
    base: &Path,
    node: &mut dyn FnMut(&Path) -> io::Result<Node>,
) -> Leads {
    if os != Os::Windows {
        return Leads::Here;
    }
    walk(path, base, node).unwrap_or_else(Leads::Away)
}

/// [`leads_on`] by Windows' rules; the error is why `path` leads away.
fn walk(
    path: &Path,
    base: &Path,
    node: &mut dyn FnMut(&Path) -> io::Result<Node>,
) -> Result<Leads, Why> {
    let mut at = Place::of(path, base)?;
    let shared = match Place::of(base, base) {
        Ok(base) if base.top.eq_ignore_ascii_case(&at.top) => {
            let pairs = at.names.iter().zip(&base.names);
            pairs.take_while(|(name, own)| name == own).count()
        }
        _ => 0,
    };
    // The names that are still to be gone through, the next one last.
    let mut ahead = at.names.split_off(shared);
    ahead.reverse();
    let mut links = 0;
    while let Some(name) = ahead.pop() {
        if name == ".." {
            at.names.pop().ok_or(Why::Untold)?;
            continue;
        }
        at.names.push(name);
        match node(&at.path()) {
            Ok(Node::Directory) => {}
            Ok(Node::File | Node::Other) if ahead.is_empty() => {}
            Ok(Node::File | Node::Other) => return Ok(Leads::Nowhere),
            Ok(Node::Link(text)) => {
                links += 1;
                if links > MOST_LINKS {
                    return Err(Why::Untold);
                }
                ahead.extend(at.follow(&text, base)?.into_iter().rev());
            }
            Err(error) => {
                return match error.kind() {
                    io::ErrorKind::NotFound
                    | io::ErrorKind::NotADirectory
                    | io::ErrorKind::InvalidFilename
                    | io::ErrorKind::InvalidInput => Ok(Leads::Nowhere),
                    io::ErrorKind::PermissionDenied => Err(Why::Unseen),
                    _ => Err(Why::Untold),
                };
            }
        }
    }
    Ok(Leads::Here)
}

/// A place by Windows' rules, on this computer or on the reader's server.
struct Place {
    /// The drive, the volume or the share, in the extended form, in which
    /// every name after it is taken as it is written; empty for a path of
    /// a Unix system, which only a test there has.
    top: String,
    names: Vec<String>,
}

impl Place {
    /// The place that the absolute `path` names, nothing looked at.
    fn of(path: &Path, base: &Path) -> Result<Place, Why> {
        let text = path.to_str().ok_or(Why::Untold)?;
        if !cfg!(windows) && text.starts_with('/') && !text.starts_with("//") {
            let names = names_of(text.split('/'), true)?;
            let top = String::new();
            return above_applied(names).map(|names| Place { top, names });
        }
        let text = text.replace('/', r"\");
        let (top, rest, literal) = top_of(&text, base)?;
        let names = names_of(rest.split('\\'), literal)?;
        // Taken as it is written, `..` is not known to be a step up.
        if literal && names.iter().any(|name| name == "..") {
            return Err(Why::Untold);
        }
        let names = above_applied(names)?;
        Ok(Place { top, names })
    }

    fn path(&self) -> PathBuf {
        let separator = if self.top.is_empty() { "/" } else { r"\" };
        let mut text = self.top.clone();
        for name in &self.names {
            text.push_str(separator);
            text.push_str(name);
        }
        if self.names.is_empty() {
            text.push_str(separator);
        }
        text.into()
    }

    /// Goes from the link at this place, which says `text`, to where the
    /// names that are returned go on from. The text is judged here, before
    /// anything that it names is looked at.
    fn follow(&mut self, text: &Path, base: &Path) -> Result<Vec<String>, Why> {
        let text = text.to_str().ok_or(Why::Untold)?.replace('/', r"\");
        let is_rooted = text.starts_with('\\');
        let names = if text.starts_with(r"\\")
            || text.starts_with(r"\??\")
            || text.as_bytes().get(1) == Some(&b':')
        {
            let (top, rest, literal) = top_of(&text, base)?;
            let names = names_of(rest.split('\\'), literal)?;
            self.top = top;
            self.names.clear();
            names
        } else {
            let names = names_of(text.split('\\'), false)?;
            // The system's own name for a device, which is not on a disk.
            if is_rooted && names.first().is_some_and(|name| is_of_the_system(name)) {
                return Err(Why::Elsewhere);
            }
            if is_rooted {
                self.names.clear();
            } else {
                self.names.pop();
            }
            names
        };
        if names.is_empty() && text.is_empty() {
            return Err(Why::Untold);
        }
        // Whether `a\..` is nothing, or goes through `a`, is not known.
        let steps_up = names.iter().take_while(|name| *name == "..").count();
        if names[steps_up..].iter().any(|name| name == "..") {
            return Err(Why::Untold);
        }
        Ok(names)
    }
}

/// Whether `name` is a directory at the top of the system's own names,
/// where its devices and servers are.
fn is_of_the_system(name: &str) -> bool {
    ["Device", "DosDevices", "GLOBAL??", "??"]
        .iter()
        .any(|own| own.eq_ignore_ascii_case(name))
}

/// The drive, the volume or the share at the beginning of the absolute
/// Windows path `text`, which has `\` alone, in the extended form; what
/// comes after it; and whether the names there are taken as they are
/// written.
fn top_of<'a>(text: &'a str, base: &Path) -> Result<(String, &'a str, bool), Why> {
    let verbatim = text
        .strip_prefix(r"\\?\")
        .or_else(|| text.strip_prefix(r"\??\"));
    let named = verbatim.or_else(|| text.strip_prefix(r"\\.\"));
    let (first, rest) = named.unwrap_or(text).split_once('\\').unwrap_or_default();
    // The rule on the text knows no volume, which is a disk here.
    if verbatim.is_some() && is_volume(first) {
        return Ok((format!(r"\\?\{first}"), rest, true));
    }
    if paths::other_server_on(Os::Windows, Path::new(text), base) {
        return Err(Why::Elsewhere);
    }
    if paths::is_drive(first) {
        return Ok((format!(r"\\?\{first}"), rest, verbatim.is_some()));
    }
    let share = match named {
        Some(_) if first.eq_ignore_ascii_case("UNC") => rest,
        Some(_) => return Err(Why::Untold),
        None => text.strip_prefix(r"\\").ok_or(Why::Untold)?,
    };
    let (server, rest) = share.split_once('\\').ok_or(Why::Untold)?;
    let (share, rest) = rest.split_once('\\').unwrap_or((rest, ""));
    if !paths::is_literal(share) {
        return Err(Why::Untold);
    }
    let top = format!(r"\\?\UNC\{server}\{share}");
    Ok((top, rest, verbatim.is_some()))
}

/// Whether `name` is `Volume{…}` with a GUID.
fn is_volume(name: &str) -> bool {
    let Some(("Volume", guid)) = name.strip_suffix('}').and_then(|name| name.split_once('{'))
    else {
        return false;
    };
    let is_hex = |part: &str| part.bytes().all(|byte| byte.is_ascii_hexdigit());
    let lengths = [8, 4, 4, 4, 12];
    let parts: Vec<&str> = guid.split('-').collect();
    parts.len() == lengths.len()
        && parts
            .iter()
            .zip(lengths)
            .all(|(part, length)| part.len() == length && is_hex(part))
}

/// The names among `parts`. One that the system may read as another is an
/// error, but where it is taken as it is written (`literal`).
fn names_of<'a>(parts: impl Iterator<Item = &'a str>, literal: bool) -> Result<Vec<String>, Why> {
    parts
        .filter(|part| !part.is_empty() && *part != ".")
        .map(|part| {
            // What follows a colon is a stream of the file or directory.
            let name = part.split(':').next().unwrap_or_default();
            let is_sure = part == ".." || literal || paths::is_literal(part);
            (is_sure && !name.is_empty())
                .then(|| name.to_owned())
                .ok_or(Why::Untold)
        })
        .collect()
}

/// `names` with each `..` applied to the text, as Windows does itself
/// before it looks at a path.
fn above_applied(names: Vec<String>) -> Result<Vec<String>, Why> {
    let mut applied = Vec::with_capacity(names.len());
    for name in names {
        if name == ".." {
            applied.pop().ok_or(Why::Untold)?;
        } else {
            applied.push(name);
        }
    }
    Ok(applied)
}
