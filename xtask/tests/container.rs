//! Runs the built xtask binary's `ci-container` against a scratch
//! repository. Tests that start a container skip with a message when no
//! container engine is available or the image cannot be had.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const IMAGE: &str = "rust:1";
const WORKFLOW: &str = ".github/workflows/ci.yml";
/// Podman has no unqualified-search registry by default.
const QUALIFIED_IMAGE: &str = "docker.io/library/rust:1";

struct Scratch {
    _tmp: tempfile::TempDir,
    dir: PathBuf,
    engine: Option<String>,
    jobs: Vec<String>,
}

impl Scratch {
    /// `jobs` are `(name, script lines)`; names get a per-process prefix so
    /// that parallel test runs do not share volumes.
    fn new(label: &str, jobs: &[(&str, &[&str])]) -> Self {
        let tmp = tempfile::Builder::new()
            .prefix(&format!("xtask-container-{label}-"))
            .tempdir()
            .unwrap();
        let dir = tmp.path().to_path_buf();
        let mut yaml = String::from("on:\n  push:\njobs:\n");
        let mut names = Vec::new();
        for (name, script) in jobs {
            let name = format!("xt{}-{name}", std::process::id());
            yaml.push_str(&format!(
                "  {name}:\n    runs-on: ubuntu-latest\n    container: {IMAGE}\n    steps:\n"
            ));
            yaml.push_str(
                "      - uses: actions/checkout@0000000000000000000000000000000000000000\n",
            );
            for line in *script {
                yaml.push_str(&format!("      - run: '{line}'\n"));
            }
            names.push(name);
        }
        fs::create_dir_all(dir.join(".github/workflows")).unwrap();
        fs::write(dir.join(WORKFLOW), yaml).unwrap();
        fs::write(dir.join("tracked.txt"), "content\n").unwrap();
        let git = |args: &[&str]| {
            Command::new("git")
                .args(args)
                .current_dir(&dir)
                .output()
                .unwrap();
        };
        git(&["init", "-q"]);
        Scratch {
            _tmp: tmp,
            dir,
            engine: engine(),
            jobs: names,
        }
    }

    fn job(&self, n: usize) -> &str {
        &self.jobs[n]
    }

    fn xtask(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_xtask"))
            .arg("ci-container")
            .args(args)
            .arg("--root")
            .arg(&self.dir)
            .output()
            .unwrap()
    }

