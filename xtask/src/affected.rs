//! `xtask ci --affected <range>`: which crates' tests a git range makes
//! worth running: the crates with a changed file, and every workspace
//! crate that depends on one of them, transitively.

use std::collections::{BTreeMap, BTreeSet};

use crate::workspace::Package;

/// What a range makes the test step run.
#[derive(Debug, PartialEq, Eq)]
pub enum Scope {
    /// Every crate, and why.
    Everything(String),
    /// These crates only, each with why.
    Crates(Vec<Member>),
}

/// An affected crate and the reason it runs.
#[derive(Debug, PartialEq, Eq)]
pub struct Member {
    pub name: String,
    pub why: String,
}

/// The workspace crates each workspace package depends on (normal,
/// development and build dependencies alike), from `cargo metadata
/// --no-deps` output.
pub fn dependencies_in(_metadata: &str) -> BTreeMap<String, BTreeSet<String>> {
    BTreeMap::new()
}

/// The scope of the `changed` files (relative to the workspace root).
pub fn scope(
    _changed: &[String],
    _packages: &[Package],
    _dependencies: &BTreeMap<String, BTreeSet<String>>,
) -> Scope {
    Scope::Everything("not decided".into())
}

/// The lines `ci --affected` prints about `scope`.
pub fn describe(_scope: &Scope) -> String {
    String::new()
}

