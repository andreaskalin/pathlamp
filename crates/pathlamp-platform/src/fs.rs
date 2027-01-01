//! What the file system says about a file that `std` leaves to the platform.

use std::fs::Metadata;
use std::path::Path;
use std::time::SystemTime;

use crate::os::{Os, current_os};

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

/// Which special file `path` leads to, links followed; `None` when it cannot
/// be examined. Looks without opening. On Windows, which has no such files, not
/// even that: a look there contacts the server that a link leads to.
pub fn special_at(path: impl AsRef<Path>) -> Option<Special> {
    special_at_on(current_os(), path.as_ref())
}

fn special_at_on(os: Os, path: &Path) -> Option<Special> {
    if os == Os::Windows {
        return None;
    }
    special(&std::fs::metadata(path).ok()?)
}

/// What tells a file from every other, by whatever path it is found.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Identity {
    device: u64,
    inode: u64,
    /// When it was made, where the file system says: the inode of a file
    /// that is gone is given to a new one.
    born: Option<SystemTime>,
}

/// The identity of the file `path` leads to, links followed; `None` when
/// there is none, and where the system gives no inode. Always `None` on
/// Windows.
pub fn identity_at(path: impl AsRef<Path>) -> Option<Identity> {
    imp::identity_at(path.as_ref())
}

/// The identity of the open file that `metadata` was asked of, to be compared
/// with others from here alone: the time of birth is not known by it with every
/// C library. `None` where [`identity_at`] gives none.
pub fn identity_of(metadata: &Metadata) -> Option<Identity> {
    imp::of_metadata(metadata)
}

/// The identity of what standard input is, without a read of it; `None`
/// when it is closed, and where [`identity_at`] gives none.
pub fn stdin_identity() -> Option<Identity> {
    imp::stdin_identity()
}

#[cfg(unix)]
mod imp {
    use std::fs::{File, Metadata};
    use std::os::fd::AsFd;
    use std::os::unix::fs::{FileTypeExt, MetadataExt};
    use std::path::Path;

    #[cfg(target_os = "linux")]
    use super::statx;
    use super::{Identity, Special};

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

    /// Asked for itself on Linux: `Metadata` has no time of birth in
    /// every C library.
    #[cfg(target_os = "linux")]
    pub fn identity_at(path: &Path) -> Option<Identity> {
        statx::or_looked(statx::at(path), || std::fs::metadata(path).ok())
    }

    #[cfg(target_os = "linux")]
    pub fn stdin_identity() -> Option<Identity> {
        statx::or_looked(statx::of_stdin(), stdin_metadata)
    }

    #[cfg(not(target_os = "linux"))]
    pub fn identity_at(path: &Path) -> Option<Identity> {
        of_metadata(&std::fs::metadata(path).ok()?)
    }

    #[cfg(not(target_os = "linux"))]
    pub fn stdin_identity() -> Option<Identity> {
        of_metadata(&stdin_metadata()?)
    }

    pub fn of_metadata(metadata: &Metadata) -> Option<Identity> {
        (metadata.ino() != 0).then(|| Identity {
            device: metadata.dev(),
            inode: metadata.ino(),
            born: metadata.created().ok(),
        })
    }

    fn stdin_metadata() -> Option<Metadata> {
        let copy = std::io::stdin().as_fd().try_clone_to_owned().ok()?;
        File::from(copy).metadata().ok()
    }
}

#[cfg(windows)]
mod imp {
    use std::fs::Metadata;
    use std::path::Path;

    use super::{Identity, Special};

    pub fn special(_metadata: &Metadata) -> Option<Special> {
        None
    }

    pub fn identity_at(_path: &Path) -> Option<Identity> {
        None
    }

    pub fn stdin_identity() -> Option<Identity> {
        None
    }

    pub fn of_metadata(_metadata: &Metadata) -> Option<Identity> {
        None
    }
}

/// The kernel's answer to `statx`, by its own layout: `libc` declares
/// neither the call nor this for every C library the viewer is built with.
#[cfg(target_os = "linux")]
mod statx {
    use std::ffi::{CStr, CString};
    use std::fs::Metadata;
    use std::os::unix::ffi::OsStrExt;
    use std::path::Path;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    use super::{Identity, imp};

    // `libc` does not have these for every C library either.
    pub const BASIC_STATS: u32 = 0x07ff;
    pub const BTIME: u32 = 0x0800;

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

