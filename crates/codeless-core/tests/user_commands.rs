//! User commands (`[commands.<name>]`) through the session: registered
//! as `user.<name>` from every configuration layer, described by
//! `rpc.discover`, run as jobs, refused with 1004 when the program is
//! missing, and replaced by `config.reload`.

#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use codeless_core::Session;
use codeless_core::config_files::{ConfigSpec, load};
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);

/// A configuration directory with a `bin` directory for fixture
/// programs, removed when dropped.
struct Config {
    dir: PathBuf,
}

impl Config {
    fn new(name: &str) -> Config {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "codeless-user-{name}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("bin")).unwrap();
        Config {
            dir: fs::canonicalize(dir).unwrap(),
        }
    }

    /// An executable `#!/bin/sh` program `bin/<name>` running `body`.
    fn program(&self, name: &str, body: &str) -> String {
        let path = self.dir.join("bin").join(name);
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path.display().to_string()
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    fn write(&self, name: &str, text: &str) -> PathBuf {
        let path = self.path(name);
        fs::write(&path, text).unwrap();
        path
    }

    fn user_file(&self) -> PathBuf {
        self.path("config.toml")
    }

    fn session(&self) -> Session {
        Session::with_config(
            &[],
            load(ConfigSpec {
                file: Some(self.user_file()),
                ..ConfigSpec::default()
            }),
        )
    }
}

impl Drop for Config {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn call(session: &mut Session, method: &str) -> Value {
    session
        .dispatch(method, json!({}))
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

/// The `rpc.discover` entry of `name`, if any.
fn discovered(session: &mut Session, name: &str) -> Option<Value> {
    call(session, "rpc.discover")["methods"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["name"] == name)
        .cloned()
}

fn user_methods(session: &mut Session) -> Vec<String> {
    call(session, "rpc.discover")["methods"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|m| m["name"].as_str())
        .filter(|n| n.starts_with("user."))
        .map(str::to_owned)
        .collect()
}

/// Runs `method` and waits for its job's result.
fn run_job(session: &mut Session, method: &str) -> Value {
    let handle = call(session, method);
    assert_eq!(handle["state"], "running", "{handle}");
    let job = handle["job"].as_str().unwrap().to_owned();
    session
        .wait_job(&job, Some(TIMEOUT))
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn job_status(session: &mut Session, job: &str) -> Value {
    session.dispatch("job.status", json!({"job": job})).unwrap()
}

#[test]
fn a_declared_command_is_registered_in_the_user_namespace_and_discovered() {
    let config = Config::new("discover");
    let program = config.program("word-count.sh", "wc -w");
    config.write(
        "config.toml",
        &format!("[commands.word_count]\nrun = \"{program}\"\n"),
    );
    let mut session = config.session();
    assert_eq!(session.config_issues(), []);
    let method = discovered(&mut session, "user.word_count").expect("user.word_count");
    let description = method["description"].as_str().unwrap();
    assert!(description.contains(&program), "{description}");
    assert_eq!(user_methods(&mut session), ["user.word_count"]);
}

#[test]
fn a_key_may_be_bound_to_a_user_command_in_the_same_file() {
    let config = Config::new("keys");
    let program = config.program("p", "true");
    config.write(
        "config.toml",
        &format!("[commands.mine]\nrun = \"{program}\"\n[keys.document]\nZ = \"user.mine\"\n"),
    );
    let session = config.session();
    assert_eq!(session.config_issues(), []);
}

#[test]
fn the_command_returns_a_job_that_is_running_while_the_program_runs_and_done_after() {
    let config = Config::new("job");
    let gate = config.path("gate");
    let program = config.program(
        "slow",
        &format!(
            "while [ ! -e '{}' ]; do sleep 0.02; done; echo hello; echo oops >&2",
            gate.display()
        ),
    );
    config.write(
        "config.toml",
        &format!("[commands.word_count]\nrun = \"{program}\"\n"),
    );
    let mut session = config.session();
    let handle = call(&mut session, "user.word_count");
    assert_eq!(handle["state"], "running");
    let job = handle["job"].as_str().unwrap().to_owned();
    assert_eq!(job_status(&mut session, &job)["state"], "running");
    let listed = call(&mut session, "job.list");
    let entry = listed["jobs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|j| j["job"] == job.as_str())
        .cloned()
        .unwrap();
    assert_eq!(entry["command"], "user.word_count");

    fs::write(&gate, "").unwrap();
    let result = session.wait_job(&job, Some(TIMEOUT)).unwrap();
    assert_eq!(
        result,
        json!({"exit": 0, "stdout": "hello\n", "stderr": "oops\n", "truncated": false})
    );
    let status = job_status(&mut session, &job);
    assert_eq!(status["state"], "done");
    assert_eq!(status["result"]["exit"], 0);
}

#[test]
fn the_exit_status_of_a_failing_program_is_the_result_not_an_error() {
    let config = Config::new("exit");
    let program = config.program("p", "exit 7");
    config.write(
        "config.toml",
        &format!("[commands.x]\nrun = \"{program}\"\n"),
    );
    let mut session = config.session();
    assert_eq!(run_job(&mut session, "user.x")["exit"], 7);
}

#[test]
fn run_is_the_program_and_fixed_arguments_with_no_shell_and_stdin_closed() {
    let config = Config::new("argv");
    let program = config.program(
        "p",
        "for a in \"$@\"; do printf '[%s]' \"$a\"; done; cat; printf '%s' \"${CODELESS_SOCKET-unset}\"",
    );
    config.write(
        "config.toml",
        &format!("[commands.x]\nrun = \"{program}  one   $HOME '*'\"\n"),
    );
    let mut session = config.session();
    let result = run_job(&mut session, "user.x");
    assert_eq!(result["stdout"], "[one][$HOME]['*']unset");
}

#[test]
fn a_command_takes_no_parameters() {
    let config = Config::new("params");
    let program = config.program("p", "true");
    config.write(
        "config.toml",
        &format!("[commands.x]\nrun = \"{program}\"\n"),
    );
    let mut session = config.session();
    let error = session
        .dispatch("user.x", json!({"path": "README.md"}))
        .unwrap_err();
    assert_eq!(error.code(), -32602);
}

#[test]
fn omitting_mode_registers_the_same_command_as_mode_async() {
    let config = Config::new("mode");
    let program = config.program("p", "echo ran");
    let mut described = Vec::new();
    for mode in ["", "mode = \"async\"\n"] {
        config.write(
            "config.toml",
            &format!("[commands.x]\nrun = \"{program}\"\n{mode}"),
        );
        let mut session = config.session();
        assert_eq!(session.config_issues(), []);
        let method = discovered(&mut session, "user.x").unwrap();
        described.push((
            method["description"].clone(),
            method["x-params-schema"].clone(),
        ));
        assert_eq!(run_job(&mut session, "user.x")["stdout"], "ran\n");
    }
    assert_eq!(described[0], described[1]);
}

#[test]
fn a_bad_name_is_an_issue_with_file_line_and_key_and_the_others_register() {
    let config = Config::new("names");
    let program = config.program("p", "true");
    let file = config.write(
        "config.toml",
        &format!(
            "[commands.good]\nrun = \"{program}\"\n\
             [commands.Upper]\nrun = \"{program}\"\n\
             [commands.\"has.dot\"]\nrun = \"{program}\"\n\
             [commands.9lives]\nrun = \"{program}\"\n\
             [commands.also_good]\nrun = \"{program}\"\nmode = \"async\"\nstdin = \"none\"\n\
             stdout = \"ignore\"\ntimeout = \"5s\"\n"
        ),
    );
    let mut session = config.session();
    let issues = session.config_issues().to_vec();
    assert_eq!(issues.len(), 3, "{issues:?}");
    for (issue, (line, key)) in issues
        .iter()
        .zip([(3, "Upper"), (5, "has.dot"), (7, "9lives")])
    {
        assert_eq!(issue.file, file);
        assert_eq!(issue.line, Some(line), "{issue}");
        assert!(
            issue.message.contains(&format!("commands.{key}")),
            "{issue}"
        );
    }
    assert!(
        !issues.iter().any(|i| i.message.contains("no option")),
        "{issues:?}"
    );
    assert_eq!(user_methods(&mut session), ["user.also_good", "user.good"]);
}

#[test]
fn a_missing_program_is_1004_at_dispatch_and_starts_no_job() {
    let config = Config::new("missing");
    let absent = config.path("bin/absent");
    config.write(
        "config.toml",
        &format!(
            "[commands.missing_binary]\nrun = \"{}\"\n\
             [commands.missing_bare]\nrun = \"codeless-no-such-program-anywhere\"\n\
             [commands.relative]\nrun = \"bin/absent\"\n",
            absent.display()
        ),
    );
    let mut session = config.session();
    for method in ["user.missing_binary", "user.missing_bare", "user.relative"] {
        let error = session.dispatch(method, json!({})).unwrap_err();
        assert_eq!(error.code(), 1004, "{method}");
        assert_eq!(error.kind(), "user.program_missing", "{method}");
    }
    assert_eq!(call(&mut session, "job.list")["jobs"], json!([]));
}

#[test]
fn the_program_is_resolved_at_each_invocation() {
    let config = Config::new("late");
    let path = config.path("bin/late");
    config.write(
        "config.toml",
        &format!("[commands.late]\nrun = \"{}\"\n", path.display()),
    );
    let mut session = config.session();
    assert_eq!(
        session.dispatch("user.late", json!({})).unwrap_err().code(),
        1004
    );
    config.program("late", "echo now");
    assert_eq!(run_job(&mut session, "user.late")["stdout"], "now\n");
}

#[test]
fn the_user_file_replaces_the_base_and_a_reload_replaces_the_set() {
    let config = Config::new("layers");
    let base = config.program("base-x", "echo base");
    let user = config.program("user-x", "echo user");
    let newer = config.program("newer-x", "echo newer");
    let other = config.program("other", "echo other");
    config.write(
        "base.toml",
        &format!("[commands.x]\nrun = \"{base}\"\n[commands.from_base]\nrun = \"{other}\"\n"),
    );
    config.write(
        "config.toml",
        &format!("[commands.x]\nrun = \"{user}\"\n[commands.gone]\nrun = \"{other}\"\n"),
    );
    let mut session = config.session();
    assert_eq!(session.config_issues(), []);
    assert_eq!(run_job(&mut session, "user.x")["stdout"], "user\n");
    assert_eq!(
        user_methods(&mut session),
        ["user.from_base", "user.gone", "user.x"]
    );
    let description = discovered(&mut session, "user.x").unwrap()["description"].clone();
    assert!(
        description.as_str().unwrap().contains(&user),
        "{description}"
    );

    config.write(
        "config.toml",
        &format!("[commands.x]\nrun = \"{newer}\"\n[commands.added]\nrun = \"{other}\"\n"),
    );
    let reloaded = call(&mut session, "config.reload");
    assert_eq!(reloaded["failures"], json!([]));
    assert_eq!(run_job(&mut session, "user.x")["stdout"], "newer\n");
    assert_eq!(
        session.dispatch("user.gone", json!({})).unwrap_err().code(),
        -32601
    );
    assert_eq!(
        user_methods(&mut session),
        ["user.added", "user.from_base", "user.x"]
    );
    let description = discovered(&mut session, "user.x").unwrap()["description"].clone();
    assert!(
        description.as_str().unwrap().contains(&newer),
        "{description}"
    );
}

#[test]
fn a_reload_reports_a_bad_name_and_a_key_may_bind_a_command_added_by_it() {
    let config = Config::new("reload-keys");
    let program = config.program("p", "true");
    config.write("config.toml", "");
    let mut session = config.session();
    let file = config.write(
        "config.toml",
        &format!(
            "[commands.added]\nrun = \"{program}\"\n[commands.Bad]\nrun = \"{program}\"\n\
             [keys.document]\nZ = \"user.added\"\n"
        ),
    );
    let reloaded = call(&mut session, "config.reload");
    assert_eq!(
        reloaded["failures"].as_array().unwrap().len(),
        1,
        "{reloaded}"
    );
    assert_eq!(reloaded["failures"][0]["file"], file.display().to_string());
    assert_eq!(reloaded["failures"][0]["line"], 3);
    assert_eq!(user_methods(&mut session), ["user.added"]);
}

#[test]
fn a_session_without_configuration_has_no_user_commands() {
    let mut session = Session::new();
    assert_eq!(user_methods(&mut session), [] as [&str; 0]);
}
