//! Which image files a document may have opened. A link is opened when the
//! reader follows it, an image when the document is opened, so a document
//! from somebody else must not reach outside its project.

use std::collections::VecDeque;
use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::path::{Component, Path, PathBuf};

use pathlamp_platform::beneath::Tree;
use pathlamp_platform::links::Node;
use pathlamp_platform::os::{Os, current_os};
use pathlamp_platform::paths;

use crate::percent_decode;

/// An image file that may be read: open, so that what is read is what was
/// judged, and by the path it has with every link followed.
#[derive(Debug)]
pub struct ImageFile {
    pub path: PathBuf,
    pub file: File,
}

/// Where the images of one document may be.
///
/// Hard links and mounts below the root are followed: a file that one of
/// them puts there lies in the root by its name.
#[derive(Debug, Clone)]
pub struct ImageRoot {
    /// The root, canonical.
    root: PathBuf,
    /// The document's directory, below the root.
    dir: PathBuf,
    /// Only what lies in the root itself, in no directory below it.
    flat: bool,
}

impl ImageRoot {
    /// For the document `from`, read in the working directory `cwd` by the
    /// user whose home directory is `home`. The root is the nearest
    /// directory above the document with a `.git`; else the working
    /// directory, when the document is below it; else the document's own.
    /// The top of a disk, the home directory and a directory above it are
    /// all of somebody's files and no project: neither a `.git` there nor
    /// working there makes one the root. A document that lies in such a
    /// directory itself shows only what lies right beside it, in no folder
    /// below, and nothing in a folder is looked at for it.
    ///
    /// A relative `from` is one in `cwd`.
    pub fn of(tree: &dyn Tree, from: &Path, cwd: &Path, home: Option<&Path>) -> Option<ImageRoot> {
        let document = tree.real_path(&cwd.join(from)).ok()?;
        let dir = document.parent()?;
        let home = home.and_then(|home| tree.real_path(home).ok());
        let may_be_root = |root: &Path| {
            root.parent().is_some()
                && !home
                    .as_ref()
                    .is_some_and(|home| paths::below(home, root).is_some())
        };
        // The nearest `.git` ends the search, whether it counts or not.
        let git = dir
            .ancestors()
            .find(|above| tree.node(&above.join(".git")).is_ok())
            .filter(|git| may_be_root(git));
        let working = || {
            let cwd = tree.real_path(cwd).ok()?;
            (may_be_root(&cwd) && paths::below(dir, &cwd).is_some()).then_some(cwd)
        };
        let root = git.map(Path::to_path_buf).or_else(working);
        let root = root.unwrap_or_else(|| dir.to_path_buf());
        // Only the document's own directory is a root that may not be one.
        let flat = !may_be_root(&root);
        let dir = paths::below(dir, &root)?.to_path_buf();
        Some(ImageRoot { root, dir, flat })
    }

    /// The file of the image `target`, as written in the document, when it
    /// may be opened. A `?query` or a `#fragment` is taken off when there
    /// is no file with the name as written.
    ///
    /// The path is judged as text first: nothing is looked at for one that
    /// is not below the root as written. Then links are followed here, one
    /// step at a time, and a step that leaves the root refuses the file,
    /// also when a later one would come back.
    pub fn open(&self, tree: &dyn Tree, target: &str) -> Option<ImageFile> {
        let without_suffix = target.split(['?', '#']).next().unwrap_or_default();
        let name = percent_decode(target);
        let without_suffix = percent_decode(without_suffix);
        match self.walk(tree, &name) {
            Err(Miss::NoFile) if without_suffix != name => self.walk(tree, &without_suffix),
            walked => walked,
        }
        .ok()
    }

    fn walk(&self, tree: &dyn Tree, name: &str) -> Result<ImageFile, Miss> {
        let written = written(current_os(), &self.dir, name).ok_or(Miss::NoFile)?;
        let mut ahead: VecDeque<OsString> = steps(&written);
        // What has been gone through, all of it directories and no links.
        let mut below = PathBuf::new();
        let mut links = 0;
        while let Some(step) = ahead.pop_front() {
            if step == ".." {
                if !below.pop() {
                    return Err(Miss::Refused);
                }
                continue;
            }
            if !is_step(current_os(), &step) {
                return Err(Miss::Refused);
            }
            // A step with more after it would be a folder to look into.
            if self.flat && !ahead.is_empty() {
                return Err(Miss::Refused);
            }
            let next = below.join(&step);
            match tree.node(&self.root.join(&next)) {
                Ok(Node::Directory) => below = next,
                Ok(Node::File) if ahead.is_empty() => {
                    let file = tree.open(&self.root, &next).map_err(|_| Miss::Refused)?;
                    let path = self.root.join(next);
                    return Ok(ImageFile { path, file });
                }
                Ok(Node::Link(target)) => {
                    links += 1;
                    if links > LINKS_AT_MOST {
                        return Err(Miss::Refused);
                    }
                    // One with a root or a drive begins again at the top.
                    let from_the_top = target.has_root()
                        || matches!(target.components().next(), Some(Component::Prefix(_)));
                    let target = match from_the_top {
                        true => {
                            let rest = paths::below(&target, &self.root).ok_or(Miss::Refused)?;
                            below.clear();
                            rest
                        }
                        false => &target,
                    };
                    let mut steps = steps(target);
                    steps.append(&mut ahead);
                    ahead = steps;
                }
                Ok(Node::File | Node::Other) => return Err(Miss::Refused),
                Err(_) => return Err(Miss::NoFile),
            }
        }
        // The end is a directory.
        Err(Miss::Refused)
    }
}

