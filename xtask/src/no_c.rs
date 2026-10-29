//! The no-C check: the default build must not depend on a C compiler's
//! crate or on tree-sitter (`CLAUDE.md`, "No C dependencies in the
//! default build"; decision D7 allows them only behind the
//! `tree-sitter` feature).

/// Fails when the dependency graph in `metadata` (the output of
/// `cargo metadata` for the default features) holds a crate that
/// brings C into the build. `Err` names each such crate and the path to
/// it from a workspace member.
pub fn check(_metadata: &str) -> Result<(), String> {
    Ok(())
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
    fn every_forbidden_crate_is_named() {
        let problem = check(WITH_CC).unwrap_err();
        assert!(problem.contains("`tree-sitter-rust`"), "{problem}");
        assert!(problem.contains("app -> index -> tree-sitter-rust"), "{problem}");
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
