//! The name of a project's files in the state and cache directories.

use std::path::Path;

/// A name for the project at `root`, for the file that holds what is
/// kept for it: sixteen hex digits of an FNV-1a hash (64 bits) of the
/// root's bytes, which is the same in every build and on every system,
/// as `DefaultHasher` is not. For naming a file, not against anyone: a
/// collision costs a project the history of another.
pub fn project_key(root: &Path) -> String {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    let bytes = root.as_os_str().as_encoded_bytes();
    let hash = bytes.iter().chain(&[0xff]).fold(OFFSET, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(PRIME)
    });
    format!("{hash:016x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_key_is_sixteen_hex_digits() {
        let key = project_key(Path::new("/home/me/project"));
        assert_eq!(key.len(), 16);
        assert!(key.bytes().all(|b| b.is_ascii_hexdigit()), "{key}");
    }

    #[test]
    fn the_key_is_the_same_in_every_build() {
        // FNV-1a of the root's bytes and a 0xff end: fixed, so that a file
        // written by one build is found by the next.
        assert_eq!(project_key(Path::new("/")), "07d5c907b49bccb3");
    }

    #[test]
    fn different_roots_have_different_keys() {
        assert_ne!(
            project_key(Path::new("/a/b")),
            project_key(Path::new("/a/c"))
        );
    }
}