/// How many links one path may go through, as Linux has it.
const LINKS_AT_MOST: usize = 40;

/// Why a name gives no file.
enum Miss {
    /// There is nothing of that name, or it names nothing.
    NoFile,
    /// There is something, and it is not to be read.
    Refused,
}

/// The names of `path`, `..` among them.
fn steps(path: &Path) -> VecDeque<OsString> {
    path.components()
        .filter(|part| matches!(part, Component::Normal(_) | Component::ParentDir))
        .map(|part| part.as_os_str().to_owned())
        .collect()
}

/// Where `name`, written in a document of the directory `dir` below the
/// root, leads below the root, by its text alone; `None` when that is not
/// below the root, or is no name of a file at all. `..` is applied to the
/// text, as in an address.
fn written(os: Os, dir: &Path, name: &str) -> Option<PathBuf> {
    let windows = os == Os::Windows;
    let name = match windows {
        true => name.replace('\\', "/"),
        false => name.to_owned(),
    };
    let name = name.as_str();
    let two_separators = name
        .bytes()
        .take(2)
        .filter(|byte| matches!(byte, b'/' | b'\\'))
        .count()
        == 2;
    // What ends so is a directory.
    let last = name.rsplit('/').next().unwrap_or_default();
    let no_file = matches!(last, "" | "." | "..");
    if no_file || name.contains('\0') || two_separators || has_scheme(name) {
        return None;
    }
    let mut below = match name.starts_with('/') {
        true => PathBuf::new(),
        false => dir.to_path_buf(),
    };
    let mut names = name.split('/').peekable();
    // Nothing is expanded, so `~/x` would name what nobody means.
    if names.peek() == Some(&"~") {
        return None;
    }
    for name in names {
        match name {
            "" | "." => {}
            ".." => {
                if !below.pop() {
                    return None;
                }
            }
            name if is_name(os, name) => below.push(name),
            _ => return None,
        }
    }
    Some(below)
}

/// Whether `step`, a part of a path or of what a link says, may be gone
/// through on `os`.
fn is_step(os: Os, step: &OsStr) -> bool {
    step.to_str()
        .map_or(os != Os::Windows, |name| is_name(os, name))
}

/// Whether `name`, one part of a path, is taken on `os` as it is written.
/// Windows drops dots and spaces at its end, gives a device for some
/// names, and a `:` names a stream of a file.
fn is_name(os: Os, name: &str) -> bool {
    os != Os::Windows || paths::is_literal(name) && !name.contains(':')
}

/// Whether `name` begins as an address does, `https:` or `file:`. A drive,
/// `C:`, does too.
fn has_scheme(name: &str) -> bool {
    name.split_once(':').is_some_and(|(scheme, _)| {
        scheme.starts_with(|c: char| c.is_ascii_alphabetic())
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn below(os: Os, name: &str) -> Option<String> {
        written(os, Path::new("docs"), name).map(|path| path.to_str().unwrap().replace('\\', "/"))
    }

    #[test]
    fn windows_refuses_a_server_a_device_and_a_stream() {
        for name in [
            r"\\server\x.png",
            r"\/server/x.png",
            r"\\?\C:\x.png",
            r"\\.\pipe\x",
            "C:x.png",
            r"C:\x.png",
            "nul",
            "img/CON.png",
            r"img\com1.png",
            "img/aux.d/x.png",
            "img/x.png:stream",
            "./x.png::$DATA",
            "x.png.",
            "x.png ",
            "img /x.png",
            r"..\..\x.png",
            ".. /x.png",
            r"~\x.png",
        ] {
            assert_eq!(below(Os::Windows, name), None, "{name:?}");
        }
    }

    #[test]
    fn windows_takes_a_backslash_for_a_separator() {
        for (name, path) in [
            (r"img\x.png", "docs/img/x.png"),
            (r"..\img\x.png", "img/x.png"),
            (r"\img\x.png", "img/x.png"),
            ("console.png", "docs/console.png"),
        ] {
            assert_eq!(below(Os::Windows, name).as_deref(), Some(path), "{name:?}");
        }
    }

    /// What cannot be read as text cannot be judged.
    #[test]
    fn windows_refuses_a_step_that_is_no_text() {
        // Only a Unix can make one here; Windows has its own such names.
        if let Some(step) = paths::os_string(vec![b'a', 0xFF]) {
            assert!(!is_step(Os::Windows, &step));
            assert!(is_step(Os::Unix, &step));
        }
    }

    #[test]
    fn elsewhere_these_are_names() {
        for name in ["nul", "x.png.", r"img\x.png", "img/x.png:1"] {
            let path = format!("docs/{}", name.replace('\\', "/"));
            assert_eq!(below(Os::Unix, name), Some(path), "{name:?}");
        }
    }
}
