//! Which image files a document may have opened.

use std::cell::RefCell;
use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use pathlamp_fs::ImageRoot;
use pathlamp_platform::beneath::{Disk, Tree};
use pathlamp_platform::links::Node;
use pathlamp_platform::paths;

/// A folder with files whose content is their own path below it.
struct Folder {
    _temp: tempfile::TempDir,
    top: PathBuf,
}

impl Folder {
    fn new(files: &[&str]) -> Folder {
        let temp = tempfile::Builder::new()
            .prefix("pl-image-")
            .tempdir()
            .unwrap();
        let top = paths::canonicalize(temp.path()).unwrap();
        for name in files {
            let path = top.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, name).unwrap();
        }
        Folder { _temp: temp, top }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.top.join(name)
    }

    /// What is read for `target` in the document `from`, in the working
    /// directory `cwd` and with the home directory `home`.
    fn read_in(&self, from: &str, cwd: &Path, home: &Path, target: &str) -> Option<String> {
        let root = ImageRoot::of(&Disk, &self.path(from), cwd, Some(home))?;
        let mut image = root.open(&Disk, target)?;
        let mut text = String::new();
        image.file.read_to_string(&mut text).unwrap();
        assert_eq!(image.path, self.path(&text));
        Some(text)
    }

    /// [`Folder::read_in`] from a working directory beside the folder.
    fn read(&self, from: &str, target: &str) -> Option<String> {
        let elsewhere = Path::new("/nowhere");
        self.read_in(from, elsewhere, elsewhere, target)
    }
}

#[test]
fn an_ordinary_document_shows_its_images() {
    let folder = Folder::new(&[
        "p/.git/HEAD",
        "p/docs/a.md",
        "p/docs/x.png",
        "p/docs/sub/y.png",
        "p/img/x.png",
        "p/img/two words.png",
    ]);
    for (target, file) in [
        ("x.png", "p/docs/x.png"),
        ("./sub/y.png", "p/docs/sub/y.png"),
        ("../img/x.png", "p/img/x.png"),
        ("/img/x.png", "p/img/x.png"),
        ("x.png?raw=true", "p/docs/x.png"),
        ("/img/x.png?raw=true", "p/img/x.png"),
        ("../img/two%20words.png", "p/img/two words.png"),
    ] {
        assert_eq!(
            folder.read("p/docs/a.md", target).as_deref(),
            Some(file),
            "{target}"
        );
    }
}

#[cfg(unix)]
#[test]
fn a_name_with_a_question_mark_is_the_file_of_that_name() {
    let folder = Folder::new(&["a.md", "x.png", "x.png?1"]);
    assert_eq!(folder.read("a.md", "x.png?1").as_deref(), Some("x.png?1"));
    assert_eq!(folder.read("a.md", "x.png?2").as_deref(), Some("x.png"));
}

#[test]
fn the_root_is_the_git_folder_else_the_working_directory_else_the_document_s_own() {
    let folder = Folder::new(&[
        "w/docs/a.md",
        "w/img/x.png",
        "g/.git",
        "g/d/a.md",
        "g/x.png",
    ]);
    let cwd = folder.path("w");
    let other = folder.path("g");
    let none = Path::new("/nowhere");
    let read = |cwd: &Path, home: &Path| folder.read_in("w/docs/a.md", cwd, home, "../img/x.png");
    assert_eq!(read(&cwd, none).as_deref(), Some("w/img/x.png"));
    assert_eq!(read(none, none), None, "the document's own");
    assert_eq!(read(&other, none), None, "not below the working directory");
    assert_eq!(read(&cwd, &cwd), None, "the home directory is no project");
    assert_eq!(read(Path::new("/"), none), None, "nor is all of the disk");
    // A `.git` above the document wins over the working directory.
    let above = |target| folder.read_in("g/d/a.md", &folder.top, none, target);
    assert_eq!(above("../x.png").as_deref(), Some("g/x.png"));
    assert_eq!(above("../../w/img/x.png"), None);
}

/// The disk, and every path that was asked about.
#[derive(Default)]
struct Recording {
    seen: RefCell<Vec<PathBuf>>,
}

impl Recording {
    fn record(&self, path: &Path) {
        self.seen.borrow_mut().push(path.to_path_buf());
    }
}

impl Tree for Recording {
    fn real_path(&self, path: &Path) -> io::Result<PathBuf> {
        self.record(path);
        Disk.real_path(path)
    }

    fn node(&self, path: &Path) -> io::Result<Node> {
        self.record(path);
        Disk.node(path)
    }

