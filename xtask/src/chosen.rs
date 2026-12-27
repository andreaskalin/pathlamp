//! Which test programs `xtask red` runs for a commit: those that the
//! files it changes belong to. A pure function of the files and of the
//! packages and targets of `cargo metadata`.
//!
//! A file that the commit adds can be used only by what it adds or
//! changes. So an added file under `tests/` that is no target, is in no
//! test's directory and is no regressions file, and an added snapshot
//! under `src/`, choose nothing of their own when another file of the
//! package chooses; with no such file they choose all its tests.

use std::collections::BTreeSet;
use std::path::Path;

use crate::workspace::{Package, Target, owner};

/// One file a commit changes.
pub struct Change {
    /// Relative to the workspace root.
    pub file: String,
    pub status: Status,
}

/// What a commit does to a file. A move is a deletion and an addition.
#[derive(Clone, Copy, PartialEq)]
pub enum Status {
    Added,
    Changed,
    Deleted,
}

/// The test programs chosen.
#[derive(Default)]
pub struct Choice {
    /// The packages whose every test runs.
    all: BTreeSet<String>,
    /// The packages whose unit and doc tests run.
    units: BTreeSet<String>,
    /// The integration tests, by package and target name.
    tests: BTreeSet<(String, String)>,
}

impl Choice {
    /// Whether no test program is chosen.
    pub fn is_empty(&self) -> bool {
        self.all.is_empty() && self.units.is_empty() && self.tests.is_empty()
    }

    /// Whether some test program of `package` is chosen.
    fn any(&self, package: &str) -> bool {
        self.docs(package) || self.tests.iter().any(|(of, _)| of == package)
    }

    /// Whether the doc tests of `package` run.
    pub fn docs(&self, package: &str) -> bool {
        self.all.contains(package) || self.units.contains(package)
    }

    /// Whether the test program of this target runs.
    pub fn runs(&self, package: &str, name: &str, kind: &str) -> bool {
        if self.all.contains(package) {
            return true;
        }
        match kind {
            "test" => self
                .tests
                .contains(&(package.to_string(), name.to_string())),
            _ => is_unit(kind) && self.units.contains(package),
        }
    }
}

/// The kinds of the targets that hold unit tests.
fn is_unit(kind: &str) -> bool {
    matches!(
        kind,
        "lib" | "rlib" | "dylib" | "cdylib" | "staticlib" | "proc-macro" | "bin"
    )
}

pub fn choose(changes: &[Change], packages: &[Package], targets: &[Target]) -> Choice {
    let mut choice = Choice::default();
    // The packages of the helpers passed over.
    let mut passed = BTreeSet::new();
    for change in changes {
        let Some(package) = owner(&change.file, packages) else {
            continue;
        };
        let file = Path::new(&change.file);
        let tests: Vec<_> = targets
            .iter()
            .filter(|target| target.kind == "test" && belongs(file, target))
            .map(|target| (target.package.clone(), target.name.clone()))
            .collect();
        let in_src = file.starts_with(package.dir.join("src"));
        let in_tests = file.starts_with(package.dir.join("tests"));
        let away = !in_src && !in_tests;
        let markdown = file.extension().is_some_and(|e| e == "md");
        if away && (markdown || in_regressions(file)) {
            continue;
        }
        if change.status == Status::Added
            && tests.is_empty()
            && (in_tests && !is_regressions(file) || in_src && is_snapshot(file))
            && !targets.iter().any(|target| target.src == file)
        {
            passed.insert(package.name.clone());
            continue;
        }
        if change.status == Status::Deleted
            || (in_src || in_tests) && is_recorded(file)
            || !in_src && tests.is_empty()
        {
            choice.all.insert(package.name.clone());
        } else if in_src {
            choice.units.insert(package.name.clone());
        }
        choice.tests.extend(tests);
    }
    // With no other file of its package choosing, a helper may be in use
    // by any test of it.
    for package in passed {
        if !choice.any(&package) {
            choice.all.insert(package);
        }
    }
    choice
}

