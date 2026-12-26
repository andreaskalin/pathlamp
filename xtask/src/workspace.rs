//! The workspace's packages, from `cargo metadata`: which package owns a
//! changed file. Shared by `xtask red` and `xtask ci --affected`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

/// A workspace package: where its files are, and whether it has a
/// library, which is what has doc tests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
    pub name: String,
    /// Relative to the workspace root; empty for a root package.
    pub dir: PathBuf,
    pub has_lib: bool,
}

/// One target of a workspace package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub package: String,
    pub name: String,
    /// The first of its kinds, e.g. `lib`, `bin` or `test`.
    pub kind: String,
    /// Its root file, relative to the workspace root.
    pub src: PathBuf,
}

/// The targets of every package in `cargo metadata --no-deps` output,
/// their root files relative to `root`.
pub fn targets_in(metadata: &str, root: &Path) -> Vec<Target> {
    let Ok(metadata) = serde_json::from_str::<serde_json::Value>(metadata) else {
        return Vec::new();
    };
    let list = |value: &serde_json::Value| value.as_array().cloned().unwrap_or_default();
    let mut targets = Vec::new();
    for package in list(&metadata["packages"]) {
        for target in list(&package["targets"]) {
            let read = || {
                Some(Target {
                    package: package["name"].as_str()?.to_string(),
                    name: target["name"].as_str()?.to_string(),
                    kind: target["kind"][0].as_str()?.to_string(),
                    src: Path::new(target["src_path"].as_str()?)
                        .strip_prefix(root)
                        .ok()?
                        .to_path_buf(),
                })
            };
            targets.extend(read());
        }
    }
    targets
}

/// The packages in `cargo metadata --no-deps` output, their directories
/// relative to `root`.
pub fn packages_in(metadata: &str, root: &Path) -> Vec<Package> {
    let Ok(metadata) = serde_json::from_str::<serde_json::Value>(metadata) else {
        return Vec::new();
    };
    let Some(packages) = metadata["packages"].as_array() else {
        return Vec::new();
    };
    packages
        .iter()
        .filter_map(|package| {
            let manifest = Path::new(package["manifest_path"].as_str()?);
            let dir = manifest.parent()?.strip_prefix(root).ok()?.to_path_buf();
            let has_lib = package["targets"].as_array()?.iter().any(|target| {
                target["kind"].as_array().is_some_and(|kinds| {
                    kinds
                        .iter()
                        .any(|k| matches!(k.as_str(), Some("lib" | "rlib" | "proc-macro")))
                })
            });
            Some(Package {
                name: package["name"].as_str()?.to_string(),
                dir,
                has_lib,
            })
        })
        .collect()
}

/// The package that owns `file` (relative to the workspace root): the one
/// whose directory is the longest prefix of it.
pub fn owner<'a>(file: &str, packages: &'a [Package]) -> Option<&'a Package> {
    packages
        .iter()
        .filter(|package| Path::new(file).starts_with(&package.dir))
        .max_by_key(|package| package.dir.components().count())
}

/// Names of the packages that own the `changed` files. Sorted; files of
/// no package count for nothing.
pub fn touched_packages(changed: &[String], packages: &[Package]) -> Vec<String> {
    let names: BTreeSet<&str> = changed
        .iter()
        .filter_map(|file| owner(file, packages))
        .map(|package| package.name.as_str())
        .collect();
    names.into_iter().map(String::from).collect()
}

/// `cargo metadata --no-deps` of the workspace at the checkout in `dir`.
pub fn workspace_metadata(dir: &Path) -> Result<String, String> {
    let out = Command::new(crate::cargo_program())
        .current_dir(dir)
        .args(["metadata", "--no-deps", "--format-version=1"])
        .output()
        .map_err(|e| format!("cannot run cargo: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "cargo metadata: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// The workspace's packages at the checkout in `dir`, whose root is `dir`.
pub fn workspace_packages(dir: &Path) -> Result<Vec<Package>, String> {
    let root = dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf());
    Ok(packages_in(&workspace_metadata(dir)?, &root))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn package(name: &str, dir: &str, has_lib: bool) -> Package {
        Package {
            name: name.into(),
            dir: dir.into(),
            has_lib,
        }
    }

    fn files(paths: &[&str]) -> Vec<String> {
        paths.iter().map(|p| p.to_string()).collect()
    }

    #[test]
    fn a_changed_file_belongs_to_the_package_whose_directory_holds_it() {
        let packages = [
            package("a", "crates/a", true),
            package("b", "crates/b", true),
        ];
        let changed = files(&["crates/b/src/lib.rs", "crates/a/tests/t.rs"]);
        assert_eq!(touched_packages(&changed, &packages), ["a", "b"]);
    }

    #[test]
    fn the_longest_directory_wins_and_a_name_prefix_is_not_a_directory() {
        let packages = [
            package("outer", "crates/x", true),
            package("inner", "crates/x/y", true),
            package("other", "crates/xy", true),
        ];
        let changed = files(&["crates/x/y/src/lib.rs", "crates/xy/src/lib.rs"]);
        assert_eq!(touched_packages(&changed, &packages), ["inner", "other"]);
    }

    #[test]
    fn files_of_no_package_touch_nothing() {
        let packages = [package("a", "crates/a", true)];
        let changed = files(&["docs/x.md", "Cargo.lock", "plan/p.md"]);
        assert!(touched_packages(&changed, &packages).is_empty());
    }

    #[test]
    fn a_root_package_owns_what_no_other_package_does() {
        let packages = [package("scratch", "", true), package("a", "crates/a", true)];
        let changed = files(&["src/lib.rs", "crates/a/src/lib.rs"]);
        assert_eq!(touched_packages(&changed, &packages), ["a", "scratch"]);
    }

    #[test]
    fn targets_come_from_metadata_with_their_kind_and_relative_root_file() {
        let metadata = serde_json::json!({"packages": [
            {"name": "a", "targets": [
                {"name": "a", "kind": ["lib"], "src_path": "/w/crates/a/src/lib.rs"},
                {"name": "t", "kind": ["test"], "src_path": "/w/crates/a/tests/t.rs"},
            ]},
        ]})
        .to_string();
        let target = |name: &str, kind: &str, src: &str| Target {
            package: "a".into(),
            name: name.into(),
            kind: kind.into(),
            src: src.into(),
        };
        assert_eq!(
            targets_in(&metadata, Path::new("/w")),
            [
                target("a", "lib", "crates/a/src/lib.rs"),
                target("t", "test", "crates/a/tests/t.rs"),
            ]
        );
    }

    #[test]
    fn packages_come_from_metadata_with_relative_directories_and_their_libraries() {
        let metadata = serde_json::json!({"packages": [
            {"name": "lib", "manifest_path": "/w/crates/lib/Cargo.toml",
             "targets": [{"kind": ["lib"]}, {"kind": ["test"]}]},
            {"name": "macros", "manifest_path": "/w/crates/macros/Cargo.toml",
             "targets": [{"kind": ["proc-macro"]}]},
            {"name": "tool", "manifest_path": "/w/tool/Cargo.toml",
             "targets": [{"kind": ["bin"]}]},
            {"name": "root", "manifest_path": "/w/Cargo.toml",
             "targets": [{"kind": ["rlib"]}]},
        ]})
        .to_string();
        let packages = packages_in(&metadata, Path::new("/w"));
        assert_eq!(
            packages,
            [
                package("lib", "crates/lib", true),
                package("macros", "crates/macros", true),
                package("tool", "tool", false),
                package("root", "", true),
            ]
        );
    }
}
