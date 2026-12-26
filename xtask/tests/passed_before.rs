//! `scripts/passed-before.sh`, the question the daily CI run begins with
//! (has this commit passed already?), with a `gh` that gives the answers
//! of GitHub's API which the test wrote.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::{Value, json};

/// `gh api [options] <path>`: prints the file named after the path and the
/// page asked for, and fails when the test wrote none.
const GH: &str = r#"#!/bin/bash
for url; do :; done
printf '%s\n' "$url" >>"$ANSWERS/asked"
page=1
if [[ $url =~ [?\&]page=([0-9]+) ]]; then page=${BASH_REMATCH[1]}; fi
path=${url%%\?*}
file="$ANSWERS/${path//\//_}.$page"
if ! [ -f "$file" ]; then echo 'gh: HTTP 502' >&2; exit 1; fi
cat "$file"
"#;

const SHA: &str = "1111111111111111111111111111111111111111";
const THIS_RUN: u64 = 900;
const REQUIRED: [&str; 3] = ["linux-glibc", "macos", "windows"];

struct GitHub {
    _tmp: tempfile::TempDir,
    dir: PathBuf,
}

impl GitHub {
    /// GitHub with these runs of the workflow, this one before them.
    fn with(runs: &[Value]) -> Self {
        let github = Self::silent();
        let mut all = vec![run(THIS_RUN, "in_progress", Value::Null)];
        all.extend(runs.iter().cloned());
        github.answer(
            "actions/workflows/ci.yml/runs",
            1,
            &json!({"total_count": all.len(), "workflow_runs": all}).to_string(),
        );
        github.jobs(THIS_RUN, &[("gate", Value::Null)]);
        github
    }

    /// GitHub whose every answer is an error.
    fn silent() -> Self {
        let tmp = tempfile::Builder::new()
            .prefix("xtask-passed-before-")
            .tempdir()
            .unwrap();
        let dir = tmp.path().to_path_buf();
        fs::write(dir.join("gh"), GH).unwrap();
        let status = Command::new("chmod")
            .arg("+x")
            .arg(dir.join("gh"))
            .status()
            .unwrap();
        assert!(status.success());
        GitHub { _tmp: tmp, dir }
    }

    fn answer(&self, path: &str, page: usize, text: &str) {
        let name = format!("repos/someone/pathlamp/{path}").replace('/', "_");
        fs::write(self.dir.join(format!("{name}.{page}")), text).unwrap();
    }

    /// The jobs of a run, on one page.
    fn jobs(&self, run: u64, jobs: &[(&str, Value)]) {
        self.jobs_page(run, 1, jobs.len(), jobs);
    }

    fn jobs_page(&self, run: u64, page: usize, total: usize, jobs: &[(&str, Value)]) {
        let jobs: Vec<_> = jobs
            .iter()
            .map(|(name, conclusion)| json!({"name": name, "conclusion": conclusion}))
            .collect();
        self.answer(
            &format!("actions/runs/{run}/jobs"),
            page,
            &json!({"total_count": total, "jobs": jobs}).to_string(),
        );
    }

    fn ask_for(&self, required: &str) -> Output {
        let script = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .join("scripts/passed-before.sh");
        assert!(script.is_file(), "no {}", script.display());
        let path = std::env::var("PATH").unwrap();
        Command::new("bash")
            .arg(script)
            .env("PATH", format!("{}:{path}", self.dir.display()))
            .env("ANSWERS", &self.dir)
            .env("GITHUB_REPOSITORY", "someone/pathlamp")
            .env("GITHUB_SHA", SHA)
            .env("GITHUB_RUN_ID", THIS_RUN.to_string())
            .env("REQUIRED", required)
            .output()
            .unwrap()
    }

    #[track_caller]
    fn assert_passed_before(&self, expected: bool) {
        let out = self.ask_for(&REQUIRED.join(" "));
        assert_eq!(out.status.success(), expected, "{out:?}");
    }

    fn asked(&self) -> String {
        fs::read_to_string(self.dir.join("asked")).unwrap()
    }
}

fn run(id: u64, status: &str, conclusion: Value) -> Value {
    json!({
        "id": id, "head_sha": SHA, "event": "schedule",
        "status": status, "conclusion": conclusion,
    })
}

fn finished(id: u64, conclusion: &str) -> Value {
    run(id, "completed", json!(conclusion))
}

/// The required jobs, passed, but `name`, which ended as `conclusion`.
fn all_passed_but(name: &str, conclusion: Value) -> Vec<(&'static str, Value)> {
    REQUIRED
        .into_iter()
        .map(|job| {
            let end = if job == name {
                conclusion.clone()
            } else {
                json!("success")
            };
            (job, end)
        })
        .collect()
}

fn all_passed() -> Vec<(&'static str, Value)> {
    all_passed_but("", Value::Null)
}

#[test]
fn a_run_whose_required_jobs_passed_counts() {
    let github = GitHub::with(&[finished(7, "success")]);
    github.jobs(7, &all_passed());
    github.assert_passed_before(true);
}

