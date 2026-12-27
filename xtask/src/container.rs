//! `xtask ci-container`: runs the container jobs of the GitHub workflow
//! (`.github/workflows/ci.yml`) in local containers.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::Instant;

use yaml_rust2::{Yaml, YamlLoader};

/// Keys a container job may have: `runs-on`, `needs`, `environment`,
/// `timeout-minutes` (a limit for the hosted runners) and
/// `permissions` are accepted and ignored, the jobs run in file order.
/// `if` only tells whether the job runs on tags alone (see
/// `Job::tags_only`), so a check job runs here whatever the workflow's
/// gate would say.
const JOB_KEYS: [&str; 9] = [
    "runs-on",
    "timeout-minutes",
    "container",
    "env",
    "steps",
    "if",
    "needs",
    "environment",
    "permissions",
];
/// Keys a step may have. A step that `uses` an action is skipped, with
/// its `with`; `name` and `id` are ignored.
const STEP_KEYS: [&str; 6] = ["name", "id", "run", "env", "uses", "with"];
/// Keys a `container` mapping may have. `volumes` are directories of the
/// hosted runner that a job empties for the room; there are none here.
const CONTAINER_KEYS: [&str; 3] = ["image", "options", "volumes"];
/// The only `options` a container may have: `ci-container` always runs
/// with `--init`, as the hosted job must.
const CONTAINER_OPTIONS: &str = "--init";
/// Top-level keys; only `env` and `jobs` change what runs.
const TOP_KEYS: [&str; 6] = ["name", "on", "permissions", "defaults", "env", "jobs"];

/// One container job of the workflow, with the workflow `env` applied.
#[derive(Debug, PartialEq)]
pub struct Job {
    pub name: String,
    pub image: String,
    pub variables: Vec<(String, String)>,
    /// The text of the job's `run` steps, in order.
    pub script: Vec<String>,
    /// The job runs only on tags (its `if` tests a `refs/tags/` ref). A
    /// run of all jobs skips it: it needs the release environment, which
    /// a container does not have.
    pub tags_only: bool,
}

/// The jobs of a workflow that run in a container, in file order. Jobs
/// on a hosted runner itself (no `container`), the gate among them, are
/// left out.
pub fn parse_jobs(yaml: &str) -> Result<Vec<Job>, String> {
    let docs = YamlLoader::load_from_str(yaml).map_err(|e| format!("invalid YAML: {e}"))?;
    let root = docs
        .first()
        .and_then(Yaml::as_hash)
        .ok_or("the file is not a mapping")?;
    reject_other_keys("workflow", root, &TOP_KEYS)?;
    let globals = variables(root.get(&key("env")))?;
    let Some(all) = root.get(&key("jobs")) else {
        return Ok(Vec::new());
    };
    let all = all.as_hash().ok_or("`jobs` is not a mapping")?;
    let mut jobs = Vec::new();
    for (name, body) in all {
        let name = name.as_str().ok_or("a job name is not a string")?;
        let body = body
            .as_hash()
            .ok_or_else(|| format!("job `{name}` is not a mapping"))?;
        let Some(container) = body.get(&key("container")) else {
            continue;
        };
        reject_other_keys(name, body, &JOB_KEYS)?;
        let image = match container {
            Yaml::String(image) => image.as_str(),
            Yaml::Hash(map) => {
                reject_other_keys(name, map, &CONTAINER_KEYS)?;
                if let Some(options) = map.get(&key("options"))
                    && options.as_str() != Some(CONTAINER_OPTIONS)
                {
                    return Err(format!(
                        "job `{name}`: the container `options` may only be exactly `{CONTAINER_OPTIONS}`"
                    ));
                }
                map.get(&key("image"))
                    .and_then(Yaml::as_str)
                    .ok_or_else(|| format!("job `{name}`: the container has no image"))?
            }
            _ => return Err(format!("job `{name}`: the container is not an image")),
        };
        let mut vars = globals.clone();
        for (k, v) in variables(body.get(&key("env")))? {
            match vars.iter_mut().find(|(have, _)| *have == k) {
                Some(slot) => slot.1 = v,
                None => vars.push((k, v)),
            }
        }
        let steps = body
            .get(&key("steps"))
            .and_then(Yaml::as_vec)
            .ok_or_else(|| format!("job `{name}` has no step list"))?;
        let mut script = Vec::new();
        for step in steps {
            let step = step
                .as_hash()
                .ok_or_else(|| format!("job `{name}`: a step is not a mapping"))?;
            reject_other_keys(name, step, &STEP_KEYS)?;
            let Some(run) = step.get(&key("run")) else {
                continue;
            };
            let run = run
                .as_str()
                .ok_or_else(|| format!("job `{name}`: a `run` is not a string"))?;
            script.push(step_text(run, &variables(step.get(&key("env")))?));
        }
        let tags_only = body
            .get(&key("if"))
            .and_then(Yaml::as_str)
            .is_some_and(|condition| condition.contains("refs/tags/"));
        jobs.push(Job {
            name: name.to_string(),
            image: image.to_string(),
            variables: vars,
            script,
            tags_only,
        });
    }
    Ok(jobs)
}

