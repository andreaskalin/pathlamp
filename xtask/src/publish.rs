//! `xtask publish-check`: proves the workspace packages for crates.io.
//!
//! Two parts. The metadata part reads `cargo metadata --no-deps` and
//! fails, naming crate and field, where a published crate lacks what
//! crates.io needs or where the internal requirements are not the exact
//! workspace version (`cargo publish --dry-run` only warns about missing
//! metadata). It takes seconds and runs inside `xtask ci`. The dry-run
//! part, `cargo publish --dry-run --workspace`, packages and builds every
//! published crate; it takes minutes and is a CI job of its own.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use serde_json::Value;

const USAGE: &str = "usage: xtask publish-check [--metadata-only] [--root <dir>]";

pub fn run(mut args: impl Iterator<Item = String>) -> ExitCode {
    let mut metadata_only = false;
    let mut root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    while let Some(flag) = args.next() {
        match flag.as_str() {
            "--metadata-only" => metadata_only = true,
            "--root" => match args.next() {
                Some(dir) => root = PathBuf::from(dir),
                None => return usage(),
            },
            _ => return usage(),
        }
    }
    println!("xtask: publish-check: metadata");
    if let Err(problems) = check_metadata(&root) {
        eprintln!("{problems}");
        return ExitCode::FAILURE;
    }
    if metadata_only {
        return ExitCode::SUCCESS;
    }
    println!("xtask: publish-check: cargo publish --dry-run --workspace");
    if dry_run(&root) {
        ExitCode::SUCCESS
    } else {
        eprintln!("xtask: publish-check: the dry run failed");
        ExitCode::FAILURE
    }
}

fn usage() -> ExitCode {
    eprintln!("{USAGE}");
    ExitCode::FAILURE
}

fn cargo_program() -> String {
    std::env::var("CARGO").unwrap_or_else(|_| "cargo".into())
}

/// Runs the dry run so that it cannot see an earlier run's code: its own
/// target directory, emptied first, and no unpacked copies of the
/// workspace's crates left in the cargo home (see `stale_unpacked_crates`).
fn dry_run(root: &Path) -> bool {
    let target = root.join("target");
    let own_target = target.join("publish-check");
    let _ = std::fs::remove_dir_all(target.join("package"));
    let _ = std::fs::remove_dir_all(&own_target);
    if let (Some(home), Ok(Some(version)), Ok(metadata)) =
        (cargo_home(), workspace_version(root), load_metadata(root))
    {
        let members = published_names(&metadata);
        for dir in stale_unpacked_crates(&home.join("registry/src"), &members, &version) {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
    let dirty = Command::new("git")
        .current_dir(root)
        .args(["status", "--porcelain"])
        .output()
        .is_ok_and(|out| !out.stdout.is_empty());
    let mut command = Command::new(cargo_program());
    command
        .current_dir(root)
        .env("CARGO_TARGET_DIR", &own_target)
        .args(["publish", "--dry-run", "--workspace"]);
    if dirty {
        command.arg("--allow-dirty");
    }
    command.status().is_ok_and(|status| status.success())
}

fn published_names(metadata: &Value) -> Vec<String> {
    let packages = metadata["packages"].as_array().cloned().unwrap_or_default();
    packages
        .iter()
        .filter(|p| is_published(p))
        .map(|p| text(p, "name").to_string())
        .collect()
}

fn load_metadata(root: &Path) -> Result<Value, String> {
    let output = Command::new(cargo_program())
        .current_dir(root)
        .args([
            "metadata",
            "--no-deps",
            "--format-version",
            "1",
            "--offline",
        ])
        .output()
        .map_err(|e| format!("cargo metadata: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "cargo metadata failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    serde_json::from_slice(&output.stdout).map_err(|e| format!("cargo metadata: {e}"))
}

/// The version in the root manifest's `[workspace.package]` table, if any.
fn workspace_version(root: &Path) -> Result<Option<String>, String> {
    let path = root.join("Cargo.toml");
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut in_table = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_table = line == "[workspace.package]";
        } else if in_table && let Some(rest) = line.strip_prefix("version") {
            let value = rest.trim_start().strip_prefix('=').map(str::trim);
            if let Some(version) = value.and_then(|v| v.strip_prefix('"')?.split('"').next()) {
                return Ok(Some(version.to_string()));
            }
        }
    }
    Ok(None)
}

/// The metadata part: every problem found, one per line.
pub fn check_metadata(root: &Path) -> Result<(), String> {
    let version = workspace_version(root)?;
    let metadata = load_metadata(root)?;
    let problems = problems(&metadata, version.as_deref());
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems
            .iter()
            .map(|p| format!("xtask: publish-check: {p}"))
            .collect::<Vec<_>>()
            .join("\n"))
    }
}

/// `publish = false` is an empty list in `cargo metadata`.
pub fn is_published(package: &Value) -> bool {
    package["publish"]
        .as_array()
        .is_none_or(|list| !list.is_empty())
}

