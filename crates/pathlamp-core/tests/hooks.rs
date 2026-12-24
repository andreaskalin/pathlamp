//! Hooks through the session: `[hooks."<event>"]` declarations run as
//! jobs when their event is published, drained on the main thread after
//! each dispatch, job collection and wait; the recursion guard, the
//! configuration issues and `config.reload`. The rate limit, which needs
//! an injected clock, is tested inside the crate (`commands/hooks.rs`).

#![cfg(unix)]

use std::cell::RefCell;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::Duration;

use pathlamp_core::Session;
use pathlamp_core::config_files::{ConfigSpec, load};
use pathlamp_ext::hooks::PUBLISHED;
use proptest::prelude::*;
use proptest::test_runner::{Config as Cases, TestRunner};
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);

/// A directory with fixture programs, documents and configuration
/// files, removed when dropped.
struct Config {
    dir: PathBuf,
    _temp: tempfile::TempDir,
}

impl Config {
    fn new(name: &str) -> Config {
        let temp = tempfile::Builder::new()
            .prefix(&format!("pathlamp-hooks-{name}-"))
            .tempdir()
            .unwrap();
        let dir = temp.path().to_owned();
        fs::create_dir_all(&dir).unwrap();
        Config {
            _temp: temp,
            dir: fs::canonicalize(dir).unwrap(),
        }
    }

    /// A text document of ten numbered lines; its path.
    fn document(&self, name: &str) -> String {
        let path = self.dir.join(name);
        let text: String = (1..=10).map(|n| format!("line {n}\n")).collect();
        fs::write(&path, text).unwrap();
        path.display().to_string()
    }

    /// An executable `#!/bin/sh` program running `body`; its path.
    fn program(&self, name: &str, body: &str) -> String {
        let path = self.dir.join(name);
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path.display().to_string()
    }

    fn file(&self) -> PathBuf {
        self.dir.join("config.toml")
    }

    fn write(&self, name: &str, text: &str) {
        fs::write(self.dir.join(name), text).unwrap();
    }

    /// A session reading `config.toml`, whatever its issues.
    fn loaded(&self) -> Session {
        Session::with_config(
            &[],
            load(ConfigSpec {
                file: Some(self.file()),
                ..ConfigSpec::default()
            }),
        )
    }

    /// A session reading `config.toml`, which must have no issues.
    fn session(&self) -> Session {
        let session = self.loaded();
        assert_eq!(session.config_issues(), []);
        session
    }
}

/// `[hooks."<event>"]` running `program`, with `fields` added.
fn hook(event: &str, program: &str, fields: &str) -> String {
    format!("[hooks.\"{event}\"]\nrun = \"{program}\"\n{fields}\n")
}

