//! Facts about the release set-up that must not drift: the tag-only
//! `publish` job in `.github/workflows/ci.yml` and the crate order in
//! `docs/releasing.md`.

use std::path::{Path, PathBuf};
use std::process::Command;

use yaml_rust2::{Yaml, YamlLoader};

const WORKFLOW: &str = ".github/workflows/ci.yml";
/// The condition of the tag-only jobs: a pushed tag `v*`.
const ON_VERSION_TAGS: &str = "startsWith(github.ref, 'refs/tags/v')";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf()
}

fn workflow_text() -> String {
    std::fs::read_to_string(root().join(WORKFLOW)).unwrap()
}

fn job(name: &str) -> Yaml {
    let file = YamlLoader::load_from_str(&workflow_text())
        .unwrap()
        .remove(0);
    let job = file["jobs"][name].clone();
    assert!(!job.is_badvalue(), "no job `{name}` in {WORKFLOW}");
    job
}

fn strings(node: &Yaml) -> Vec<String> {
    match node {
        Yaml::String(s) => vec![s.clone()],
        Yaml::Array(v) => v
            .iter()
            .filter_map(|s| s.as_str().map(String::from))
            .collect(),
        _ => Vec::new(),
    }
}

/// The text of the job's `run` steps.
fn runs(job: &Yaml) -> String {
    job["steps"]
        .as_vec()
        .unwrap()
        .iter()
        .filter_map(|step| step["run"].as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn the_publish_job_runs_only_on_version_tags() {
    assert_eq!(job("publish")["if"].as_str(), Some(ON_VERSION_TAGS));
}

#[test]
fn the_publish_job_has_the_release_environment_and_may_ask_for_an_id_token() {
    let job = job("publish");
    assert_eq!(job["environment"].as_str(), Some("release"));
    let permissions = job["permissions"].as_hash().expect("job permissions");
    let granted: Vec<_> = permissions
        .iter()
        .map(|(k, v)| (k.as_str().unwrap(), v.as_str().unwrap()))
        .collect();
    assert_eq!(granted, [("contents", "read"), ("id-token", "write")]);
}

/// The token comes from crates.io's own action, which trades the job's
/// id token for one that expires after 30 minutes, and goes only to the
/// step that publishes.
#[test]
fn the_publish_job_runs_after_publish_check_and_holds_no_secret() {
    let job = job("publish");
    assert!(strings(&job["needs"]).contains(&"publish-check".to_string()));
    assert!(job["env"].is_badvalue(), "no job env");
    let steps = job["steps"].as_vec().unwrap();
    let auth = steps
        .iter()
        .find(|s| {
            s["uses"]
                .as_str()
                .is_some_and(|u| u.starts_with("rust-lang/crates-io-auth-action@"))
        })
        .expect("the crates.io auth action");
    let id = auth["id"].as_str().expect("the auth step has an id");
    let publish = steps
        .iter()
        .find(|s| {
            s["run"]
                .as_str()
                .is_some_and(|r| r.contains("cargo publish --workspace --no-verify"))
        })
        .expect("a publish step");
    assert_eq!(
        publish["env"]["CARGO_REGISTRY_TOKEN"].as_str(),
        Some(format!("${{{{ steps.{id}.outputs.token }}}}").as_str())
    );
    let text = workflow_text();
    assert!(!text.contains("secrets."), "the workflow uses no secret");
    for line in text.lines().filter(|l| !l.trim_start().starts_with('#')) {
        assert!(
            !line.contains("CARGO_REGISTRY_TOKEN") || !line.contains("echo"),
            "{line}"
        );
    }
    let file = YamlLoader::load_from_str(&text).unwrap().remove(0);
    for (name, _) in file["env"].as_hash().unwrap() {
        let name = name.as_str().unwrap().to_uppercase();
        assert!(
            !name.contains("TOKEN") && !name.contains("SECRET"),
            "{name}"
        );
    }
}

/// Nothing is published before every check has run on the tagged
/// commit: the publish job needs every job that is not itself tag-only
/// (Andreas, 2026-12-13: all tests run before a publish), but the one on an
/// arm64 Mac, which GitHub often has no machine for (P112). The gate is no
/// check, and `deny` only takes the place of a full run (P114).
#[test]
fn the_publish_job_waits_for_every_check_job_but_the_arm64_mac() {
    let needs = strings(&job("publish")["needs"]);
    let file = YamlLoader::load_from_str(&workflow_text())
        .unwrap()
        .remove(0);
    let jobs = file["jobs"].as_hash().unwrap();
    for (name, job) in jobs {
        let name = name.as_str().unwrap();
        let tag_only = job["if"].as_str() == Some(ON_VERSION_TAGS);
        if !tag_only && !["gate", "deny"].contains(&name) {
            assert_eq!(
                needs.contains(&name.to_string()),
                name != "macos-arm64",
                "whether publish needs {name}"
            );
        }
    }
}

#[test]
fn the_smoke_test_follows_the_publish_on_version_tags() {
    let job = job("install-smoke");
    assert!(strings(&job["needs"]).contains(&"publish".to_string()));
    assert_eq!(job["if"].as_str(), Some(ON_VERSION_TAGS));
    assert!(runs(&job).contains("scripts/install-smoke.sh --registry"));
}

/// The published crates and what each depends on, from `cargo metadata`.
fn published() -> Vec<(String, Vec<String>)> {
    let out = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
        .current_dir(root())
        .args([
            "metadata",
            "--no-deps",
            "--format-version",
            "1",
            "--offline",
        ])
        .output()
        .unwrap();
    let value: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    value["packages"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p["publish"] != serde_json::json!([]))
        .map(|p| {
            let deps = p["dependencies"]
                .as_array()
                .unwrap()
                .iter()
                .map(|d| d["name"].as_str().unwrap().to_string())
                .collect();
            (p["name"].as_str().unwrap().to_string(), deps)
        })
        .collect()
}

/// The crate order in the document: the lines of the fenced block that
/// follows the heading line `Crate order`, one name per line.
fn documented_order() -> Vec<String> {
    let text = std::fs::read_to_string(root().join("docs/releasing.md")).unwrap();
    let after = text
        .split("Crate order")
        .nth(1)
        .expect("a `Crate order` heading");
    let block = after.split("```").nth(1).expect("a fenced block");
    block
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with("pathlamp"))
        .map(String::from)
        .collect()
}

#[test]
fn the_documented_crate_order_is_the_published_set_with_dependencies_first() {
    let published = published();
    let order = documented_order();
    let mut names: Vec<_> = published.iter().map(|(n, _)| n.clone()).collect();
    let mut sorted = order.clone();
    names.sort();
    sorted.sort();
    assert_eq!(
        sorted, names,
        "docs/releasing.md lists exactly the published crates"
    );
    for (name, deps) in &published {
        let at = order.iter().position(|n| n == name).unwrap();
        for dep in deps.iter().filter(|d| order.contains(d)) {
            let dep_at = order.iter().position(|n| n == dep).unwrap();
            assert!(dep_at < at, "{dep} must come before {name}");
        }
    }
}

#[test]
fn the_runbook_does_not_refer_to_the_plan() {
    let text = std::fs::read_to_string(root().join("docs/releasing.md")).unwrap();
    assert!(!text.contains("plan/"));
}