fn text<'a>(value: &'a Value, field: &str) -> &'a str {
    value[field].as_str().unwrap_or("")
}

fn problems(metadata: &Value, version: Option<&str>) -> Vec<String> {
    let packages = metadata["packages"].as_array().cloned().unwrap_or_default();
    let published: Vec<&str> = packages
        .iter()
        .filter(|p| is_published(p))
        .map(|p| text(p, "name"))
        .collect();
    let members: Vec<&str> = packages.iter().map(|p| text(p, "name")).collect();
    let mut problems = Vec::new();
    let Some(version) = version else {
        if !published.is_empty() {
            problems.push("the root manifest has no version in [workspace.package]".into());
        }
        return problems;
    };
    let exact = format!("={version}");
    for package in packages.iter().filter(|p| is_published(p)) {
        let name = text(package, "name");
        for field in ["description", "repository", "license"] {
            if text(package, field).trim().is_empty() {
                problems.push(format!("crate `{name}`: `{field}` is missing or empty"));
            }
        }
        if text(package, "version") != version {
            problems.push(format!(
                "crate `{name}`: version {} is not the workspace version {version}",
                text(package, "version")
            ));
        }
        let dependencies = package["dependencies"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        for dep in dependencies {
            let dep_name = text(&dep, "name");
            if !members.contains(&dep_name) {
                continue;
            }
            let dev = dep["kind"].as_str() == Some("dev");
            let req = text(&dep, "req");
            if published.contains(&dep_name) {
                if req != exact {
                    problems.push(format!(
                        "crate `{name}`: dependency `{dep_name}` requires `{req}`, \
                         expected `{exact}`"
                    ));
                }
            } else if !dev {
                problems.push(format!(
                    "crate `{name}`: dependency `{dep_name}` is not published \
                     but is not a dev-dependency"
                ));
            } else if req != "*" {
                problems.push(format!(
                    "crate `{name}`: dev-dependency `{dep_name}` is not published \
                     and must have no version, has `{req}`"
                ));
            }
        }
    }
    problems
}

/// The unpacked copies of the workspace's own crates, at the workspace
/// version, under `registry_src` (`$CARGO_HOME/registry/src`). Nothing
/// else is listed.
///
/// Cause: the dry run lays the packaged crates out as a local registry and
/// unpacks them into `registry/src/<hash>/<crate>-<version>`, and never
/// unpacks again while the version stays the same; the verify build then
/// takes them for immutable registry crates. Without removing them, a
/// second run at the same version builds against the first run's code.
fn stale_unpacked_crates(registry_src: &Path, members: &[String], version: &str) -> Vec<PathBuf> {
    let wanted: Vec<String> = members.iter().map(|m| format!("{m}-{version}")).collect();
    let mut found = Vec::new();
    let Ok(hashes) = std::fs::read_dir(registry_src) else {
        return found;
    };
    for hash in hashes.flatten().filter(|e| e.path().is_dir()) {
        let Ok(crates) = std::fs::read_dir(hash.path()) else {
            continue;
        };
        for entry in crates.flatten() {
            let name = entry.file_name();
            if entry.path().is_dir() && wanted.iter().any(|w| name.to_str() == Some(w)) {
                found.push(entry.path());
            }
        }
    }
    found
}

fn cargo_home() -> Option<PathBuf> {
    std::env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".cargo")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_members_at_the_workspace_version_are_picked() {
        let tmp = tempfile::Builder::new()
            .prefix("xtask-registry-src-")
            .tempdir()
            .unwrap();
        let src = tmp.path().to_path_buf();
        for dir in [
            "hash-a/alpha-0.1.0",
            "hash-a/alpha-0.0.9",
            "hash-a/alpha-extra-0.1.0",
            "hash-a/serde-0.1.0",
            "hash-b/alpha-0.1.0",
            "hash-b/beta-0.1.0",
        ] {
            std::fs::create_dir_all(src.join(dir)).unwrap();
        }
        std::fs::write(src.join("hash-a/alpha-0.1.0.txt"), "").unwrap();
        let members = ["alpha".to_string(), "beta".to_string()];
        let mut picked = stale_unpacked_crates(&src, &members, "0.1.0");
        picked.sort();
        let expected: Vec<PathBuf> = [
            "hash-a/alpha-0.1.0",
            "hash-b/alpha-0.1.0",
            "hash-b/beta-0.1.0",
        ]
        .iter()
        .map(|p| src.join(p))
        .collect();
        let _ = std::fs::remove_dir_all(&src);
        assert_eq!(picked, expected);
    }

    #[test]
    fn a_missing_registry_src_picks_nothing() {
        let tmp = tempfile::Builder::new()
            .prefix("xtask-registry-src-")
            .tempdir()
            .unwrap();
        let missing = tmp.path().join("missing-dir");
        assert!(stale_unpacked_crates(&missing, &["alpha".into()], "0.1.0").is_empty());
    }
}
