//! The rust-version check: what a build of the published crates uses,
//! their normal and build dependencies on every platform with the
//! default features, must not need a newer Rust than the workspace's
//! `rust-version` says.

use std::collections::BTreeSet;
use std::path::Path;

use serde_json::Value;

use crate::{graph, licences, publish};

/// What `cargo metadata` is asked: the default features, and no
/// `--filter-platform`, so that every platform's dependencies are there.
const METADATA_ARGS: [&str; 4] = ["metadata", "--format-version", "1", "--locked"];

/// The arguments `check_workspace` gives `cargo metadata`.
fn metadata_args() -> &'static [&'static str] {
    &METADATA_ARGS
}

/// The check of the workspace at `root`.
pub fn check_workspace(root: &Path) -> Result<(), String> {
    check(&licences::cargo_metadata(root, metadata_args())?)
}

/// Fails when a crate that a published crate builds with, as
/// `metadata` (the output of `cargo metadata`) has it, needs a newer
/// Rust than the published crates name (the lowest, should they differ).
/// `Err` names each such crate.
pub fn check(metadata: &str) -> Result<(), String> {
    let root: Value =
        serde_json::from_str(metadata).map_err(|e| format!("cannot parse cargo metadata: {e}"))?;
    let members: BTreeSet<&str> = graph::array(&root, "workspace_members")?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let packages = graph::array(&root, "packages")?;
    let names = graph::names(&root)?;

    let mut published = Vec::new();
    let mut ours: Option<(Number, &str)> = None;
    for package in packages {
        let Some(id) = package["id"].as_str() else {
            continue;
        };
        if !members.contains(id) || !publish::is_published(package) {
            continue;
        }
        let name = graph::name_of(&names, id);
        let Some(text) = package["rust_version"].as_str() else {
            return Err(format!(
                "`{name}` is published but names no `rust-version`; \
                 add `rust-version.workspace = true` to its Cargo.toml"
            ));
        };
        let number = number(name, text)?;
        if ours.is_none_or(|(lowest, _)| number < lowest) {
            ours = Some((number, text));
        }
        published.push(id);
    }
    let reached = graph::walk(&root, &published, is_of_a_build)?;
    let Some((ours, our_text)) = ours else {
        return Ok(());
    };

    let mut problems = BTreeSet::new();
    for package in packages {
        let Some(id) = package["id"].as_str() else {
            continue;
        };
        let Some(needs) = package["rust_version"].as_str() else {
            continue;
        };
        if !reached.contains_key(id) {
            continue;
        }
        let name = graph::name_of(&names, id);
        if number(name, needs)? > ours {
            let version = package["version"].as_str().unwrap_or("?");
            problems.insert(format!(
                "`{name}` {version} needs Rust {needs}, but `rust-version` says {our_text} \
                 ({})",
                graph::path_to(&reached, &names, id)
            ));
        }
    }
    if problems.is_empty() {
        return Ok(());
    }
    let mut problems: Vec<String> = problems.into_iter().collect();
    problems.push(
        "raise `rust-version` in Cargo.toml (and in the documents that name it), \
         or keep the dependency at a version that builds with it"
            .to_string(),
    );
    Err(problems.join("\n"))
}

/// Whether a build uses this entry of a node's `deps`: it is there as
/// more than a dev-dependency (a normal one has the kind `null`).
fn is_of_a_build(dep: &Value) -> bool {
    dep["dep_kinds"]
        .as_array()
        .is_none_or(|kinds| kinds.iter().any(|k| k["kind"].as_str() != Some("dev")))
}

/// A `rust-version` as numbers: major, minor, patch.
type Number = [u64; 3];

