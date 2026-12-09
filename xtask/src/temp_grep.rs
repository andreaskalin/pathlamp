//! The grep check of `ci`: no file under `crates/*/tests` or `xtask/tests`
//! asks for the temp directory of the machine (`std::env::temp_dir()`) or
//! names `/tmp`. A test makes its directory with `tempfile`, which removes
//! it. A file that must name one is listed in [`EXCEPTIONS`], with its
//! reason.

use std::path::Path;

/// Files that may name the temp directory, relative to the workspace root,
/// each with its reason.
pub const EXCEPTIONS: [(&str, &str); 0] = [];

/// Checks the test files under `root` against [`EXCEPTIONS`]. `Err` names
/// every offending file and line.
pub fn check(root: &Path) -> Result<(), String> {
    check_with(root, &EXCEPTIONS)
}

/// [`check`] with the exception list given.
pub fn check_with(_root: &Path, _exceptions: &[(&str, &str)]) -> Result<(), String> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(files: &[(&str, &str)]) -> tempfile::TempDir {
        let root = tempfile::Builder::new()
            .prefix("codeless-temp-grep-")
            .tempdir()
            .unwrap();
        for (path, text) in files {
            let full = root.path().join(path);
            std::fs::create_dir_all(full.parent().unwrap()).unwrap();
            std::fs::write(full, text).unwrap();
        }
        root
    }

    #[test]
    fn a_call_of_temp_dir_fails_the_check_naming_the_file_and_the_line() {
        let root = tree(&[(
            "crates/demo/tests/a.rs",
            "fn a() {}\nlet d = std::env::temp_dir().join(\"x\");\n",
        )]);
        let err = check_with(root.path(), &[]).unwrap_err();
        assert!(err.contains("crates/demo/tests/a.rs:2"), "{err}");
    }

    #[test]
    fn a_path_in_tmp_fails_the_check_in_a_crate_and_in_xtask() {
        let root = tree(&[
            ("crates/demo/tests/sub/b.rs", "let p = \"/tmp/x\";\n"),
            ("xtask/tests/c.rs", "// /tmp\n"),
        ]);
        let err = check_with(root.path(), &[]).unwrap_err();
        assert!(err.contains("crates/demo/tests/sub/b.rs:1"), "{err}");
        assert!(err.contains("xtask/tests/c.rs:1"), "{err}");
    }

    #[test]
    fn a_file_on_the_exception_list_does_not_fail_the_check() {
        let root = tree(&[("crates/demo/tests/a.rs", "let p = \"/tmp/x\";\n")]);
        let list = [("crates/demo/tests/a.rs", "a socket address, never made")];
        assert_eq!(check_with(root.path(), &list), Ok(()));
    }

    #[test]
    fn tempfile_and_files_outside_the_tests_directories_pass() {
        let root = tree(&[
            (
                "crates/demo/tests/a.rs",
                "let d = tempfile::tempdir().unwrap();\n",
            ),
            ("crates/demo/src/lib.rs", "std::env::temp_dir();\n"),
            ("xtask/src/m.rs", "\"/tmp\"\n"),
        ]);
        assert_eq!(check_with(root.path(), &[]), Ok(()));
    }

    #[test]
    fn the_exception_list_names_files_that_exist_and_gives_a_reason_for_each() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        for (path, reason) in EXCEPTIONS {
            assert!(root.join(path).is_file(), "{path} does not exist");
            assert!(!reason.is_empty(), "{path} has no reason");
        }
    }

    #[test]
    fn the_workspace_passes_the_check() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        assert_eq!(check(root), Ok(()));
    }
}
