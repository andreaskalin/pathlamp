//! `xtask ci --affected <range>`: which crates' tests a git range makes
//! worth running: the crates with a changed file, and every workspace
//! crate that depends on one of them, transitively.

use std::collections::{BTreeMap, BTreeSet};

use crate::workspace::{Package, touched_packages};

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
pub fn dependencies_in(metadata: &str) -> BTreeMap<String, BTreeSet<String>> {
    let Ok(metadata) = serde_json::from_str::<serde_json::Value>(metadata) else {
        return BTreeMap::new();
    };
    let Some(packages) = metadata["packages"].as_array() else {
        return BTreeMap::new();
    };
    let names: BTreeSet<&str> = packages.iter().filter_map(|p| p["name"].as_str()).collect();
    packages
        .iter()
        .filter_map(|package| {
            let uses = package["dependencies"]
                .as_array()?
                .iter()
                .filter_map(|dependency| dependency["name"].as_str())
                .filter(|name| names.contains(name))
                .map(String::from)
                .collect();
            Some((package["name"].as_str()?.to_string(), uses))
        })
        .collect()
}

/// A changed file that no test reads: the plan, and the notes for the
/// next session and for agents. Every other file outside `crates/` may
/// be read by some test (`include_str!`, a path from the repository
/// root), and a new test may read a new file, so it runs everything.
fn is_unread(file: &str) -> bool {
    file.starts_with("plan/") || matches!(file, "HANDOFF.md" | "CLAUDE.md")
}

/// A changed file outside `crates/` that tests may read (the build tool
/// in `xtask/` included).
fn is_global(file: &str) -> bool {
    !file.starts_with("crates/") && !is_unread(file)
}

/// The workspace packages that depend on `name`, directly or not, in the
/// order they are found, each with the package it was found through.
fn dependents(
    name: &str,
    dependencies: &BTreeMap<String, BTreeSet<String>>,
) -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = Vec::new();
    let mut queue = std::collections::VecDeque::from([name.to_string()]);
    while let Some(current) = queue.pop_front() {
        for (package, uses) in dependencies {
            if uses.contains(&current)
                && package != name
                && !found.iter().any(|(seen, _)| seen == package)
            {
                found.push((package.clone(), current.clone()));
                queue.push_back(package.clone());
            }
        }
    }
    found
}

/// The scope of the `changed` files (relative to the workspace root).
/// Everything runs when a file outside the crates changed (other than
/// the plan and the notes no test reads), or when a
/// changed crate has dependents among more than half of the workspace's
/// other crates.
pub fn scope(
    changed: &[String],
    packages: &[Package],
    dependencies: &BTreeMap<String, BTreeSet<String>>,
) -> Scope {
    if let Some(file) = changed.iter().find(|file| is_global(file)) {
        return Scope::Everything(format!("{file} changed"));
    }
    let touched = touched_packages(changed, packages);
    let others = packages.len().saturating_sub(1);
    let mut members: Vec<Member> = touched
        .iter()
        .map(|name| Member {
            name: name.clone(),
            why: "changed".into(),
        })
        .collect();
    for name in &touched {
        let found = dependents(name, dependencies);
        if found.len() * 2 > others {
            return Scope::Everything(format!(
                "{name} changed, and {} of {others} other workspace crates depend on it",
                found.len()
            ));
        }
        for (dependent, through) in found {
            if !members.iter().any(|member| member.name == dependent) {
                members.push(Member {
                    name: dependent,
                    why: format!("depends on {through}"),
                });
            }
        }
    }
    Scope::Crates(members)
}

/// The lines `ci --affected` prints about `scope`.
pub fn describe(scope: &Scope) -> String {
    match scope {
        Scope::Everything(why) => format!("xtask: affected: running everything: {why}\n"),
        Scope::Crates(members) if members.is_empty() => {
            "xtask: affected: no crate has a changed file, so no tests run\n".into()
        }
        Scope::Crates(members) => members.iter().fold(
            "xtask: affected: running the tests of these crates only\n".to_string(),
            |text, member| format!("{text}xtask: affected:   {}: {}\n", member.name, member.why),
        ),
    }
}

