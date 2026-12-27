//! The canonicalize check of `ci`: no product code but pathlamp-platform's
//! asks the standard library for a canonical path, which on Windows has
//! the extended form (`\\?\C:\...`). `pathlamp_platform::paths::canonicalize`
//! gives the form people write.

use std::path::Path;

use crate::product_code::{files, word_at};

/// The function no product code may use but as [`ALLOWED`].
const NAME: &str = "canonicalize";

/// What comes before [`NAME`] where it is the platform's own.
const ALLOWED: &str = "paths::";

/// Checks the product code under `root`: `crates/*/src` but
/// pathlamp-platform's, without its test code. `Err` names every
/// offending file and line.
pub fn check(root: &Path) -> Result<(), String> {
    let problems: Vec<String> = files(root, |krate| krate != "pathlamp-platform")
        .iter()
        .flat_map(|(file, lines)| {
            lines
                .iter()
                .filter(|line| uses(&line.code))
                .map(move |line| format!("{file}:{}", line.number))
        })
        .collect();
    if problems.is_empty() {
        return Ok(());
    }
    Err(format!(
        "canonicalize-grep: on Windows the standard library gives a path the form \
         `\\\\?\\C:\\...`; call `pathlamp_platform::paths::canonicalize` instead:\n  {}",
        problems.join("\n  ")
    ))
}

