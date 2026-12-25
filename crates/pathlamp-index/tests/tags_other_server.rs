//! The files a `tags` file names are read to find the line of a pattern.
//! The `tags` file comes with the project, so a name on another server is
//! dropped before anything looks at it: on Windows a look alone contacts
//! the server. The look here notes every path it is asked for, and paths
//! are read as on Windows on every system.
//!
//! The look never asks the disk for a path that names the server `evil`.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use pathlamp_index::TagsFile;
use pathlamp_platform::os::Os;
use pathlamp_platform::paths;
use pathlamp_platform::sight::{Look, Sight};

const HEADER: &str = "!_TAG_FILE_SORTED\t1\t/0=unsorted, 1=sorted, 2=foldcase/\n";

const FORMS: [&str; 9] = [
    r"\\evil\share\x.rs",
    "//evil/share/x.rs",
    r"\/EVIL/share\x.rs",
    r"\\evil@SSL@443\share\x.rs",
    r"\\?\UNC\evil\share\x.rs",
    r"\\.\UNC\evil\share\x.rs",
    r"\\.\C:\..\UNC\evil\share\x.rs",
    r"\\?\GLOBALROOT\Device\Mup\evil\share\x.rs",
    r"\\.\pipe\evil",
];

/// The disk, with a note of each path it is asked for.
#[derive(Default)]
struct Noted(Mutex<Vec<String>>);

impl Noted {
    /// Notes `path`; whether the disk may be asked for it.
    fn note(&self, path: &Path) -> bool {
        let text = path.to_string_lossy().into_owned();
        let harmless = !names_evil(&text);
        self.0.lock().unwrap().push(text);
        harmless
    }

    /// The paths asked for since the last call.
    fn take(&self) -> Vec<String> {
        std::mem::take(&mut self.0.lock().unwrap())
    }
}

fn names_evil(path: &str) -> bool {
    path.to_ascii_lowercase().contains("evil")
}

impl Look for Noted {
    fn exists(&self, path: &Path) -> bool {
        self.note(path) && path.exists()
    }

    fn canonicalize(&self, path: &Path) -> io::Result<PathBuf> {
        if self.note(path) {
            paths::canonicalize(path)
        } else {
            Err(io::ErrorKind::NotFound.into())
        }
    }
}

/// A project with `lib.rs`, whose second line is `fn here() {}`, and a
/// `tags` file.
struct Project {
    root: PathBuf,
    noted: Arc<Noted>,
    _temp: tempfile::TempDir,
}

impl Project {
    fn new() -> Project {
        let temp = tempfile::Builder::new()
            .prefix("pathlamp-tags-server-")
            .tempdir()
            .unwrap();
        let root = paths::canonicalize(temp.path()).unwrap();
        fs::write(root.join("lib.rs"), "\nfn here() {}\n").unwrap();
        Project {
            root,
            noted: Arc::default(),
            _temp: temp,
        }
    }

    /// The lines of the definitions of `here`, which `tags` says are in
    /// `file` at `address`.
    fn lines(&self, os: Os, file: &str, address: &str) -> Vec<usize> {
        let tags = self.root.join("tags");
        fs::write(&tags, format!("{HEADER}here\t{file}\t{address};\"\tf\n")).unwrap();
        let tags = TagsFile::open(&tags)
            .unwrap()
            .with_sight(Sight::new(os, self.noted.clone()));
        let hints = tags.lookup("here");
        hints.into_iter().map(|hint| hint.line).collect()
    }
}

const PATTERN: &str = "/^fn here() {}$/";

#[test]
fn a_file_on_another_server_is_not_looked_at_for_a_pattern() {
    let project = Project::new();
    for file in FORMS {
        let lines = project.lines(Os::Windows, file, PATTERN);
        let asked = project.noted.take();
        assert!(
            !asked.iter().any(|path| names_evil(path)),
            "{file} was looked at: {asked:?}"
        );
        assert!(lines.is_empty(), "{file}");
    }
}

/// An entry with a line needs no look at all here; the caller checks it.
#[test]
fn a_file_on_another_server_is_not_looked_at_for_a_line_number() {
    let project = Project::new();
    for file in FORMS {
        project.lines(Os::Windows, file, "2");
        let asked = project.noted.take();
        assert!(!asked.iter().any(|path| names_evil(path)), "{asked:?}");
    }
}

/// The control: the look sees a file of the project, relative or not.
#[test]
fn a_file_of_the_project_is_looked_at_and_read() {
    let project = Project::new();
    let absolute = project.root.join("lib.rs");
    for file in ["lib.rs", "./lib.rs", absolute.to_str().unwrap()] {
        assert_eq!(project.lines(Os::Windows, file, PATTERN), [2], "{file}");
        let asked = project.noted.take();
        assert!(
            asked.iter().any(|path| path.ends_with("lib.rs")),
            "{asked:?}"
        );
    }
}

/// `//tmp/...` is a file here and a share of the server `tmp` to Windows.
#[cfg(unix)]
#[test]
fn a_file_with_two_slashes_is_read_here_and_not_as_on_windows() {
    let project = Project::new();
    let file = format!("/{}/lib.rs", project.root.display());
    assert_eq!(project.lines(Os::Unix, &file, PATTERN), [2]);
    project.noted.take();

    assert!(project.lines(Os::Windows, &file, PATTERN).is_empty());
    let asked = project.noted.take();
    assert!(
        !asked.iter().any(|path| path.starts_with("//")),
        "{asked:?}"
    );
}
