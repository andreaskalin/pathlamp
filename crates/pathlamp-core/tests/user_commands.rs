//! User commands (`[commands.<name>]`) through the session: registered
//! as `user.<name>` from every configuration layer, described by
//! `rpc.discover`, run as jobs, refused with 1004 when the program is
//! missing, and replaced by `config.reload`.

#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::Duration;
use std::{io, sync::mpsc, thread};

use pathlamp_core::Session;
use pathlamp_core::config_files::{ConfigSpec, load};
use pathlamp_core::runtime::{Event, FrontEnd, Runtime};
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);

/// A configuration directory with a `bin` directory for fixture
/// programs, removed when dropped.
struct Config {
    dir: PathBuf,
    _temp: tempfile::TempDir,
}

impl Config {
    fn new(name: &str) -> Config {
        let temp = tempfile::Builder::new()
            .prefix(&format!("pathlamp-user-{name}-"))
            .tempdir()
            .unwrap();
        let dir = temp.path().to_owned();
        fs::create_dir_all(dir.join("bin")).unwrap();
        Config {
            _temp: temp,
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
        // Shipped by pathlamp, not declared by these tests.
        .filter(|n| {
            !matches!(
                *n,
                "user.changes"
                    | "user.follow"
                    | "user.open_editor"
                    | "user.open_with"
                    | "user.send"
                    | "user.send_kitty"
                    | "user.send_pane"
                    | "user.send_panes"
                    | "user.send_tmux"
                    | "user.send_wezterm"
                    | "user.send_zellij"
            )
        })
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
        "for a in \"$@\"; do printf '[%s]' \"$a\"; done; cat; printf '%s' \"${PATHLAMP_SOCKET-unset}\"",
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
             [commands.missing_bare]\nrun = \"pathlamp-no-such-program-anywhere\"\n\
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

// A program that a user command leaves behind, on purpose maybe.

/// Its output is waited for as long as it has that open, unlike git's.
#[test]
fn guard_the_output_of_a_program_left_behind_is_waited_for() {
    let config = Config::new("late");
    let program = config.program("late", "(sleep 3; echo late) & echo early");
    config.write(
        "config.toml",
        &format!("[commands.late]\nrun = \"{program}\"\n"),
    );
    let result = run_job(&mut config.session(), "user.late");
    assert_eq!(result["stdout"], "early\nlate\n", "{result}");
}

/// It has taken its output elsewhere: the job ends without it, and it goes
/// on until its file is gone.
#[test]
fn guard_a_program_left_behind_goes_on_after_the_job() {
    let config = Config::new("stay");
    let stay = config.write("stay", "");
    let program = config.program(
        "leaves",
        &format!(
            "(while [ -e '{}' ]; do sleep 0.05; done; : > '{}') >/dev/null 2>&1 &",
            stay.display(),
            config.path("heard").display()
        ),
    );
    config.write(
        "config.toml",
        &format!("[commands.leaves]\nrun = \"{program}\"\n"),
    );
    run_job(&mut config.session(), "user.leaves");
    assert!(!config.path("heard").exists());
    fs::remove_file(stay).unwrap();
    let give_up = std::time::Instant::now() + TIMEOUT;
    while !config.path("heard").exists() {
        assert!(std::time::Instant::now() < give_up, "it was ended");
        thread::sleep(Duration::from_millis(5));
    }
}

// Filter mode, and the timeout.

/// A script that records its own pid and the pid of a child it forked in
/// `pids`, then waits for the child, which sleeps `seconds`.
fn forking(config: &Config, seconds: u32) -> (String, PathBuf) {
    let pids = config.path("pids");
    let program = config.program(
        "forking",
        &format!(
            "sleep {seconds} & echo \"$$ $!\" > '{0}.tmp'; mv '{0}.tmp' '{0}'; wait",
            pids.display()
        ),
    );
    (program, pids)
}

/// The pids `forking` wrote, once it has.
fn pids_of(file: &std::path::Path) -> Vec<i32> {
    let give_up = std::time::Instant::now() + TIMEOUT;
    loop {
        if let Ok(text) = fs::read_to_string(file) {
            return text
                .split_whitespace()
                .map(|p| p.parse().unwrap())
                .collect();
        }
        assert!(std::time::Instant::now() < give_up, "no pids in {file:?}");
        thread::sleep(Duration::from_millis(5));
    }
}

/// Whether process `pid` is gone; a zombie runs nothing and counts.
fn gone(pid: i32) -> bool {
    for _ in 0..400 {
        let state = std::process::Command::new("ps")
            .args(["-o", "stat=", "-p", &pid.to_string()])
            .output()
            .unwrap();
        let state = String::from_utf8_lossy(&state.stdout);
        if state.trim().is_empty() || state.trim().starts_with('Z') {
            return true;
        }
        thread::sleep(Duration::from_millis(5));
    }
    false
}

#[test]
fn a_filter_that_outlives_its_timeout_is_killed_with_its_children_and_waiting_is_1005() {
    let config = Config::new("filter-timeout");
    let (program, pids) = forking(&config, 30);
    config.write(
        "config.toml",
        &format!("[commands.slow]\nrun = \"{program}\"\nmode = \"filter\"\ntimeout = \"200ms\"\n"),
    );
    let mut session = config.session();
    assert_eq!(session.config_issues(), []);
    let handle = call(&mut session, "user.slow");
    let job = handle["job"].as_str().unwrap().to_owned();
    let error = session.wait_job(&job, Some(TIMEOUT)).unwrap_err();
    assert_eq!(error.code(), 1005);
    assert_eq!(error.kind(), "user.timeout");
    assert_eq!(error.data("timeout"), Some(&json!("200ms")));
    for pid in pids_of(&pids) {
        assert!(gone(pid), "process {pid} is still there");
    }
    assert_eq!(job_status(&mut session, &job)["state"], "error");
}

#[test]
fn a_filter_that_finishes_inside_its_timeout_returns_its_result() {
    let config = Config::new("filter-ok");
    let program = config.program("p", "echo fast");
    config.write(
        "config.toml",
        &format!("[commands.fast]\nrun = \"{program}\"\nmode = \"filter\"\ntimeout = \"1m\"\n"),
    );
    let mut session = config.session();
    assert_eq!(
        run_job(&mut session, "user.fast"),
        json!({"exit": 0, "stdout": "fast\n", "stderr": "", "truncated": false})
    );
}

struct Blind;

impl FrontEnd for Blind {
    type Size = ();

    fn resize(&mut self, _: &mut Session, _: ()) {}

    fn dispatched(&mut self, _: &mut Session) -> bool {
        false
    }

    fn present(&mut self, _: &mut Session, _: bool) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn the_loop_serves_another_command_while_a_filter_waits_on_its_gate_and_collects_it_after() {
    let config = Config::new("filter-loop");
    let gate = config.path("gate");
    let program = config.program(
        "gated",
        &format!(
            "while [ ! -e '{}' ]; do sleep 0.02; done; echo gated",
            gate.display()
        ),
    );
    config.write(
        "config.toml",
        &format!("[commands.gated]\nrun = \"{program}\"\nmode = \"filter\"\ntimeout = \"1m\"\n"),
    );
    let session = config.session();
    let finished = session.registry().bus().subscribe("job.finished");
    let (senders, sender) = mpsc::channel();
    let looping = thread::spawn(move || {
        let runtime = Runtime::new(session, Blind, ());
        senders.send(runtime.sender()).unwrap();
        runtime.run().unwrap();
    });
    let sender = sender.recv().unwrap();
    let call = |method: &str| {
        let (reply, result) = mpsc::channel();
        sender
            .send(Event::Command {
                method: method.into(),
                params: json!({}),
                reply: Some(reply),
            })
            .unwrap();
        result.recv_timeout(TIMEOUT).unwrap()
    };
    let handle = call("user.gated").unwrap();
    assert_eq!(handle["state"], "running");
    // The program is blocked on the gate, yet the loop answers.
    assert_eq!(call("rpc.ping"), Ok(json!({})));
    assert!(finished.try_recv().is_err());
    fs::write(&gate, "").unwrap();
    let event = finished.recv_timeout(TIMEOUT).unwrap();
    assert_eq!(event.data["state"], "done");
    let status = call("job.list").unwrap();
    assert_eq!(status["jobs"][0]["state"], "done");
    call("session.close").unwrap();
    looping.join().unwrap();
}

#[test]
fn job_cancel_on_a_running_filter_kills_the_program_and_waiting_is_1005_cancelled() {
    let config = Config::new("filter-cancel");
    let (program, pids) = forking(&config, 30);
    config.write(
        "config.toml",
        &format!("[commands.slow]\nrun = \"{program}\"\nmode = \"filter\"\ntimeout = \"1m\"\n"),
    );
    let mut session = config.session();
    let job = call(&mut session, "user.slow")["job"]
        .as_str()
        .unwrap()
        .to_owned();
    let pids = pids_of(&pids);
    let status = session.dispatch("job.cancel", json!({"job": job})).unwrap();
    assert_eq!(status["state"], "cancelled");
    let error = session.wait_job(&job, Some(TIMEOUT)).unwrap_err();
    assert_eq!(error.code(), 1005);
    assert_eq!(error.kind(), "job.cancelled");
    for pid in pids {
        assert!(gone(pid), "process {pid} is still there");
    }
}

#[test]
fn a_timeout_on_an_async_command_kills_it_the_same_way() {
    let config = Config::new("async-timeout");
    let (program, pids) = forking(&config, 30);
    config.write(
        "config.toml",
        &format!("[commands.slow]\nrun = \"{program}\"\ntimeout = \"200ms\"\n"),
    );
    let mut session = config.session();
    assert_eq!(session.config_issues(), []);
    let job = call(&mut session, "user.slow")["job"]
        .as_str()
        .unwrap()
        .to_owned();
    let error = session.wait_job(&job, Some(TIMEOUT)).unwrap_err();
    assert_eq!(error.code(), 1005);
    assert_eq!(error.kind(), "user.timeout");
    for pid in pids_of(&pids) {
        assert!(gone(pid), "process {pid} is still there");
    }
}

#[test]
fn a_filter_without_a_timeout_or_with_a_bad_one_is_an_issue_and_not_registered() {
    let config = Config::new("filter-issues");
    let program = config.program("p", "true");
    let file = config.write(
        "config.toml",
        &format!(
            "[commands.none]\nrun = \"{program}\"\nmode = \"filter\"\n\
             [commands.spaced]\nrun = \"{program}\"\nmode = \"filter\"\ntimeout = \"2 s\"\n\
             [commands.hours]\nrun = \"{program}\"\nmode = \"filter\"\ntimeout = \"2h\"\n\
             [commands.fine]\nrun = \"{program}\"\nmode = \"filter\"\ntimeout = \"2s\"\n"
        ),
    );
    let mut session = config.session();
    let issues = session.config_issues().to_vec();
    let lines: Vec<_> = issues.iter().map(|i| i.line).collect();
    assert_eq!(lines, [Some(1), Some(7), Some(11)], "{issues:?}");
    assert!(issues.iter().all(|i| i.file == file));
    assert_eq!(user_methods(&mut session), ["user.fine"]);
}

#[test]
fn a_program_that_is_there_but_cannot_start_is_1004_naming_the_program_as_written() {
    let config = Config::new("unstartable");
    // Executable, but its interpreter is not there: found, then not started.
    let path = config.path("bin/broken");
    config.write("bin/broken", "#!/pathlamp-no-such-interpreter\n");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    config.write(
        "config.toml",
        &format!("[commands.broken]\nrun = \"{} --flag\"\n", path.display()),
    );
    let mut session = config.session();
    let error = session.dispatch("user.broken", json!({})).unwrap_err();
    assert_eq!(error.code(), 1004);
    assert_eq!(error.kind(), "user.program_missing");
    assert_eq!(
        error.data("program"),
        Some(&json!(path.display().to_string()))
    );
    assert_eq!(call(&mut session, "job.list")["jobs"], json!([]));
}
