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

/// The last step of a Linux job that runs the suite, so that a disk that
/// gets full is seen before it is.
const FREE_DISK: &str = "df -h .";

#[test]
fn the_native_jobs_run_the_full_suite_on_arm64_linux_and_macos() {
    let jobs = file()["jobs"].clone();
    for (name, runner) in [
        ("linux-arm64", "ubuntu-24.04-arm"),
        ("macos", "macos-26-intel"),
        ("macos-arm64", "macos-latest"),
    ] {
        let job = &jobs[name];
        assert_eq!(job["runs-on"].as_str(), Some(runner), "{name}");
        assert!(job["container"].is_badvalue(), "{name} runs natively");
        assert!(
            job["continue-on-error"].is_badvalue() || names_its_story(name),
            "{name} may fail only with a comment naming its bug story"
        );
        let mut runs = runs(job);
        if name.starts_with("linux") {
            assert_eq!(runs.pop().as_deref(), Some(FREE_DISK), "{name}");
        }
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

/// Windows is best effort (architecture.md's platform table): the job
/// builds every target and runs `cargo xtask smoke`, not the suite,
/// most of which needs a Unix. It may fail only with a comment naming
/// its story, which says it stays until the job has passed on GitHub.
#[test]
fn the_windows_job_builds_every_target_and_runs_the_smoke_not_the_suite() {
    let job = file()["jobs"]["windows"].clone();
    assert_eq!(job["runs-on"].as_str(), Some("windows-latest"));
    assert!(job["container"].is_badvalue(), "windows runs natively");
    assert!(
        job["continue-on-error"].is_badvalue() || names_its_story("windows"),
        "windows may fail only with a comment naming its story"
    );
    let runs = runs(&job);
    assert_eq!(
        runs.last().map(String::as_str),
        Some("cargo xtask smoke"),
        "{runs:?}"
    );
    assert!(
        runs.iter()
            .any(|r| r == "cargo build --workspace --all-targets"),
        "{runs:?}"
    );
    assert!(runs.iter().any(|r| r == "rustup toolchain install"));
    // Tests that can only run on Windows: the platform's signals,
    assert!(
        runs.iter()
            .any(|r| r == "cargo test -p pathlamp-platform --lib windows_has_no_job_control"),
        "{runs:?}"
    );
    // and the named pipe.
    assert!(
        runs.iter()
            .any(|r| r == "cargo test -p pathlamp-platform --test ipc_pipe"),
        "{runs:?}"
    );
    // and the console in a pseudo-console.
    for test in [
        "cargo test -p pathlamp-platform --test console_modes",
        "cargo test -p pathlamp-term --test console_input",
        "cargo test -p pathlamp-term --test console_title",
        "cargo test -p pathlamp-platform --test output_sequences",
        "cargo test -p pathlamp --test windows_output",
        // and `pathlamp` itself there.
        "cargo test -p pathlamp --test windows_caps",
        "cargo test -p pathlamp --test windows_viewer",
    ] {
        assert!(runs.iter().any(|r| r == test), "{runs:?}");
    }
    for tool in ["cargo xtask ci", "cargo-deny", "jq"] {
        assert!(
            !runs.iter().any(|r| r.contains(tool)),
            "{tool} is for `cargo xtask ci`, which this job does not run"
        );
    }
    // It passed on GitHub (run 49359144239, 2026-12-14): it may fail no
    // longer.
    assert!(
        file()["jobs"]["windows"]["continue-on-error"].is_badvalue(),
        "the windows job must pass"
    );
}

/// The Linux job runs no cross-target check of its own: `cargo xtask ci`
/// lints the workspace for Windows and macOS (clippy, with the default
/// features off, since the grammars are C), so the job's steps must not
/// repeat them.
#[test]
fn linux_glibc_leaves_the_cross_target_checks_to_xtask_ci() {
    let runs = runs(&file()["jobs"]["linux-glibc"]);
    assert!(runs.iter().any(|r| r == "cargo xtask ci"), "{runs:?}");
    assert!(
        !runs
            .iter()
            .any(|r| r.starts_with("cargo check") && r.contains("--target")),
        "{runs:?}"
    );
}

/// The lints for Windows and macOS are left out, and pass, where their
/// target is not installed, so the toolchain file has to list both.
#[test]
fn the_toolchain_lists_the_targets_of_the_cross_lints() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let toolchain = std::fs::read_to_string(root.join("rust-toolchain.toml")).unwrap();
    for target in ["x86_64-pc-windows-msvc", "aarch64-apple-darwin"] {
        assert!(toolchain.contains(&format!("\"{target}\"")), "{toolchain}");
    }
}

/// The smoke is portable, so the Linux job runs it too, after `ci`
/// has built the binary: it passes on Linux, not only on Windows.
#[test]
fn linux_glibc_runs_the_smoke_after_the_suite() {
    let runs = runs(&file()["jobs"]["linux-glibc"]);
    assert!(
        runs.ends_with(&["cargo xtask smoke".to_owned(), FREE_DISK.to_owned()]),
        "{runs:?}"
    );
}

/// The shared runners of the earlier CI ran out of disk (pipelines 9
/// and 10), and so did GitHub's.
#[test]
fn the_builds_keep_no_incremental_caches_no_debug_information_and_no_symbols() {
    let env = file()["env"].clone();
    assert_eq!(env["CARGO_INCREMENTAL"].as_str(), Some("0"));
    assert_eq!(env["CARGO_PROFILE_DEV_DEBUG"].as_str(), Some("0"));
    assert_eq!(env["CARGO_PROFILE_TEST_STRIP"].as_str(), Some("symbols"));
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
        // The gate builds nothing.
        assert_eq!(cached, !tags_only && name != "gate", "{name}");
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
    assert_eq!(seen, 8);
}

fn rust_version_job() -> Yaml {
    let job = file()["jobs"]["rust-version"].clone();
    assert!(!job.is_badvalue(), "no job `rust-version`");
    job
}

/// The `rust-version` of the workspace's `Cargo.toml`.
fn rust_version() -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let manifest = std::fs::read_to_string(root.join("Cargo.toml")).unwrap();
    manifest
        .lines()
        .find_map(|line| line.strip_prefix("rust-version = \""))
        .and_then(|rest| rest.split('"').next())
        .expect("rust-version in Cargo.toml")
        .to_string()
}