/// A `run` step's text; a step `env` is exported in a subshell, so that
/// it holds for that step only, as on GitHub.
fn step_text(run: &str, env: &[(String, String)]) -> String {
    if env.is_empty() {
        return run.to_string();
    }
    let mut text = String::from("(\n");
    for (name, value) in env {
        text.push_str(&format!("export {name}=\"{}\"\n", double_quoted(value)));
    }
    text.push_str(run.trim_end_matches('\n'));
    text.push_str("\n)");
    text
}

/// Where the job's checkout lives in the container.
const PROJECT_DIR: &str = "/builds/project";
/// Where the repository is mounted, read-only.
const SOURCE_DIR: &str = "/src";

/// The arguments after `<engine>` that run `job` in a fresh container.
pub fn run_args(job: &Job, root: &Path) -> Vec<String> {
    let volume = |kind: &str| format!("pathlamp-ci-{}-{kind}", job.name);
    let mut args = vec!["run".to_string(), "--rm".to_string(), "--init".to_string()];
    let mounts = [
        format!("{}:{SOURCE_DIR}:ro", root.display()),
        format!("{}:{PROJECT_DIR}/.cargo-home", volume("cargo")),
        format!("{}:{PROJECT_DIR}/target", volume("target")),
    ];
    let git_mounts = linked_git_dirs(root)
        .into_iter()
        .map(|dir| format!("{0}:{0}:ro", dir.display()));
    for mount in mounts.into_iter().chain(git_mounts) {
        args.extend(["-v".to_string(), mount]);
    }
    for (name, value) in [("GITHUB_WORKSPACE", PROJECT_DIR), ("GITHUB_JOB", &job.name)] {
        args.extend(["-e".to_string(), format!("{name}={value}")]);
    }
    args.extend(["-w".to_string(), PROJECT_DIR.to_string()]);
    args.extend([
        qualified(&job.image),
        "bash".into(),
        "-c".into(),
        script_text(job),
    ]);
    args
}

/// Directories a linked worktree's `.git` file points at: its own git
/// directory and the common one. Empty for an ordinary checkout.
fn linked_git_dirs(root: &Path) -> Vec<PathBuf> {
    let Ok(pointer) = std::fs::read_to_string(root.join(".git")) else {
        return Vec::new();
    };
    let Some(gitdir) = pointer.trim().strip_prefix("gitdir:").map(str::trim) else {
        return Vec::new();
    };
    let gitdir = root.join(gitdir);
    let mut dirs = vec![gitdir.clone()];
    if let Ok(common) = std::fs::read_to_string(gitdir.join("commondir"))
        && let Ok(common) = gitdir.join(common.trim()).canonicalize()
    {
        dirs.push(common);
    }
    dirs
}

/// The shell script the container runs: `set -e`, a copy of the mounted
/// working tree, the cargo home on its cached volume, the variables, then
/// the job's `run` steps.
pub fn script_text(job: &Job) -> String {
    let mut text = String::from("set -e\n");
    // The copy is owned by the container's user, not the host's.
    text.push_str("git config --global --add safe.directory '*' 2>/dev/null || true\n");
    text.push_str(&format!(
        "tar -C {SOURCE_DIR} --exclude=./target --exclude=./.cargo-home -cf - . \\\n  | tar -C {PROJECT_DIR} -xf -\n"
    ));
    text.push_str("image_cargo=\"${CARGO_HOME:-}\"\n");
    text.push_str(&format!(
        "export CARGO_HOME=\"{PROJECT_DIR}/.cargo-home\"\n"
    ));
    for (name, value) in &job.variables {
        let value = double_quoted(value);
        text.push_str(&format!("export {name}=\"{value}\"\n"));
    }
    // The volume's CARGO_HOME hides the image's cargo and rustup proxies, which
    // rustup then refuses to run from; seed it from the image's own.
    text.push_str(concat!(
        "if [ -n \"$image_cargo\" ] && [ \"$CARGO_HOME\" != \"$image_cargo\" ]",
        " && [ -d \"$image_cargo/bin\" ]; then\n",
        "  mkdir -p \"$CARGO_HOME/bin\"\n",
        "  cp -an \"$image_cargo/bin/.\" \"$CARGO_HOME/bin/\"\n",
        "fi\n"
    ));
    for line in &job.script {
        text.push_str(line);
        text.push('\n');
    }
    text
}

