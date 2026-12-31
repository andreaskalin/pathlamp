// Links in a project that lead to another server, as Windows reads them,
// for tests on a Unix system. The text of such a link is
// `\\srv\share`, which here is one name in the link's own directory:
// what is put there shows by what comes of it whether the link was
// followed. No server is named to the system, and none is contacted.

// Not every test needs all of it.
#![allow(dead_code)]

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use pathlamp_platform::links::{self, Node};
use pathlamp_platform::os::Os;
use pathlamp_platform::paths;
use pathlamp_platform::sight::{Look, Sight};

/// What a link to a share says; also the name, in the directory of the
/// link, of what it leads to here.
pub const SHARE: &str = r"\\srv\share";

/// Makes `link` one to the share, and gives the path of what it leads to
/// here, where nothing is yet.
pub fn link_to_share(link: &Path) -> PathBuf {
    link_to(link, SHARE);
    link.with_file_name(SHARE)
}

/// Makes `link` a symbolic link that says `text`.
pub fn link_to(link: &Path, text: impl AsRef<Path>) {
    std::os::unix::fs::symlink(text, link).unwrap();
}

/// The disk, with a note of each look that would go where one of the links
/// `away` leads, on Windows.
#[derive(Default)]
pub struct Watched {
    /// The links that lead away, and those before them that lead to one.
    away: Vec<PathBuf>,
    /// The links that cannot be read.
    unreadable: Vec<PathBuf>,
    asked: Mutex<Vec<PathBuf>>,
    contacts: Mutex<Vec<String>>,
}

impl Watched {
    pub fn new(away: &[&Path]) -> Watched {
        Watched {
            away: away.iter().map(|link| link.to_path_buf()).collect(),
            ..Watched::default()
        }
    }

    /// With `link` one that cannot be read, as those of WSL.
    pub fn with_unreadable(mut self, link: &Path) -> Watched {
        self.unreadable.push(link.to_path_buf());
        self.away.push(link.to_path_buf());
        self
    }

    /// By Windows' rules for paths.
    pub fn sight(self: &Arc<Self>) -> Sight {
        Sight::new(Os::Windows, self.clone())
    }

    fn note(&self, what: &str, path: &Path, through: impl Fn(&Path) -> bool) {
        self.asked.lock().unwrap().push(path.to_path_buf());
        if self.away.iter().any(|link| through(link)) {
            let contact = format!("{what} {}", path.display());
            self.contacts.lock().unwrap().push(contact);
        }
    }

    /// The looks that would have contacted a server since the last call.
    pub fn contacts(&self) -> Vec<String> {
        std::mem::take(&mut self.contacts.lock().unwrap())
    }

    #[track_caller]
    pub fn assert_no_contact(&self, what: &str) {
        let contacts = self.contacts();
        assert!(contacts.is_empty(), "{what} contacted by {contacts:#?}");
    }

    /// The paths asked for since the last call.
    pub fn asked(&self) -> Vec<PathBuf> {
        std::mem::take(&mut self.asked.lock().unwrap())
    }
}

impl Look for Watched {
    fn exists(&self, path: &Path) -> bool {
        self.note("exists", path, |link| path.starts_with(link));
        path.exists()
    }

    fn canonicalize(&self, path: &Path) -> io::Result<PathBuf> {
        self.note("canonicalize", path, |link| path.starts_with(link));
        paths::canonicalize(path)
    }

    fn node(&self, path: &Path) -> io::Result<Node> {
        // The link itself may be looked at, and nothing behind it.
        let behind = |link: &Path| path != link && path.starts_with(link);
        self.note("node", path, behind);
        if self.unreadable.iter().any(|link| link == path) {
            return Err(io::Error::other("Unsupported reparse point type"));
        }
        links::node(path)
    }
}

/// A directory of its own, canonical, removed when dropped.
pub struct Place {
    pub dir: PathBuf,
    _temp: tempfile::TempDir,
}

impl Place {
    pub fn new() -> Place {
        let temp = tempfile::Builder::new()
            .prefix("pathlamp-links-away-")
            .tempdir()
            .unwrap();
        Place {
            dir: paths::canonicalize(temp.path()).unwrap(),
            _temp: temp,
        }
    }

    /// Writes `text` to `file`, with the directories above it.
    pub fn write(&self, file: impl AsRef<Path>, text: &str) -> PathBuf {
        let file = self.dir.join(file);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, text).unwrap();
        file
    }

    pub fn directory(&self, name: &str) -> PathBuf {
        let dir = self.dir.join(name);
        fs::create_dir_all(&dir).unwrap();
        dir
    }
}
