//! Facts about the hosted CI (`.github/workflows/ci.yml`) that must not
//! drift: where it runs, what it may do, and what it trusts.

use std::path::Path;

use yaml_rust2::{Yaml, YamlLoader};

const WORKFLOW: &str = ".github/workflows/ci.yml";

fn text() -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    std::fs::read_to_string(root.join(WORKFLOW)).unwrap()
}

fn file() -> Yaml {
    YamlLoader::load_from_str(&text()).unwrap().remove(0)
}

fn runs(job: &Yaml) -> Vec<String> {
    job["steps"]
        .as_vec()
        .unwrap()
        .iter()
        .filter_map(|step| step["run"].as_str().map(String::from))
        .collect()
}

/// The suite runs once a day, on demand, on version tags and on pull
/// requests; a push to `main` alone does not run it, since the suite
/// has run on the developer's machine before (Andreas, 2026-12-13).
#[test]
fn it_runs_daily_on_demand_on_version_tags_and_pull_requests_not_on_every_push() {
    let on = file()["on"].clone();
    let keys: Vec<_> = on
        .as_hash()
        .unwrap()
        .keys()
        .map(|k| k.as_str().unwrap().to_string())
        .collect();
    assert_eq!(
        keys,
        ["push", "pull_request", "schedule", "workflow_dispatch"]
    );
    assert!(
        on["push"]["branches"].is_badvalue(),
        "a push to main runs it"
    );
    let tags: Vec<_> = on["push"]["tags"].as_vec().unwrap().to_vec();
    assert_eq!(tags, [Yaml::String("v*".into())]);
    let schedule = on["schedule"].as_vec().unwrap();
    assert_eq!(schedule.len(), 1, "once a day");
    let cron = schedule[0]["cron"].as_str().unwrap();
    let fields: Vec<_> = cron.split_whitespace().collect();
    assert_eq!(fields.len(), 5, "{cron}");
    assert!(
        fields[0].parse::<u8>().is_ok() && fields[1].parse::<u8>().is_ok(),
        "one fixed time: {cron}"
    );
    assert_eq!(fields[2..], ["*", "*", "*"], "every day: {cron}");
}

#[test]
fn the_workflow_may_only_read_the_repository() {
    let permissions = file()["permissions"].clone();
    let granted: Vec<_> = permissions
        .as_hash()
        .expect("top-level permissions")
        .iter()
        .map(|(k, v)| (k.as_str().unwrap(), v.as_str().unwrap()))
        .collect();
    assert_eq!(granted, [("contents", "read")]);
}

/// Every action is pinned by its full commit, with the version it is in
/// a comment, so a moved tag cannot change what runs.
#[test]
fn every_action_is_pinned_by_a_full_commit_sha_with_a_version_comment() {
    let mut seen = 0;
    for line in text().lines() {
        let Some((_, rest)) = line.split_once("uses: ") else {
            continue;
        };
        seen += 1;
        let (action, comment) = rest.split_once(" # ").unwrap_or((rest, ""));
        let (_, sha) = action.split_once('@').unwrap_or_else(|| panic!("{line}"));
        assert!(
            sha.len() == 40 && sha.chars().all(|c| c.is_ascii_hexdigit()),
            "not a full commit sha: {line}"
        );
        assert!(comment.starts_with('v'), "no version comment: {line}");
    }
    assert!(seen > 0);
}

#[test]
fn the_native_jobs_run_the_full_suite_on_arm64_linux_macos_and_windows() {
    let jobs = file()["jobs"].clone();
    for (name, runner) in [
        ("linux-arm64", "ubuntu-24.04-arm"),
        ("macos", "macos-latest"),
        ("windows", "windows-latest"),
    ] {
        let job = &jobs[name];
        assert_eq!(job["runs-on"].as_str(), Some(runner), "{name}");
        assert!(job["container"].is_badvalue(), "{name} runs natively");
        assert!(
            job["continue-on-error"].is_badvalue() || names_its_story(name),
            "{name} may fail only with a comment naming its bug story"
        );
        let runs = runs(job);
        assert_eq!(
            runs.last().map(String::as_str),
            Some("cargo xtask ci"),
            "{name}"
        );
        assert!(
            runs.iter().any(|r| r == "rustup toolchain install"),
            "{name}"
        );
        assert!(runs.iter().any(|r| r.contains("cargo-deny")), "{name}");
    }
}

/// The shared runners of the earlier CI ran out of disk (pipelines 9
/// and 10).
#[test]
fn the_builds_keep_no_incremental_caches_and_line_tables_only() {
    let env = file()["env"].clone();
    assert_eq!(env["CARGO_INCREMENTAL"].as_str(), Some("0"));
    assert_eq!(
        env["CARGO_PROFILE_DEV_DEBUG"].as_str(),
        Some("line-tables-only")
    );
}

#[test]
fn every_job_caches_its_build_except_the_tag_only_ones() {
    let jobs = file()["jobs"].clone();
    for (name, job) in jobs.as_hash().unwrap() {
        let name = name.as_str().unwrap();
        let cached = job["steps"].as_vec().unwrap().iter().any(|s| {
            s["uses"]
                .as_str()
                .is_some_and(|u| u.starts_with("Swatinem/rust-cache@"))
        });
        let tags_only = job["if"].as_str().is_some_and(|c| c.contains("refs/tags/"));
        assert_eq!(cached, !tags_only, "{name}");
    }
}

/// A job allowed to fail says why, in a comment right above its
/// `continue-on-error`, naming the bug story (`plan/…/<story>.md`).
fn names_its_story(job: &str) -> bool {
    let text = text();
    let lines: Vec<&str> = text.lines().collect();
    let Some(start) = lines.iter().position(|l| *l == format!("  {job}:")) else {
        return false;
    };
    let mut previous = "";
    for line in &lines[start + 1..] {
        if !line.starts_with("    ") && !line.is_empty() {
            return false;
        }
        if line.trim_start().starts_with("continue-on-error:") {
            let comment = previous.trim_start();
            return comment.starts_with('#')
                && comment.contains("plan/")
                && comment.contains(".md");
        }
        previous = line;
    }
    false
}

#[test]
fn every_container_job_runs_with_init_so_that_killed_processes_are_reaped() {
    let file = file();
    let mut seen = 0;
    for (name, job) in file["jobs"].as_hash().unwrap() {
        if job["container"].is_badvalue() {
            continue;
        }
        seen += 1;
        assert!(job["container"]["image"].as_str().is_some(), "{name:?}");
        assert_eq!(
            job["container"]["options"].as_str(),
            Some("--init"),
            "{name:?}"
        );
    }
    assert_eq!(seen, 7);
}
