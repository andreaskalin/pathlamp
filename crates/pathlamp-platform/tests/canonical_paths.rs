//! `paths::canonicalize` is `std::fs::canonicalize` with its result in
//! the plain form. The rule for that form is tested in `plain_paths`; the
//! tests here ask the file system. Those for Windows run on the Windows
//! CI job.

use std::fs;

use pathlamp_platform::paths::canonicalize;

#[test]
fn a_path_to_nothing_is_the_error_of_the_file_system() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("missing");
    let error = canonicalize(&path).unwrap_err();
    assert_eq!(error.kind(), fs::canonicalize(&path).unwrap_err().kind());
}

#[cfg(unix)]
mod unix {
    #[cfg(target_os = "linux")]
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt};

    use std::path::PathBuf;

    use super::*;

    #[test]
    fn a_name_that_looks_like_a_windows_path_is_a_name() {
        let temp = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(temp.path()).unwrap();
        let file = PathBuf::from(format!(r"{}/\\?\C:\a.md", root.display()));
        fs::write(&file, "text").unwrap();
        std::os::unix::fs::symlink(&file, root.join("link")).unwrap();
        assert_eq!(canonicalize(root.join("link")).unwrap(), file);
    }

    // macOS refuses such a name.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_name_that_is_not_utf_8_is_kept() {
        let temp = tempfile::tempdir().unwrap();
        let file = fs::canonicalize(temp.path())
            .unwrap()
            .join(OsStr::from_bytes(b"a\xff.md"));
        fs::write(&file, "text").unwrap();
        assert_eq!(canonicalize(&file).unwrap(), file);
    }
}

#[cfg(windows)]
mod windows {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use std::path::{Path, PathBuf};

    use super::*;

    /// What the standard library gives, which has the prefix.
    #[track_caller]
    fn extended(path: &Path) -> String {
        let path = fs::canonicalize(path).unwrap();
        let text = path.to_str().unwrap();
        assert!(text.starts_with(r"\\?\"), "{text}");
        text.to_owned()
    }

    /// The canonical path of the file `path` is `expected`, by which the
    /// same file is read.
    #[track_caller]
    fn assert_canonical(path: &Path, expected: &str) {
        let text = path.display().to_string();
        fs::write(path, &text).unwrap();
        let found = canonicalize(path).unwrap();
        assert_eq!(found, PathBuf::from(expected));
        assert_eq!(found.to_str(), Some(expected));
        assert_eq!(fs::read_to_string(&found).unwrap(), text);
    }

    /// The canonical path of a directory made for a test, with the
    /// prefix: below it any name can be made.
    fn directory(temp: &tempfile::TempDir) -> PathBuf {
        PathBuf::from(extended(temp.path()))
    }

    #[test]
    fn a_file_on_a_drive_has_the_plain_form() {
        let temp = tempfile::tempdir().unwrap();
        for name in ["a.md", "LICENSE", "två ord.md"] {
            let file = directory(&temp).join(name);
            let plain = file.to_str().unwrap().strip_prefix(r"\\?\").unwrap();
            assert_eq!(plain[1..3], *r":\", "{plain}");
            assert_canonical(&file, plain);
        }
    }

    #[test]
    fn a_name_the_plain_form_would_read_otherwise_keeps_the_extended_one() {
        let temp = tempfile::tempdir().unwrap();
        for name in ["aux", "nul.md", "a.", "a "] {
            let file = directory(&temp).join(name);
            assert_canonical(&file, file.to_str().unwrap());
        }
    }

    #[test]
    fn a_long_path_keeps_the_extended_form() {
        let temp = tempfile::tempdir().unwrap();
        let mut dir = directory(&temp);
        for _ in 0..5 {
            dir.push("d".repeat(60));
        }
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("a.md");
        assert_canonical(&file, file.to_str().unwrap());
    }

    #[test]
    fn a_name_that_is_not_unicode_is_kept() {
        let temp = tempfile::tempdir().unwrap();
        // Half of a surrogate pair.
        let name = OsString::from_wide(&[u16::from(b'a'), 0xd800]);
        let file = directory(&temp).join(name);
        fs::write(&file, "text").unwrap();
        assert_eq!(
            canonicalize(&file).unwrap().as_os_str(),
            file.as_os_str(),
            "no plain form is made of a path that is not text"
        );
    }

    /// By the share Windows has of every drive, open to administrators.
    #[test]
    fn a_file_on_a_server_begins_with_the_server() {
        let temp = tempfile::tempdir().unwrap();
        let dir = extended(temp.path());
        let (drive, rest) = dir[r"\\?\".len()..].split_once(':').unwrap();
        let share = format!(r"\\localhost\{drive}${rest}");
        if let Err(error) = fs::read_dir(&share) {
            println!("not tested: {share}: {error}");
            return;
        }
        let file = PathBuf::from(format!(r"{share}\a.md"));
        fs::write(&file, "").unwrap();
        let expected = extended(&file).replacen(r"\\?\UNC\", r"\\", 1);
        assert_canonical(&file, &expected);
    }
}
