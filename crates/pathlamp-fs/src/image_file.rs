//! Which image files a document may have opened. A link is opened when the
//! reader follows it, an image when the document is opened, so a document
//! from somebody else must not reach outside its project.

use std::fs::File;
use std::path::{Path, PathBuf};

use pathlamp_platform::beneath::Tree;

/// An image file that may be read: open, so that what is read is what was
/// judged, and by the path it has with every link followed.
#[derive(Debug)]
pub struct ImageFile {
    pub path: PathBuf,
    pub file: File,
}

/// Where the images of one document may be.
#[derive(Debug, Clone)]
pub struct ImageRoot {}

impl ImageRoot {
    /// For the document `from`, read in the working directory `cwd` by the
    /// user whose home directory is `home`.
    pub fn of(
        _tree: &dyn Tree,
        _from: &Path,
        _cwd: &Path,
        _home: Option<&Path>,
    ) -> Option<ImageRoot> {
        None
    }

    /// The file of the image `target`, as written in the document, when it
    /// may be opened.
    pub fn open(&self, _tree: &dyn Tree, _target: &str) -> Option<ImageFile> {
        None
    }
}