    fn porcelain(&self) -> String {
        let out = Command::new("git")
            .args(["status", "--porcelain"])
            .current_dir(&self.dir)
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    /// The engine, or `None` after printing why the test is skipped.
    fn usable_engine(&self, test: &str) -> Option<&str> {
        let Some(engine) = self.engine.as_deref() else {
            eprintln!("skipped {test}: neither podman nor docker is available");
            return None;
        };
        let have = |args: &[&str]| {
            Command::new(engine)
                .args(args)
                .output()
                .is_ok_and(|o| o.status.success())
        };
        if !have(&["image", "inspect", QUALIFIED_IMAGE]) && !have(&["pull", "-q", QUALIFIED_IMAGE])
        {
            eprintln!("skipped {test}: image {IMAGE} is not present and cannot be pulled");
            return None;
        }
        Some(engine)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        if let Some(engine) = &self.engine {
            for job in &self.jobs {
                for kind in ["cargo", "target"] {
                    let _ = Command::new(engine)
                        .args(["volume", "rm", "-f", &format!("pathlamp-ci-{job}-{kind}")])
                        .output();
                }
            }
        }
    }
}

fn engine() -> Option<String> {
    ["podman", "docker"]
        .into_iter()
        .find(|e| {
            Command::new(e)
                .arg("--version")
                .output()
                .is_ok_and(|o| o.status.success())
        })
        .map(String::from)
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn usage_lists_ci_container() {
    let out = Command::new(env!("CARGO_BIN_EXE_xtask")).output().unwrap();
    assert!(!out.status.success());
    assert!(text(&out.stderr).contains("ci-container"), "{out:?}");
}

#[test]
fn an_unknown_job_fails_listing_the_jobs_in_the_file() {
    let scratch = Scratch::new("unknown", &[("one", &["true"]), ("two", &["true"])]);
    let out = scratch.xtask(&["nonexistent"]);
    assert!(!out.status.success(), "{out:?}");
    let err = text(&out.stderr);
    assert!(err.contains("nonexistent"), "{err}");
    assert!(
        err.contains(scratch.job(0)) && err.contains(scratch.job(1)),
        "{err}"
    );
}

#[test]
fn a_failing_job_makes_the_command_fail_and_the_summary_names_it() {
    let scratch = Scratch::new("fails", &[("bad", &["echo before", "false", "echo after"])]);
    if scratch
        .usable_engine("a_failing_job_makes_the_command_fail")
        .is_none()
    {
        return;
    }
    let out = scratch.xtask(&[scratch.job(0)]);
    assert!(!out.status.success(), "{out:?}");
    let stdout = text(&out.stdout);
    assert!(
        stdout.contains("before"),
        "output streams through: {stdout}"
    );
    assert!(
        !stdout.contains("after"),
        "set -e stops the script: {stdout}"
    );
    let summary = stdout.lines().find(|l| l.contains("FAILED")).unwrap_or("");
    assert!(summary.contains(scratch.job(0)), "{stdout}");
}

#[test]
fn a_passing_job_is_summarised_and_leaves_the_working_tree_unchanged() {
    let scratch = Scratch::new(
        "tree",
        &[(
            "good",
            &[
                "cat tracked.txt",
                "touch written-by-the-job",
                "echo x >> tracked.txt",
            ],
        )],
    );
    if scratch.usable_engine("a_passing_job").is_none() {
        return;
    }
    let before = scratch.porcelain();
    let out = scratch.xtask(&[scratch.job(0)]);
    assert!(out.status.success(), "{out:?}");
    let stdout = text(&out.stdout);
    assert!(
        stdout.contains("content"),
        "the job saw the working tree: {stdout}"
    );
    assert!(
        stdout
            .lines()
            .any(|l| l.contains("passed") && l.contains(scratch.job(0))),
        "{stdout}"
    );
    assert_eq!(scratch.porcelain(), before);
    assert!(!Path::new(&scratch.dir).join("written-by-the-job").exists());
    assert_eq!(
        fs::read_to_string(scratch.dir.join("tracked.txt")).unwrap(),
        "content\n"
    );
}

#[test]
fn an_unsupported_key_in_the_file_fails_the_command_naming_it() {
    let scratch = Scratch::new("key", &[("one", &["true"])]);
    let yaml = fs::read_to_string(scratch.dir.join(WORKFLOW)).unwrap();
    fs::write(
        scratch.dir.join(WORKFLOW),
        format!("{yaml}    continue-on-error: true\n"),
    )
    .unwrap();
    let out = scratch.xtask(&[]);
    assert!(!out.status.success(), "{out:?}");
    assert!(text(&out.stderr).contains("`continue-on-error`"), "{out:?}");
}

#[test]
fn a_job_on_a_hosted_runner_is_not_a_container_job() {
    let scratch = Scratch::new("hosted", &[("boxed", &["true"])]);
    let yaml = fs::read_to_string(scratch.dir.join(WORKFLOW)).unwrap();
    fs::write(
        scratch.dir.join(WORKFLOW),
        format!(
            "{yaml}  native:\n    runs-on: macos-latest\n    steps:\n      - run: cargo xtask ci\n"
        ),
    )
    .unwrap();
    let out = scratch.xtask(&["native"]);
    assert!(!out.status.success(), "{out:?}");
    let err = text(&out.stderr);
    assert!(
        err.contains("`native`") && err.contains(scratch.job(0)),
        "{err}"
    );
    assert!(err.contains(WORKFLOW), "{err}");
}

#[test]
fn container_options_other_than_init_are_refused_naming_the_job() {
    let scratch = Scratch::new("options", &[("boxed", &["true"])]);
    let yaml = fs::read_to_string(scratch.dir.join(WORKFLOW)).unwrap();
    let yaml = yaml.replace(
        &format!("container: {IMAGE}\n"),
        &format!("container:\n      image: {IMAGE}\n      options: --cpus 1\n"),
    );
    fs::write(scratch.dir.join(WORKFLOW), yaml).unwrap();
    let out = scratch.xtask(&[]);
    assert!(!out.status.success(), "{out:?}");
    let err = text(&out.stderr);
    assert!(
        err.contains(scratch.job(0)) && err.contains("`options`") && err.contains("--init"),
        "{err}"
    );
}