    fn open(&self, root: &Path, below: &Path) -> io::Result<File> {
        self.record(&root.join(below));
        Disk.open(root, below)
    }
}

#[test]
fn a_path_that_is_out_as_written_is_not_looked_at() {
    let folder = Folder::new(&["p/.git", "p/docs/a.md", "p/docs/x.png", "out.png"]);
    let absolute_out = folder.path("out.png");
    let none = Path::new("/nowhere");
    let tree = Recording::default();
    let root = ImageRoot::of(&tree, &folder.path("p/docs/a.md"), none, None).unwrap();
    tree.seen.borrow_mut().clear();
    for target in [
        "../../out.png",
        "../../p/docs/x.png",
        "/../out.png",
        "x/../../../out.png",
        "%2e%2e/%2e%2e/out.png",
        "..%2f..%2fout.png",
        "%2F%2Fserver/x.png",
        "//server/x.png",
        r"\\server\x.png",
        "C:x.png",
        "a:b",
        "file:x.png",
        "file:///etc/passwd",
        "https://example.org/x.png",
        "data:image/png;base64,AAAA",
        "~/x.png",
        "~",
        "x%00.png",
        "x\0.png",
        "",
        ".",
        "x.png/",
    ] {
        assert!(root.open(&tree, target).is_none(), "{target:?}");
        assert_eq!(*tree.seen.borrow(), Vec::<PathBuf>::new(), "{target:?}");
    }
    // An absolute path is one below the root: nothing else is looked at.
    for target in [absolute_out.to_str().unwrap(), "/net/host/x.png"] {
        assert!(root.open(&tree, target).is_none(), "{target}");
    }
    let seen = tree.seen.take();
    assert!(!seen.is_empty());
    for path in seen {
        assert!(path.starts_with(folder.path("p")), "{path:?}");
    }
}

#[cfg(unix)]
#[test]
fn a_colon_that_begins_no_scheme_is_part_of_a_name() {
    let folder = Folder::new(&["a.md", "10:30.png", "my shot 10:30.png", "d/a:b.png"]);
    for name in ["10:30.png", "my shot 10:30.png", "d/a:b.png"] {
        assert_eq!(folder.read("a.md", name).as_deref(), Some(name));
    }
}

/// Makes `link` in the folder lead to `target`, as written.
#[cfg(unix)]
fn link(folder: &Folder, link: &str, target: impl AsRef<Path>) {
    std::os::unix::fs::symlink(target, folder.path(link)).unwrap();
}

#[cfg(unix)]
#[test]
fn links_that_stay_in_the_root_are_followed() {
    let folder = Folder::new(&["p/.git", "p/a.md", "p/img/x.png", "p/d/e/y.png"]);
    link(&folder, "p/file.png", "img/x.png");
    link(&folder, "p/dir", "d/e");
    link(&folder, "p/absolute.png", folder.path("p/img/x.png"));
    link(&folder, "p/twice.png", "dir/up.png");
    link(&folder, "p/d/e/up.png", "../../img/x.png");
    for (target, file) in [
        ("file.png", "p/img/x.png"),
        ("dir/y.png", "p/d/e/y.png"),
        ("absolute.png", "p/img/x.png"),
        ("twice.png", "p/img/x.png"),
    ] {
        assert_eq!(
            folder.read("p/a.md", target).as_deref(),
            Some(file),
            "{target}"
        );
    }
}

#[cfg(unix)]
#[test]
fn a_step_that_leaves_the_root_refuses_the_file() {
    let folder = Folder::new(&["p/.git", "p/a.md", "p/x.png", "out/x.png"]);
    std::fs::create_dir(folder.path("p/d")).unwrap();
    link(&folder, "p/file.png", "../out/x.png");
    link(&folder, "p/dir", "../out");
    link(&folder, "p/absolute", folder.path("out"));
    link(&folder, "p/first.png", "d/second.png");
    link(&folder, "p/d/second.png", "../../out/x.png");
    // Out, and back in.
    link(&folder, "p/back.png", "../p/x.png");
    link(&folder, "out/return", folder.path("p"));
    link(&folder, "p/round.png", folder.path("out/return/x.png"));
    link(&folder, "p/above", folder.top.clone());
    let tree = Recording::default();
    let root = ImageRoot::of(&tree, &folder.path("p/a.md"), Path::new("/nowhere"), None).unwrap();
    tree.seen.borrow_mut().clear();
    for target in [
        "file.png",
        "dir/x.png",
        "absolute/x.png",
        "first.png",
        "back.png",
        "round.png",
        "above/p/x.png",
    ] {
        assert!(root.open(&tree, target).is_none(), "{target}");
    }
    for path in tree.seen.take() {
        assert!(path.starts_with(folder.path("p")), "{path:?}");
    }
}

