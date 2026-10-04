//! The path half of the breadcrumbs: the chain of directories from the
//! project root down to a document or directory.

use std::path::{Component, Path, PathBuf};

/// One step of the path from the project root: a directory (or, last,
/// the document itself) and its full path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Segment {
    /// The component's name; for a root without one (`/`), the root as
    /// written.
    pub name: String,
    /// The path up to and including this component.
    pub path: PathBuf,
}

/// The segments from `root` down to `path`, one per component: the root
/// first (named by its last component), `path` last. Both should be
/// absolute. A `path` not inside `root` has no place below it, so its
/// segments run from the filesystem root instead. `.` components are
/// ignored.
pub fn segments(root: &Path, path: &Path) -> Vec<Segment> {
    let root = clean(root);
    let path = clean(path);
    let (base, rest) = match path.strip_prefix(&root) {
        Ok(rest) => (root, rest.to_path_buf()),
        Err(_) => {
            let anchor: PathBuf = path
                .components()
                .take_while(|c| matches!(c, Component::RootDir | Component::Prefix(_)))
                .collect();
            let rest = path.strip_prefix(&anchor).unwrap_or(&path).to_path_buf();
            (anchor, rest)
        }
    };
    let name = base
        .file_name()
        .unwrap_or(base.as_os_str())
        .to_string_lossy()
        .into_owned();
    let mut out = vec![Segment {
        name,
        path: base.clone(),
    }];
    let mut at = base;
    for component in rest.components() {
        at.push(component);
        out.push(Segment {
            name: component.as_os_str().to_string_lossy().into_owned(),
            path: at.clone(),
        });
    }
    out
}

/// `path` without `.` components.
fn clean(path: &Path) -> PathBuf {
    path.components()
        .filter(|c| !matches!(c, Component::CurDir))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn names(segments: &[Segment]) -> Vec<&str> {
        segments.iter().map(|s| s.name.as_str()).collect()
    }

    #[test]
    fn three_directories_below_the_root_give_four_segments() {
        let segments = segments(Path::new("/p"), Path::new("/p/a/b/c/doc.md"));
        assert_eq!(names(&segments), ["p", "a", "b", "c", "doc.md"]);
        assert_eq!(segments[0].path, Path::new("/p"));
        assert_eq!(segments[2].path, Path::new("/p/a/b"));
        assert_eq!(segments[4].path, Path::new("/p/a/b/c/doc.md"));
    }

    #[test]
    fn the_root_itself_is_one_segment() {
        let segments = segments(Path::new("/p"), Path::new("/p"));
        assert_eq!(names(&segments), ["p"]);
    }

    #[test]
    fn a_filesystem_root_is_named_as_written() {
        let segments = segments(Path::new("/"), Path::new("/etc"));
        assert_eq!(names(&segments), ["/", "etc"]);
        assert_eq!(segments[1].path, Path::new("/etc"));
    }

    #[test]
    fn a_path_outside_the_root_runs_from_the_filesystem_root() {
        let segments = segments(Path::new("/p"), Path::new("/q/x.md"));
        assert_eq!(names(&segments), ["/", "q", "x.md"]);
    }

    #[test]
    fn a_sibling_with_the_root_as_name_prefix_is_outside() {
        let segments = segments(Path::new("/p"), Path::new("/pq/x.md"));
        assert_eq!(names(&segments), ["/", "pq", "x.md"]);
    }

    #[test]
    fn a_trailing_slash_and_dot_components_change_nothing() {
        let segments = segments(Path::new("/p/"), Path::new("/p/./a/"));
        assert_eq!(names(&segments), ["p", "a"]);
    }

    proptest! {
        #[test]
        fn one_segment_per_component_below_the_root_plus_the_root(
            below in proptest::collection::vec("[a-z]{1,5}", 0..6),
        ) {
            let root = Path::new("/proj/root");
            let path: PathBuf = below.iter().fold(root.to_path_buf(), |p, c| p.join(c));
            let segments = segments(root, &path);
            prop_assert_eq!(segments.len(), below.len() + 1);
            prop_assert_eq!(&segments.last().unwrap().path, &path);
            prop_assert_eq!(&segments[0].path, root);
            for pair in segments.windows(2) {
                prop_assert_eq!(pair[1].path.parent().unwrap(), pair[0].path.as_path());
            }
        }
    }
}
