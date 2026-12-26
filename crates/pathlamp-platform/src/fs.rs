//! What the file system says about a file that `std` leaves to the platform.

use std::fs::Metadata;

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

#[cfg(unix)]
mod imp {
    use std::fs::Metadata;
    use std::os::unix::fs::FileTypeExt;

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
}

#[cfg(windows)]
mod imp {
    use std::fs::Metadata;

    use super::Special;

    pub fn special(_metadata: &Metadata) -> Option<Special> {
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
    fn dev_null_is_a_device_and_a_bound_socket_a_socket() {
        let of = |path: &std::path::Path| special(&std::fs::metadata(path).unwrap());
        assert_eq!(of("/dev/null".as_ref()), Some(Special::Device));
        let tmp = tempfile::Builder::new().prefix("pl-fs-").tempdir().unwrap();
        let socket = tmp.path().join("s");
        let _bound = std::os::unix::net::UnixListener::bind(&socket).unwrap();
        assert_eq!(of(&socket), Some(Special::Socket));
    }
}