/// The jobs whose command is `command`, as `(job, state)`.
fn jobs_of(session: &mut Session, command: &str) -> Vec<(String, String)> {
    session.dispatch("job.list", json!({})).unwrap()["jobs"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|job| job["command"] == command)
        .map(|job| {
            (
                job["job"].as_str().unwrap().to_owned(),
                job["state"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

/// The jobs of every hook.
fn hook_jobs(session: &mut Session) -> Vec<(String, String)> {
    let listed = session.dispatch("job.list", json!({})).unwrap();
    listed["jobs"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|job| job["command"].as_str().unwrap().starts_with("hook:"))
        .map(|job| {
            (
                job["job"].as_str().unwrap().to_owned(),
                job["state"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

/// Waits for every running hook job, again and again, until none is
/// left running; a hook that kept triggering itself would show as many
/// jobs (bounded, so the test ends either way).
fn settle(session: &mut Session) {
    for _ in 0..50 {
        let running: Vec<String> = hook_jobs(session)
            .into_iter()
            .filter(|(_, state)| state == "running")
            .map(|(job, _)| job)
            .collect();
        if running.is_empty() {
            return;
        }
        for job in running {
            let _ = session.wait_job(&job, Some(TIMEOUT));
        }
    }
}

/// The path and line of the mark `name`.
fn mark(session: &mut Session, name: &str) -> (String, u64) {
    let location = session
        .dispatch("mark.get", json!({"name": name}))
        .unwrap_or_else(|e| panic!("mark {name}: {e:?}"));
    (
        location["path"].as_str().unwrap().to_owned(),
        location["pos"]["line"].as_u64().unwrap(),
    )
}

/// A `commands` hook on `doc.opened` that sets the global mark `A` at
/// line 3 of `$PATHLAMP_FILE`.
fn marking(config: &Config) -> String {
    let program = config.program(
        "mark-it",
        "printf 'mark.set name=A path=%s line=3\\n' \"$PATHLAMP_FILE\"",
    );
    hook("doc.opened", &program, "stdout = \"commands\"")
}

#[test]
fn a_doc_opened_hook_runs_once_per_open_with_pathlamp_file_the_file_just_opened() {
    let config = Config::new("opened");
    let first = config.document("first.txt");
    let second = config.document("second.txt");
    config.write("config.toml", &marking(&config));
    let mut session = config.session();

    session
        .dispatch("doc.open", json!({"path": first}))
        .unwrap();
    let started = jobs_of(&mut session, "hook:doc.opened");
    assert_eq!(started.len(), 1, "{started:?}");
    let result = session.wait_job(&started[0].0, Some(TIMEOUT)).unwrap();
    assert_eq!(result["commands"]["ran"], 1, "{result}");
    settle(&mut session);
    assert_eq!(mark(&mut session, "A"), (first.clone(), 3));
    assert_eq!(jobs_of(&mut session, "hook:doc.opened").len(), 1);

    session
        .dispatch("doc.open", json!({"path": second}))
        .unwrap();
    settle(&mut session);
    assert_eq!(mark(&mut session, "A"), (second, 3));
    assert_eq!(jobs_of(&mut session, "hook:doc.opened").len(), 2);
}

#[test]
fn a_hook_s_own_open_does_not_run_it_again_but_runs_another_hook() {
    let config = Config::new("recursion");
    let first = config.document("first.txt");
    let second = config.document("second.txt");
    // Whatever opened, it opens `second` (another `doc.opened`) and then
    // closes it (a `doc.closed`, which another hook is bound to).
    let opener = config.program(
        "open-second",
        &format!("echo \"doc.open path='{second}'\"\necho \"doc.close path='{second}'\""),
    );
    let closed = config.program("on-close", "exit 0");
    config.write(
        "config.toml",
        &format!(
            "{}{}",
            hook("doc.opened", &opener, "stdout = \"commands\""),
            hook("doc.closed", &closed, "")
        ),
    );
    let mut session = config.session();

    session
        .dispatch("doc.open", json!({"path": first}))
        .unwrap();
    let started = jobs_of(&mut session, "hook:doc.opened");
    assert_eq!(started.len(), 1, "{started:?}");
    let result = session.wait_job(&started[0].0, Some(TIMEOUT)).unwrap();
    assert_eq!(result["commands"]["ran"], 2, "{result}");
    settle(&mut session);

    assert_eq!(
        jobs_of(&mut session, "hook:doc.opened").len(),
        1,
        "the hook's own open did not run it again"
    );
    let closing = jobs_of(&mut session, "hook:doc.closed");
    assert_eq!(closing.len(), 1, "another hook ran for the hook's action");
    assert_eq!(closing[0].1, "done");
}

/// With a client the turn settles between the lines a hook prints
/// (`Session::set_between_commands`), so events are taken in and hooks
/// run in the middle of its follow-up: what its lines did is the hook's
/// still, whether the command publishes the event or the turn does.
#[test]
fn hooks_that_run_between_the_lines_of_another_hook_do_not_run_themselves_again() {
    for opening in ["doc.open", "nav.goto"] {
        let config = Config::new("between-lines");
        let first = config.document("first.txt");
        let open_and_close = |name: &str| {
            let document = config.document(&format!("{name}.txt"));
            config.program(
                name,
                &format!("echo \"{opening} path='{document}'\"\necho \"doc.close path='{document}'\"\necho doc.info"),
            )
        };
        config.write(
            "config.toml",
            &format!(
                "{}{}",
                hook("doc.opened", &open_and_close("a"), "stdout = \"commands\""),
                hook("doc.closed", &open_and_close("b"), "stdout = \"commands\"")
            ),
        );
        let mut session = config.session();
        session.set_between_commands(|_| {});

        session
            .dispatch("doc.open", json!({"path": first}))
            .unwrap();
        settle(&mut session);
        for event in ["doc.opened", "doc.closed"] {
            let ran = jobs_of(&mut session, &format!("hook:{event}"));
            assert_eq!(ran.len(), 1, "{opening}, {event}: {ran:?}");
            assert_eq!(ran[0].1, "done", "{opening}, {event}");
        }
    }
}

thread_local! {
    /// The gate and the job of a program that ends between two lines.
    static ENDS: RefCell<Option<(PathBuf, String)>> = const { RefCell::new(None) };
}

/// A client between whose commands the program of [`ENDS`] ends, once,
/// and its lines run.
fn end_it(session: &mut Session) {
    if let Some((gate, job)) = ENDS.with(RefCell::take) {
        fs::write(gate, "").unwrap();
        session.wait_job(&job, Some(TIMEOUT)).unwrap();
    }
}

/// How often the hook on `event`, which prints two lines, ran when
/// `user.u`, which it did not start, ends between those lines and runs
/// `line`. The hook starts when `doc.open` opens the first document, or
/// `user.w` ends.
fn runs_of_a_hook_with_another_program_between_its_lines(
    event: &str,
    line: impl Fn(&Config) -> String,
) -> usize {
    let config = Config::new("not-its-own");
    let first = config.document("first.txt");
    let gate = config.dir.join("gate");
    let two_lines = config.program("a", "echo rpc.ping\necho rpc.ping");
    let waits = format!("while [ ! -e '{}' ]; do sleep 0.01; done", gate.display());
    let u = config.program("u", &format!("{waits}\necho \"{}\"", line(&config)));
    let quiet = config.program("quiet", "exit 0");
    config.write(
        "config.toml",
        &format!(
            "[commands.u]\nrun = \"{u}\"\nstdout = \"commands\"\n[commands.w]\nrun = \"{quiet}\"\n{}{}",
            hook(event, &two_lines, "stdout = \"commands\""),
            hook("doc.closed", &quiet, ""),
        ),
    );
    let mut session = config.session();
    let started = session.dispatch("user.u", json!({})).unwrap();
    let job = started["job"].as_str().unwrap().to_owned();
    session.set_between_commands(end_it);
    ENDS.with(|ends| ends.replace(Some((gate, job))));

    session
        .dispatch("doc.open", json!({"path": first}))
        .unwrap();
    let w = session.dispatch("user.w", json!({})).unwrap();
    session
        .wait_job(w["job"].as_str().unwrap(), Some(TIMEOUT))
        .unwrap();
    settle(&mut session);
    assert!(ENDS.with(RefCell::take).is_none(), "it ended between lines");
    jobs_of(&mut session, &format!("hook:{event}")).len()
}

/// It opens another document: the hook runs for that one too.
#[test]
fn what_another_program_does_between_a_hook_s_lines_is_not_the_hook_s() {
    let runs = runs_of_a_hook_with_another_program_between_its_lines("doc.opened", |config| {
        format!("doc.open path='{}'", config.document("second.txt"))
    });
    assert_eq!(runs, 2, "for the first document and the second");
}

/// It closes a document, for which another hook runs: that hook's job is
/// not the first one's.
#[test]
fn a_job_another_hook_starts_between_a_hook_s_lines_is_not_the_hook_s() {
    let runs = runs_of_a_hook_with_another_program_between_its_lines("user.finished", |config| {
        format!(
            "doc.close path='{}'",
            config.dir.join("first.txt").display()
        )
    });
    assert_eq!(runs, 3, "for user.w, user.u and the hook on doc.closed");
}

#[test]
fn a_hook_s_goto_does_not_run_it_again() {
    let config = Config::new("goto-recursion");
    let first = config.document("first.txt");
    let second = config.document("second.txt");
    let opener = config.program("goto-second", &format!("echo \"nav.goto path='{second}'\""));
    config.write(
        "config.toml",
        &hook("doc.opened", &opener, "stdout = \"commands\""),
    );
    let mut session = config.session();

    session
        .dispatch("doc.open", json!({"path": first}))
        .unwrap();
    let started = jobs_of(&mut session, "hook:doc.opened");
    session.wait_job(&started[0].0, Some(TIMEOUT)).unwrap();
    settle(&mut session);
    assert_eq!(
        jobs_of(&mut session, "hook:doc.opened").len(),
        1,
        "the document the hook went to did not run it again"
    );
}

#[test]
fn a_job_finished_hook_runs_once_for_a_job_and_not_for_its_own() {
    let config = Config::new("job-finished");
    let command = config.program("x", "exit 0");
    let on_finished = config.program("on-finished", "exit 0");
    config.write(
        "config.toml",
        &format!(
            "[commands.x]\nrun = \"{command}\"\n{}",
            hook("job.finished", &on_finished, "")
        ),
    );
    let mut session = config.session();

    let handle = session.dispatch("user.x", json!({})).unwrap();
    session
        .wait_job(handle["job"].as_str().unwrap(), Some(TIMEOUT))
        .unwrap();
    let started = jobs_of(&mut session, "hook:job.finished");
    assert_eq!(started.len(), 1, "{started:?}");
    settle(&mut session);
    session.collect_jobs();
    settle(&mut session);
    let ran = jobs_of(&mut session, "hook:job.finished");
    assert_eq!(ran.len(), 1, "not again for its own job: {ran:?}");
    assert_eq!(ran[0].1, "done");
}

#[test]
fn a_job_a_hook_s_lines_start_is_the_hook_s_and_does_not_run_it_again() {
    let config = Config::new("lines-job");
    let command = config.program("x", "exit 0");
    // On every `user.finished`, it runs `user.x`, which finishes too.
    let again = config.program("again", "echo user.x");
    config.write(
        "config.toml",
        &format!(
            "[commands.x]\nrun = \"{command}\"\n{}",
            hook("user.finished", &again, "stdout = \"commands\"")
        ),
    );
    let mut session = config.session();

    let handle = session.dispatch("user.x", json!({})).unwrap();
    session
        .wait_job(handle["job"].as_str().unwrap(), Some(TIMEOUT))
        .unwrap();
    settle(&mut session);
    for (job, _) in jobs_of(&mut session, "user.x") {
        let _ = session.wait_job(&job, Some(TIMEOUT));
    }
    settle(&mut session);
    assert_eq!(
        jobs_of(&mut session, "hook:user.finished").len(),
        1,
        "the user.x its line started finished without running it again"
    );
    assert_eq!(jobs_of(&mut session, "user.x").len(), 2);
}

#[test]
fn a_hook_s_job_publishes_user_finished_naming_the_hook() {
    let config = Config::new("user-finished");
    let program = config.program("on-open", "exit 0");
    config.write("config.toml", &hook("doc.opened", &program, ""));
    let mut session = config.session();
    let events = session.registry().bus().subscribe("user.finished");
    let first = config.document("first.txt");
    session
        .dispatch("doc.open", json!({"path": first}))
        .unwrap();
    settle(&mut session);
    let finished: Vec<Value> = events.try_iter().map(|event| event.data).collect();
    assert_eq!(finished.len(), 1, "{finished:?}");
    assert_eq!(finished[0]["command"], "hook:doc.opened");
}

#[test]
fn an_event_with_no_hook_runs_nothing_and_never_errors() {
    let config = Config::new("no-hook");
    let program = config.program("on-open", "exit 0");
    config.write("config.toml", &hook("doc.opened", &program, ""));
    let session = RefCell::new(config.session());
    let others: Vec<String> = PUBLISHED
        .iter()
        .filter(|name| **name != "doc.opened")
        .map(|name| (*name).to_owned())
        .collect();
    let name = prop_oneof![
        proptest::sample::select(others),
        "[a-z][a-z0-9_]{0,7}\\.[a-z][a-z0-9_]{0,7}"
            .prop_filter("not the hook's", |name| name != "doc.opened"),
    ];
    let mut runner = TestRunner::new(Cases::with_cases(64));
    runner
        .run(&proptest::collection::vec(name, 1..8), |names| {
            let mut session = session.borrow_mut();
            for name in &names {
                session.registry().bus().publish(name, json!({"job": "j1"}));
            }
            session.collect_jobs();
            prop_assert_eq!(hook_jobs(&mut session), Vec::<(String, String)>::new());
            Ok(())
        })
        .unwrap();

    // The hook that is declared does run.
    let mut session = session.into_inner();
    session.registry().bus().publish("doc.opened", json!({}));
    session.collect_jobs();
    assert_eq!(jobs_of(&mut session, "hook:doc.opened").len(), 1);
}

#[test]
fn an_unknown_event_loads_with_a_warning_on_its_line_and_its_hook_is_kept() {
    let config = Config::new("unknown");
    let program = config.program("on-it", "exit 0");
    config.write(
        "config.toml",
        &format!("view.wrap = false\n{}", hook("no.such.event", &program, "")),
    );
    let mut session = config.loaded();
    let issues = session.config_issues().to_vec();
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert_eq!(issues[0].file, config.file());
    assert_eq!(issues[0].line, Some(2));
    assert!(issues[0].message.starts_with("warning:"), "{issues:?}");
    assert!(issues[0].message.contains("no.such.event"), "{issues:?}");
    let wrap = session
        .dispatch("config.get", json!({"name": "view.wrap"}))
        .unwrap();
    assert_eq!(wrap, false, "the rest of the file loaded");

    session.registry().bus().publish("no.such.event", json!({}));
    session.collect_jobs();
    assert_eq!(jobs_of(&mut session, "hook:no.such.event").len(), 1);
}

#[test]
fn a_filter_hook_without_a_timeout_is_an_issue_and_does_not_run() {
    let config = Config::new("filter");
    let program = config.program("on-open", "exit 0");
    config.write(
        "config.toml",
        &hook("doc.opened", &program, "mode = \"filter\""),
    );
    let mut session = config.loaded();
    let issues = session.config_issues().to_vec();
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert_eq!(issues[0].file, config.file());
    assert_eq!(issues[0].line, Some(1));
    assert!(issues[0].message.contains("timeout"), "{issues:?}");

    let first = config.document("first.txt");
    session
        .dispatch("doc.open", json!({"path": first}))
        .unwrap();
    assert_eq!(hook_jobs(&mut session), []);
}

#[test]
fn config_reload_replaces_the_hooks_with_the_files_current_set() {
    let config = Config::new("reload");
    let program = config.program("on-it", "exit 0");
    config.write("config.toml", &hook("doc.opened", &program, ""));
    let mut session = config.session();
    let first = config.document("first.txt");

    config.write("config.toml", &hook("doc.closed", &program, ""));
    let reloaded = session.dispatch("config.reload", json!({})).unwrap();
    assert_eq!(reloaded["failures"], json!([]));
    session
        .dispatch("doc.open", json!({"path": first}))
        .unwrap();
    assert_eq!(hook_jobs(&mut session), [], "the doc.opened hook is gone");
    session
        .dispatch("doc.close", json!({"path": first}))
        .unwrap();
    assert_eq!(jobs_of(&mut session, "hook:doc.closed").len(), 1);
    settle(&mut session);
}

#[test]
fn the_user_file_s_hook_replaces_the_base_file_s_on_the_same_event() {
    let config = Config::new("layers");
    let base = config.program("base", "echo base");
    let user = config.program("user", "echo user");
    config.write(
        "base.toml",
        &hook("doc.opened", &base, "stdout = \"status\""),
    );
    config.write(
        "config.toml",
        &hook("doc.opened", &user, "stdout = \"status\""),
    );
    let mut session = config.session();
    let first = config.document("first.txt");
    session
        .dispatch("doc.open", json!({"path": first}))
        .unwrap();
    let started = jobs_of(&mut session, "hook:doc.opened");
    assert_eq!(started.len(), 1, "{started:?}");
    let result = session.wait_job(&started[0].0, Some(TIMEOUT)).unwrap();
    assert_eq!(result["status"], "user");
}

#[test]
fn a_job_running_before_a_hook_s_follow_up_is_not_attributed_to_it() {
    let config = Config::new("older-job");
    let hook_gate = config.dir.join("hook-gate");
    let gate = config.dir.join("gate");
    let quick = config.program("quick", "exit 0");
    let slow = config.program(
        "slow",
        &format!("while [ ! -e '{}' ]; do sleep 0.05; done", gate.display()),
    );
    // The hook's follow-up runs one command; it starts no job. The hook
    // waits, so that it is still running when the slow job starts.
    let on_finished = config.program(
        "on-finished",
        &format!(
            "while [ ! -e '{}' ]; do sleep 0.05; done\necho job.list",
            hook_gate.display()
        ),
    );
    config.write(
        "config.toml",
        &format!(
            "[commands.quick]\nrun = \"{quick}\"\n[commands.slow]\nrun = \"{slow}\"\n{}",
            hook("job.finished", &on_finished, "stdout = \"commands\"")
        ),
    );
    let mut session = config.session();

    // The quick job is 1 and its hook 2; the slow job, started while the
    // hook runs, is 3: the newest job when the hook's follow-up begins.
    let handle = session.dispatch("user.quick", json!({})).unwrap();
    session
        .wait_job(handle["job"].as_str().unwrap(), Some(TIMEOUT))
        .unwrap();
    let hooks = hook_jobs(&mut session);
    assert_eq!(hooks.len(), 1, "{hooks:?}");
    let slow_job = session.dispatch("user.slow", json!({})).unwrap()["job"]
        .as_str()
        .unwrap()
        .to_owned();
    fs::write(&hook_gate, "").unwrap();
    let result = session.wait_job(&hooks[0].0, Some(TIMEOUT)).unwrap();
    assert_eq!(result["commands"]["ran"], 1, "{result}");

    fs::write(&gate, "").unwrap();
    session.wait_job(&slow_job, Some(TIMEOUT)).unwrap();
    settle(&mut session);
    let ran = jobs_of(&mut session, "hook:job.finished");
    assert_eq!(
        ran.len(),
        2,
        "the slow job began before the follow-up, so its finish runs the hook: {ran:?}"
    );
}
