//! What the file system says about a file that `std` leaves to the platform.

use std::fs::Metadata;

/// Whether `metadata` describes a character or a block device: a file
/// that may have no end, or whose bytes are not a document's. A FIFO and
/// a socket are not devices. Always false on Windows, which has no such
/// files.
pub fn is_device(metadata: &Metadata) -> bool {
    imp::is_device(metadata)
}

#[cfg(unix)]
mod imp {
    use std::fs::Metadata;
    use std::os::unix::fs::FileTypeExt;

    pub fn is_device(metadata: &Metadata) -> bool {
        let kind = metadata.file_type();
        kind.is_char_device() || kind.is_block_device()
    }
}

#[cfg(windows)]
mod imp {
    use std::fs::Metadata;

    pub fn is_device(_metadata: &Metadata) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_regular_file_and_a_directory_are_no_devices() {
        let tmp = tempfile::Builder::new()
            .prefix("codeless-platform-fs-")
            .tempdir()
            .unwrap();
        let dir = tmp.path();
        assert!(!is_device(&std::fs::metadata(dir).unwrap()));
        let file = dir.join("file");
        std::fs::write(&file, b"x").unwrap();
        assert!(!is_device(&std::fs::metadata(&file).unwrap()));
    }

    #[cfg(unix)]
    #[test]
    fn dev_null_is_a_device() {
        assert!(is_device(&std::fs::metadata("/dev/null").unwrap()));
    }
}
