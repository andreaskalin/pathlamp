//! Which image files a document may have opened. A link is opened when the
//! reader follows it, an image when the document is opened, so a document
//! from somebody else must not reach outside its project.

use std::fs::File;
use std::path::{Path, PathBuf};

use pathlamp_platform::beneath::Tree;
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
#[derive(Debug, Clone)]
pub struct ImageRoot {
    /// The root, canonical.
    root: PathBuf,
    /// The document's directory, below the root.
    dir: PathBuf,
}

impl ImageRoot {
    /// For the document `from`, read in the working directory `cwd` by the
    /// user whose home directory is `home`. The root is the nearest
    /// directory above the document with a `.git`; else the working
    /// directory, when the document is below it and it is neither the top
    /// of a disk nor the home directory; else the document's own.
    pub fn of(tree: &dyn Tree, from: &Path, cwd: &Path, home: Option<&Path>) -> Option<ImageRoot> {
        let document = tree.canonicalize(from).ok()?;
        let dir = document.parent()?;
        let home = home.and_then(|home| tree.canonicalize(home).ok());
        let git = dir
            .ancestors()
            .find(|above| tree.node(&above.join(".git")).is_ok());
        let working = tree.canonicalize(cwd).ok().filter(|cwd| {
            cwd.parent().is_some() && home.as_ref() != Some(cwd) && paths::below(dir, cwd).is_some()
        });
        let root = git.map(Path::to_path_buf).or(working);
        let root = root.unwrap_or_else(|| dir.to_path_buf());
        let dir = paths::below(dir, &root)?.to_path_buf();
        Some(ImageRoot { root, dir })
    }

    /// The file of the image `target`, as written in the document, when it
    /// may be opened. A `?query` is taken off when there is no file with
    /// the name as written.
    pub fn open(&self, tree: &dyn Tree, target: &str) -> Option<ImageFile> {
        let without_query = target.split('?').next().unwrap_or_default();
        self.open_name(tree, &percent_decode(target))
            .or_else(|| self.open_name(tree, &percent_decode(without_query)))
    }

    fn open_name(&self, tree: &dyn Tree, name: &str) -> Option<ImageFile> {
        let written = self.root.join(written(current_os(), &self.dir, name)?);
        let path = tree.canonicalize(&written).ok()?;
        let below = paths::below(&path, &self.root)?;
        let file = tree.open(&self.root, below).ok()?;
        Some(ImageFile { path, file })
    }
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

    #[test]
    fn elsewhere_these_are_names() {
        for name in ["nul", "x.png.", r"img\x.png", "img/x.png:1"] {
            let path = format!("docs/{}", name.replace('\\', "/"));
            assert_eq!(below(Os::Unix, name), Some(path), "{name:?}");
        }
    }
}
