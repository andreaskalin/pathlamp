//! `user.open_editor` through the session: the editor chosen from
//! `VISUAL`, `EDITOR` and `editor.command` (looked up through the
//! `EditorEnv` slot, never this process's environment), the arguments
//! the table gives it, the user's `editors.toml`, the errors, and a
//! declaration of the same name replacing the shipped command.

#![cfg(unix)]

use std::collections::HashMap;
use std::ffi::OsString;
use std::fs;
use std::os::unix::ffi::OsStringExt;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use codeless_core::config_files::{ConfigSpec, load};
use codeless_core::{EditorEnv, Session};
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);

/// A foreground run ignores `SIGINT` and `SIGQUIT` and then restores
/// them, which is the process's: the tests take turns, as
/// `user_foreground.rs`'s do.
static FOREGROUND: Mutex<()> = Mutex::new(());

/// What the `EditorEnv` lookup answers, changeable while the session
/// lives.
type Variables = Arc<Mutex<HashMap<String, OsString>>>;

/// A configuration directory with the fixture document and stub
/// editors, removed on drop; it holds the turn for as long as it lives.
struct Config {
    dir: PathBuf,
    _turn: MutexGuard<'static, ()>,
}

impl Config {
    fn new(name: &str) -> Config {
        let turn = FOREGROUND.lock().unwrap_or_else(|e| e.into_inner());
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "codeless-editor-{name}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("bin")).unwrap();
        fs::create_dir_all(dir.join("folder")).unwrap();
        let config = Config {
            dir: fs::canonicalize(dir).unwrap(),
            _turn: turn,
        };
        let text: String = (1..=60)
            .map(|n| format!("line {n:02} of the fixture document\n"))
            .collect();
        fs::write(config.document(), text).unwrap();
        config
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    /// The fixture document; its name has a space, which must reach the
    /// editor as part of one argument.
    fn document(&self) -> String {
        self.path("the notes.txt").display().to_string()
    }

    /// The file a stub writes its arguments to, one per line.
    fn capture(&self, stub: &str) -> PathBuf {
        self.path(&format!("{stub}.args"))
    }

    /// An executable stub editor `bin/<name>` that writes its arguments
    /// to [`capture`](Self::capture)`(<name>)` and exits with `exit`;
    /// its absolute path.
    fn stub(&self, name: &str, exit: i32) -> String {
        let path = self.path("bin").join(name);
        fs::write(
            &path,
            format!(
                "#!/bin/sh\nfor a in \"$@\"; do printf '%s\\n' \"$a\"; done > '{}'\nexit {exit}\n",
                self.capture(name).display()
            ),
        )
        .unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path.display().to_string()
    }

    /// What the stub `name` was given, or `None` when it did not run.
    fn captured(&self, name: &str) -> Option<Vec<String>> {
        fs::read_to_string(self.capture(name))
            .ok()
            .map(|text| text.lines().map(str::to_owned).collect())
    }

    fn write_config(&self, text: &str) {
        fs::write(self.path("config.toml"), text).unwrap();
    }

    /// A session over `config.toml` (`text`), its `EditorEnv` lookup
    /// answering from `variables`.
    fn session(&self, text: &str, variables: &Variables) -> Session {
        self.write_config(text);
        let mut session = Session::with_config(
            &[],
            load(ConfigSpec {
                file: Some(self.path("config.toml")),
                ..ConfigSpec::default()
            }),
        );
        let lookup = Arc::clone(variables);
        session
            .state_mut::<EditorEnv>()
            .expect("the editor environment slot")
            .install(Box::new(move |name| {
                lookup.lock().unwrap().get(name).cloned()
            }));
        session
    }

    /// A session with the fixture current at line 42, column 7.
    fn session_at_42_7(&self, text: &str, variables: &Variables) -> Session {
        let mut session = self.session(text, variables);
        session
            .dispatch(
                "nav.goto",
                json!({"path": self.document(), "line": 42, "col": 7}),
            )
            .unwrap();
        session
    }
}

impl Drop for Config {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn variables(pairs: &[(&str, &str)]) -> Variables {
    Arc::new(Mutex::new(
        pairs
            .iter()
            .map(|(name, value)| ((*name).to_owned(), OsString::from(value)))
            .collect(),
    ))
}

/// Runs `user.open_editor` and waits for its job's outcome.
fn open_editor(session: &mut Session) -> Result<Value, codeless_core::command::Error> {
    let handle = session.dispatch("user.open_editor", json!({}))?;
    let job = handle["job"]
        .as_str()
        .unwrap_or_else(|| panic!("{handle}"))
        .to_owned();
    session.wait_job(&job, Some(TIMEOUT))
}

/// The `rpc.discover` entries named `name`.
fn discovered(session: &mut Session, name: &str) -> Vec<Value> {
    session.dispatch("rpc.discover", json!({})).unwrap()["methods"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| m["name"] == name)
        .cloned()
        .collect()
}

// The editor and its arguments.

#[test]
fn editor_from_the_lookup_runs_with_the_line_and_the_file_and_the_job_has_its_exit() {
    let config = Config::new("editor");
    let stub = config.stub("editor", 0);
    let mut session = config.session_at_42_7("", &variables(&[("EDITOR", &stub)]));
    let result = open_editor(&mut session).unwrap();
    assert_eq!(
        result,
        json!({"exit": 0, "stdout": "", "stderr": "", "truncated": false})
    );
    assert_eq!(
        config.captured("editor").unwrap(),
        ["+42".to_owned(), config.document()]
    );
}

#[test]
fn visual_wins_over_editor() {
    let config = Config::new("visual");
    let editor = config.stub("editor", 0);
    let visual = config.stub("visual", 0);
    let mut session =
        config.session_at_42_7("", &variables(&[("EDITOR", &editor), ("VISUAL", &visual)]));
    assert_eq!(open_editor(&mut session).unwrap()["exit"], 0);
    assert_eq!(
        config.captured("visual").unwrap(),
        ["+42".to_owned(), config.document()]
    );
    assert_eq!(config.captured("editor"), None);
}

#[test]
fn a_visual_that_is_empty_or_not_utf8_counts_as_unset() {
    let config = Config::new("unset");
    let editor = config.stub("editor", 0);
    for visual in [OsString::from("  "), OsString::from_vec(vec![b'v', 0xff])] {
        let lookup = variables(&[("EDITOR", &editor)]);
        lookup.lock().unwrap().insert("VISUAL".to_owned(), visual);
        let mut session = config.session_at_42_7("", &lookup);
        assert_eq!(open_editor(&mut session).unwrap()["exit"], 0);
        assert!(config.captured("editor").is_some());
        fs::remove_file(config.capture("editor")).unwrap();
    }
}

#[test]
fn with_neither_set_the_option_s_editor_runs_in_its_own_form() {
    let config = Config::new("option");
    let hx = config.stub("hx", 0);
    let mut session =
        config.session_at_42_7(&format!("[editor]\ncommand = \"{hx}\"\n"), &variables(&[]));
    assert_eq!(open_editor(&mut session).unwrap()["exit"], 0);
    assert_eq!(
        config.captured("hx").unwrap(),
        [format!("{}:42:7", config.document())]
    );
}

#[test]
fn an_editor_that_fails_is_a_finished_job_with_its_exit_code() {
    let config = Config::new("fails");
    let stub = config.stub("editor", 3);
    let mut session = config.session_at_42_7("", &variables(&[("EDITOR", &stub)]));
    assert_eq!(
        open_editor(&mut session).unwrap(),
        json!({"exit": 3, "stdout": "", "stderr": "", "truncated": false})
    );
}

#[test]
fn an_editor_that_is_not_there_is_1004_program_missing() {
    let config = Config::new("missing");
    let absent = config.path("bin").join("nothing").display().to_string();
    let mut session = config.session_at_42_7("", &variables(&[("EDITOR", &absent)]));
    let error = session.dispatch("user.open_editor", json!({})).unwrap_err();
    assert_eq!(error.code(), 1004, "{error:?}");
    assert_eq!(error.kind(), "user.program_missing");
}

// The errors.

#[test]
fn with_nothing_set_it_is_1004_editor_none_and_nothing_starts() {
    let config = Config::new("none");
    config.stub("editor", 0);
    let mut session = config.session_at_42_7("", &variables(&[]));
    let error = session.dispatch("user.open_editor", json!({})).unwrap_err();
    assert_eq!(error.code(), 1004, "{error:?}");
    assert_eq!(error.kind(), "editor.none");
    for name in ["VISUAL", "EDITOR", "editor.command", "editor", "vi"] {
        assert!(error.message().contains(name), "{}", error.message());
    }
    assert_eq!(config.captured("editor"), None);
}

#[test]
fn with_no_document_it_is_1001_and_with_a_directory_1003_and_nothing_starts() {
    let config = Config::new("nodoc");
    let stub = config.stub("editor", 0);
    let lookup = variables(&[("EDITOR", &stub)]);
    let mut session = config.session("", &lookup);
    let error = session.dispatch("user.open_editor", json!({})).unwrap_err();
    assert_eq!(error.code(), 1001, "{error:?}");
    assert_eq!(error.kind(), "doc.no_current");

    session
        .dispatch(
            "doc.open",
            json!({"path": config.path("folder").display().to_string()}),
        )
        .unwrap();
    let error = session.dispatch("user.open_editor", json!({})).unwrap_err();
    assert_eq!(error.code(), 1003, "{error:?}");
    assert_eq!(error.kind(), "doc.not_a_file");
    assert_eq!(config.captured("editor"), None);
}

// The platform's default editor, found on `PATH` (looked up through the
// same slot, so a test gives it a fake one).

#[test]
fn with_nothing_set_an_editor_on_path_runs_with_plus_line() {
    let config = Config::new("fallback-editor");
    config.stub("editor", 0);
    config.stub("vi", 0);
    let path = config.path("bin").display().to_string();
    let mut session = config.session_at_42_7("", &variables(&[("PATH", &path)]));
    assert_eq!(open_editor(&mut session).unwrap()["exit"], 0);
    assert_eq!(
        config.captured("editor").unwrap(),
        ["+42".to_owned(), config.document()]
    );
    assert_eq!(config.captured("vi"), None);
}

#[test]
fn without_editor_but_with_vi_it_runs_vi_in_vi_s_form() {
    let config = Config::new("fallback-vi");
    config.stub("vi", 0);
    let path = config.path("bin").display().to_string();
    let mut session = config.session_at_42_7("", &variables(&[("PATH", &path)]));
    assert_eq!(open_editor(&mut session).unwrap()["exit"], 0);
    assert_eq!(
        config.captured("vi").unwrap(),
        ["+call cursor(42,7)".to_owned(), config.document()]
    );
}

#[test]
fn a_named_editor_wins_over_the_default_and_none_on_path_is_editor_none() {
    let config = Config::new("fallback-order");
    config.stub("editor", 0);
    let hx = config.stub("hx", 0);
    let path = config.path("bin").display().to_string();
    let mut session = config.session_at_42_7("", &variables(&[("PATH", &path), ("EDITOR", &hx)]));
    open_editor(&mut session).unwrap();
    assert!(config.captured("hx").is_some());
    assert_eq!(config.captured("editor"), None);

    let empty = config.path("folder").display().to_string();
    let mut session = config.session_at_42_7("", &variables(&[("PATH", &empty)]));
    let error = session.dispatch("user.open_editor", json!({})).unwrap_err();
    assert_eq!(error.kind(), "editor.none", "{error:?}");
}

#[test]
fn the_description_says_the_editor_has_exited_and_the_job_is_settled() {
    let config = Config::new("describe");
    let stub = config.stub("editor", 0);
    let mut session = config.session_at_42_7("", &variables(&[("EDITOR", &stub)]));
    let entries = discovered(&mut session, "user.open_editor");
    let description = entries[0]["description"].as_str().unwrap();
    for words in ["has exited", "`job.wait`", "`running`"] {
        assert!(description.contains(words), "{words}: {description}");
    }
    // What it states: the editor has run when the call answers, the
    // handle says `running`, and the job is done once its worker has
    // posted the outcome that is already settled.
    let handle = session.dispatch("user.open_editor", json!({})).unwrap();
    assert!(config.captured("editor").is_some());
    assert_eq!(handle["state"], "running", "{handle}");
    let result = session
        .wait_job(
            handle["job"].as_str().unwrap(),
            Some(Duration::from_secs(1)),
        )
        .unwrap();
    assert_eq!(result["exit"], 0);
    let status = session
        .dispatch("job.status", json!({"job": handle["job"]}))
        .unwrap();
    assert_eq!(status["state"], "done", "{status}");
}

// The user's table.

#[test]
fn the_user_s_editors_file_positions_the_editor_and_is_read_again_on_reload() {
    let config = Config::new("table");
    let vim = config.stub("vim", 0);
    let table = config.path("editors.toml");
    fs::write(
        &table,
        "[[editor]]\nnames = [\"vim\"]\nargs = [\"{file}\", \"--at={line}.{col}\"]\n",
    )
    .unwrap();
    let mut session = config.session_at_42_7("", &variables(&[("EDITOR", &vim)]));
    assert!(
        session.config_issues().is_empty(),
        "{:?}",
        session.config_issues()
    );
    open_editor(&mut session).unwrap();
    assert_eq!(
        config.captured("vim").unwrap(),
        [config.document(), "--at=42.7".to_owned()]
    );

    fs::write(
        &table,
        "[[editor]]\nnames = [\"vim\"]\nargs = [\"-l{line}\", \"{file}\"]\n",
    )
    .unwrap();
    session.dispatch("config.reload", json!({})).unwrap();
    open_editor(&mut session).unwrap();
    assert_eq!(
        config.captured("vim").unwrap(),
        ["-l42".to_owned(), config.document()]
    );

    fs::write(
        &table,
        "[[editor]]\nnames = [\"vim\"]\n\nargs = [\"{file}\"\n",
    )
    .unwrap();
    session.dispatch("config.reload", json!({})).unwrap();
    let issue = session
        .config_issues()
        .iter()
        .find(|issue| issue.file == table)
        .unwrap_or_else(|| panic!("{:?}", session.config_issues()))
        .clone();
    assert!(issue.line.is_some(), "{issue:?}");
    open_editor(&mut session).unwrap();
    assert_eq!(
        config.captured("vim").unwrap(),
        ["+call cursor(42,7)".to_owned(), config.document()]
    );
}

#[test]
fn an_entry_without_args_is_an_issue_with_the_file_and_line_at_start() {
    let config = Config::new("noargs");
    let table = config.path("editors.toml");
    fs::write(&table, "\n[[editor]]\nnames = [\"vim\"]\n").unwrap();
    let session = config.session("", &variables(&[]));
    let issue = session
        .config_issues()
        .iter()
        .find(|issue| issue.file == table)
        .unwrap_or_else(|| panic!("{:?}", session.config_issues()));
    assert_eq!(issue.line, Some(2), "{issue:?}");
}

// A declaration of the same name.

#[test]
fn a_declaration_named_open_editor_replaces_the_shipped_command_until_it_is_removed() {
    let config = Config::new("declared");
    let editor = config.stub("editor", 0);
    let declared = config.stub("declared", 0);
    let lookup = variables(&[("EDITOR", &editor)]);
    let mut session = config.session_at_42_7(
        &format!("[commands.open_editor]\nrun = \"{declared} --mine\"\nmode = \"foreground\"\n"),
        &lookup,
    );
    assert_eq!(open_editor(&mut session).unwrap()["exit"], 0);
    assert_eq!(config.captured("declared").unwrap(), ["--mine"]);
    assert_eq!(config.captured("editor"), None);
    let entries = discovered(&mut session, "user.open_editor");
    assert_eq!(entries.len(), 1, "{entries:?}");
    let description = entries[0]["description"].as_str().unwrap();
    assert!(
        description.contains("[commands.open_editor]"),
        "{description}"
    );

    lookup.lock().unwrap().clear();
    config.write_config("");
    session.dispatch("config.reload", json!({})).unwrap();
    let error = session.dispatch("user.open_editor", json!({})).unwrap_err();
    assert_eq!(error.kind(), "editor.none", "{error:?}");
    let entries = discovered(&mut session, "user.open_editor");
    assert_eq!(entries.len(), 1, "{entries:?}");
    let description = entries[0]["description"].as_str().unwrap();
    assert!(description.contains("VISUAL"), "{description}");
}

#[test]
fn the_shipped_command_is_listed_once_under_user() {
    let config = Config::new("listed");
    let mut session = config.session("", &variables(&[]));
    let entries = discovered(&mut session, "user.open_editor");
    assert_eq!(entries.len(), 1, "{entries:?}");
    session.dispatch("config.reload", json!({})).unwrap();
    assert_eq!(discovered(&mut session, "user.open_editor").len(), 1);
}

#[test]
fn an_editors_file_that_cannot_be_read_is_an_issue_without_a_line_and_the_shipped_table_stays() {
    let config = Config::new("unreadable");
    let table = config.path("editors.toml");
    // A directory in the file's place: it exists, and reading it fails
    // with something other than "not found".
    fs::create_dir(&table).unwrap();
    let session = config.session("", &variables(&[]));
    let issue = session
        .config_issues()
        .iter()
        .find(|issue| issue.file == table)
        .unwrap_or_else(|| panic!("{:?}", session.config_issues()));
    assert_eq!(issue.line, None, "{issue:?}");
    assert!(!issue.message.is_empty(), "{issue:?}");
}

#[test]
fn no_editors_file_is_no_issue() {
    let config = Config::new("absent-table");
    let session = config.session("", &variables(&[]));
    assert!(
        session
            .config_issues()
            .iter()
            .all(|issue| issue.file != config.path("editors.toml")),
        "{:?}",
        session.config_issues()
    );
}