#[cfg(unix)]
#[test]
fn a_loop_of_links_ends() {
    let folder = Folder::new(&["a.md"]);
    link(&folder, "self.png", "self.png");
    link(&folder, "one.png", "two.png");
    link(&folder, "two.png", "one.png");
    link(&folder, "grows", "grows/grows");
    for target in ["self.png", "one.png", "grows/x.png"] {
        assert_eq!(folder.read("a.md", target), None, "{target}");
    }
}

/// The open waits for none of these, as a read of them would.
#[cfg(unix)]
#[test]
fn only_a_regular_file_is_opened() {
    let folder = Folder::new(&["a.md", "d.png/x"]);
    let pipe = folder.path("pipe.png");
    let made = std::process::Command::new("mkfifo").arg(&pipe).status();
    assert!(made.unwrap().success());
    let _socket = std::os::unix::net::UnixListener::bind(folder.path("socket.png")).unwrap();
    link(&folder, "device.png", "/dev/zero");
    link(&folder, "to-pipe.png", "pipe.png");
    link(&folder, "to-dir.png", "d.png");
    for target in [
        "pipe.png",
        "socket.png",
        "device.png",
        "to-pipe.png",
        "to-dir.png",
        "d.png",
    ] {
        assert_eq!(folder.read("a.md", target), None, "{target}");
    }
}

/// The disk, where something is exchanged between the look and the open.
#[cfg(unix)]
struct Exchanging<F: Fn()> {
    exchange: F,
}

#[cfg(unix)]
impl<F: Fn()> Tree for Exchanging<F> {
    fn real_path(&self, path: &Path) -> io::Result<PathBuf> {
        Disk.real_path(path)
    }

    fn node(&self, path: &Path) -> io::Result<Node> {
        Disk.node(path)
    }

    fn open(&self, root: &Path, below: &Path) -> io::Result<File> {
        (self.exchange)();
        Disk.open(root, below)
    }
}

#[cfg(unix)]
#[test]
fn what_is_put_in_the_way_after_the_look_is_not_opened() {
    // The path that is exchanged, and what for a link out of the root.
    for (exchanged, out) in [
        ("p/d/e/x.png", "out/d/e/x.png"),
        ("p/d/e", "out/d/e"),
        ("p/d", "out/d"),
        ("p", "out"),
    ] {
        let folder = Folder::new(&["p/.git", "p/a.md", "p/d/e/x.png", "out/d/e/x.png"]);
        let root =
            ImageRoot::of(&Disk, &folder.path("p/a.md"), Path::new("/nowhere"), None).unwrap();
        let tree = Exchanging {
            exchange: || {
                std::fs::rename(folder.path(exchanged), folder.path("aside")).unwrap();
                link(&folder, exchanged, folder.path(out));
            },
        };
        let image = root.open(&tree, "d/e/x.png");
        assert!(image.is_none(), "{exchanged}");
    }
}

/// A pipe that takes the place of the file is not waited for.
#[cfg(unix)]
#[test]
fn a_pipe_put_in_the_way_after_the_look_is_not_opened() {
    let folder = Folder::new(&["a.md", "x.png"]);
    let root = ImageRoot::of(&Disk, &folder.path("a.md"), Path::new("/nowhere"), None).unwrap();
    let tree = Exchanging {
        exchange: || {
            std::fs::remove_file(folder.path("x.png")).unwrap();
            let made = std::process::Command::new("mkfifo")
                .arg(folder.path("x.png"))
                .status();
            assert!(made.unwrap().success());
        },
    };
    assert!(root.open(&tree, "x.png").is_none());
}

#[test]
fn a_fragment_is_taken_off_as_a_query_is() {
    let folder = Folder::new(&["a.md", "x.png"]);
    for target in [
        "x.png#gh-dark-mode-only",
        "x.png?raw=true#a",
        "x.png#a?b",
        "/x.png#a",
    ] {
        assert_eq!(
            folder.read("a.md", target).as_deref(),
            Some("x.png"),
            "{target}"
        );
    }
    assert_eq!(folder.read("a.md", "#x.png"), None);
}

#[cfg(unix)]
#[test]
fn a_name_with_a_number_sign_is_the_file_of_that_name() {
    let folder = Folder::new(&["a.md", "x.png", "x.png#1", "y#2.png", "x.png#a?b"]);
    for name in ["x.png#1", "y#2.png", "x.png#a?b"] {
        assert_eq!(folder.read("a.md", name).as_deref(), Some(name));
    }
}