/// Engines without an unqualified-search registry (podman by default)
/// cannot resolve `rust:1`; docker's own default is made explicit.
fn qualified(image: &str) -> String {
    match image.split_once('/') {
        None => format!("docker.io/library/{image}"),
        Some((first, _)) if first.contains(['.', ':']) || first == "localhost" => image.to_string(),
        Some(_) => format!("docker.io/{image}"),
    }
}

const CI_FILE: &str = ".github/workflows/ci.yml";
const USAGE: &str =
    "usage: xtask ci-container [--engine <podman|docker>] [--fresh] [--root <dir>] [JOB...]";

/// `xtask ci-container [--engine <name>] [--fresh] [--root <dir>] [JOB...]`.
pub fn run(args: impl Iterator<Item = String>) -> ExitCode {
    match run_jobs(args) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(message) => {
            eprintln!("xtask: ci-container: {message}");
            ExitCode::FAILURE
        }
    }
}

struct Request {
    engine: Option<String>,
    root: PathBuf,
    fresh: bool,
    names: Vec<String>,
}

fn parse_args(mut args: impl Iterator<Item = String>) -> Result<Request, String> {
    let mut request = Request {
        engine: None,
        root: Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .map_or_else(|| PathBuf::from("."), Path::to_path_buf),
        fresh: false,
        names: Vec::new(),
    };
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--engine" => request.engine = Some(args.next().ok_or(USAGE)?),
            "--root" => request.root = PathBuf::from(args.next().ok_or(USAGE)?),
            "--fresh" => request.fresh = true,
            flag if flag.starts_with("--") => {
                return Err(format!("unknown flag `{flag}`\n{USAGE}"));
            }
            _ => request.names.push(arg),
        }
    }
    Ok(request)
}

/// Runs the selected jobs one after another; `Ok(true)` when all passed.
fn run_jobs(args: impl Iterator<Item = String>) -> Result<bool, String> {
    let request = parse_args(args)?;
    let file = request.root.join(CI_FILE);
    let yaml = std::fs::read_to_string(&file)
        .map_err(|e| format!("cannot read {}: {e}", file.display()))?;
    let all = parse_jobs(&yaml)?;
    let selected: Vec<&Job> = if request.names.is_empty() {
        for job in all.iter().filter(|j| j.tags_only) {
            println!(
                "xtask: ci-container: {} skipped: it runs only on tags (name it to run it anyway)",
                job.name
            );
        }
        all.iter().filter(|j| !j.tags_only).collect()
    } else {
        let mut selected = Vec::new();
        for name in &request.names {
            let job = all.iter().find(|j| &j.name == name).ok_or_else(|| {
                let known: Vec<_> = all.iter().map(|j| j.name.as_str()).collect();
                format!(
                    "unknown job `{name}`; the container jobs in {CI_FILE} are: {}",
                    known.join(", ")
                )
            })?;
            selected.push(job);
        }
        selected
    };
    let engine = match request.engine {
        Some(engine) => engine,
        None => detect_engine()?,
    };
    let root = request
        .root
        .canonicalize()
        .map_err(|e| format!("cannot resolve {}: {e}", request.root.display()))?;
    let mut results = Vec::new();
    for job in selected {
        if request.fresh {
            for kind in ["cargo", "target"] {
                let _ = Command::new(&engine)
                    .args([
                        "volume",
                        "rm",
                        "-f",
                        &format!("pathlamp-ci-{}-{kind}", job.name),
                    ])
                    .stdout(Stdio::null())
                    .status();
            }
        }
        println!("xtask: ci-container: {} ({})", job.name, job.image);
        let start = Instant::now();
        let passed = Command::new(&engine)
            .args(run_args(job, &root))
            .stdin(Stdio::null())
            .status()
            .is_ok_and(|status| status.success());
        results.push((job.name.as_str(), passed, start.elapsed()));
    }
    for (name, passed, took) in &results {
        let verdict = if *passed { "passed" } else { "FAILED" };
        println!(
            "xtask: ci-container: {name} {verdict} in {}s",
            took.as_secs()
        );
    }
    Ok(results.iter().all(|(_, passed, _)| *passed))
}

