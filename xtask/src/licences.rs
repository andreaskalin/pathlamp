//! THIRD-PARTY.md completeness: every non-workspace package in
//! `cargo metadata` with every feature on must be listed, and nothing
//! else may be.

use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

use serde_json::Value;

/// Checks `THIRD-PARTY.md` against the packages Cargo resolved for `root`.
/// `Err` carries a human-readable list of the discrepancies.
pub fn check_third_party(root: &Path) -> Result<(), String> {
    let metadata = cargo_metadata(root, &METADATA_ARGS)?;
    let actual = external_packages(&metadata)?;
    let text = std::fs::read_to_string(root.join("THIRD-PARTY.md"))
        .map_err(|e| format!("cannot read THIRD-PARTY.md: {e}"))?;
    let listed = listed_crates(&text);
    let mut problems = Vec::new();
    for name in actual.difference(&listed) {
        problems.push(format!(
            "`{name}` is a dependency but missing from THIRD-PARTY.md"
        ));
    }
    for name in listed.difference(&actual) {
        problems.push(format!(
            "`{name}` is listed in THIRD-PARTY.md but is not a dependency"
        ));
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems.join("\n"))
    }
}

/// The text of `crates/codeless/acknowledgements.md`: codeless's own
/// licence, `THIRD-PARTY.md`, and the notices of the packages in
/// `metadata`, identical texts once.
pub fn generate_acknowledgements(_root: &Path, _metadata: &str) -> Result<String, String> {
    Ok(String::new())
}

/// What the check asks `cargo metadata`: the packages of every
/// feature, so that an optional dependency (the tree-sitter grammars)
/// is listed too.
const METADATA_ARGS: [&str; 5] = [
    "metadata",
    "--format-version",
    "1",
    "--locked",
    "--all-features",
];