#[test]
fn the_home_directory_and_what_is_above_it_are_no_root() {
    let folder = Folder::new(&[
        "u/.git",
        "u/h/.git",
        "u/h/x.png",
        "u/h/down/a.md",
        "u/h/down/y.png",
        "u/h/p/.git",
        "u/h/p/d/a.md",
        "u/h/p/x.png",
    ]);
    let home = folder.path("u/h");
    let none = Path::new("/nowhere");
    let read = |from: &str, cwd: &Path, target| folder.read_in(from, cwd, &home, target);
    // A `.git` in the home directory, as of one's dotfiles.
    assert_eq!(read("u/h/down/a.md", none, "../x.png"), None);
    assert_eq!(
        read("u/h/down/a.md", none, "y.png").as_deref(),
        Some("u/h/down/y.png")
    );
    // A project below the home directory is one still.
    assert_eq!(
        read("u/h/p/d/a.md", none, "../x.png").as_deref(),
        Some("u/h/p/x.png")
    );
    // Then the working directory is the root, as with no `.git`: one below
    // the home directory, not one above it.
    std::fs::remove_file(folder.path("u/h/p/.git")).unwrap();
    let project = folder.path("u/h/p");
    assert_eq!(
        read("u/h/p/d/a.md", &project, "../x.png").as_deref(),
        Some("u/h/p/x.png")
    );
    for above in [folder.path("u"), folder.top.clone()] {
        assert_eq!(read("u/h/down/a.md", &above, "../x.png"), None, "{above:?}");
    }
    // A `.git` above the home directory does not count either.
    std::fs::remove_file(folder.path("u/h/.git")).unwrap();
    assert_eq!(read("u/h/down/a.md", none, "../x.png"), None);
}

/// The disk, with a `.git` at the top of it.
struct GitAtTheTop;

impl Tree for GitAtTheTop {
    fn real_path(&self, path: &Path) -> io::Result<PathBuf> {
        Disk.real_path(path)
    }

    fn node(&self, path: &Path) -> io::Result<Node> {
        if path.ends_with(".git") && path.parent().is_some_and(|top| top.parent().is_none()) {
            return Ok(Node::Directory);
        }
        Disk.node(path)
    }

    fn open(&self, root: &Path, below: &Path) -> io::Result<File> {
        Disk.open(root, below)
    }
}

#[test]
fn the_top_of_a_disk_is_no_root_for_its_git() {
    let folder = Folder::new(&["p/d/a.md", "p/x.png", "p/d/y.png"]);
    let from = folder.path("p/d/a.md");
    let none = Path::new("/nowhere");
    for home in [None, Some(none)] {
        let root = ImageRoot::of(&GitAtTheTop, &from, none, home).unwrap();
        assert!(root.open(&GitAtTheTop, "y.png").is_some());
        assert!(root.open(&GitAtTheTop, "../x.png").is_none());
    }
}

/// A document that lies in the home directory shows what lies right
/// beside it, and nothing in a folder is looked at.
#[cfg(unix)]
#[test]
fn a_document_in_the_home_directory_shows_only_what_is_beside_it() {
    let folder = Folder::new(&["h/a.md", "h/x.png", "h/secret/x.png", "u.md", "h.png"]);
    link(&folder, "h/folder", "secret");
    link(&folder, "h/into.png", "secret/x.png");
    link(&folder, "h/through.png", "secret/../x.png");
    link(&folder, "h/absolute.png", folder.path("h/secret/x.png"));
    link(&folder, "h/beside.png", folder.path("h/x.png"));
    let home = folder.path("h");
    for (from, beside) in [("h/a.md", "h/x.png"), ("u.md", "h.png")] {
        let tree = Recording::default();
        let none = Path::new("/nowhere");
        let root = ImageRoot::of(&tree, &folder.path(from), none, Some(&home)).unwrap();
        tree.seen.borrow_mut().clear();
        let name = Path::new(beside).file_name().unwrap().to_str().unwrap();
        let found = root.open(&tree, name).map(|image| image.path);
        assert_eq!(found, Some(folder.path(beside)), "{from}");
        for target in [
            "secret/x.png",
            "h/x.png",
            "h/secret/x.png",
            "folder/x.png",
            "into.png",
            "through.png",
            "absolute.png",
            "../x.png",
        ] {
            assert!(root.open(&tree, target).is_none(), "{from}: {target}");
        }
        // Nothing but what lies in the document's own directory.
        let dir = folder.path(from).parent().unwrap().to_owned();
        for path in tree.seen.take() {
            assert_eq!(path.parent(), Some(dir.as_path()), "{from}: {path:?}");
        }
    }
    assert_eq!(
        folder
            .read_in("h/a.md", &home, &home, "beside.png")
            .as_deref(),
        Some("h/x.png")
    );
}

