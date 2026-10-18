//! The name of a project's files in the state and cache directories.

use std::path::Path;

/// A name for the project at `root`, for the file that holds what is
/// kept for it: sixteen hex digits.
pub fn project_key(root: &Path) -> String {
    let _ = root;
    String::new()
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