/// The `git diff` arguments listing the files `range` changes. A range
/// `a..b` is read as from the merge base of `a` and `b` to `b`, so that
/// what `a` gained meanwhile does not count as changed.
pub fn diff_args(range: &str) -> Vec<String> {
    let range = match range.split_once("..") {
        Some((from, to)) if !to.starts_with('.') => format!("{from}...{to}"),
        _ => range.to_string(),
    };
    vec![
        "diff".into(),
        "--name-only".into(),
        "--no-renames".into(),
        range,
    ]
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
    fn files_only_the_plan_and_notes_hold_run_no_tests() {
        let (packages, dependencies) = workspace();
        let scope = scope(
            &files(&[
                "plan/README.md",
                "plan/release/m/story.md",
                "HANDOFF.md",
                "CLAUDE.md",
            ]),
            &packages,
            &dependencies,
        );
        assert_eq!(scope, Scope::Crates(Vec::new()));
    }

    #[test]
    fn a_file_outside_the_crates_that_tests_may_read_runs_everything() {
        let (packages, dependencies) = workspace();
        for file in [
            "docs/scripting-guide.md",
            "docs/architecture.md",
            "examples/scripts/batch.sh",
            "README.md",
            "LICENSE",
            "THIRD-PARTY.md",
            "prompt.md",
            "idea-review.md",
            "deny.toml",
            ".github/workflows/ci.yml",
        ] {
            let scope = scope(&files(&[file]), &packages, &dependencies);
            assert!(everything(&scope).contains(file), "{file}: {scope:?}");
        }
    }

    #[test]
    fn a_plan_file_next_to_a_doc_still_runs_everything() {
        let (packages, dependencies) = workspace();
        let scope = scope(
            &files(&["plan/README.md", "docs/commands.md"]),
            &packages,
            &dependencies,
        );
        assert!(everything(&scope).contains("docs/commands.md"));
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
            ["diff", "--name-only", "--no-renames", "main...story"]
        );
        assert_eq!(
            diff_args("main...story"),
            ["diff", "--name-only", "--no-renames", "main...story"]
        );
        assert_eq!(
            diff_args("HEAD~3"),
            ["diff", "--name-only", "--no-renames", "HEAD~3"]
        );
    }

    #[test]
    fn a_file_moved_between_crates_lists_both_paths() {
        let repo = tempfile::tempdir().unwrap();
        let git = |args: &[&str]| {
            let out = std::process::Command::new("git")
                .current_dir(repo.path())
                .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
                .args(args)
                .output()
                .unwrap();
            assert!(out.status.success(), "{args:?}: {out:?}");
            String::from_utf8(out.stdout).unwrap()
        };
        git(&["init", "-q"]);
        std::fs::create_dir_all(repo.path().join("crates/a/tests")).unwrap();
        std::fs::create_dir_all(repo.path().join("crates/b/tests")).unwrap();
        let body = "pub fn shared() -> u32 { 42 }\n".repeat(20);
        std::fs::write(repo.path().join("crates/a/tests/support.rs"), body).unwrap();
        git(&["add", "."]);
        git(&["commit", "-q", "-m", "one"]);
        git(&[
            "mv",
            "crates/a/tests/support.rs",
            "crates/b/tests/support.rs",
        ]);
        git(&["commit", "-q", "-m", "two"]);
        let listed = git(&diff_args("HEAD~1..HEAD")
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>());
        let mut paths: Vec<&str> = listed.lines().collect();
        paths.sort_unstable();
        assert_eq!(
            paths,
            ["crates/a/tests/support.rs", "crates/b/tests/support.rs"]
        );
    }
}