/// A tree with nothing in it but folders, for a document at the top of the
/// disk: nothing there is made or asked.
#[cfg(unix)]
#[derive(Default)]
struct Bare {
    seen: RefCell<Vec<PathBuf>>,
}

#[cfg(unix)]
impl Tree for Bare {
    fn real_path(&self, path: &Path) -> io::Result<PathBuf> {
        Ok(path.to_path_buf())
    }

    fn node(&self, path: &Path) -> io::Result<Node> {
        if path.ends_with(".git") {
            return Err(io::ErrorKind::NotFound.into());
        }
        self.seen.borrow_mut().push(path.to_path_buf());
        Ok(Node::Directory)
    }

    fn open(&self, _root: &Path, _below: &Path) -> io::Result<File> {
        Err(io::ErrorKind::NotFound.into())
    }
}

#[cfg(unix)]
#[test]
fn a_document_at_the_top_of_a_disk_has_no_folder_looked_at() {
    let tree = Bare::default();
    let readme = Path::new("/README.md");
    let root = ImageRoot::of(&tree, readme, Path::new("/"), None).unwrap();
    assert!(root.open(&tree, "/net/host/x.png").is_none());
    assert!(root.open(&tree, "net/host/x.png").is_none());
    assert_eq!(tree.seen.take(), Vec::<PathBuf>::new());
}

#[test]
fn a_relative_document_is_one_in_the_working_directory() {
    let folder = Folder::new(&["p/.git", "p/docs/a.md", "p/x.png"]);
    let cwd = folder.path("p");
    let root = ImageRoot::of(&Disk, Path::new("docs/a.md"), &cwd, None).unwrap();
    assert!(root.open(&Disk, "../x.png").is_some());
}

#[test]
fn a_name_without_a_suffix_is_looked_for_once() {
    let folder = Folder::new(&["a.md"]);
    let tree = Recording::default();
    let none = Path::new("/nowhere");
    let root = ImageRoot::of(&tree, &folder.path("a.md"), none, None).unwrap();
    tree.seen.borrow_mut().clear();
    assert!(root.open(&tree, "gone%20.png").is_none());
    assert_eq!(*tree.seen.borrow(), [folder.path("gone .png")]);
}

/// A directory that may be gone through and not listed is a root as any.
#[cfg(unix)]
#[test]
fn a_root_that_cannot_be_read_shows_its_images() {
    use std::os::unix::fs::PermissionsExt;

    let folder = Folder::new(&["p/a.md", "p/d/x.png"]);
    let allow = |mode| {
        let mode = std::fs::Permissions::from_mode(mode);
        std::fs::set_permissions(folder.path("p"), mode).unwrap();
    };
    let root = ImageRoot::of(&Disk, &folder.path("p/a.md"), Path::new("/nowhere"), None).unwrap();
    allow(0o111);
    let found = root.open(&Disk, "d/x.png");
    allow(0o755);
    // Elsewhere than on Linux the system cannot say that it only goes
    // through.
    assert_eq!(found.is_some(), cfg!(target_os = "linux"));
}

#[cfg(unix)]
#[test]
fn a_home_that_is_given_through_a_link_is_the_home() {
    let folder = Folder::new(&["h/.git", "h/d/a.md", "h/x.png"]);
    link(&folder, "home", "h");
    let home = folder.path("home");
    let none = Path::new("/nowhere");
    assert_eq!(folder.read_in("h/d/a.md", none, &home, "../x.png"), None);
}

#[cfg(unix)]
#[test]
fn forty_links_are_gone_through_and_no_more() {
    let folder = Folder::new(&["a.md", "x.png"]);
    link(&folder, "1.png", "x.png");
    for n in 2..=41 {
        link(&folder, &format!("{n}.png"), format!("{}.png", n - 1));
    }
    assert_eq!(folder.read("a.md", "40.png").as_deref(), Some("x.png"));
    assert_eq!(folder.read("a.md", "41.png"), None);
}

#[cfg(unix)]
#[test]
fn an_absolute_link_in_a_folder_begins_at_the_top_again() {
    let folder = Folder::new(&["p/.git", "p/a.md", "p/x.png", "p/d/e/y.png"]);
    link(&folder, "p/d/e/link.png", folder.path("p/x.png"));
    assert_eq!(
        folder.read("p/a.md", "d/e/link.png").as_deref(),
        Some("p/x.png")
    );
}
