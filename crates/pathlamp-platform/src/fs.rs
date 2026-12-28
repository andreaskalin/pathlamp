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

/// The kernel's answer to `statx`, by its own layout: `libc` declares
/// neither the call nor this for every C library the viewer is built with.
#[cfg(target_os = "linux")]
mod statx {
    use std::fs::Metadata;

    use super::Identity;

    #[repr(C)]
    #[derive(Default)]
    pub struct Time {
        pub sec: i64,
        pub nsec: u32,
        pub reserved: i32,
    }

    #[repr(C)]
    #[derive(Default)]
    pub struct Answer {
        pub mask: u32,
        pub blksize: u32,
        pub attributes: u64,
        pub nlink: u32,
        pub uid: u32,
        pub gid: u32,
        pub mode: u16,
        pub spare: u16,
        pub ino: u64,
        pub size: u64,
        pub blocks: u64,
        pub attributes_mask: u64,
        pub atime: Time,
        pub btime: Time,
        pub ctime: Time,
        pub mtime: Time,
        pub rdev_major: u32,
        pub rdev_minor: u32,
        pub dev_major: u32,
        pub dev_minor: u32,
        pub rest: [u64; 14],
    }

    /// The identity `answer` gives, or without an answer the one in what
    /// `looked` finds.
    pub fn or_looked(
        _answer: Option<Answer>,
        _looked: impl FnOnce() -> Option<Metadata>,
    ) -> Option<Identity> {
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

    #[cfg(target_os = "linux")]
    fn answer(mask: u32, sec: i64) -> statx::Answer {
        statx::Answer {
            mask,
            ino: 7,
            dev_major: 8,
            dev_minor: 1,
            btime: statx::Time {
                sec,
                nsec: 5,
                reserved: 0,
            },
            ..Default::default()
        }
    }

    #[cfg(target_os = "linux")]
    fn born_by(answer: statx::Answer) -> Option<SystemTime> {
        statx::or_looked(Some(answer), || None)
            .expect("it has an inode")
            .born
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_time_of_birth_is_taken_only_when_the_answer_says_it_has_one() {
        use std::time::{Duration, UNIX_EPOCH};

        let with = libc::STATX_BASIC_STATS | libc::STATX_BTIME;
        let nanos = Duration::from_nanos(5);
        let second = Duration::from_secs(1);
        assert_eq!(born_by(answer(with, 1)), Some(UNIX_EPOCH + second + nanos));
        assert_eq!(born_by(answer(with, -1)), Some(UNIX_EPOCH - second + nanos));
        assert_eq!(born_by(answer(libc::STATX_BASIC_STATS, 1)), None);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn an_answer_without_an_inode_is_no_identity() {
        let none = statx::Answer::default();
        assert_eq!(statx::or_looked(Some(none), || None), None);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn without_an_answer_the_metadata_tells() {
        use std::os::unix::fs::MetadataExt;

        let tmp = tempfile::Builder::new().prefix("pl-fs-").tempdir().unwrap();
        let metadata = std::fs::metadata(tmp.path()).unwrap();
        let found = statx::or_looked(None, || Some(metadata.clone())).expect("an identity");
        assert_eq!(
            (found.device, found.inode),
            (metadata.dev(), metadata.ino())
        );
        assert_eq!(found.born, metadata.created().ok());
        assert_eq!(statx::or_looked(None, || None), None);
    }
}