/// The output of `cargo metadata` run with `args` in `root`.
pub fn cargo_metadata(root: &Path, args: &[&str]) -> Result<String, String> {
    let output = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
        .current_dir(root)
        .args(args)
        .output()
        .map_err(|e| format!("cannot run cargo metadata: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "cargo metadata failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    String::from_utf8(output.stdout).map_err(|e| e.to_string())
}

/// Names of all resolved packages that are not workspace members.
fn external_packages(metadata: &str) -> Result<BTreeSet<String>, String> {
    let root: Value =
        serde_json::from_str(metadata).map_err(|e| format!("cannot parse cargo metadata: {e}"))?;
    let members: BTreeSet<&str> = root
        .get("workspace_members")
        .and_then(Value::as_array)
        .ok_or("metadata has no workspace_members")?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let packages = root
        .get("packages")
        .and_then(Value::as_array)
        .ok_or("metadata has no packages")?;
    let mut names = BTreeSet::new();
    for package in packages {
        let id = package
            .get("id")
            .and_then(Value::as_str)
            .ok_or("package without id")?;
        let name = package
            .get("name")
            .and_then(Value::as_str)
            .ok_or("package without name")?;
        if !members.contains(id) {
            names.insert(name.to_string());
        }
    }
    Ok(names)
}

/// Crate names in the dependency table: rows before the "Ported code" heading.
fn listed_crates(markdown: &str) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for line in markdown.lines() {
        if line.trim_start().starts_with('#') && line.to_lowercase().contains("ported code") {
            break;
        }
        let Some(row) = line.trim().strip_prefix('|') else {
            continue;
        };
        let cell = row
            .split('|')
            .next()
            .unwrap_or("")
            .trim()
            .trim_matches('`')
            .trim();
        let is_header = cell.eq_ignore_ascii_case("crate");
        let is_separator = cell.chars().all(|c| matches!(c, '-' | ':' | ' '));
        if !cell.is_empty() && !is_header && !is_separator {
            names.insert(cell.to_string());
        }
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_check_reads_the_dependencies_of_every_feature() {
        assert!(
            METADATA_ARGS.contains(&"--all-features"),
            "{METADATA_ARGS:?}"
        );
    }

    #[test]
    fn external_packages_skips_workspace_members() {
        let metadata = r#"{
            "workspace_members": ["path+file:///repo/xtask#0.1.0"],
            "packages": [
                {"id": "path+file:///repo/xtask#0.1.0", "name": "xtask"},
                {"id": "registry+x#serde@1.0.0", "name": "serde"},
                {"id": "registry+x#anyhow@1.0.0", "name": "anyhow"}
            ]
        }"#;
        let names: Vec<_> = external_packages(metadata).unwrap().into_iter().collect();
        assert_eq!(names, ["anyhow", "serde"]);
    }

    #[test]
    fn malformed_metadata_is_an_error() {
        assert!(external_packages("{\"packages\": ").is_err());
    }

    #[test]
    fn lists_crate_names_from_table_rows_only_before_ported_code() {
        let md = "| Crate | Version | Licence |\n|---|:-:|---|\n| `serde` | 1 | MIT |\n\
                  | anyhow | 1 | MIT |\n\n## Ported code\n\n| markless | MIT |\n";
        let names: Vec<_> = listed_crates(md).into_iter().collect();
        assert_eq!(names, ["anyhow", "serde"]);
    }

    /// A scratch tree with `LICENSE`, `THIRD-PARTY.md` and three
    /// packages, two of which ship the same Apache text.
    fn scratch_tree(tag: &str) -> (std::path::PathBuf, String) {
        let dir = std::env::temp_dir().join(format!("xtask-ack-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let write = |rel: &str, text: &str| {
            let path = dir.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        write("LICENSE", "MIT License\n\nCopyright (c) 2026 Owner\n");
        write("THIRD-PARTY.md", "# Third-party\n\n| Crate |\n");
        write("reg/alpha/Cargo.toml", "");
        write("reg/alpha/LICENSE-APACHE", "Apache text\r\nline two\r\n");
        write("reg/alpha/LICENSE-MIT", "MIT alpha Copyright (c) Alpha\n");
        write("reg/beta/Cargo.toml", "");
        write("reg/beta/LICENSE", "Apache text\nline two\n");
        write("reg/beta/src/license.rs", "not a notice");
        write("reg/gamma/Cargo.toml", "");
        let metadata = serde_json::json!({
            "workspace_members": ["path+file:///repo/ws#0.1.0"],
            "packages": [
                {"id": "path+file:///repo/ws#0.1.0", "name": "ws", "version": "0.1.0",
                 "license": "MIT", "manifest_path": dir.join("ws/Cargo.toml")},
                {"id": "b", "name": "beta", "version": "2.0.0", "license": "Apache-2.0",
                 "manifest_path": dir.join("reg/beta/Cargo.toml")},
                {"id": "a", "name": "alpha", "version": "1.0.0", "license": "MIT OR Apache-2.0",
                 "manifest_path": dir.join("reg/alpha/Cargo.toml")},
                {"id": "g", "name": "gamma", "version": "0.3.0", "license": "Zlib",
                 "manifest_path": dir.join("reg/gamma/Cargo.toml")}
            ]
        })
        .to_string();
        (dir, metadata)
    }

    #[test]
    fn the_generated_file_starts_with_the_licence_then_third_party_then_notices() {
        let (dir, metadata) = scratch_tree("order");
        let text = generate_acknowledgements(&dir, &metadata).unwrap();
        let licence = text.find("MIT License").unwrap();
        let table = text.find("# Third-party").unwrap();
        let notices = text.find("## Notices").unwrap();
        assert!(licence < table && table < notices, "{text}");
        assert_eq!(licence, 0);
    }

    #[test]
    fn identical_notice_texts_are_shown_once_with_every_crate_that_shares_them() {
        let (dir, metadata) = scratch_tree("dedupe");
        let text = generate_acknowledgements(&dir, &metadata).unwrap();
        assert_eq!(text.matches("Apache text").count(), 1, "{text}");
        assert!(text.contains("alpha 1.0.0, beta 2.0.0"), "{text}");
        assert!(text.contains("MIT alpha Copyright (c) Alpha"), "{text}");
    }

    #[test]
    fn crlf_is_normalised_and_non_notice_files_are_ignored() {
        let (dir, metadata) = scratch_tree("crlf");
        let text = generate_acknowledgements(&dir, &metadata).unwrap();
        assert!(!text.contains('\r'));
        assert!(!text.contains("not a notice"));
    }

    #[test]
    fn a_package_without_a_licence_file_is_listed_under_its_licence_name() {
        let (dir, metadata) = scratch_tree("none");
        let text = generate_acknowledgements(&dir, &metadata).unwrap();
        assert!(text.contains("gamma 0.3.0: Zlib"), "{text}");
    }

    #[test]
    fn the_generated_file_is_deterministic_and_names_no_path() {
        let (dir, metadata) = scratch_tree("stable");
        let first = generate_acknowledgements(&dir, &metadata).unwrap();
        let second = generate_acknowledgements(&dir, &metadata).unwrap();
        assert_eq!(first, second);
        assert!(!first.contains(dir.to_str().unwrap()));
        assert!(!first.contains("ws 0.1.0"));
    }
}
