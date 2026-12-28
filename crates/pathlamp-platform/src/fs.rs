//! What the file system says about a file that `std` leaves to the platform.

use std::fs::Metadata;
use std::path::Path;
use std::time::SystemTime;

/// A file that is neither a regular file nor a directory.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Special {
    /// A FIFO: opening it waits for a writer.
    NamedPipe,
    /// A socket, which cannot be read as a file.
    Socket,
    /// A character or a block device: a file that may have no end, or
    /// whose bytes are not a document's.
    Device,
}

/// Which special file `metadata` describes; `None` for a regular file, a
/// directory and a symbolic link. Always `None` on Windows, which has no
/// such files.
pub fn special(metadata: &Metadata) -> Option<Special> {
    imp::special(metadata)
}

/// What tells a file from every other, by whatever path it is found.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Identity {
    device: u64,
    inode: u64,
    /// When it was made, where the file system says: the inode of a file
    /// that is gone is given to a new one.
    born: Option<SystemTime>,
}

/// The identity of the file `metadata` describes; `None` where the system
/// gives no inode. Always `None` on Windows.
pub fn identity(metadata: &Metadata) -> Option<Identity> {
    let (device, inode) = imp::device_and_inode(metadata)?;
    Some(Identity {
        device,
        inode,
        born: metadata.created().ok(),
    })
}

/// The identity of the file `path` leads to, links followed; `None` when
/// there is none, and where [`identity`] gives none.
pub fn identity_at(path: impl AsRef<Path>) -> Option<Identity> {
    identity(&std::fs::metadata(path).ok()?)
}

/// The identity of what standard input is, without a read of it; `None`
/// where [`stdin_metadata`] or [`identity`] gives none.
pub fn stdin_identity() -> Option<Identity> {
    identity(&stdin_metadata()?)
}

/// What standard input is: its metadata, without a read of it. `None` on
/// Windows, and when it is closed.
pub fn stdin_metadata() -> Option<Metadata> {
    imp::stdin_metadata()
}

#[cfg(unix)]
mod imp {
    use std::fs::{File, Metadata};
    use std::os::fd::AsFd;
    use std::os::unix::fs::{FileTypeExt, MetadataExt};

    use super::Special;

    pub fn special(metadata: &Metadata) -> Option<Special> {
        let kind = metadata.file_type();
        if kind.is_fifo() {
            Some(Special::NamedPipe)
        } else if kind.is_socket() {
            Some(Special::Socket)
        } else if kind.is_char_device() || kind.is_block_device() {
            Some(Special::Device)
        } else {
            None
        }
    }

    pub fn device_and_inode(metadata: &Metadata) -> Option<(u64, u64)> {
        (metadata.ino() != 0).then(|| (metadata.dev(), metadata.ino()))
    }

    pub fn stdin_metadata() -> Option<Metadata> {
        let copy = std::io::stdin().as_fd().try_clone_to_owned().ok()?;
        File::from(copy).metadata().ok()
    }
}

#[cfg(windows)]
mod imp {
    use std::fs::Metadata;

    use super::Special;

    pub fn special(_metadata: &Metadata) -> Option<Special> {
        None
    }

    pub fn device_and_inode(_metadata: &Metadata) -> Option<(u64, u64)> {
        None
    }

    pub fn stdin_metadata() -> Option<Metadata> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_regular_file_and_a_directory_are_not_special() {
        let tmp = tempfile::Builder::new()
            .prefix("pathlamp-platform-fs-")
            .tempdir()
            .unwrap();
        let dir = tmp.path();
        assert_eq!(special(&std::fs::metadata(dir).unwrap()), None);
        let file = dir.join("file");
        std::fs::write(&file, b"x").unwrap();
        assert_eq!(special(&std::fs::metadata(&file).unwrap()), None);
    }

    #[cfg(unix)]
    #[test]
    fn a_file_has_one_identity_by_every_path_and_a_new_one_another() {
        let tmp = tempfile::Builder::new().prefix("pl-fs-").tempdir().unwrap();
        let of = |name: &str| identity(&std::fs::metadata(tmp.path().join(name)).unwrap());
        for name in ["one", "two"] {
            std::fs::write(tmp.path().join(name), b"x").unwrap();
        }
        std::os::unix::fs::symlink("one", tmp.path().join("way")).unwrap();
        assert!(of("one").is_some());
        assert_eq!(of("one"), of("way"));
        assert_ne!(of("one"), of("two"));
        std::fs::write(tmp.path().join("one"), b"longer").unwrap();
        assert_eq!(of("one"), of("way"));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn standard_input_is_what_its_path_leads_to() {
        let by_path = std::fs::metadata("/proc/self/fd/0").unwrap();
        let by_itself = stdin_metadata().expect("the test has standard input");
        assert_eq!(identity(&by_itself), identity(&by_path));
    }

    #[cfg(unix)]
    #[test]
    fn dev_null_is_a_device_and_a_bound_socket_a_socket() {
        let of = |path: &std::path::Path| special(&std::fs::metadata(path).unwrap());
        assert_eq!(of("/dev/null".as_ref()), Some(Special::Device));
        let tmp = tempfile::Builder::new().prefix("pl-fs-").tempdir().unwrap();
        let socket = tmp.path().join("s");
        let _bound = std::os::unix::net::UnixListener::bind(&socket).unwrap();
        assert_eq!(of(&socket), Some(Special::Socket));
    }
}
