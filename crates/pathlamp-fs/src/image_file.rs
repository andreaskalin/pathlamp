//! Which image files a document may have opened. A link is opened when the
//! reader follows it, an image when the document is opened, so a document
//! from somebody else must not reach outside its project.

use std::fs::File;
use std::path::{Path, PathBuf};

use pathlamp_platform::beneath::Tree;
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
        let written = match name.strip_prefix('/') {
            Some(below_root) => self.root.join(below_root),
            None => self.root.join(&self.dir).join(name),
        };
        let path = tree.canonicalize(&written).ok()?;
        let below = paths::below(&path, &self.root)?;
        let file = tree.open(&self.root, below).ok()?;
        Some(ImageFile { path, file })
    }
}