/// Stand-ins for `cargo` and `rustup`: they note, for each call of
/// cargo, the toolchain it was asked for and its arguments.
const STAND_INS: &str = r#"
cargo() {
  local toolchain=${RUSTUP_TOOLCHAIN-}
  case ${1-} in +*) toolchain=${1#+}; shift ;; esac
  printf '%s|%s\n' "$toolchain" "$*" >> "$CALLS"
}
rustup() {
  if [ "${1-}" = run ]; then
    shift
    while [ "${1#-}" != "$1" ]; do shift; done
    local toolchain=$1
    shift 2
    printf '%s|%s\n' "$toolchain" "$*" >> "$CALLS"
  fi
}
export -f cargo rustup
"#;

/// Runs the job's steps that have to do with Rust, in a directory with
/// only a `Cargo.toml` that says `version`, and gives the calls of cargo
/// as (toolchain, arguments). What a step adds to `GITHUB_ENV` reaches
/// the later steps.
fn cargo_calls(version: &str) -> Vec<(String, String)> {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-workflow-")
        .tempdir()
        .unwrap();
    let dir = tmp.path();
    std::fs::write(
        dir.join("Cargo.toml"),
        format!(
            "[workspace]\nmembers = []\n\n[workspace.package]\nedition = \"2024\"\n\
             rust-version = \"{version}\"\nversion = \"9.8.7\"\n\n\
             [workspace.dependencies]\nserde = \"1\"\n"
        ),
    )
    .unwrap();
    let calls = dir.join("calls");
    let github_env = dir.join("github-env");
    std::fs::write(&calls, "").unwrap();
    std::fs::write(&github_env, "").unwrap();
    let steps = runs(&rust_version_job());
    for step in steps
        .iter()
        .filter(|s| s.contains("cargo") || s.contains("rustup") || s.contains("Cargo.toml"))
    {
        let added = std::fs::read_to_string(&github_env).unwrap();
        let out = std::process::Command::new("bash")
            .args(["--noprofile", "--norc", "-eo", "pipefail", "-c"])
            .arg(format!("{STAND_INS}{step}"))
            .current_dir(dir)
            // Without the RUSTUP_TOOLCHAIN that `cargo test` sets.
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", dir)
            .env("CALLS", &calls)
            .env("GITHUB_ENV", &github_env)
            .envs(added.lines().filter_map(|line| line.split_once('=')))
            .output()
            .unwrap();
        assert!(out.status.success(), "{step}: {out:?}");
    }
    std::fs::read_to_string(&calls)
        .unwrap()
        .lines()
        .map(|line| {
            let (toolchain, args) = line.split_once('|').unwrap();
            (toolchain.to_string(), args.to_string())
        })
        .collect()
}