#[test]
fn it_asks_for_the_runs_of_this_commit_and_the_latest_attempt_of_their_jobs() {
    let github = GitHub::with(&[finished(7, "success")]);
    github.jobs(7, &all_passed());
    github.assert_passed_before(true);
    let asked = github.asked();
    let mut lines = asked.lines();
    assert!(
        lines.next().unwrap().contains(&format!("head_sha={SHA}")),
        "{asked}"
    );
    assert!(lines.all(|line| line.contains("filter=latest")), "{asked}");
}

#[test]
fn a_run_with_a_failed_cancelled_skipped_or_unfinished_required_job_does_not_count() {
    for end in [
        json!("failure"),
        json!("cancelled"),
        json!("skipped"),
        json!("timed_out"),
        Value::Null,
    ] {
        // Whatever the run says about itself: a run with skipped jobs is
        // a success to GitHub.
        let github = GitHub::with(&[finished(7, "success")]);
        github.jobs(7, &all_passed_but("macos", end));
        github.assert_passed_before(false);
    }
}

#[test]
fn a_run_without_one_of_the_required_jobs_does_not_count() {
    let github = GitHub::with(&[finished(7, "success")]);
    github.jobs(7, &all_passed()[..2]);
    github.assert_passed_before(false);
}

#[test]
fn a_run_that_the_gate_cut_short_hides_no_older_run_that_passed() {
    let github = GitHub::with(&[finished(8, "success"), finished(7, "success")]);
    let skipped: Vec<_> = REQUIRED.map(|job| (job, json!("skipped"))).to_vec();
    github.jobs(8, &skipped);
    github.assert_passed_before(false);
    github.jobs(7, &all_passed());
    github.assert_passed_before(true);
}

/// The jobs of two runs are not added up.
#[test]
fn two_runs_that_passed_half_each_do_not_count() {
    let github = GitHub::with(&[finished(8, "failure"), finished(7, "failure")]);
    github.jobs(8, &all_passed()[..2]);
    github.jobs(7, &all_passed()[1..]);
    github.assert_passed_before(false);
}

#[test]
fn an_arm64_mac_that_never_came_does_not_matter() {
    let github = GitHub::with(&[finished(7, "failure")]);
    let mut jobs = all_passed();
    jobs.push(("macos-arm64", json!("cancelled")));
    github.jobs(7, &jobs);
    github.assert_passed_before(true);
}

/// A run can wait a day for an arm64 Mac, until after the next daily run
/// has begun. What its other jobs have found stands.
#[test]
fn a_run_still_going_on_counts_once_its_required_jobs_have_passed() {
    let github = GitHub::with(&[run(7, "in_progress", Value::Null)]);
    let mut jobs = all_passed();
    jobs.push(("macos-arm64", Value::Null));
    github.jobs(7, &jobs);
    github.assert_passed_before(true);
    github.jobs(7, &all_passed_but("windows", Value::Null));
    github.assert_passed_before(false);
}

#[test]
fn no_earlier_run_is_no_pass() {
    GitHub::with(&[]).assert_passed_before(false);
}

/// A pull request's run tests the commit merged with `main`, though it
/// names the commit alone. A run of another commit says nothing either.
#[test]
fn a_run_of_a_pull_request_or_of_another_commit_does_not_count() {
    for (key, value) in [("event", "pull_request"), ("head_sha", "2222")] {
        let mut other = finished(7, "success");
        other[key] = json!(value);
        let github = GitHub::with(&[other]);
        github.jobs(7, &all_passed());
        github.assert_passed_before(false);
    }
}

#[test]
fn the_jobs_are_read_from_every_page() {
    let github = GitHub::with(&[finished(7, "success")]);
    let jobs = all_passed();
    github.jobs_page(7, 1, 3, &jobs[..2]);
    github.jobs_page(7, 2, 3, &jobs[2..]);
    github.assert_passed_before(true);
    github.jobs_page(7, 2, 3, &[("windows", json!("failure"))]);
    github.assert_passed_before(false);
}

#[test]
fn an_error_or_an_answer_that_makes_no_sense_is_no_pass() {
    // No list of runs.
    GitHub::silent().assert_passed_before(false);
    for text in ["", "{}", "<html>", r#"{"message": "Not Found"}"#] {
        let github = GitHub::silent();
        github.answer("actions/workflows/ci.yml/runs", 1, text);
        github.assert_passed_before(false);
        let github = GitHub::with(&[finished(7, "success")]);
        github.answer("actions/runs/7/jobs", 1, text);
        github.assert_passed_before(false);
    }
    // No jobs of a run.
    GitHub::with(&[finished(7, "success")]).assert_passed_before(false);
    // The second page is an error, or empty.
    let github = GitHub::with(&[finished(7, "success")]);
    github.jobs_page(7, 1, 4, &all_passed());
    github.assert_passed_before(false);
    github.jobs_page(7, 2, 4, &[]);
    github.assert_passed_before(false);
}

/// Without the names of the required jobs every run would have passed.
#[test]
fn an_empty_list_of_required_jobs_is_no_pass() {
    let github = GitHub::with(&[finished(7, "success")]);
    github.jobs(7, &all_passed());
    for required in ["", " "] {
        let out = github.ask_for(required);
        assert!(!out.status.success(), "{out:?}");
    }
}
