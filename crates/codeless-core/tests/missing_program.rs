//! A program that is not there is reported, never silent (ext 1,
//! `missing-program-warning`): a hook or a user command whose `run`
//! program cannot be found is a configuration warning with its file and
//! line, at load and at `config.reload`, and is still registered; a
//! triggered hook whose program is missing publishes `user.finished`
//! with error 1004 once, until the next `config.reload`.

#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use codeless_core::Session;
use codeless_core::config_files::{ConfigSpec, load};
use serde_json::{Value, json};

/// A configuration directory, removed when dropped.
struct Config {
    dir: PathBuf,
}

impl Config {
    fn new(name: &str) -> Config {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "codeless-missing-{name}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Config {
            dir: fs::canonicalize(dir).unwrap(),
        }
    }

    fn file(&self) -> PathBuf {
        self.dir.join("config.toml")
    }

    fn write(&self, text: &str) {
        fs::write(self.file(), text).unwrap();
    }

    fn absent(&self) -> String {
        self.dir.join("absent").display().to_string()
    }

    /// An executable program; its path.
    fn program(&self, name: &str) -> String {
        let path = self.dir.join(name);
        fs::write(&path, "#!/bin/sh\nexit 0\n").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path.display().to_string()
    }

    fn session(&self) -> Session {
        Session::with_config(
            &[],
            load(ConfigSpec {
                file: Some(self.file()),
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

#[test]
fn a_hook_and_a_command_with_a_missing_program_each_warn_with_file_and_line_and_stay_registered() {
    let config = Config::new("warn");
    let absent = config.absent();
    config.write(&format!(
        "view.wrap = false\n\
         [commands.gone]\nrun = \"{absent}\"\n\
         [hooks.\"doc.opened\"]\nrun = \"codeless-no-such-program-anywhere\"\n"
    ));
    let mut session = config.session();
    let check = |session: &Session| {
        let issues = session.config_issues().to_vec();
        assert_eq!(issues.len(), 2, "{issues:?}");
        assert_eq!(issues[0].file, config.file());
        assert_eq!(issues[0].line, Some(2));
        assert!(issues[0].message.starts_with("warning:"), "{issues:?}");
        assert!(issues[0].message.contains("commands.gone"), "{issues:?}");
        assert!(issues[0].message.contains(&absent), "{issues:?}");
        assert_eq!(issues[1].file, config.file());
        assert_eq!(issues[1].line, Some(4));
        assert!(issues[1].message.starts_with("warning:"), "{issues:?}");
        assert!(issues[1].message.contains("doc.opened"), "{issues:?}");
        assert!(
            issues[1]
                .message
                .contains("codeless-no-such-program-anywhere"),
            "{issues:?}"
        );
    };
    check(&session);
    let error = session.dispatch("user.gone", json!({})).unwrap_err();
    assert_eq!(error.kind(), "user.program_missing", "still registered");

    let reloaded = session.dispatch("config.reload", json!({})).unwrap();
    assert_eq!(reloaded["failures"].as_array().unwrap().len(), 2);
    check(&session);
    let error = session.dispatch("user.gone", json!({})).unwrap_err();
    assert_eq!(error.kind(), "user.program_missing", "still registered");
}

#[test]
fn a_program_that_is_there_gives_no_warning() {
    let config = Config::new("there");
    let program = config.program("present");
    config.write(&format!(
        "[commands.here]\nrun = \"{program} --flag\"\n\
         [commands.bare]\nrun = \"sh -c true\"\n\
         [hooks.\"doc.opened\"]\nrun = \"{program}\"\n"
    ));
    let mut session = config.session();
    assert_eq!(session.config_issues(), []);
    session.dispatch("config.reload", json!({})).unwrap();
    assert_eq!(session.config_issues(), []);
}

#[test]
fn a_program_installed_after_the_warning_is_found_when_reloaded() {
    let config = Config::new("late");
    config.write(&format!(
        "[hooks.\"doc.opened\"]\nrun = \"{}\"\n",
        config.absent()
    ));
    let mut session = config.session();
    assert_eq!(session.config_issues().len(), 1);
    let path = config.dir.join("absent");
    fs::write(&path, "#!/bin/sh\nexit 0\n").unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    session.dispatch("config.reload", json!({})).unwrap();
    assert_eq!(session.config_issues(), []);
}

#[test]
fn the_warning_names_the_file_of_the_declaration_that_is_in_effect() {
    let config = Config::new("layers");
    let absent = config.absent();
    let base = config.dir.join("base.toml");
    fs::write(&base, format!("[commands.x]\nrun = \"{absent}-base\"\n")).unwrap();
    let program = config.program("present");
    config.write(&format!("\n[commands.x]\nrun = \"{program}\"\n"));
    let session = config.session();
    assert_eq!(
        session.config_issues(),
        [],
        "the user file's declaration replaced the base file's, which is not in effect"
    );
}

/// The `user.finished` events published so far, as data.
fn finished(events: &std::sync::mpsc::Receiver<codeless_core::command::Event>) -> Vec<Value> {
    events.try_iter().map(|event| event.data).collect()
}

#[test]
fn a_triggered_hook_with_a_missing_program_says_so_once_until_config_reload() {
    let config = Config::new("trigger");
    config.write(&format!(
        "[hooks.\"doc.opened\"]\nrun = \"{}\"\n",
        config.absent()
    ));
    let mut session = config.session();
    let events = session.registry().bus().subscribe("user.finished");
    let document = config.dir.join("a.txt");
    fs::write(&document, "text\n").unwrap();
    let path = document.display().to_string();

    session.dispatch("doc.open", json!({"path": path})).unwrap();
    let first = finished(&events);
    assert_eq!(first.len(), 1, "{first:?}");
    assert_eq!(first[0]["command"], "hook:doc.opened");
    assert_eq!(first[0]["state"], "error");
    assert_eq!(first[0]["error"]["data"]["kind"], "user.program_missing");

    session.dispatch("doc.open", json!({"path": path})).unwrap();
    assert_eq!(
        finished(&events),
        Vec::<Value>::new(),
        "not again for the same hook"
    );

    session.dispatch("config.reload", json!({})).unwrap();
    session.dispatch("doc.open", json!({"path": path})).unwrap();
    assert_eq!(finished(&events).len(), 1, "again after config.reload");
}
