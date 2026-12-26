//! Which test programs `xtask red` runs for a commit: those that the
//! files it changes belong to. A pure function of the files and of the
//! packages and targets of `cargo metadata`.

use crate::workspace::{Package, Target};

/// One file a commit changes.
pub struct Change {
    /// Relative to the workspace root.
    pub file: String,
    pub deleted: bool,
}

/// The test programs chosen.
pub struct Choice;

impl Choice {
    /// Whether the test program of this target runs.
    pub fn runs(&self, _package: &str, _name: &str, _kind: &str) -> bool {
        false
    }
}

pub fn choose(_changes: &[Change], _packages: &[Package], _targets: &[Target]) -> Choice {
    Choice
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
        TARGETS
            .iter()
            .filter(|(name, kind, _)| choice.runs("a", name, kind))
            .map(|(name, _, _)| *name)
            .collect()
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
}
