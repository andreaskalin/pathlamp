//! A part of a path that the system does not let the reader look at is not
//! a link that nobody can follow: it has a reason of its own, and a path of
//! the reader's own is gone through all the same.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use pathlamp_platform::links::{Leads, Node, Why};
use pathlamp_platform::os::Os;
use pathlamp_platform::sight::{Look, Sight};

/// A disk where `hr` may not be looked at, `l` below it is a link to a
/// share, `w` one that cannot be read, and all else is a directory.
struct Share;

impl Look for Share {
    fn exists(&self, path: &Path) -> bool {
        panic!("{} is asked for", path.display())
    }

    fn canonicalize(&self, path: &Path) -> io::Result<PathBuf> {
        panic!("{} is asked for", path.display())
    }

    fn node(&self, path: &Path) -> io::Result<Node> {
        let path = path.to_str().unwrap();
        match path.rsplit(['/', '\\']).next().unwrap() {
            "hr" => Err(io::ErrorKind::PermissionDenied.into()),
            "l" => Ok(Node::Link(r"\\srv\share".into())),
            "w" => Err(io::Error::other("Unsupported reparse point type")),
            _ => Ok(Node::Directory),
        }
    }
}

fn sight() -> Sight {
    Sight::new(Os::Windows, Arc::new(Share))
}

/// A path that is absolute on the system that runs the test.
fn path(below: &str) -> PathBuf {
    let top = if cfg!(windows) { r"C:\" } else { "/" };
    Path::new(top).join(below)
}

#[test]
fn a_part_that_is_denied_has_a_reason_of_its_own() {
    for below in ["p/hr", "p/hr/x/a.md"] {
        let leads = sight().leads(&path(below), &path("p"));
        assert_eq!(leads, Leads::Away(Why::Unseen), "{below}");
    }
    let told = Why::Unseen.to_string();
    assert!(told.contains("could not be looked at"), "{told}");
}

#[test]
fn a_path_of_the_readers_own_goes_on_past_a_part_that_is_denied() {
    let leads = |below| sight().leads_by_now(&path(below));
    assert_eq!(leads("p/hr"), Leads::Here);
    assert_eq!(leads("p/hr/x/a.md"), Leads::Here);
    assert_eq!(leads("p/hr/l/a.md"), Leads::Away(Why::Elsewhere));
    assert_eq!(leads("p/hr/w/a.md"), Leads::Away(Why::Untold));
}

/// It may be no link at all: a name that Windows reads as another.
#[test]
fn where_nobody_can_tell_no_link_is_claimed() {
    let told = Why::Untold.to_string();
    assert!(
        told.contains("pathlamp cannot tell where it leads"),
        "{told}"
    );
    assert!(!told.contains("link"), "{told}");
}

/// The link of a process of somebody else is there and may not be read:
/// that is a link of which nobody can tell where it leads.
#[test]
#[cfg(target_os = "linux")]
fn a_link_that_may_not_be_read_is_not_taken_for_a_part_that_is_denied() {
    let link = Path::new("/proc/1/exe");
    assert!(link.symlink_metadata().unwrap().is_symlink());
    if let Err(error) = pathlamp_platform::links::node(link) {
        assert_ne!(error.kind(), io::ErrorKind::PermissionDenied);
    }
}