/// podman, or docker when podman is missing.
fn detect_engine() -> Result<String, String> {
    ["podman", "docker"]
        .into_iter()
        .find(|engine| {
            Command::new(engine)
                .arg("--version")
                .stdout(Stdio::null())
                .status()
                .is_ok_and(|status| status.success())
        })
        .map(String::from)
        .ok_or_else(|| "neither podman nor docker was found; use --engine".to_string())
}

/// Escapes what a double-quoted shell string treats specially, leaving
/// `$VAR` references to expand as the runner's shell does.
fn double_quoted(value: &str) -> String {
    let mut out = String::new();
    for c in value.chars() {
        if matches!(c, '\\' | '"' | '`') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

fn reject_other_keys(
    owner: &str,
    map: &yaml_rust2::yaml::Hash,
    allowed: &[&str],
) -> Result<(), String> {
    match map
        .keys()
        .filter_map(Yaml::as_str)
        .find(|k| !allowed.contains(k))
    {
        Some(bad) => Err(format!(
            "`{owner}`: the key `{bad}` is not supported by ci-container (supported: {})",
            allowed.join(", ")
        )),
        None => Ok(()),
    }
}

fn key(name: &str) -> Yaml {
    Yaml::String(name.to_string())
}

fn variables(node: Option<&Yaml>) -> Result<Vec<(String, String)>, String> {
    let Some(map) = node else {
        return Ok(Vec::new());
    };
    let map = map.as_hash().ok_or("`env` is not a mapping")?;
    map.iter()
        .map(|(k, v)| match (k.as_str(), v) {
            (Some(k), Yaml::String(v)) => Ok((k.to_string(), v.clone())),
            (Some(k), Yaml::Integer(v)) => Ok((k.to_string(), v.to_string())),
            (Some(k), Yaml::Boolean(v)) => Ok((k.to_string(), v.to_string())),
            _ => Err("an `env` entry must be a name with a string value".to_string()),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn real_file() -> String {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap();
        std::fs::read_to_string(root.join(".github/workflows/ci.yml")).unwrap()
    }

    #[test]
    fn real_file_yields_the_container_jobs_with_image_variables_and_script_in_order() {
        let jobs = parse_jobs(&real_file()).unwrap();
        let names: Vec<_> = jobs.iter().map(|j| j.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "linux-glibc",
                "linux-musl",
                "linux-no-tree-sitter",
                "publish-check",
                "multiplexer-smoke",
                "rust-version",
                "publish",
                "install-smoke"
            ]
        );
        let tags: Vec<_> = jobs.iter().map(|j| j.tags_only).collect();
        assert_eq!(tags, [false, false, false, false, false, false, true, true]);
        for job in jobs.iter().take(4) {
            assert_eq!(job.image, "rust:1");
            let variables: Vec<_> = job
                .variables
                .iter()
                .map(|(name, value)| (name.as_str(), value.as_str()))
                .collect();
            assert_eq!(
                variables,
                [
                    ("CARGO_INCREMENTAL", "0"),
                    ("CARGO_PROFILE_DEV_DEBUG", "0"),
                    ("CARGO_PROFILE_TEST_STRIP", "symbols"),
                ]
            );
        }
        assert_eq!(
            jobs[0].script,
            [
                "if [ -d /runner ]; then find /runner -mindepth 2 -delete; fi\ndf -h .\n",
                "git config --system --add safe.directory \"$GITHUB_WORKSPACE\"",
                "rustup toolchain install",
                "apt-get update -qq && apt-get install -y -qq jq",
                "cargo install --locked cargo-deny",
                "cargo xtask ci",
                "cargo xtask smoke",
                "df -h ."
            ]
        );
        assert!(jobs[1].script.ends_with(&[
            "cargo xtask ci --target x86_64-unknown-linux-musl".to_owned(),
            "df -h .".to_owned()
        ]));
        assert!(jobs[2].script.ends_with(&[
            "cargo xtask ci --no-default-features".to_owned(),
            "df -h .".to_owned()
        ]));
        assert_eq!(jobs[3].script.last().unwrap(), "cargo xtask publish-check");
        assert_eq!(jobs[4].image, "rust:1-trixie");
    }

    /// The first step of these jobs empties the directories of the hosted
    /// runner that `volumes` mounts at `/runner`: none of this machine may
    /// be there.
    #[test]
    fn guard_the_volumes_of_the_file_are_never_mounted_here() {
        assert!(real_file().contains(":/runner/"));
        for job in parse_jobs(&real_file()).unwrap() {
            let args = run_args(&job, Path::new("/nonexistent/project"));
            let mounts = args.windows(2).filter(|pair| pair[0] == "-v");
            let mounts: Vec<&str> = mounts.map(|pair| pair[1].as_str()).collect();
            assert_eq!(mounts.len(), 3, "{mounts:?}");
            assert!(mounts.iter().all(|m| !m.contains("/runner")), "{mounts:?}");
        }
    }

    /// The two check jobs are one job: the musl one differs in the
    /// target and the install of the C compiler driver the grammar build
    /// scripts need (tree-sitter is a default feature).
    #[test]
    fn the_musl_job_differs_from_the_glibc_job_in_the_target_and_musl_tools() {
        let jobs = parse_jobs(&real_file()).unwrap();
        let (glibc, musl) = (&jobs[0], &jobs[1]);
        assert_eq!(
            (glibc.name.as_str(), musl.name.as_str()),
            ("linux-glibc", "linux-musl")
        );
        assert_eq!(glibc.image, musl.image);
        assert_eq!(glibc.variables, musl.variables);
        assert_eq!(glibc.tags_only, musl.tags_only);

        // After `ci` the glibc job also runs the smoke; the musl job does not.
        let mut script = musl.script.clone();
        let install = "apt-get update -qq && apt-get install -y -qq musl-tools";
        let at = script.iter().position(|l| l == install);
        assert!(at.is_some(), "no musl-tools install in {script:?}");
        script.remove(at.unwrap());
        let suite = script.len() - 2;
        assert_eq!(
            script[suite],
            "cargo xtask ci --target x86_64-unknown-linux-musl"
        );
        script[suite] = "cargo xtask ci".to_owned();
        script.insert(suite + 1, "cargo xtask smoke".to_owned());
        assert_eq!(script, glibc.script);
    }

    /// The job installs the pinned multiplexers, checks the zellij
    /// download, shows both versions and runs `mux-smoke` only.
    #[test]
    fn the_multiplexer_job_installs_the_pinned_versions_and_runs_mux_smoke_only() {
        let jobs = parse_jobs(&real_file()).unwrap();
        let job = jobs.iter().find(|j| j.name == "multiplexer-smoke").unwrap();
        let script = job.script.join("\n");
        let zellij = crate::mux::PINS
            .iter()
            .find(|p| p.program == "zellij")
            .unwrap();
        let version = job
            .variables
            .iter()
            .find(|(name, _)| name == "ZELLIJ_VERSION")
            .map(|(_, value)| value.as_str());
        assert_eq!(version, Some(zellij.version));
        assert!(
            job.variables
                .iter()
                .any(|(name, _)| name == "ZELLIJ_SHA256"),
            "{:?}",
            job.variables
        );
        for part in [
            "apt-get install",
            " tmux",
            "zellij-x86_64-unknown-linux-musl.tar.gz",
            "sha256sum --check",
            "tmux -V",
            "zellij --version",
        ] {
            assert!(script.contains(part), "{part}:\n{script}");
        }
        assert_eq!(job.script.last().unwrap(), "cargo xtask mux-smoke");
        assert!(!script.contains("cargo xtask ci"), "{script}");
    }

    /// A small workflow: `jobs` is the text under `jobs:`, indented by two.
    fn workflow(jobs: &str) -> String {
        format!(
            "name: ci\non:\n  push:\n    branches: [main]\nenv:\n  X: one\n  Y: two\njobs:\n{jobs}"
        )
    }

    #[test]
    fn a_job_env_overrides_the_workflow_env() {
        let yaml = workflow(
            "  j:\n    runs-on: ubuntu-latest\n    container: b:2\n    env:\n      X: three\n    steps:\n      - run: echo\n",
        );
        let jobs = parse_jobs(&yaml).unwrap();
        assert_eq!(jobs[0].image, "b:2");
        assert_eq!(
            jobs[0].variables,
            [
                ("X".to_string(), "three".to_string()),
                ("Y".to_string(), "two".to_string())
            ]
        );
    }

    #[test]
    fn the_container_may_be_a_mapping_with_an_image() {
        let yaml = workflow(
            "  j:\n    runs-on: ubuntu-latest\n    container:\n      image: c:3\n    steps:\n      - run: echo\n",
        );
        assert_eq!(parse_jobs(&yaml).unwrap()[0].image, "c:3");
    }

    #[test]
    fn a_job_without_a_container_is_left_out() {
        let yaml = workflow(
            "  hosted:\n    runs-on: macos-latest\n    strategy: {}\n    steps:\n      - run: cargo xtask ci\n\
             \x20 boxed:\n    runs-on: ubuntu-latest\n    container: rust:1\n    steps:\n      - run: echo\n",
        );
        let names: Vec<_> = parse_jobs(&yaml)
            .unwrap()
            .into_iter()
            .map(|j| j.name)
            .collect();
        assert_eq!(names, ["boxed"]);
    }

    /// The gate is for the hosted daily run; here a job that waits for it
    /// always runs.
    #[test]
    fn the_gate_is_left_out_and_the_jobs_that_wait_for_it_run() {
        let yaml = workflow(
            "  gate:\n    runs-on: ubuntu-latest\n    outputs: {full: x}\n    steps:\n      - run: exit 1\n\
             \x20 check:\n    needs: gate\n    if: ${{ !cancelled() && needs.gate.outputs.full != 'false' }}\n\
             \x20   runs-on: ubuntu-latest\n    container: rust:1\n    steps:\n      - run: echo\n",
        );
        let jobs = parse_jobs(&yaml).unwrap();
        let [check] = &jobs[..] else {
            panic!("{jobs:?}");
        };
        assert_eq!(check.name, "check");
        assert!(!check.tags_only);
        assert_eq!(check.script, ["echo"]);
    }

    #[test]
    fn steps_that_use_an_action_add_nothing_and_run_steps_keep_their_order() {
        let yaml = workflow(
            "  j:\n    runs-on: ubuntu-latest\n    container: rust:1\n    steps:\n\
             \x20     - uses: actions/checkout@0000000000000000000000000000000000000000\n\
             \x20       with:\n          persist-credentials: false\n\
             \x20     - name: First\n        run: echo one\n\
             \x20     - id: auth\n        uses: some/action@1111111111111111111111111111111111111111\n\
             \x20     - run: |\n          echo two\n          echo three\n",
        );
        assert_eq!(
            parse_jobs(&yaml).unwrap()[0].script,
            ["echo one", "echo two\necho three\n"]
        );
    }

    #[test]
    fn a_run_step_with_env_exports_it_in_a_subshell_of_its_own() {
        let yaml = workflow(
            "  j:\n    runs-on: ubuntu-latest\n    container: rust:1\n    steps:\n\
             \x20     - run: echo \"$A\"\n        env:\n          A: x\"y\n",
        );
        assert_eq!(
            parse_jobs(&yaml).unwrap()[0].script,
            ["(\nexport A=\"x\\\"y\"\necho \"$A\"\n)"]
        );
    }

    #[test]
    fn a_job_with_an_unsupported_key_is_rejected_naming_job_and_key() {
        let yaml = workflow(
            "  j:\n    runs-on: ubuntu-latest\n    container: rust:1\n    continue-on-error: true\n    steps:\n      - run: echo\n",
        );
        let err = parse_jobs(&yaml).unwrap_err();
        assert!(
            err.contains("`j`") && err.contains("`continue-on-error`"),
            "{err}"
        );
    }

    #[test]
    fn the_container_options_may_be_exactly_init() {
        let yaml = workflow(
            "  j:\n    runs-on: ubuntu-latest\n    container:\n      image: c:3\n      options: --init\n    steps:\n      - run: echo\n",
        );
        assert_eq!(parse_jobs(&yaml).unwrap()[0].image, "c:3");
    }

    #[test]
    fn container_options_other_than_init_are_refused_naming_the_job_and_the_value() {
        for options in ["--cpus 1", "--init --cpus 1", "''"] {
            let yaml = workflow(&format!(
                "  j:\n    runs-on: ubuntu-latest\n    container:\n      image: c:3\n      options: {options}\n    steps:\n      - run: echo\n"
            ));
            let err = parse_jobs(&yaml).unwrap_err();
            assert!(
                err.contains("`j`") && err.contains("`options`") && err.contains("--init"),
                "{options}: {err}"
            );
        }
    }

    #[test]
    fn unsupported_keys_are_rejected_in_steps_containers_and_at_top_level() {
        let step = workflow(
            "  j:\n    runs-on: ubuntu-latest\n    container: rust:1\n    steps:\n      - run: echo\n        shell: sh\n",
        );
        let err = parse_jobs(&step).unwrap_err();
        assert!(err.contains("`j`") && err.contains("`shell`"), "{err}");
        let container = workflow(
            "  j:\n    runs-on: ubuntu-latest\n    container:\n      image: a\n      options: --cpus 1\n    steps:\n      - run: echo\n",
        );
        let err = parse_jobs(&container).unwrap_err();
        assert!(err.contains("`j`") && err.contains("`options`"), "{err}");
        let top = format!(
            "concurrency: ci\n{}",
            workflow(
                "  j:\n    runs-on: ubuntu-latest\n    container: a\n    steps:\n      - run: x\n"
            )
        );
        assert!(parse_jobs(&top).unwrap_err().contains("`concurrency`"));
    }

    #[test]
    fn a_job_is_tags_only_when_its_condition_tests_a_tag_ref() {
        let job = |condition: &str| {
            workflow(&format!(
                "  j:\n    if: {condition}\n    runs-on: ubuntu-latest\n    container: a\n    steps:\n      - run: x\n"
            ))
        };
        let tags = job("startsWith(github.ref, 'refs/tags/v')");
        assert!(parse_jobs(&tags).unwrap()[0].tags_only);
        let other = job("github.event_name == 'push'");
        assert!(!parse_jobs(&other).unwrap()[0].tags_only);
        let none = workflow(
            "  j:\n    runs-on: ubuntu-latest\n    container: a\n    steps:\n      - run: x\n",
        );
        assert!(!parse_jobs(&none).unwrap()[0].tags_only);
    }

    #[test]
    fn the_supported_keys_are_accepted() {
        let yaml = format!(
            "permissions:\n  contents: read\ndefaults:\n  run:\n    shell: bash\n{}",
            workflow(
                "  j:\n    if: always()\n    needs: [k]\n    runs-on: ubuntu-latest\n    container: a\n\
                 \x20   environment: release\n    permissions:\n      id-token: write\n\
                 \x20   env: {A: b}\n    steps:\n      - run: x\n"
            )
        );
        assert!(parse_jobs(&yaml).is_ok(), "{:?}", parse_jobs(&yaml));
    }

    fn job() -> Job {
        Job {
            name: "linux-glibc".into(),
            image: "rust:1".into(),
            variables: vec![("CARGO_INCREMENTAL".into(), "0".into())],
            script: vec!["echo one".into(), "echo two".into()],
            tags_only: false,
        }
    }

    #[test]
    fn the_container_is_fresh_and_sees_the_tree_read_only() {
        let args = run_args(&job(), Path::new("/work/tree"));
        assert_eq!(args[0], "run");
        assert!(args.contains(&"--rm".to_string()), "{args:?}");
        assert!(args.contains(&"/work/tree:/src:ro".to_string()), "{args:?}");
    }

    #[test]
    fn caches_are_named_volumes_per_job_under_the_project_directory() {
        let args = run_args(&job(), Path::new("/w"));
        for volume in [
            "pathlamp-ci-linux-glibc-cargo:/builds/project/.cargo-home",
            "pathlamp-ci-linux-glibc-target:/builds/project/target",
        ] {
            assert!(args.contains(&volume.to_string()), "{volume} in {args:?}");
        }
    }

    #[test]
    fn the_image_comes_before_the_script_which_is_the_last_argument() {
        let args = run_args(&job(), Path::new("/w"));
        let image = args
            .iter()
            .position(|a| a == "docker.io/library/rust:1")
            .unwrap();
        assert!(image < args.len() - 1, "{args:?}");
        assert_eq!(args.last().unwrap(), &script_text(&job()));
    }

    #[test]
    fn the_script_stops_at_the_first_failure_copies_the_tree_and_keeps_line_order() {
        let text = script_text(&job());
        assert!(text.starts_with("set -e\n"), "{text}");
        let at = |needle: &str| {
            text.find(needle)
                .unwrap_or_else(|| panic!("{needle} in {text}"))
        };
        assert!(at("/src") < at("export CARGO_INCREMENTAL="));
        assert!(at("export CARGO_INCREMENTAL=") < at("echo one"));
        assert!(at("echo one") < at("echo two"));
        assert!(text.contains("export CARGO_INCREMENTAL=\"0\""));
    }

    #[test]
    fn the_copy_leaves_out_the_host_cache_directories() {
        let text = script_text(&job());
        assert!(text.contains("--exclude=./target"), "{text}");
        assert!(text.contains("--exclude=./.cargo-home"), "{text}");
    }

    #[test]
    fn variable_values_keep_references_but_cannot_break_out_of_their_quotes() {
        let mut j = job();
        j.variables = vec![("V".into(), "a\"b`c\\d $HOME".into())];
        let text = script_text(&j);
        assert!(
            text.contains("export V=\"a\\\"b\\`c\\\\d $HOME\"\n"),
            "{text}"
        );
    }

    #[test]
    fn short_image_names_are_qualified_for_engines_without_a_search_registry() {
        let run = |image: &str| {
            let mut j = job();
            j.image = image.into();
            run_args(&j, Path::new("/w"))
        };
        assert!(run("rust:1").contains(&"docker.io/library/rust:1".to_string()));
        assert!(run("someone/tool:2").contains(&"docker.io/someone/tool:2".to_string()));
        for full in ["registry.example.com/a/b:1", "localhost/x", "host:5000/x"] {
            assert!(run(full).contains(&full.to_string()), "{full}");
        }
    }

    #[test]
    fn the_cargo_home_is_the_cached_volume_seeded_with_the_toolchain_proxies_of_the_image() {
        let text = script_text(&job());
        assert!(
            text.contains("export CARGO_HOME=\"/builds/project/.cargo-home\"\n"),
            "{text}"
        );
        let at = |needle: &str| {
            text.find(needle)
                .unwrap_or_else(|| panic!("{needle} in {text}"))
        };
        assert!(at("image_cargo=\"${CARGO_HOME:-}\"") < at("export CARGO_HOME="));
        assert!(
            at("export CARGO_HOME=") < at("cp -an \"$image_cargo/bin/.\" \"$CARGO_HOME/bin/\"")
        );
        assert!(at("cp -an") < at("echo one"));
        assert!(at("export CARGO_HOME=") < at("export CARGO_INCREMENTAL="));
    }

    #[test]
    fn the_container_is_told_its_workspace_and_job_as_on_github() {
        let args = run_args(&job(), Path::new("/w"));
        for env in ["GITHUB_WORKSPACE=/builds/project", "GITHUB_JOB=linux-glibc"] {
            assert!(args.contains(&env.to_string()), "{env} in {args:?}");
        }
    }

    #[test]
    #[cfg(unix)]
    fn a_linked_worktree_mounts_its_git_directories_read_only_at_the_same_path() {
        let tmp = tempfile::Builder::new()
            .prefix("xtask-linked-")
            .tempdir()
            .unwrap();
        // The checkout is reached through a link, as `/var` is a link to
        // `/private/var` on macOS.
        std::fs::create_dir(tmp.path().join("real")).unwrap();
        std::os::unix::fs::symlink(tmp.path().join("real"), tmp.path().join("via")).unwrap();
        // The mounts are canonical paths; so is the expected value.
        let base = tmp.path().join("via").canonicalize().unwrap();
        let (common, gitdir, tree) = (
            base.join("main/.git"),
            base.join("main/.git/worktrees/w"),
            base.join("w"),
        );
        std::fs::create_dir_all(&gitdir).unwrap();
        std::fs::create_dir_all(&tree).unwrap();
        std::fs::write(gitdir.join("commondir"), "../..\n").unwrap();
        std::fs::write(tree.join(".git"), format!("gitdir: {}\n", gitdir.display())).unwrap();
        let args = run_args(&job(), &tree);
        for dir in [&gitdir, &common] {
            let mount = format!("{0}:{0}:ro", dir.display());
            assert!(args.contains(&mount), "{mount} in {args:?}");
        }
    }

    #[test]
    fn git_is_told_to_trust_the_copied_checkout() {
        assert!(script_text(&job()).contains("safe.directory"));
    }

    #[test]
    fn the_container_has_an_init_that_reaps_orphaned_processes() {
        assert!(run_args(&job(), Path::new("/w")).contains(&"--init".to_string()));
    }
}
