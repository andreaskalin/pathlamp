//! Which image files a document may have opened.

use std::io::Read;
use std::path::{Path, PathBuf};

use pathlamp_fs::ImageRoot;
use pathlamp_platform::beneath::Disk;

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
        let top = std::fs::canonicalize(temp.path()).unwrap();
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
