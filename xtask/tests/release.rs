//! Facts about the release set-up that must not drift: the tag-only
//! `publish` job in `.gitlab-ci.yml` and the crate order in
//! `docs/releasing.md`.

use std::path::{Path, PathBuf};
use std::process::Command;

use yaml_rust2::{Yaml, YamlLoader};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf()
}

fn ci_file() -> Yaml {
    let text = std::fs::read_to_string(root().join(".gitlab-ci.yml")).unwrap();
    YamlLoader::load_from_str(&text).unwrap().remove(0)
}

fn get<'a>(node: &'a Yaml, key: &str) -> &'a Yaml {
    &node[key]
}

fn strings(node: &Yaml) -> Vec<String> {
    node.as_vec()
        .map(|v| {
            v.iter()
                .filter_map(|s| s.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default()
}

fn stage_index(file: &Yaml, job: &str) -> usize {
    let stage = get(get(file, job), "stage").as_str().unwrap();
    strings(get(file, "stages"))
        .iter()
        .position(|s| s == stage)
        .unwrap_or_else(|| panic!("stage `{stage}` of `{job}` is not in `stages`"))
}

#[test]
fn the_publish_job_runs_only_on_version_tags() {
    let job = get(&ci_file(), "publish").clone();
    let rules = job["rules"].as_vec().expect("publish has rules");
    assert_eq!(rules.len(), 1, "one rule, no fallback that runs elsewhere");
    let condition = rules[0]["if"].as_str().unwrap();
    assert!(condition.contains("$CI_COMMIT_TAG =~ /^v"), "{condition}");
    assert!(rules[0]["when"].is_badvalue(), "no `when` override");
}

#[test]
fn the_publish_job_has_the_release_environment_and_a_crates_io_id_token() {
    let job = get(&ci_file(), "publish").clone();
    assert_eq!(job["environment"].as_str(), Some("release"));
    let tokens = job["id_tokens"].as_hash().expect("id_tokens");
    assert_eq!(tokens.len(), 1);
    let (_, token) = tokens.iter().next().unwrap();
    assert_eq!(token["aud"].as_str(), Some("crates.io"));
}

#[test]
fn the_publish_job_runs_after_publish_check_and_holds_no_secret() {
    let file = ci_file();
    let job = get(&file, "publish");
    assert!(strings(&job["needs"]).contains(&"publish-check".to_string()));
    assert!(stage_index(&file, "publish") > stage_index(&file, "publish-check"));
    assert!(job["variables"].is_badvalue(), "no job variables");
    assert!(job["before_script"].is_badvalue());
    let text = std::fs::read_to_string(root().join(".gitlab-ci.yml")).unwrap();
    let lines: Vec<&str> = text
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .collect();
    // A token is only ever made at run time, from the id token.
    for line in &lines {
        let t = line.trim_start();
        assert!(
            !t.starts_with("CARGO_REGISTRY_TOKEN:"),
            "a CI variable holds a token: {line}"
        );
        assert!(
            !t.contains("$CARGO_REGISTRY_TOKEN") || !t.contains("echo"),
            "{line}"
        );
    }
    let global = get(&file, "variables").as_hash().unwrap();
    for (name, _) in global {
        let name = name.as_str().unwrap().to_uppercase();
        assert!(
            !name.contains("TOKEN") && !name.contains("SECRET"),
            "{name}"
        );
    }
    let script = strings(&job["script"]).join("\n");
    assert!(script.contains("cargo publish --workspace --no-verify"));
}

#[test]
fn the_smoke_test_follows_the_publish_in_the_tag_pipeline() {
    let file = ci_file();
    let job = get(&file, "install-smoke");
    assert!(strings(&job["needs"]).contains(&"publish".to_string()));
    assert!(stage_index(&file, "install-smoke") > stage_index(&file, "publish"));
    let rule = job["rules"][0]["if"].as_str().unwrap();
    assert!(rule.contains("$CI_COMMIT_TAG =~ /^v"), "{rule}");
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