/// Whether `code` has [`NAME`] as a whole word that is not the
/// platform's.
fn uses(code: &str) -> bool {
    word_at(code, NAME).any(|at| !code[..at].ends_with(ALLOWED))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(files: &[(&str, &str)]) -> tempfile::TempDir {
        let root = tempfile::Builder::new()
            .prefix("pathlamp-canonicalize-grep-")
            .tempdir()
            .unwrap();
        for (path, text) in files {
            let full = root.path().join(path);
            std::fs::create_dir_all(full.parent().unwrap()).unwrap();
            std::fs::write(full, text).unwrap();
        }
        root
    }

    /// The check of a workspace whose one file is `text`, a crate's.
    fn check_text(text: &str) -> Result<(), String> {
        check(tree(&[("crates/demo/src/lib.rs", text)]).path())
    }

    /// `line`, the second of a crate's file, fails the check.
    #[track_caller]
    fn assert_found(line: &str) {
        let error = check_text(&format!("fn a() {{}}\n{line}\n")).unwrap_err();
        assert!(
            error.contains("crates/demo/src/lib.rs:2"),
            "{line}: {error}"
        );
    }

    #[test]
    fn a_call_of_the_function_is_found() {
        assert_found("fn b() { std::fs::canonicalize(\"a\").unwrap(); }");
        assert_found("fn b() { fs::canonicalize(\"a\").unwrap(); }");
    }

    #[test]
    fn a_call_of_the_method_is_found() {
        assert_found("fn b(p: &Path) { p.canonicalize().unwrap(); }");
        assert_found("        .canonicalize()");
    }

    #[test]
    fn the_function_handed_on_or_imported_is_found() {
        assert_found("fn b(p: Option<&Path>) { p.map(std::fs::canonicalize); }");
        assert_found("fn b(p: Option<&Path>) { p.map(Path::canonicalize); }");
        assert_found("use std::fs::{canonicalize, read};");
    }

    #[test]
    fn every_use_is_named_whatever_the_file() {
        let root = tree(&[
            ("crates/a/src/lib.rs", "fn a() {}\n"),
            (
                "crates/a/src/deep/down.rs",
                "fn a() {\n    fs::canonicalize(\"a\");\n    fs::canonicalize(\"b\");\n}\n",
            ),
            (
                "crates/b/src/main.rs",
                "fn main() { fs::canonicalize(\"a\"); }\n",
            ),
        ]);
        let error = check(root.path()).unwrap_err();
        for place in [
            "crates/a/src/deep/down.rs:2",
            "crates/a/src/deep/down.rs:3",
            "crates/b/src/main.rs:1",
        ] {
            assert!(error.contains(place), "no {place} in {error}");
        }
        assert!(!error.contains("crates/a/src/lib.rs"), "{error}");
        assert!(
            error.contains("pathlamp_platform::paths::canonicalize"),
            "what to call is not said: {error}"
        );
    }

    #[test]
    fn the_platform_s_own_function_passes() {
        let text = "use pathlamp_platform::paths;\n\
                    fn b() { paths::canonicalize(\"a\").unwrap(); }\n\
                    fn c() { pathlamp_platform::paths::canonicalize(\"a\").unwrap(); }\n";
        assert_eq!(check_text(text), Ok(()));
    }

    #[test]
    fn a_comment_and_a_longer_name_pass() {
        let text = "//! As `std::fs::canonicalize(path)` does.\n\
                    /// Not `path.canonicalize()`.\n\
                    // fs::canonicalize(path)\n\
                    fn canonicalized() {}\n";
        assert_eq!(check_text(text), Ok(()));
    }

    #[test]
    fn pathlamp_platform_and_what_is_no_product_code_pass() {
        let call = "fn a() { std::fs::canonicalize(\"a\").unwrap(); }\n";
        let root = tree(&[
            ("crates/pathlamp-platform/src/paths.rs", call),
            ("crates/demo/tests/a.rs", call),
            ("crates/demo/benches/a.rs", call),
            ("xtask/src/main.rs", call),
        ]);
        assert_eq!(check(root.path()), Ok(()));
    }

    #[test]
    fn a_test_module_in_a_file_passes() {
        for cfg in ["#[cfg(test)]", "#[cfg(all(test, unix))]"] {
            let text = format!(
                "fn a() {{}}\n\n{cfg}\nmod tests {{\n    #[test]\n    fn b() {{\n        \
                 std::fs::canonicalize(\"a\").unwrap();\n    }}\n}}\n"
            );
            assert_eq!(check_text(&text), Ok(()), "{cfg}");
        }
    }

    #[test]
    fn product_code_around_a_test_module_is_still_found() {
        let text = "fn a() { fs::canonicalize(\"a\"); }\n\
                    #[cfg(test)]\n\
                    mod tests {\n    \
                        fn b() {\n        \
                            fs::canonicalize(\"b\");\n    \
                        }\n\
                    }\n\
                    fn c() { fs::canonicalize(\"c\"); }\n";
        let error = check_text(text).unwrap_err();
        assert!(error.contains("lib.rs:1"), "{error}");
        assert!(!error.contains("lib.rs:5"), "{error}");
        assert!(error.contains("lib.rs:8"), "{error}");
    }

    /// As pathlamp-tui's `window_tests` is.
    #[test]
    fn a_test_module_in_files_of_its_own_passes() {
        let call = "fn a() { fs::canonicalize(\"a\"); }\n";
        let root = tree(&[
            (
                "crates/demo/src/lib.rs",
                "mod product;\n#[cfg(test)]\nmod checks;\n#[cfg(test)]\nmod more;\n",
            ),
            ("crates/demo/src/checks/mod.rs", "mod deep;\n"),
            ("crates/demo/src/checks/deep/down.rs", call),
            ("crates/demo/src/more.rs", call),
        ]);
        assert_eq!(check(root.path()), Ok(()));
    }

    #[test]
    fn a_module_in_files_of_its_own_that_is_no_test_is_found() {
        let root = tree(&[
            (
                "crates/demo/src/lib.rs",
                "#[cfg(test)]\nmod checks;\nmod product;\n",
            ),
            ("crates/demo/src/checks.rs", ""),
            (
                "crates/demo/src/product.rs",
                "fn a() { fs::canonicalize(\"a\"); }\n",
            ),
        ]);
        let error = check(root.path()).unwrap_err();
        assert!(error.contains("crates/demo/src/product.rs:1"), "{error}");
    }

    #[test]
    fn the_workspace_passes_the_check() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        assert_eq!(check(root), Ok(()));
    }
}