    /// The answer for the file `path` leads to, links followed.
    pub fn at(path: &Path) -> Option<Answer> {
        let path = CString::new(path.as_os_str().as_bytes()).ok()?;
        ask(libc::AT_FDCWD, &path, 0)
    }

    /// The answer for standard input's descriptor.
    pub fn of_stdin() -> Option<Answer> {
        ask(libc::STDIN_FILENO, c"", libc::AT_EMPTY_PATH)
    }

    /// The system call itself, so that no newer C library is needed for it.
    /// `None` when there is no answer: no such file, or a kernel or a
    /// filter that refuses the call.
    fn ask(directory: libc::c_int, path: &CStr, flags: libc::c_int) -> Option<Answer> {
        let mut answer = Answer::default();
        let wanted: libc::c_uint = BASIC_STATS | BTIME;
        // SAFETY: `path` ends in a NUL and lives through the call, and
        // `answer` has the size and the layout the kernel writes.
        let status = unsafe {
            libc::syscall(
                libc::SYS_statx,
                directory,
                path.as_ptr(),
                flags,
                wanted,
                &raw mut answer,
            )
        };
        (status == 0).then_some(answer)
    }

    /// The identity `answer` gives, or without an answer the one in what
    /// `looked` finds.
    pub fn or_looked(
        answer: Option<Answer>,
        looked: impl FnOnce() -> Option<Metadata>,
    ) -> Option<Identity> {
        match answer {
            Some(answer) => identity(&answer),
            None => imp::of_metadata(&looked()?),
        }
    }

    fn identity(answer: &Answer) -> Option<Identity> {
        (answer.ino != 0).then(|| Identity {
            device: libc::makedev(answer.dev_major, answer.dev_minor),
            inode: answer.ino,
            born: (answer.mask & BTIME != 0)
                .then(|| time(&answer.btime))
                .flatten(),
        })
    }

    fn time(time: &Time) -> Option<SystemTime> {
        let whole = Duration::from_secs(time.sec.unsigned_abs());
        let second = if time.sec < 0 {
            UNIX_EPOCH.checked_sub(whole)
        } else {
            UNIX_EPOCH.checked_add(whole)
        };
        second?.checked_add(Duration::from_nanos(time.nsec.into()))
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
        let of = |name: &str| identity_at(tmp.path().join(name));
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
        let by_path = identity_at("/proc/self/fd/0");
        assert!(by_path.is_some(), "the test has standard input");
        assert_eq!(stdin_identity(), by_path);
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

    /// Where a look alone contacts the server that a link leads to, none is
    /// taken: there is nothing to find. The device here would show it.
    #[cfg(unix)]
    #[test]
    fn on_windows_no_path_is_looked_at_for_a_special_file() {
        let at = |os| special_at_on(os, "/dev/null".as_ref());
        assert_eq!(at(current_os()), Some(Special::Device));
        assert_eq!(at(Os::Windows), None);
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

        let with = statx::BASIC_STATS | statx::BTIME;
        let nanos = Duration::from_nanos(5);
        let second = Duration::from_secs(1);
        assert_eq!(born_by(answer(with, 1)), Some(UNIX_EPOCH + second + nanos));
        assert_eq!(born_by(answer(with, -1)), Some(UNIX_EPOCH - second + nanos));
        assert_eq!(born_by(answer(statx::BASIC_STATS, 1)), None);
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

    /// The kernel writes into the structure by its own layout.
    #[cfg(target_os = "linux")]
    #[test]
    fn the_answer_for_a_file_is_what_metadata_says_of_it() {
        use std::os::unix::fs::MetadataExt;

        assert_eq!(size_of::<statx::Answer>(), 256);
        let tmp = tempfile::Builder::new().prefix("pl-fs-").tempdir().unwrap();
        let file = tmp.path().join("file");
        std::fs::write(&file, b"x").unwrap();
        let answer = statx::at(&file).expect("this kernel has statx");
        assert_eq!(answer.size, 1);
        let found = identity_at(&file).expect("an identity");
        let metadata = std::fs::metadata(&file).unwrap();
        assert_eq!(
            (found.device, found.inode),
            (metadata.dev(), metadata.ino())
        );
        // Under musl `Metadata` has no time of birth to hold it against.
        if let Ok(born) = metadata.created() {
            assert_eq!(found.born, Some(born));
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_path_with_a_nul_in_it_is_no_identity() {
        assert_eq!(identity_at("a\0b"), None);
    }
}