/// `text`, the `rust-version` of the crate `name`, as numbers; a part
/// that is left out is 0.
fn number(name: &str, text: &str) -> Result<Number, String> {
    let wrong = || format!("`{name}` has a `rust-version` that is no version: `{text}`");
    let mut number = Number::default();
    let mut parts = text.split('.');
    for (slot, part) in number.iter_mut().zip(parts.by_ref()) {
        *slot = part.parse().map_err(|_| wrong())?;
    }
    match parts.next() {
        None => Ok(number),
        Some(_) => Err(wrong()),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    /// A package of a fixture, and what it depends on.
    struct Crate {
        name: &'static str,
        version: &'static str,
        rust_version: Option<&'static str>,
        /// A workspace member, and whether it is published.
        member: Option<bool>,
        /// Name, kind (`None` is a normal dependency) and platform.
        deps: Vec<(&'static str, Option<&'static str>, Option<&'static str>)>,
    }

    impl Crate {
        fn dep(mut self, name: &'static str) -> Self {
            self.deps.push((name, None, None));
            self
        }

        fn kind(
            mut self,
            name: &'static str,
            kind: Option<&'static str>,
            target: Option<&'static str>,
        ) -> Self {
            self.deps.push((name, kind, target));
            self
        }
    }

    fn published(name: &'static str, rust_version: &'static str) -> Crate {
        Crate {
            name,
            version: "0.2.0",
            rust_version: Some(rust_version),
            member: Some(true),
            deps: Vec::new(),
        }
    }

    /// A member with `publish = false`.
    fn unpublished(name: &'static str, rust_version: &'static str) -> Crate {
        Crate {
            member: Some(false),
            ..published(name, rust_version)
        }
    }

    fn external(name: &'static str, version: &'static str, needs: Option<&'static str>) -> Crate {
        Crate {
            name,
            version,
            rust_version: needs,
            member: None,
            deps: Vec::new(),
        }
    }

    /// The parts of `cargo metadata --format-version 1` that matter here,
    /// in cargo's shape.
    fn metadata(crates: &[Crate]) -> String {
        let id = |name: &str| {
            let found = crates.iter().find(|c| c.name == name).unwrap();
            format!("registry+x#{}@{}", found.name, found.version)
        };
        let packages: Vec<Value> = crates
            .iter()
            .map(|c| {
                json!({
                    "id": id(c.name),
                    "name": c.name,
                    "version": c.version,
                    "rust_version": c.rust_version,
                    // `publish = false` is an empty list of registries.
                    "publish": (c.member == Some(false)).then(Vec::<String>::new),
                })
            })
            .collect();
        let members: Vec<String> = crates
            .iter()
            .filter(|c| c.member.is_some())
            .map(|c| id(c.name))
            .collect();
        let nodes: Vec<Value> = crates
            .iter()
            .map(|c| {
                // Cargo lists a package once, with all the ways it is
                // depended on.
                let mut names: Vec<&str> = c.deps.iter().map(|d| d.0).collect();
                names.sort_unstable();
                names.dedup();
                let deps: Vec<Value> = names
                    .iter()
                    .map(|name| {
                        let kinds: Vec<Value> = c
                            .deps
                            .iter()
                            .filter(|d| d.0 == *name)
                            .map(|d| json!({"kind": d.1, "target": d.2}))
                            .collect();
                        json!({"name": name, "pkg": id(name), "dep_kinds": kinds})
                    })
                    .collect();
                json!({"id": id(c.name), "deps": deps})
            })
            .collect();
        json!({
            "packages": packages,
            "workspace_members": members,
            "resolve": {"nodes": nodes},
        })
        .to_string()
    }

    /// `app`, which says it needs `ours`, with one dependency that says
    /// it needs `theirs`.
    fn one_dependency(ours: &'static str, theirs: Option<&'static str>) -> String {
        metadata(&[
            published("app", ours).dep("dep"),
            external("dep", "3.1.4", theirs),
        ])
    }

    /// The default features (neither all nor none), every platform (no
    /// `--filter-platform`) and the whole graph (no `--no-deps`).
    #[test]
    fn the_graph_is_the_one_of_a_build_with_default_features_on_every_platform() {
        assert_eq!(
            metadata_args(),
            ["metadata", "--format-version", "1", "--locked"]
        );
    }

    #[test]
    fn this_workspace_passes() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        assert_eq!(check_workspace(&root), Ok(()));
    }

    /// A workspace that cannot be read is no pass.
    #[test]
    fn a_workspace_that_cargo_cannot_read_fails() {
        let tmp = tempfile::Builder::new()
            .prefix("pathlamp-rust-version-")
            .tempdir()
            .unwrap();
        assert!(check_workspace(&tmp.path().join("missing")).is_err());
    }

    #[test]
    fn a_dependency_that_needs_a_newer_rust_is_named_with_both_versions() {
        let problem = check(&metadata(&[
            published("app", "1.88").dep("tree-sitter"),
            external("tree-sitter", "0.27.1", Some("1.90")),
        ]))
        .unwrap_err();
        for part in ["`tree-sitter`", "0.27.1", "1.90", "1.88"] {
            assert!(problem.contains(part), "{part}: {problem}");
        }
    }

    #[test]
    fn versions_are_compared_as_numbers() {
        for (ours, theirs) in [
            ("1.92", "1.9"),
            ("1.92", "1.91.9"),
            ("1.92", "1.92"),
            ("1.92", "1.92.0"),
            ("1.92.0", "1.92"),
            ("1.92.1", "1.92"),
            ("1.100", "1.92"),
        ] {
            let checked = check(&one_dependency(ours, Some(theirs)));
            assert_eq!(checked, Ok(()), "ours {ours}, theirs {theirs}");
        }
        for (ours, theirs) in [
            ("1.9", "1.92"),
            ("1.92", "1.92.1"),
            ("1.92", "1.93"),
            ("1.92", "1.100"),
            ("1.92", "2.0"),
        ] {
            let checked = check(&one_dependency(ours, Some(theirs)));
            assert!(checked.is_err(), "ours {ours}, theirs {theirs}");
        }
    }

    #[test]
    fn a_crate_that_names_no_rust_version_passes() {
        assert_eq!(check(&one_dependency("1.92", None)), Ok(()));
    }

    #[test]
    fn a_dependency_of_a_dependency_counts() {
        let problem = check(&metadata(&[
            published("app", "1.92").dep("middle"),
            external("middle", "1.0.0", Some("1.60")).dep("inner"),
            external("inner", "1.0.0", None).dep("deep"),
            external("deep", "2.0.0", Some("1.95")),
        ]))
        .unwrap_err();
        assert!(problem.contains("`deep`"), "{problem}");
        assert!(!problem.contains("`middle`"), "{problem}");
    }

    #[test]
    fn a_build_dependency_and_one_for_another_platform_count() {
        for (kind, target) in [
            (Some("build"), None),
            (None, Some("cfg(windows)")),
            (Some("build"), Some("cfg(target_os = \"macos\")")),
        ] {
            let checked = check(&metadata(&[
                published("app", "1.92").kind("dep", kind, target),
                external("dep", "1.0.0", Some("1.95")),
            ]));
            let problem = checked.expect_err(&format!("{kind:?} {target:?}"));
            assert!(problem.contains("`dep`"), "{problem}");
        }
    }

    #[test]
    fn a_dev_dependency_does_not_count_nor_does_what_only_it_uses() {
        let checked = check(&metadata(&[
            published("app", "1.92").kind("harness", Some("dev"), None),
            external("harness", "1.0.0", Some("1.95")).dep("helper"),
            external("helper", "1.0.0", Some("1.96")),
        ]));
        assert_eq!(checked, Ok(()));
    }

    #[test]
    fn a_crate_that_is_a_dev_dependency_and_a_normal_one_counts() {
        let problem = check(&metadata(&[
            published("app", "1.92")
                .kind("both", Some("dev"), None)
                .dep("both"),
            external("both", "1.0.0", Some("1.95")),
        ]))
        .unwrap_err();
        assert!(problem.contains("`both`"), "{problem}");
    }

    /// xtask is a member that is not published.
    #[test]
    fn what_only_xtask_uses_does_not_count() {
        let checked = check(&metadata(&[
            published("app", "1.92").dep("shared"),
            unpublished("xtask", "1.92").dep("shared").dep("yaml"),
            external("shared", "1.0.0", Some("1.60")),
            external("yaml", "0.13.0", Some("1.99")),
        ]));
        assert_eq!(checked, Ok(()));
    }

    #[test]
    fn every_published_member_is_looked_at() {
        let problem = check(&metadata(&[
            published("app", "1.92"),
            published("library", "1.92").dep("dep"),
            external("dep", "1.0.0", Some("1.95")),
        ]))
        .unwrap_err();
        assert!(problem.contains("`dep`"), "{problem}");
    }

    #[test]
    fn several_offenders_are_all_named() {
        let problem = check(&metadata(&[
            published("app", "1.92").dep("first").dep("fine"),
            external("first", "1.2.3", Some("1.93")).dep("second"),
            external("second", "4.5.6", Some("1.94")),
            external("fine", "7.8.9", Some("1.70")),
        ]))
        .unwrap_err();
        for part in ["`first`", "1.2.3", "1.93", "`second`", "4.5.6", "1.94"] {
            assert!(problem.contains(part), "{part}: {problem}");
        }
        assert!(!problem.contains("`fine`"), "{problem}");
    }

    #[test]
    fn a_cycle_in_the_graph_ends() {
        let checked = check(&metadata(&[
            published("app", "1.92").dep("a"),
            external("a", "1.0.0", None).dep("b"),
            external("b", "1.0.0", None).dep("a"),
        ]));
        assert_eq!(checked, Ok(()));
    }

    /// As in the scratch workspaces of `tests/checks.rs`: with nothing
    /// published there is no promise to keep.
    #[test]
    fn a_workspace_that_publishes_nothing_passes() {
        let checked = check(&metadata(&[
            unpublished("scratch", "1.92").dep("dep"),
            external("dep", "1.0.0", Some("1.95")),
        ]));
        assert_eq!(checked, Ok(()));
    }

    #[test]
    fn a_published_crate_that_names_no_rust_version_is_no_pass() {
        let mut app = published("app", "1.92").dep("dep");
        app.rust_version = None;
        let checked = check(&metadata(&[app, external("dep", "1.0.0", Some("1.95"))]));
        assert!(checked.is_err());
    }

    #[test]
    fn a_rust_version_that_is_no_number_is_an_error() {
        assert!(check(&one_dependency("1.92", Some("new"))).is_err());
    }

    #[test]
    fn malformed_metadata_is_an_error() {
        for text in [
            "",
            "{\"packages\": ",
            "{}",
            r#"{"packages": [], "workspace_members": []}"#,
            r#"{"packages": [], "resolve": {"nodes": []}}"#,
            r#"{"workspace_members": [], "resolve": {"nodes": []}}"#,
        ] {
            assert!(check(text).is_err(), "{text:?}");
        }
    }
}
