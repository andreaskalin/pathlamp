//! The no-C check: the build without default features
//! (`--no-default-features`) must not depend on a C compiler's crate or
//! on tree-sitter (`CLAUDE.md`, "No C dependencies in the build without
//! default features"; decision D7 allows them only behind the
//! `tree-sitter` feature, which the binary crate enables by default).

use std::collections::BTreeSet;
use std::path::Path;

use serde_json::Value;

use crate::{graph, licences};

/// What `cargo metadata` is asked: no default features, so that the
/// optional tree-sitter dependencies are out of the graph.
const NO_DEFAULT_FEATURES_METADATA_ARGS: [&str; 5] = [
    "metadata",
    "--format-version",
    "1",
    "--locked",
    "--no-default-features",
];

/// The arguments `check_default` gives `cargo metadata`.
fn check_default_args() -> &'static [&'static str] {
    &NO_DEFAULT_FEATURES_METADATA_ARGS
}

/// The no-C check of the workspace at `root`, on the build without
/// default features.
pub fn check_default(root: &Path) -> Result<(), String> {
    check(&licences::cargo_metadata(root, check_default_args())?)
}

/// Whether a crate of this name brings C into the build: `cc`, which
/// compiles it, and tree-sitter with its grammars.
fn is_forbidden(name: &str) -> bool {
    name == "cc" || name == "tree-sitter" || name.starts_with("tree-sitter-")
}

/// Fails when the dependency graph in `metadata` (the output of
/// `cargo metadata --no-default-features`) holds a crate that
/// brings C into the build. `Err` names each such crate and the path to
/// it from a workspace member.
pub fn check(metadata: &str) -> Result<(), String> {
    let root: Value =
        serde_json::from_str(metadata).map_err(|e| format!("cannot parse cargo metadata: {e}"))?;
    let members: Vec<&str> = graph::array(&root, "workspace_members")?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let names = graph::names(&root)?;
    let reached = graph::walk(&root, &members, |_| true)?;
    let problems: BTreeSet<String> = reached
        .keys()
        .filter(|id| is_forbidden(graph::name_of(&names, id)))
        .map(|id| {
            format!(
                "`{}` is in the build without default features, which must need no C: {}",
                graph::name_of(&names, id),
                graph::path_to(&reached, &names, id)
            )
        })
        .collect();
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems.into_iter().collect::<Vec<_>>().join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WITH_CC: &str = include_str!("fixtures/metadata-with-cc.json");

    #[test]
    fn a_graph_with_cc_fails_naming_the_crate_and_the_path_to_it() {
        let problem = check(WITH_CC).unwrap_err();
        assert!(problem.contains("`cc`"), "{problem}");
        assert!(
            problem.contains("app -> index -> tree-sitter-rust -> cc"),
            "{problem}"
        );
    }

    #[test]
    fn the_graph_is_the_one_of_the_build_without_default_features() {
        assert_eq!(
            check_default_args(),
            [
                "metadata",
                "--format-version",
                "1",
                "--locked",
                "--no-default-features"
            ]
        );
        let problem = check(WITH_CC).unwrap_err();
        assert!(problem.contains("without default features"), "{problem}");
    }

    #[test]
    fn every_forbidden_crate_is_named() {
        let problem = check(WITH_CC).unwrap_err();
        assert!(problem.contains("`tree-sitter-rust`"), "{problem}");
        assert!(
            problem.contains("app -> index -> tree-sitter-rust"),
            "{problem}"
        );
    }

    #[test]
    fn the_core_and_language_crates_are_forbidden_too() {
        for name in ["tree-sitter", "tree-sitter-language", "tree-sitter-tags"] {
            let metadata = single_dependency(name);
            let problem = check(&metadata).unwrap_err();
            assert!(problem.contains(&format!("`{name}`")), "{problem}");
        }
    }

    #[test]
    fn a_graph_without_them_passes() {
        let metadata = single_dependency("serde");
        assert_eq!(check(&metadata), Ok(()));
    }

    #[test]
    fn a_crate_that_only_starts_like_one_passes() {
        for name in ["tree-sitterx", "ccx", "tree_sitter", "mycc"] {
            assert_eq!(check(&single_dependency(name)), Ok(()), "{name}");
        }
    }

    #[test]
    fn a_package_outside_the_resolved_graph_is_not_a_dependency() {
        let metadata = r#"{
            "workspace_members": ["path+file:///r/app#0.1.0"],
            "packages": [
                {"id": "path+file:///r/app#0.1.0", "name": "app"},
                {"id": "registry+x#cc@1.0.0", "name": "cc"}
            ],
            "resolve": {"nodes": [
                {"id": "path+file:///r/app#0.1.0", "deps": []},
                {"id": "registry+x#cc@1.0.0", "deps": []}
            ]}
        }"#;
        assert_eq!(check(metadata), Ok(()));
    }

    #[test]
    fn a_cycle_in_the_graph_ends() {
        let metadata = r#"{
            "workspace_members": ["a#1"],
            "packages": [
                {"id": "a#1", "name": "a"},
                {"id": "b#1", "name": "b"}
            ],
            "resolve": {"nodes": [
                {"id": "a#1", "deps": [{"pkg": "b#1"}]},
                {"id": "b#1", "deps": [{"pkg": "a#1"}]}
            ]}
        }"#;
        assert_eq!(check(metadata), Ok(()));
    }

    #[test]
    fn malformed_metadata_is_an_error() {
        assert!(check("{\"packages\": ").is_err());
        assert!(check("{}").is_err());
    }

    /// The real workspace's build without default features holds no C.
    #[test]
    fn the_build_without_default_features_of_this_workspace_passes() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        assert_eq!(check_default(&root), Ok(()));
    }

    /// A workspace that cannot be read is no pass.
    #[test]
    fn a_workspace_that_cargo_cannot_read_fails() {
        let tmp = tempfile::Builder::new()
            .prefix("pathlamp-no-c-")
            .tempdir()
            .unwrap();
        let missing = tmp.path().join("missing");
        assert!(check_default(&missing).is_err());
    }

    fn single_dependency(name: &str) -> String {
        format!(
            r#"{{
            "workspace_members": ["path+file:///r/app#0.1.0"],
            "packages": [
                {{"id": "path+file:///r/app#0.1.0", "name": "app"}},
                {{"id": "registry+x#dep@1.0.0", "name": "{name}"}}
            ],
            "resolve": {{"nodes": [
                {{"id": "path+file:///r/app#0.1.0", "deps": [{{"pkg": "registry+x#dep@1.0.0"}}]}},
                {{"id": "registry+x#dep@1.0.0", "deps": []}}
            ]}}
        }}"#
        )
    }
}
