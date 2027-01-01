//! Which servers a document's text may name a path on: the document's own
//! and the project root's. By Windows' rules on every system; nothing
//! here asks the disk.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use pathlamp_fs::{Ask, Resolved, resolve_in};
use pathlamp_platform::links::Node;
use pathlamp_platform::os::Os;
use pathlamp_platform::sight::{Look, Sight};

/// A disk with one file, and a note of each path asked for, with `/`.
struct Noted {
    file: &'static str,
    asked: Mutex<Vec<String>>,
}

impl Look for Noted {
    fn exists(&self, path: &Path) -> bool {
        let path = path.to_string_lossy().replace('\\', "/");
        let there = path == self.file;
        self.asked.lock().unwrap().push(path);
        there
    }

    fn canonicalize(&self, path: &Path) -> io::Result<PathBuf> {
        if self.exists(path) {
            Ok(path.to_path_buf())
        } else {
            Err(io::ErrorKind::NotFound.into())
        }
    }

    fn node(&self, path: &Path) -> io::Result<Node> {
        let path = path.to_string_lossy().replace('\\', "/");
        let below = self.file.strip_prefix(&path);
        self.asked.lock().unwrap().push(path);
        match below {
            Some("") => Ok(Node::File),
            Some(rest) if rest.starts_with('/') => Ok(Node::Directory),
            _ => Err(io::ErrorKind::NotFound.into()),
        }
    }
}

/// `target`, in the text of `from`, with the root `root`, where only `file`
/// is there; and what was asked for.
fn resolve(target: &str, from: &str, root: &str, file: &'static str) -> (Resolved, Vec<String>) {
    let look = Arc::new(Noted {
        file,
        asked: Mutex::default(),
    });
    let sight = Sight::new(Os::Windows, look.clone());
    let resolved = resolve_in(&sight, Ask::Text, target, Path::new(from), Path::new(root));
    let asked = std::mem::take(&mut *look.asked.lock().unwrap());
    (resolved, asked)
}

/// The reader chose the root (`PATHLAMP_ROOT`, or where pathlamp was
/// started), so its server is as much the reader's own as the document's.
#[test]
fn a_file_under_a_root_on_a_share_is_found_from_a_document_on_a_drive() {
    let file = "//corp/home/notes/x.md";
    let (resolved, asked) = resolve("notes/x.md", "/c/docs/a.md", "//corp/home", file);
    assert!(resolved.exists && !resolved.unchecked, "{resolved:?}");
    assert!(asked.iter().any(|path| path == file), "{asked:?}");
}

/// The name says nothing of a server; the path it makes leaves its own.
#[test]
fn a_name_that_leaves_the_documents_share_is_not_looked_at() {
    let target = "../../../evil/x.md";
    let (resolved, asked) = resolve(target, "//corp/docs/a.md", "//corp/docs", "");
    assert!(resolved.unchecked && !resolved.exists, "{resolved:?}");
    assert!(asked.is_empty(), "{asked:?}");
}

/// The NT form begins with one separator, so that joined to a directory on
/// a share it looks like a path there; as it is written it names a server.
#[test]
fn a_name_that_is_a_server_only_as_written_is_not_looked_at() {
    let target = r"\??\UNC\evil\share\x.md";
    let (resolved, asked) = resolve(target, "//corp/docs/a.md", "//corp/docs", "");
    assert!(resolved.unchecked && !resolved.exists, "{resolved:?}");
    assert!(asked.is_empty(), "{asked:?}");
}

/// From a document on a drive the name goes up on the drive; under a root
/// on a share it would leave the share.
#[test]
fn a_name_that_leaves_the_roots_share_is_not_looked_at_there() {
    let target = "../../../evil/x.md";
    let (resolved, asked) = resolve(target, "/c/docs/a.md", "//corp/home", "");
    assert!(!resolved.exists, "{resolved:?}");
    assert!(
        !asked
            .iter()
            .any(|path| path.starts_with("//corp") && path.contains("..")),
        "{asked:?}"
    );
}