#[test]
fn the_rust_version_job_is_a_linux_container_job_with_a_time_limit() {
    let job = rust_version_job();
    assert_eq!(job["runs-on"].as_str(), Some("ubuntu-latest"));
    assert_eq!(job["container"]["image"].as_str(), Some("rust:1"));
    assert_eq!(job["container"]["options"].as_str(), Some("--init"));
    assert!(job["timeout-minutes"].as_i64().is_some(), "no time limit");
    assert_eq!(
        job["if"].as_str(),
        Some(UNLESS_PASSED),
        "it runs daily, not only on tags"
    );
    assert!(job["continue-on-error"].is_badvalue(), "it must pass");
}

/// `rust-toolchain.toml` pins a newer Rust, so the job has to override
/// it, with the number that `Cargo.toml` has.
#[test]
fn the_rust_version_job_builds_pathlamp_with_the_rust_of_cargo_toml() {
    let calls = cargo_calls("1.23");
    let builds: Vec<_> = calls
        .iter()
        .filter(|(_, args)| args.split_whitespace().next() == Some("build"))
        .collect();
    let [(toolchain, args)] = builds[..] else {
        panic!("one build: {calls:?}");
    };
    assert_eq!(toolchain, "1.23", "{calls:?}");
    let words: Vec<&str> = args.split_whitespace().collect();
    assert!(words.contains(&"--locked"), "{args}");
    assert!(
        words
            .windows(2)
            .any(|w| matches!(w, ["-p" | "--package", "pathlamp"]))
            || words.contains(&"--package=pathlamp"),
        "{args}"
    );
    // The build a user's `cargo install` does: the default features, and
    // nothing that only tests use.
    for other in [
        "--no-default-features",
        "--workspace",
        "--all-targets",
        "--tests",
    ] {
        assert!(!words.contains(&other), "{args}");
    }
}

#[test]
fn the_rust_version_job_does_not_write_the_number_a_second_time() {
    let job = format!("{:?}", rust_version_job());
    assert!(!job.contains(&rust_version()), "{job}");
}

/// The condition of the check jobs. A gate that failed gives no output
/// and stops none of them; without `!cancelled()` GitHub would skip them
/// then.
const UNLESS_PASSED: &str = "${{ !cancelled() && needs.gate.outputs.full != 'false' }}";
/// The jobs that are no check job of the full run: the gate, the check
/// that takes the place of the full run, and those of a publish.
const OTHER_JOBS: [&str; 4] = ["gate", "deny", "publish", "install-smoke"];

fn needs(job: &Yaml) -> Vec<String> {
    match &job["needs"] {
        Yaml::String(name) => vec![name.clone()],
        Yaml::Array(names) => names
            .iter()
            .map(|name| name.as_str().unwrap().to_string())
            .collect(),
        _ => Vec::new(),
    }
}

/// The step of the gate that gives its output.
fn gate_step() -> Yaml {
    let gate = file()["jobs"]["gate"].clone();
    assert!(!gate.is_badvalue(), "no job `gate`");
    let steps = gate["steps"].as_vec().unwrap();
    let step = steps.iter().find(|s| s["run"].as_str().is_some());
    step.expect("a `run` step").clone()
}

#[test]
fn every_check_job_waits_for_the_gate_and_runs_unless_it_says_that_all_has_passed() {
    let file = file();
    let mut seen = 0;
    for (name, job) in file["jobs"].as_hash().unwrap() {
        let name = name.as_str().unwrap();
        if OTHER_JOBS.contains(&name) {
            continue;
        }
        seen += 1;
        assert_eq!(needs(job), ["gate"], "{name}");
        assert_eq!(job["if"].as_str(), Some(UNLESS_PASSED), "{name}");
        // The gate knows the jobs of earlier runs by these names.
        assert!(job["name"].is_badvalue(), "{name} has another name");
    }
    assert_eq!(seen, 10);
}

