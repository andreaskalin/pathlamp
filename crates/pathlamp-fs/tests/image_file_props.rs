//! Over random trees of folders, files and links, no image lies outside
//! the root, and each file that a plain path reaches is found.
#![cfg(unix)]

use std::io::Read;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use pathlamp_fs::ImageRoot;
use pathlamp_platform::beneath::Disk;
use proptest::prelude::*;

/// Where nodes are put: in the root `p`, and beside it.
const PARENTS: &[&str] = &["p", "p/a", "p/a/b", "p/c", "out", "out/a"];
const NAMES: &[&str] = &["a", "b", "c", "x.png", "y.png"];
/// The parts of link targets and of written paths.
const PARTS: &[&str] = &["..", "..", ".", "a", "b", "c", "x.png", "y.png", "p", "out"];

#[derive(Debug, Clone)]
enum Kind {
    Folder,
    File,
    Link { absolute: bool, target: Vec<usize> },
}

fn parts() -> impl Strategy<Value = Vec<usize>> {
    proptest::collection::vec(0..PARTS.len(), 1..5)
}

fn kind() -> impl Strategy<Value = Kind> {
    prop_oneof![
        1 => Just(Kind::Folder),
        2 => Just(Kind::File),
        3 => (any::<bool>(), parts()).prop_map(|(absolute, target)| Kind::Link { absolute, target }),
    ]
}

fn joined(parts: &[usize]) -> String {
    parts
        .iter()
        .map(|&at| PARTS[at])
        .collect::<Vec<_>>()
        .join("/")
}

/// The tree in a new folder, and the files of it.
fn make(nodes: &[(usize, usize, Kind)]) -> (tempfile::TempDir, PathBuf, Vec<PathBuf>) {
    let temp = tempfile::Builder::new()
        .prefix("pl-image-")
        .tempdir()
        .unwrap();
    let top = std::fs::canonicalize(temp.path()).unwrap();
    for parent in PARENTS {
        std::fs::create_dir_all(top.join(parent)).unwrap();
    }
    std::fs::create_dir(top.join("p/.git")).unwrap();
    std::fs::write(top.join("p/a.md"), "").unwrap();
    std::fs::write(top.join("p/a/b/doc.md"), "").unwrap();
    let mut files = Vec::new();
    for (parent, name, kind) in nodes {
        let path = top.join(PARENTS[*parent]).join(NAMES[*name]);
        // What is there already stays.
        let made = match kind {
            Kind::Folder => std::fs::create_dir(&path),
            Kind::File => std::fs::File::create_new(&path).map(|_| {
                std::fs::write(&path, path.to_str().unwrap()).unwrap();
                files.push(path.clone());
            }),
            Kind::Link { absolute, target } => {
                let target = match absolute {
                    true => top.join(joined(target)),
                    false => joined(target).into(),
                };
                symlink(target, &path)
            }
        };
        drop(made);
    }
    (temp, top, files)
}

fn nodes() -> impl Strategy<Value = Vec<(usize, usize, Kind)>> {
    proptest::collection::vec((0..PARENTS.len(), 0..NAMES.len(), kind()), 0..30)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(300))]

    #[test]
    fn no_image_is_outside_the_root(
        nodes in nodes(),
        written in proptest::collection::vec((any::<bool>(), parts()), 1..40),
    ) {
        let (_temp, top, _) = make(&nodes);
        let inside = top.join("p");
        for from in ["p/a.md", "p/a/b/doc.md"] {
            let root = ImageRoot::of(&Disk, &top.join(from), Path::new("/nowhere"), None).unwrap();
            for (from_root, parts) in &written {
                let slash = if *from_root { "/" } else { "" };
                let target = format!("{slash}{}", joined(parts));
                let Some(mut image) = root.open(&Disk, &target) else {
                    continue;
                };
                let real = std::fs::canonicalize(&image.path).unwrap();
                prop_assert_eq!(&real, &image.path, "{}", &target);
                prop_assert!(real.starts_with(&inside), "{}: {:?}", &target, real);
                let mut text = String::new();
                image.file.read_to_string(&mut text).unwrap();
                prop_assert!(text.is_empty() || Path::new(&text) == real, "{}", &target);
            }
        }
    }

    #[test]
    fn each_file_inside_is_found_by_its_plain_path(nodes in nodes()) {
        let (_temp, top, files) = make(&nodes);
        let inside = top.join("p");
        for (from, up) in [("p/a.md", ""), ("p/a/b/doc.md", "../../")] {
            let root = ImageRoot::of(&Disk, &top.join(from), Path::new("/nowhere"), None).unwrap();
            for file in files.iter().filter(|file| file.starts_with(&inside)) {
                let below = file.strip_prefix(&inside).unwrap().to_str().unwrap();
                for target in [format!("{up}{below}"), format!("/{below}")] {
                    let found = root.open(&Disk, &target).map(|image| image.path);
                    prop_assert_eq!(found.as_ref(), Some(file), "{}", &target);
                }
            }
        }
    }
}