/// Whether `file` is the root file of the integration test `target`, or
/// lies in the directory of its name: `x/` beside `x.rs` or `x/main.rs`.
/// A root file named otherwise has no such directory.
fn belongs(file: &Path, target: &Target) -> bool {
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

/// Whether `file` is a regressions file or a snapshot: what some test
/// reads, which its place does not say.
fn is_recorded(file: &Path) -> bool {
    is_regressions(file) || is_snapshot(file)
}

fn is_snapshot(file: &Path) -> bool {
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    name.ends_with(".snap") || name.ends_with(".snap.new")
}

fn is_regressions(file: &Path) -> bool {
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    name.ends_with(".proptest-regressions") || in_regressions(file)
}

fn in_regressions(file: &Path) -> bool {
    file.components()
        .any(|part| part.as_os_str() == "proptest-regressions")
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
        let files: Vec<_> = files
            .iter()
            .map(|&(file, deleted)| {
                let status = if deleted {
                    Status::Deleted
                } else {
                    Status::Changed
                };
                (file, status)
            })
            .collect();
        choice_of(&files)
    }

    /// The names of `a`'s targets that run when `added` are new and
    /// `changed` change.
    fn adding(added: &[&str], changed: &[&str]) -> Vec<&'static str> {
        let added = added.iter().map(|&file| (file, Status::Added));
        let changed = changed.iter().map(|&file| (file, Status::Changed));
        choice_of(&added.chain(changed).collect::<Vec<_>>()).0
    }

    fn choice_of(files: &[(&str, Status)]) -> (Vec<&'static str>, bool) {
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
            tested: true,
        });
        let changes: Vec<Change> = files
            .iter()
            .map(|&(file, status)| Change {
                file: format!("crates/a/{file}"),
                status,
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

    const ALL: [&str; 7] = [
        "a",
        "tool",
        "one",
        "two",
        "renamed",
        "demo",
        "build-script-build",
    ];

    #[test]
    fn any_other_file_of_the_package_chooses_all_its_tests() {
        for file in [
            "Cargo.toml",
            "build.rs",
            "examples/demo.rs",
            "benches/speed.rs",
            "lib/outside_src.rs",
            "tests/common/mod.rs",
            "tests/data/page.md",
            "tests/odd/helper.rs",
            "tests/renamed/helper.rs",
            "snapshots/screen.snap",
        ] {
            assert_eq!(chosen(&[(file, false)]), (ALL.to_vec(), true), "{file}");
        }
    }

    #[test]
    fn a_deleted_file_and_a_regressions_file_or_snapshot_by_the_code_choose_all() {
        assert_eq!(ran_of(&[("tests/gone.rs", true)]), ALL);
        assert_eq!(ran_of(&[("src/gone.rs", true)]), ALL);
        for file in [
            "tests/one.proptest-regressions",
            "tests/one/proptest-regressions/x.txt",
            "tests/one/screen.snap",
            "src/lib.proptest-regressions",
            "src/proptest-regressions/lib.txt",
            "src/snapshots/a__b.snap.new",
        ] {
            assert_eq!(ran(file), ALL, "{file}");
        }
    }

    #[test]
    fn regressions_and_markdown_away_from_the_code_choose_nothing() {
        for file in ["proptest-regressions/lib.txt", "README.md", "docs/guide.md"] {
            assert_eq!(chosen(&[(file, false)]), (vec![], false), "{file}");
            assert_eq!(chosen(&[(file, true)]), (vec![], false), "{file}");
        }
        assert_eq!(
            ran_of(&[("README.md", false), ("tests/one.rs", false)]),
            ["one"]
        );
    }

    #[test]
    fn an_added_helper_beside_a_test_chooses_nothing_of_its_own() {
        for added in [
            "tests/common/mod.rs",
            "tests/data/new.txt",
            "tests/snapshots/a.snap",
        ] {
            assert_eq!(adding(&[added], &["tests/one.rs"]), ["one"], "{added}");
        }
    }

    #[test]
    fn an_added_helper_alone_chooses_all() {
        assert_eq!(adding(&["tests/common/mod.rs"], &[]), ALL);
        // A file that chooses nothing is no user of it.
        assert_eq!(adding(&["tests/common/mod.rs"], &["README.md"]), ALL);
    }

    #[test]
    fn an_added_helper_is_judged_within_its_package() {
        let packages = ["a", "b"].map(|name| Package {
            name: name.into(),
            dir: format!("crates/{name}").into(),
            has_lib: true,
        });
        let changes = [
            ("crates/a/tests/common/mod.rs", Status::Added),
            ("crates/b/src/lib.rs", Status::Changed),
        ]
        .map(|(file, status)| Change {
            file: file.into(),
            status,
        });
        let choice = choose(&changes, &packages, &[]);
        // What chooses in b uses no helper of a.
        assert!(choice.runs("a", "one", "test"));
        assert!(!choice.runs("b", "one", "test"));
    }

    #[test]
    fn an_added_snapshot_under_src_is_as_a_helper() {
        let snapshot = "src/snapshots/a__b.snap";
        assert_eq!(adding(&[snapshot], &["src/lib.rs"]), ["a", "tool"]);
        assert_eq!(adding(&[snapshot], &[]), ALL);
    }

    #[test]
    fn an_added_regressions_file_or_snapshot_elsewhere_chooses_all() {
        for added in [
            "src/lib.proptest-regressions",
            "src/proptest-regressions/lib.txt",
            "tests/one.proptest-regressions",
            "snapshots/screen.snap",
        ] {
            assert_eq!(adding(&[added], &["tests/one.rs"]), ALL, "{added}");
        }
    }

    #[test]
    fn an_added_root_file_of_another_target_under_tests_chooses_all() {
        let packages = [Package {
            name: "a".into(),
            dir: "crates/a".into(),
            has_lib: true,
        }];
        let targets = [("show", "example", "tests/show.rs")].map(|(name, kind, src)| Target {
            package: "a".into(),
            name: name.into(),
            kind: kind.into(),
            src: format!("crates/a/{src}").into(),
            tested: true,
        });
        let changes = [
            ("crates/a/tests/show.rs", Status::Added),
            ("crates/a/src/lib.rs", Status::Changed),
        ]
        .map(|(file, status)| Change {
            file: file.into(),
            status,
        });
        let choice = choose(&changes, &packages, &targets);
        assert!(choice.runs("a", "one", "test"));
    }

    #[test]
    fn a_choice_of_nothing_says_that_it_is_empty() {
        let none = choose(&[], &[], &[]);
        assert!(none.is_empty());
    }
}
