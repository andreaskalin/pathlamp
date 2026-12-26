//! Which test programs `xtask red` runs for a commit: those that the
//! files it changes belong to. A pure function of the files and of the
//! packages and targets of `cargo metadata`.

use std::collections::BTreeSet;
use std::path::Path;

use crate::workspace::{Package, Target};

/// One file a commit changes.
pub struct Change {
    /// Relative to the workspace root.
    pub file: String,
    pub deleted: bool,
}

/// The test programs chosen.
pub struct Choice {
    /// The integration tests, by package and target name.
    tests: BTreeSet<(String, String)>,
}

impl Choice {
    /// Whether the doc tests of `package` run.
    pub fn docs(&self, _package: &str) -> bool {
        false
    }

    /// Whether the test program of this target runs.
    pub fn runs(&self, package: &str, name: &str, kind: &str) -> bool {
        kind == "test"
            && self
                .tests
                .contains(&(package.to_string(), name.to_string()))
    }
}

pub fn choose(changes: &[Change], _packages: &[Package], targets: &[Target]) -> Choice {
    let tests = targets
        .iter()
        .filter(|target| target.kind == "test")
        .filter(|target| changes.iter().any(|change| belongs(&change.file, target)))
        .map(|target| (target.package.clone(), target.name.clone()))
        .collect();
    Choice { tests }
}

/// Whether `file` is the root file of the integration test `target`, or
/// lies in the directory of its name: `x/` beside `x.rs` or `x/main.rs`.
/// A root file named otherwise has no such directory.
fn belongs(file: &str, target: &Target) -> bool {
    let file = Path::new(file);
    if file == target.src {
        return true;
    }
    let root = target.src.with_extension("");
    let dir = if root.ends_with("main") {
        root.parent()
    } else {
        Some(root.as_path())
    };
    dir.is_some_and(|dir| dir.ends_with(&target.name) && file.starts_with(dir))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The targets of `a`, a package in `crates/a`: name, kind, root.
    const TARGETS: [(&str, &str, &str); 7] = [
        ("a", "lib", "src/lib.rs"),
        ("tool", "bin", "src/bin/tool.rs"),
        ("one", "test", "tests/one.rs"),
        ("two", "test", "tests/two/main.rs"),
        ("renamed", "test", "tests/odd.rs"),
        ("demo", "example", "examples/demo.rs"),
        ("build-script-build", "custom-build", "build.rs"),
    ];

    /// The names of `a`'s targets that run when `files` change.
    fn ran_of(files: &[(&str, bool)]) -> Vec<&'static str> {
        chosen(files).0
    }

    /// The same, and whether `a`'s doc tests run.
    fn chosen(files: &[(&str, bool)]) -> (Vec<&'static str>, bool) {
        let packages = [Package {
            name: "a".into(),
            dir: "crates/a".into(),
            has_lib: true,
        }];
        let targets = TARGETS.map(|(name, kind, src)| Target {
            package: "a".into(),
            name: name.into(),
            kind: kind.into(),
            src: format!("crates/a/{src}").into(),
        });
        let changes: Vec<Change> = files
            .iter()
            .map(|&(file, deleted)| Change {
                file: format!("crates/a/{file}"),
                deleted,
            })
            .collect();
        let choice = choose(&changes, &packages, &targets);
        let names = TARGETS
            .iter()
            .filter(|(name, kind, _)| choice.runs("a", name, kind))
            .map(|(name, _, _)| *name)
            .collect();
        (names, choice.docs("a"))
    }

    fn ran(file: &str) -> Vec<&'static str> {
        ran_of(&[(file, false)])
    }

    #[test]
    fn the_root_file_of_an_integration_test_chooses_that_test() {
        assert_eq!(ran("tests/one.rs"), ["one"]);
        assert_eq!(ran("tests/two/main.rs"), ["two"]);
        assert_eq!(ran("tests/odd.rs"), ["renamed"]);
    }

    #[test]
    fn a_file_in_the_directory_of_a_tests_name_chooses_that_test() {
        assert_eq!(ran("tests/one/helper.rs"), ["one"]);
        assert_eq!(ran("tests/two/part/deep.txt"), ["two"]);
    }

    #[test]
    fn a_file_under_src_chooses_the_unit_and_doc_tests() {
        for file in ["src/lib.rs", "src/bin/tool.rs", "src/notes.md"] {
            assert_eq!(chosen(&[(file, false)]), (vec!["a", "tool"], true));
        }
        assert!(!chosen(&[("tests/one.rs", false)]).1);
    }
}
