//! A target on another server than its document is not looked at when
//! only the text asks (`docs/command-signatures.md`, `unchecked`): on
//! Windows a look alone contacts the server. The look here notes every
//! path it is asked for, so what is tested is that nobody asks, and paths
//! are read as on Windows on every system.
//!
//! The look never asks the disk for a path that names the server `evil`:
//! no test contacts it, on Windows either.

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use pathlamp_fs::{Ask, LinePos, Resolved, resolve_in};
use pathlamp_platform::links::Node;
use pathlamp_platform::os::Os;
use pathlamp_platform::paths;
use pathlamp_platform::sight::{Look, Sight};

/// Every way to write a path on the server `evil`, or on a device that
/// may lead to one.
const FORMS: [&str; 15] = [
    r"\\evil\share\x.md",
    "//evil/share/x.md",
    r"\/EVIL/share\x.md",
    "%5C%5Cevil%5Cshare%5Cx.md",
    "%5c%5cevil%5cshare%5cx.md",
    "%2F%2Fevil%2Fshare%2Fx.md",
    "/%2Fevil/share/x.md",
    r"\\evil@SSL@443\share\x.md",
    r"\\evil@8080\share\x.md",
    r"\\?\UNC\evil\share\x.md",
    "//?/UNC/evil/share/x.md",
    r"\\.\UNC\evil\share\x.md",
    r"\\.\C:\..\UNC\evil\share\x.md",
    r"\\?\GLOBALROOT\Device\Mup\evil\share\x.md",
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

/// A project with `docs/a.md` and `docs/b.md`.
struct Project {
    root: PathBuf,
    noted: Arc<Noted>,
    _temp: tempfile::TempDir,
}

impl Project {
    fn new() -> Project {
        let temp = tempfile::Builder::new()
            .prefix("pathlamp-other-server-")
            .tempdir()
            .unwrap();
        let root = paths::canonicalize(temp.path()).unwrap();
        for dir in [".git", "docs"] {
            fs::create_dir(root.join(dir)).unwrap();
        }
        for file in ["docs/a.md", "docs/b.md"] {
            fs::write(root.join(file), "# Usage\n").unwrap();
        }
        Project {
            root,
            noted: Arc::default(),
            _temp: temp,
        }
    }

    fn from(&self) -> PathBuf {
        self.root.join("docs").join("a.md")
    }

    fn resolve(&self, os: Os, ask: Ask, target: &str) -> Resolved {
        let sight = Sight::new(os, self.noted.clone());
        resolve_in(&sight, ask, target, &self.from(), &self.root)
    }
}

#[track_caller]
fn assert_not_looked_at(resolved: &Resolved, target: &str) {
    assert!(resolved.unchecked, "{target}: {resolved:?}");
    assert!(!resolved.exists, "{target}: {resolved:?}");
    assert!(resolved.outside_root, "{target}: {resolved:?}");
}

#[test]
fn no_form_of_another_server_is_looked_at_for_the_text() {
    let project = Project::new();
    for target in FORMS {
        let resolved = project.resolve(Os::Windows, Ask::Text, target);
        let asked = project.noted.take();
        assert!(
            !asked.iter().any(|path| names_evil(path)),
            "{target} was looked at: {asked:?}"
        );
        assert_not_looked_at(&resolved, target);
        assert!(
            names_evil(&resolved.path.to_string_lossy()),
            "{target} is not given back: {resolved:?}"
        );
    }
}

/// What follows the path is split off as from any other target.
#[test]
fn a_heading_or_a_line_in_a_file_there_is_given_and_not_looked_at() {
    let project = Project::new();
    for file in [
        r"\\evil\share\x.md",
        "//evil/share/x.md",
        "%5C%5Cevil%5Cshare%5Cx.md",
    ] {
        for (suffix, anchor, pos) in [
            ("#usage", Some("usage"), None),
            ("#L10", None, Some(LinePos { line: 10, col: 1 })),
            (":12:5", None, Some(LinePos { line: 12, col: 5 })),
        ] {
            let target = format!("{file}{suffix}");
            let resolved = project.resolve(Os::Windows, Ask::Text, &target);
            let asked = project.noted.take();
            assert!(!asked.iter().any(|path| names_evil(path)), "{asked:?}");
            assert_not_looked_at(&resolved, &target);
            assert_eq!(resolved.anchor.as_deref(), anchor, "{target}");
            assert_eq!(resolved.pos, pos, "{target}");
        }
    }
}

/// The control of the tests above: the same look sees these.
#[test]
fn a_target_the_reader_asks_for_is_looked_at() {
    let project = Project::new();
    for target in FORMS {
        let resolved = project.resolve(Os::Windows, Ask::Reader, target);
        let asked = project.noted.take();
        assert!(
            asked.iter().any(|path| names_evil(path)),
            "{target} was not looked at: {asked:?}"
        );
        assert!(!resolved.unchecked, "{target}: {resolved:?}");
    }
}

#[test]
fn a_target_on_this_machine_is_looked_at_as_before() {
    let project = Project::new();
    let absolute = project.root.join("docs").join("b.md");
    for target in ["b.md", "docs/b.md", "./b.md", absolute.to_str().unwrap()] {
        for ask in [Ask::Text, Ask::Reader] {
            let resolved = project.resolve(Os::Windows, ask, target);
            assert!(resolved.exists, "{target}: {resolved:?}");
            assert!(!resolved.unchecked, "{target}: {resolved:?}");
            assert!(!resolved.outside_root, "{target}: {resolved:?}");
        }
    }
    let missing = project.resolve(Os::Windows, Ask::Text, "missing.md");
    assert!(!missing.exists && !missing.unchecked && !missing.outside_root);
}

/// A disk with these files and nothing else.
struct Only(BTreeSet<PathBuf>);

impl Look for Only {
    fn exists(&self, path: &Path) -> bool {
        self.0.iter().any(|file| file.starts_with(path))
    }

    fn canonicalize(&self, path: &Path) -> io::Result<PathBuf> {
        if self.exists(path) {
            Ok(path.to_path_buf())
        } else {
            Err(io::ErrorKind::NotFound.into())
        }
    }

    fn node(&self, path: &Path) -> io::Result<Node> {
        match self.0.contains(path) {
            true => Ok(Node::File),
            false if self.exists(path) => Ok(Node::Directory),
            false => Err(io::ErrorKind::NotFound.into()),
        }
    }
}

/// Files that only the look knows are found, so what `resolve_in` asks it
/// asks the look, and the notes of the other tests are complete.
#[cfg(unix)]
#[test]
fn nothing_but_the_look_is_asked() {
    let files = [
        "/only/p/.git",
        "/only/p/docs/a.md",
        "/only/p/docs/b.md",
        "/only/p/c.md",
    ];
    let look = Only(files.iter().map(PathBuf::from).collect());
    let from = Path::new("/only/p/docs/a.md");
    for os in [Os::Unix, Os::Windows] {
        let sight = Sight::new(os, Arc::new(Only(look.0.clone())));
        for target in ["b.md", "c.md", "/only/p/c.md"] {
            let resolved = resolve_in(&sight, Ask::Text, target, from, Path::new("/elsewhere"));
            assert!(resolved.exists, "{target}: {resolved:?}");
            assert!(!resolved.outside_root, "{target}: {resolved:?}");
        }
    }
}

/// A document on a share keeps its links to that server, and to that one
/// alone.
#[test]
fn from_a_share_its_own_server_is_looked_at_and_another_is_not() {
    let look = Only(
        ["//corp/docs/a.md", "//corp/docs/b.md", "//corp/other/c.md"]
            .iter()
            .map(PathBuf::from)
            .collect(),
    );
    let sight = Sight::new(Os::Windows, Arc::new(look));
    let resolve = |target: &str| {
        let from = Path::new("//corp/docs/a.md");
        resolve_in(&sight, Ask::Text, target, from, Path::new("//corp/docs"))
    };
    for target in ["b.md", "//corp/docs/b.md", "//CORP/docs/none.md"] {
        assert!(!resolve(target).unchecked, "{target}");
    }
    for target in ["b.md", "//corp/docs/b.md", "//corp/other/c.md"] {
        assert!(resolve(target).exists, "{target}");
    }
    for target in [
        "//evil/share/x.md",
        r"\\evil\share\x.md",
        "//corp@SSL/docs/b.md",
        r"\\?\UNC\evil\share\x.md",
    ] {
        assert_not_looked_at(&resolve(target), target);
    }
}

/// On a Unix system the same texts are names, or a path from the root,
/// and are answered as they always were.
#[cfg(unix)]
#[test]
fn off_windows_every_answer_is_as_it_was() {
    let project = Project::new();
    let docs = project.root.join("docs");
    // The path beside the document, or as written, and whether it is
    // outside the project.
    let expected: [(&str, &str, bool); 15] = [
        (r"\\evil\share\x.md", r"D/\\evil\share\x.md", false),
        ("//evil/share/x.md", "//evil/share/x.md", true),
        (r"\/EVIL/share\x.md", r"D/\/EVIL/share\x.md", false),
        ("%5C%5Cevil%5Cshare%5Cx.md", r"D/\\evil\share\x.md", false),
        ("%5c%5cevil%5cshare%5cx.md", r"D/\\evil\share\x.md", false),
        ("%2F%2Fevil%2Fshare%2Fx.md", "//evil/share/x.md", true),
        ("/%2Fevil/share/x.md", "//evil/share/x.md", true),
        (
            r"\\evil@SSL@443\share\x.md",
            r"D/\\evil@SSL@443\share\x.md",
            false,
        ),
        (
            r"\\evil@8080\share\x.md",
            r"D/\\evil@8080\share\x.md",
            false,
        ),
        (
            r"\\?\UNC\evil\share\x.md",
            r"D/\\?\UNC\evil\share\x.md",
            false,
        ),
        ("//?/UNC/evil/share/x.md", "//?/UNC/evil/share/x.md", true),
        (
            r"\\.\UNC\evil\share\x.md",
            r"D/\\.\UNC\evil\share\x.md",
            false,
        ),
        (
            r"\\.\C:\..\UNC\evil\share\x.md",
            r"D/\\.\C:\..\UNC\evil\share\x.md",
            false,
        ),
        (
            r"\\?\GLOBALROOT\Device\Mup\evil\share\x.md",
            r"D/\\?\GLOBALROOT\Device\Mup\evil\share\x.md",
            false,
        ),
        (r"\\.\pipe\evil", r"D/\\.\pipe\evil", false),
    ];
    assert_eq!(expected.map(|(target, ..)| target), FORMS);
    for (target, path, outside_root) in expected {
        let path = match path.strip_prefix("D/") {
            Some(name) => format!("{}/{name}", docs.display()),
            None => path.to_owned(),
        };
        for ask in [Ask::Text, Ask::Reader] {
            let resolved = project.resolve(Os::Unix, ask, target);
            assert_eq!(resolved.path.to_str(), Some(path.as_str()), "{target}");
            assert_eq!(resolved.outside_root, outside_root, "{target}");
            assert!(!resolved.exists && !resolved.unchecked, "{target}");
            assert_eq!((resolved.anchor, resolved.pos), (None, None), "{target}");
        }
        // `Path` compares by component; the text is what is shown.
        let public = pathlamp_fs::resolve(target, &project.from(), &project.root);
        assert_eq!(public.path.to_str(), Some(path.as_str()), "{target}");
    }
}

/// `//a/b/...` is a file here and a share of the server `a` to Windows.
#[cfg(unix)]
#[test]
fn a_file_that_is_there_is_not_found_on_another_server() {
    let project = Project::new();
    let there = format!("/{}/docs/b.md", project.root.display());
    let unix = project.resolve(Os::Unix, Ask::Text, &there);
    assert!(unix.exists && !unix.outside_root, "{unix:?}");
    project.noted.take();

    let reader = project.resolve(Os::Windows, Ask::Reader, &there);
    assert!(reader.exists && !reader.unchecked, "{reader:?}");
    assert!(
        project
            .noted
            .take()
            .iter()
            .any(|path| path.starts_with("//"))
    );

    let text = project.resolve(Os::Windows, Ask::Text, &there);
    assert_not_looked_at(&text, &there);
    let asked = project.noted.take();
    assert!(
        !asked.iter().any(|path| path.starts_with("//")),
        "{asked:?}"
    );
}

/// By the rules of the system itself: the path is given back as written,
/// and `resolve` is the careful one. The server is this machine, in case
/// it is asked after all.
#[cfg(windows)]
#[test]
fn on_windows_resolve_does_not_look_at_another_server() {
    let project = Project::new();
    let name = format!("pathlamp-none-{}", std::process::id());
    for path in [
        format!(r"\\127.0.0.1\{name}\x.md"),
        format!("//127.0.0.1/{name}/x.md"),
        format!(r"\\?\UNC\127.0.0.1\{name}\x.md"),
        format!(r"\\.\pipe\{name}"),
    ] {
        let resolved = pathlamp_fs::resolve(&path, &project.from(), &project.root);
        assert_not_looked_at(&resolved, &path);
        assert_eq!(resolved.path.to_str(), Some(path.as_str()));
    }
}
