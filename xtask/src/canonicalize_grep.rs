//! The canonicalize check of `ci`: no product code but pathlamp-platform's
//! asks the standard library for a canonical path, which on Windows has
//! the extended form (`\\?\C:\...`). `pathlamp_platform::paths::canonicalize`
//! gives the form people write.
//!
//! It reads lines, as rustfmt leaves them: a comment line is no code, and
//! a test module ends at the brace in the column it began in.

use std::path::{Path, PathBuf};

use crate::temp_grep::collect;

/// The function no product code may use but as [`ALLOWED`].
const NAME: &str = "canonicalize";

/// What comes before [`NAME`] where it is the platform's own.
const ALLOWED: &str = "paths::";

/// Checks the product code under `root`: `crates/*/src` but
/// pathlamp-platform's, without its test code. `Err` names every
/// offending file and line.
pub fn check(root: &Path) -> Result<(), String> {
    let mut files = Vec::new();
    if let Ok(crates) = std::fs::read_dir(root.join("crates")) {
        for krate in crates.flatten() {
            if krate.file_name() != "pathlamp-platform" {
                collect(&krate.path().join("src"), &mut files);
            }
        }
    }
    files.sort();
    let sources: Vec<(PathBuf, Source)> = files
        .into_iter()
        .filter_map(|file| {
            let source = read(&std::fs::read_to_string(&file).ok()?);
            Some((file, source))
        })
        .collect();
    let test_files: Vec<PathBuf> = sources
        .iter()
        .flat_map(|(file, source)| {
            let dir = directory_of_modules(file);
            source.test_modules.iter().map(move |name| dir.join(name))
        })
        .collect();
    let mut problems = Vec::new();
    for (file, source) in &sources {
        // `checks` is in `checks.rs`, or in `checks/`.
        let is_test =
            |module: &PathBuf| file.starts_with(module) || *file == module.with_extension("rs");
        if test_files.iter().any(is_test) {
            continue;
        }
        let name = file.strip_prefix(root).unwrap_or(file);
        let name = name.to_string_lossy().replace('\\', "/");
        problems.extend(source.uses.iter().map(|line| format!("{name}:{line}")));
    }
    if problems.is_empty() {
        return Ok(());
    }
    Err(format!(
        "canonicalize-grep: on Windows the standard library gives a path the form \
         `\\\\?\\C:\\...`; call `pathlamp_platform::paths::canonicalize` instead:\n  {}",
        problems.join("\n  ")
    ))
}

/// What the check needs of one file.
struct Source {
    /// The lines of product code that use the standard library's function.
    uses: Vec<usize>,
    /// The test modules that are in files of their own.
    test_modules: Vec<String>,
}

fn read(text: &str) -> Source {
    let mut source = Source {
        uses: Vec::new(),
        test_modules: Vec::new(),
    };
    // After the attribute of a test, until the item it belongs to.
    let mut for_test = false;
    // The line that ends the test module being passed over.
    let mut end: Option<String> = None;
    for (number, line) in (1..).zip(text.lines()) {
        if let Some(last) = &end {
            if line == last {
                end = None;
            }
            continue;
        }
        let code = line.trim_start();
        if code.starts_with("//") {
            continue;
        }
        if code.starts_with("#[cfg(test)]") || code.starts_with("#[cfg(all(test,") {
            for_test = true;
            continue;
        }
        if for_test && code.starts_with("#[") {
            continue;
        }
        if std::mem::take(&mut for_test)
            && let Some(module) = module_of(code)
        {
            if let Some(name) = module.strip_suffix(';') {
                source.test_modules.push(name.to_owned());
                continue;
            }
            if module.ends_with('{') {
                let indent = &line[..line.len() - code.len()];
                end = Some(format!("{indent}}}"));
                continue;
            }
        }
        if uses(code) {
            source.uses.push(number);
        }
    }
    source
}

/// What follows `mod` in a line that begins a module.
fn module_of(code: &str) -> Option<&str> {
    let item = match code.strip_prefix("pub") {
        Some(rest) => rest.split_once(' ')?.1,
        None => code,
    };
    item.strip_prefix("mod ").map(str::trim_end)
}

/// Whether `code` has [`NAME`] as a whole word that is not the
/// platform's.
fn uses(code: &str) -> bool {
    let in_a_word = |c: char| c.is_alphanumeric() || c == '_';
    code.match_indices(NAME).any(|(at, _)| {
        let (before, after) = (&code[..at], &code[at + NAME.len()..]);
        !before.ends_with(in_a_word) && !after.starts_with(in_a_word) && !before.ends_with(ALLOWED)
    })
}

/// The directory in which the modules declared in `file` have their
/// files.
fn directory_of_modules(file: &Path) -> PathBuf {
    let names_its_directory = ["lib.rs", "main.rs", "mod.rs"];
    if names_its_directory.iter().any(|name| file.ends_with(name)) {
        file.parent().unwrap_or(file).to_owned()
    } else {
        file.with_extension("")
    }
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