/// The gate runs on every event, so that no job waits for a skipped one,
/// and may read earlier runs, which no other job may.
#[test]
fn the_gate_runs_on_every_event_and_alone_may_read_the_runs() {
    let file = file();
    let gate = &file["jobs"]["gate"];
    assert!(!gate.is_badvalue(), "no job `gate`");
    assert!(gate["if"].is_badvalue() && gate["needs"].is_badvalue());
    assert!(gate["timeout-minutes"].as_i64().is_some_and(|m| m <= 10));
    // `ci-container` leaves out what has no container.
    assert!(gate["container"].is_badvalue());
    for (name, job) in file["jobs"].as_hash().unwrap() {
        let name = name.as_str().unwrap();
        let actions = job["permissions"]["actions"].as_str();
        assert_eq!(actions, (name == "gate").then_some("read"), "{name}");
    }
    let id = gate_step()["id"].as_str().unwrap().to_string();
    assert_eq!(
        gate["outputs"]["full"].as_str(),
        Some(format!("${{{{ steps.{id}.outputs.full }}}}").as_str())
    );
}

/// What a publish waits for is what an earlier run must have passed.
#[test]
fn the_gate_requires_the_jobs_that_a_publish_needs() {
    let required = gate_step()["env"]["REQUIRED"].as_str().unwrap().to_string();
    let required: Vec<_> = required.split(' ').collect();
    assert_eq!(required, needs(&file()["jobs"]["publish"]));
}

/// Runs the gate's step on `event`, where the script that looks for an
/// earlier run ends with `code`. Gives its output, and whether the
/// script was called.
fn gate_says(event: &str, code: u8) -> (String, bool) {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-gate-")
        .tempdir()
        .unwrap();
    let dir = tmp.path();
    std::fs::create_dir(dir.join("scripts")).unwrap();
    std::fs::write(
        dir.join("scripts/passed-before.sh"),
        format!("touch called\nexit {code}\n"),
    )
    .unwrap();
    let out = std::process::Command::new("bash")
        .args(["--noprofile", "--norc", "-eo", "pipefail", "-c"])
        .arg(gate_step()["run"].as_str().unwrap())
        .current_dir(dir)
        .env("GITHUB_EVENT_NAME", event)
        .env("GITHUB_OUTPUT", dir.join("output"))
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    (
        std::fs::read_to_string(dir.join("output")).unwrap(),
        dir.join("called").exists(),
    )
}

#[test]
fn only_a_scheduled_run_of_a_commit_that_has_passed_is_not_full() {
    assert_eq!(gate_says("schedule", 0), ("full=false\n".into(), true));
    for code in [1, 4, 127] {
        assert_eq!(gate_says("schedule", code), ("full=true\n".into(), true));
    }
    for event in ["push", "pull_request", "workflow_dispatch"] {
        assert_eq!(gate_says(event, 0), ("full=true\n".into(), false));
    }
}

/// An expression inside `run:` is pasted into the shell's text.
#[test]
fn no_step_pastes_a_value_of_github_into_its_shell_text() {
    let file = file();
    for (name, job) in file["jobs"].as_hash().unwrap() {
        for run in runs(job) {
            assert!(!run.contains("${{"), "{name:?}: {run}");
        }
    }
}

/// A new advisory needs no commit, so this check runs also when the full
/// run, which has it, is skipped.
#[test]
fn cargo_deny_runs_by_itself_when_the_full_run_is_skipped() {
    let job = file()["jobs"]["deny"].clone();
    assert!(!job.is_badvalue(), "no job `deny`");
    assert_eq!(needs(&job), ["gate"]);
    assert_eq!(
        job["if"].as_str(),
        Some("needs.gate.outputs.full == 'false'")
    );
    assert!(job["timeout-minutes"].as_i64().is_some(), "no time limit");
    assert!(
        job["container"].is_badvalue(),
        "`ci-container` leaves it out"
    );
    assert_eq!(
        runs(&job).last().map(String::as_str),
        Some("cargo xtask deny")
    );
}

/// GitHub skips a job when one that it needs was skipped, failed or
/// cancelled, unless its condition calls one of these functions.
#[test]
fn nothing_is_published_when_a_needed_job_was_skipped() {
    let file = file();
    for name in ["publish", "install-smoke"] {
        let condition = file["jobs"][name]["if"].as_str().unwrap();
        for function in ["always", "cancelled", "failure", "success"] {
            assert!(!condition.contains(function), "{name}: {condition}");
        }
    }
    let needed = needs(&file["jobs"]["publish"]);
    assert_eq!(
        needed,
        [
            "linux-glibc",
            "linux-musl",
            "linux-no-tree-sitter",
            "publish-check",
            "multiplexer-smoke",
            "rust-version",
            "linux-arm64",
            "macos",
            "windows"
        ]
    );
}