/// The `git diff` arguments listing the files `range` changes. A range
/// `a..b` is read as from the merge base of `a` and `b` to `b`, so that
/// what `a` gained meanwhile does not count as changed.
pub fn diff_args(_range: &str) -> Vec<String> {
    Vec::new()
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
        paths.iter().map(|p| (*p).to_string()).collect()
    }

    /// A workspace of `leaf` and `mid` (which uses `leaf`) and `top`
    /// (which uses `mid`), `lone`, and widely used `base` that all the
    /// others use, `lone` through `top` only.
    fn workspace() -> (Vec<Package>, BTreeMap<String, BTreeSet<String>>) {
        let packages = vec![
            package("base", "crates/base", true),
            package("leaf", "crates/leaf", true),
            package("mid", "crates/mid", true),
            package("top", "crates/top", false),
            package("lone", "crates/lone", true),
            package("tool", "xtask", false),
        ];
        let metadata = serde_json::json!({"packages": [
            {"name": "base", "dependencies": []},
            {"name": "leaf", "dependencies": [{"name": "base"}, {"name": "serde"}]},
            {"name": "mid", "dependencies": [{"name": "leaf"}, {"name": "base"}]},
            {"name": "top", "dependencies": [{"name": "mid"}, {"name": "base"}]},
            {"name": "lone", "dependencies": [{"name": "base"}]},
            {"name": "tool", "dependencies": []},
        ]})
        .to_string();
        (packages, dependencies_in(&metadata))
    }

    fn names(scope: &Scope) -> Vec<&str> {
        match scope {
            Scope::Crates(members) => members.iter().map(|m| m.name.as_str()).collect(),
            Scope::Everything(_) => panic!("expected crates, got {scope:?}"),
        }
    }

    fn everything(scope: &Scope) -> &str {
        match scope {
            Scope::Everything(why) => why,
            Scope::Crates(_) => panic!("expected everything, got {scope:?}"),
        }
    }

    #[test]
    fn dependencies_are_the_workspace_packages_a_package_uses() {
        let (_, dependencies) = workspace();
        assert_eq!(
            dependencies["leaf"],
            BTreeSet::from(["base".to_string()]),
            "serde is not a workspace package"
        );
        assert_eq!(dependencies["tool"], BTreeSet::new());
    }

    #[test]
    fn a_changed_crate_runs_with_the_crates_that_depend_on_it_transitively() {
        let (packages, dependencies) = workspace();
        let scope = scope(
            &files(&["crates/leaf/src/lib.rs"]),
            &packages,
            &dependencies,
        );
        assert_eq!(names(&scope), ["leaf", "mid", "top"]);
    }

    #[test]
    fn each_member_says_why_it_runs() {
        let (packages, dependencies) = workspace();
        let Scope::Crates(members) = scope(
            &files(&["crates/leaf/src/lib.rs"]),
            &packages,
            &dependencies,
        ) else {
            panic!("expected crates");
        };
        assert_eq!(members[0].why, "changed");
        assert!(members[1].why.contains("depends on"), "{}", members[1].why);
        assert!(members[2].why.contains("mid"), "{}", members[2].why);
    }

    #[test]
    fn a_leaf_with_no_dependents_runs_alone() {
        let (packages, dependencies) = workspace();
        let scope = scope(
            &files(&["crates/lone/tests/x.rs"]),
            &packages,
            &dependencies,
        );
        assert_eq!(names(&scope), ["lone"]);
    }

    #[test]
    fn files_of_no_crate_run_no_tests() {
        let (packages, dependencies) = workspace();
        let scope = scope(
            &files(&["docs/architecture.md", "plan/README.md", "HANDOFF.md"]),
            &packages,
            &dependencies,
        );
        assert_eq!(scope, Scope::Crates(Vec::new()));
    }

    #[test]
    fn a_crate_that_most_of_the_workspace_depends_on_runs_everything() {
        let (packages, dependencies) = workspace();
        let scope = scope(
            &files(&["crates/base/src/lib.rs"]),
            &packages,
            &dependencies,
        );
        let why = everything(&scope);
        assert!(why.contains("base"), "{why}");
        assert!(why.contains("4 of 5"), "{why}");
    }

    #[test]
    fn exactly_half_of_the_others_is_not_most() {
        let packages = vec![
            package("a", "crates/a", true),
            package("b", "crates/b", true),
            package("c", "crates/c", true),
        ];
        let metadata = serde_json::json!({"packages": [
            {"name": "a", "dependencies": []},
            {"name": "b", "dependencies": [{"name": "a"}]},
            {"name": "c", "dependencies": []},
        ]})
        .to_string();
        let scope = scope(
            &files(&["crates/a/src/lib.rs"]),
            &packages,
            &dependencies_in(&metadata),
        );
        assert_eq!(names(&scope), ["a", "b"]);
    }

    #[test]
    fn files_that_every_build_reads_run_everything() {
        let (packages, dependencies) = workspace();
        for file in [
            "Cargo.lock",
            "Cargo.toml",
            "rust-toolchain.toml",
            "xtask/src/main.rs",
            ".cargo/config.toml",
            "fixtures/big.txt",
            "scripts/check.sh",
        ] {
            let scope = scope(&files(&[file]), &packages, &dependencies);
            assert!(everything(&scope).contains(file), "{file}: {scope:?}");
        }
    }

    #[test]
    fn a_crates_own_manifest_is_that_crates_change_not_everything() {
        let (packages, dependencies) = workspace();
        let scope = scope(
            &files(&["crates/lone/Cargo.toml"]),
            &packages,
            &dependencies,
        );
        assert_eq!(names(&scope), ["lone"]);
    }

    #[test]
    fn the_description_lists_each_crate_with_its_reason() {
        let scope = Scope::Crates(vec![
            Member {
                name: "leaf".into(),
                why: "changed".into(),
            },
            Member {
                name: "mid".into(),
                why: "depends on leaf".into(),
            },
        ]);
        let text = describe(&scope);
        assert!(text.contains("leaf: changed"), "{text}");
        assert!(text.contains("mid: depends on leaf"), "{text}");
        let all = describe(&Scope::Everything("Cargo.lock changed".into()));
        assert!(all.contains("everything"), "{all}");
        assert!(all.contains("Cargo.lock changed"), "{all}");
        assert!(describe(&Scope::Crates(Vec::new())).contains("no crate"));
    }

    #[test]
    fn a_two_dot_range_is_diffed_from_the_merge_base() {
        assert_eq!(
            diff_args("main..story"),
            ["diff", "--name-only", "main...story"]
        );
        assert_eq!(
            diff_args("main...story"),
            ["diff", "--name-only", "main...story"]
        );
        assert_eq!(diff_args("HEAD~3"), ["diff", "--name-only", "HEAD~3"]);
    }
}
