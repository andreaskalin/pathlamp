//! Which files the system's own programs do not show.

use std::fs::Metadata;
use std::path::Path;

/// Whether the file at `path` is hidden: its name begins with a dot, or,
/// on Windows, it has the attribute, for which alone `metadata` is asked.
pub fn is_hidden(path: &Path, metadata: impl FnOnce() -> Option<Metadata>) -> bool {
    path.file_name()
        .is_some_and(|name| name.as_encoded_bytes().starts_with(b"."))
        || imp::has_attribute(metadata)
}

#[cfg(unix)]
mod imp {
    use std::fs::Metadata;

    pub fn has_attribute(_metadata: impl FnOnce() -> Option<Metadata>) -> bool {
        false
    }
}

#[cfg(windows)]
mod imp {
    use std::fs::Metadata;
    use std::os::windows::fs::MetadataExt;

    use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_HIDDEN;

    pub fn has_attribute(metadata: impl FnOnce() -> Option<Metadata>) -> bool {
        metadata().is_some_and(|metadata| metadata.file_attributes() & FILE_ATTRIBUTE_HIDDEN != 0)
    }
}
