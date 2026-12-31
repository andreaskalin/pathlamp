//! `user.open_with` through the session: the rule for a file's
//! extension (`[open_with.<ext>]`, every layer, the later replacing),
//! the arguments a stub captures, the two errors, `foreground` and
//! `async` rules, and a declaration of the same name replacing the
//! shipped command. The platform's opener is the binary tests' (the
//! process's own `PATH` is not set here).

#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use pathlamp_core::config_files::{ConfigSpec, load};
use pathlamp_core::{Handoff, Opener, Session};
use pathlamp_platform::clipboard::Os;
use pathlamp_platform::spawn::runs_as_program_on;
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);

/// A foreground run ignores `SIGINT` and `SIGQUIT` and then restores
/// them, which is the process's: the tests take turns, as
/// `user_foreground.rs`'s do.
static FOREGROUND: Mutex<()> = Mutex::new(());

/// A configuration directory with fixture files and stub programs,
/// removed on drop; it holds the turn for as long as it lives.
struct Config {
    dir: PathBuf,
    _temp: tempfile::TempDir,
    _turn: MutexGuard<'static, ()>,
}

impl Config {
    fn new(name: &str) -> Config {
        let turn = FOREGROUND.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempfile::Builder::new()
            .prefix(&format!("pathlamp-open-with-{name}-"))
            .tempdir()
            .unwrap();
        let dir = temp.path().to_owned();
        fs::create_dir_all(dir.join("bin")).unwrap();
        fs::create_dir_all(dir.join("folder")).unwrap();
        Config {
            _temp: temp,
            dir: fs::canonicalize(dir).unwrap(),
            _turn: turn,
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    /// A fixture file `name` with some text; its absolute path.
    fn file(&self, name: &str) -> String {
        let path = self.path(name);
        fs::write(&path, "text\n").unwrap();
        path.display().to_string()
    }

    /// An executable stub `bin/<name>` that writes its arguments to
    /// `<name>.args`, one per line, runs `extra`, and exits with `exit`;
    /// its absolute path.
    fn stub(&self, name: &str, exit: i32, extra: &str) -> String {
        let path = self.path("bin").join(name);
        fs::write(
            &path,
            format!(
                "#!/bin/sh\nfor a in \"$@\"; do printf '%s\\n' \"$a\"; done > '{}'\n{extra}\nexit {exit}\n",
                self.path(&format!("{name}.args")).display()
            ),
        )
        .unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path.display().to_string()
    }

    /// What the stub `name` was given, or `None` when it did not run.
    fn captured(&self, name: &str) -> Option<Vec<String>> {
        fs::read_to_string(self.path(&format!("{name}.args")))
            .ok()
            .map(|text| text.lines().map(str::to_owned).collect())
    }

    fn write_config(&self, text: &str) {
        fs::write(self.path("config.toml"), text).unwrap();
    }

    /// A session over `config.toml` (`text`) whose opener is the stub
    /// `opener`, so that no test ever starts the real one.
    fn session(&self, text: &str) -> Session {
        self.write_config(text);
        let mut session = Session::with_config(
            &[],
            load(ConfigSpec {
                file: Some(self.path("config.toml")),
                ..ConfigSpec::default()
            }),
        );
        let stub = self.stub("opener", 0, "");
        session
            .state_mut::<Opener>()
            .expect("the opener slot")
            .install(vec![stub]);
        session
    }
}

/// Makes `session` decide as Windows does which files run as programs,
/// with `PATHEXT` as Windows sets it out of the box.
fn as_on_windows(session: &mut Session) {
    session
        .state_mut::<Opener>()
        .expect("the opener slot")
        .install_runs_as_program(|path| {
            let name = path.file_name()?.to_string_lossy();
            runs_as_program_on(
                Os::Windows,
                &name,
                Some(".COM;.EXE;.BAT;.CMD;.VBS;.VBE;.JS;.JSE;.WSF;.WSH;.MSC"),
            )
        });
}

/// Runs `user.open_with` with `params` and waits for its job's outcome.
fn open_with(session: &mut Session, params: Value) -> Result<Value, pathlamp_core::command::Error> {
    let handle = session.dispatch("user.open_with", params)?;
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

// The rules.

#[test]
fn the_rule_for_the_extension_runs_with_the_file_as_its_last_argument_whatever_the_case() {
    let config = Config::new("rule");
    let stub = config.stub("viewer", 0, "");
    let mut session = config.session(&format!("[open_with.png]\nrun = \"{stub} --fit\"\n"));
    assert_eq!(session.config_issues(), []);
    for name in ["a b.png", "SHOUT.PNG"] {
        let file = config.file(name);
        let result = open_with(&mut session, json!({"path": file})).unwrap();
        assert_eq!(
            result,
            json!({"exit": 0, "stdout": "", "stderr": "", "truncated": false})
        );
        assert_eq!(
            config.captured("viewer").unwrap(),
            ["--fit".to_owned(), file]
        );
        fs::remove_file(config.path("viewer.args")).unwrap();
    }
}

#[test]
fn two_rules_are_independent_and_a_changed_rule_leaves_the_other_s_invocation_alone() {
    let config = Config::new("independent");
    let pdf = config.stub("pdf", 0, "");
    let png = config.stub("png", 0, "");
    let other = config.stub("other", 0, "");
    let text = |png_run: &str| {
        format!("[open_with.pdf]\nrun = \"{pdf} -p\"\n[open_with.png]\nrun = \"{png_run}\"\n")
    };
    let mut session = config.session(&text(&format!("{png} --one")));
    let (a_pdf, a_png) = (config.file("a.pdf"), config.file("a.png"));
    open_with(&mut session, json!({"path": a_pdf})).unwrap();
    open_with(&mut session, json!({"path": a_png})).unwrap();
    assert_eq!(
        config.captured("pdf").unwrap(),
        ["-p".to_owned(), a_pdf.clone()]
    );
    assert_eq!(
        config.captured("png").unwrap(),
        ["--one".to_owned(), a_png.clone()]
    );

    config.write_config(&text(&format!("{other} --two")));
    session.dispatch("config.reload", json!({})).unwrap();
    fs::remove_file(config.path("pdf.args")).unwrap();
    open_with(&mut session, json!({"path": a_pdf})).unwrap();
    open_with(&mut session, json!({"path": a_png})).unwrap();
    assert_eq!(config.captured("pdf").unwrap(), ["-p".to_owned(), a_pdf]);
    assert_eq!(
        config.captured("other").unwrap(),
        ["--two".to_owned(), a_png]
    );
}

// The types Windows runs (P85).

#[test]
fn on_windows_a_program_type_with_no_rule_is_refused_and_nothing_opens() {
    let config = Config::new("refused");
    let mut session = config.session("");
    let called = Arc::new(Mutex::new(Vec::new()));
    let record = Arc::clone(&called);
    session
        .state_mut::<Opener>()
        .expect("the opener slot")
        .install_shell(move |path| {
            record.lock().unwrap().push(path.to_path_buf());
            Ok(())
        });
    as_on_windows(&mut session);
    for (name, ext) in [
        ("build.js", "js"),
        ("SETUP.EXE", "exe"),
        ("run.Ps1", "ps1"),
        ("a.lnk", "lnk"),
    ] {
        let file = config.file(name);
        let error = session
            .dispatch("user.open_with", json!({"path": file}))
            .unwrap_err();
        assert_eq!(error.code(), 1003, "{error:?}");
        assert_eq!(error.kind(), "open_with.executable");
        assert_eq!(
            error.message(),
            format!(
                "`.{ext}` files run as programs on Windows; add an `[open_with.{ext}]` \
                 rule to open them in a program of your choice"
            )
        );
    }
    assert_eq!(*called.lock().unwrap(), Vec::<PathBuf>::new());
    assert_eq!(config.captured("opener"), None);
}

#[test]
fn on_windows_a_rule_for_a_program_type_opens_it_as_the_rule_says() {
    let config = Config::new("ruled");
    let stub = config.stub("editor", 0, "");
    let mut session = config.session(&format!("[open_with.js]\nrun = \"{stub} --read\"\n"));
    assert_eq!(session.config_issues(), []);
    as_on_windows(&mut session);
    for name in ["build.js", "SHOUT.JS"] {
        let file = config.file(name);
        let result = open_with(&mut session, json!({"path": file})).unwrap();
        assert_eq!(
            result,
            json!({"exit": 0, "stdout": "", "stderr": "", "truncated": false})
        );
        assert_eq!(
            config.captured("editor").unwrap(),
            ["--read".to_owned(), file]
        );
        fs::remove_file(config.path("editor.args")).unwrap();
    }
    assert_eq!(config.captured("opener"), None);
}

/// Types that are not in `PATHEXT` as Windows sets it: what runs them is
/// a program installed later (Python, Git, Ruby, Perl) or Windows itself,
/// which for some contacts a server or mounts a disk image.
const RUN_BY_AN_INSTALLED_PROGRAM: &[&str] = &[
    "py",
    "pyw",
    "pyz",
    "pyc",
    "sh",
    "rb",
    "pl",
    "chm",
    "appinstaller",
    "msix",
    "diagcab",
    "library-ms",
    "searchconnector-ms",
    "search-ms",
    "website",
    "theme",
    "rdp",
    "pyzw",
    "rbw",
    "appx",
    "appxbundle",
    "msixbundle",
    "jnlp",
    "xll",
    "iso",
    "img",
    "vhd",
    "vhdx",
];

#[test]
fn on_windows_a_type_an_installed_program_runs_is_refused_with_no_rule() {
    let config = Config::new("installed");
    let mut session = config.session("");
    as_on_windows(&mut session);
    let opened: Vec<&str> = RUN_BY_AN_INSTALLED_PROGRAM
        .iter()
        .copied()
        .filter(|ext| {
            let file = config.file(&format!("tool.{ext}"));
            match open_with(&mut session, json!({"path": file})) {
                Ok(_) => true,
                Err(error) => {
                    assert_eq!(error.code(), 1003, "{error:?}");
                    assert_eq!(error.kind(), "open_with.executable");
                    // Only a rule that the configuration takes is advised.
                    assert_eq!(
                        error.message().contains(&format!("[open_with.{ext}]")),
                        !ext.contains('-'),
                        "{error:?}"
                    );
                    false
                }
            }
        })
        .collect();
    assert_eq!(opened, Vec::<&str>::new(), "these were opened");
    assert_eq!(config.captured("opener"), None);
}

#[test]
fn on_windows_a_rule_opens_a_type_an_installed_program_runs() {
    let config = Config::new("installed-ruled");
    let stub = config.stub("editor", 0, "");
    // A rule is keyed by letters and digits only, so a type with a `-`
    // in it cannot be named by one.
    let ruled: Vec<&str> = RUN_BY_AN_INSTALLED_PROGRAM
        .iter()
        .copied()
        .filter(|ext| !ext.contains('-'))
        .collect();
    let rules: String = ruled
        .iter()
        .map(|ext| format!("[open_with.{ext}]\nrun = \"{stub}\"\n"))
        .collect();
    let mut session = config.session(&rules);
    assert_eq!(session.config_issues(), []);
    as_on_windows(&mut session);
    for ext in ruled {
        let file = config.file(&format!("tool.{ext}"));
        let result = open_with(&mut session, json!({"path": file})).unwrap();
        assert_eq!(result["exit"], 0, "{result}");
        assert_eq!(config.captured("editor").unwrap(), [file]);
        fs::remove_file(config.path("editor.args")).unwrap();
    }
    assert_eq!(config.captured("opener"), None);
}

#[test]
fn on_windows_a_document_type_or_a_file_with_no_extension_opens_as_before() {
    let config = Config::new("documents");
    let mut session = config.session("");
    as_on_windows(&mut session);
    for name in ["Makefile", "notes.md"] {
        let file = config.file(name);
        open_with(&mut session, json!({"path": file})).unwrap();
        assert_eq!(config.captured("opener").unwrap(), [file]);
    }
}

#[test]
fn off_windows_a_program_type_opens_as_before() {
    let config = Config::new("unix");
    let mut session = config.session("");
    let file = config.file("build.js");
    open_with(&mut session, json!({"path": file})).unwrap();
    assert_eq!(config.captured("opener").unwrap(), [file]);
}

// The file that would be opened, not only the name typed.

/// A symbolic link `name` to the fixture file `target`, which is made;
/// the link's absolute path.
#[cfg(unix)]
fn link(config: &Config, name: &str, target: &str) -> String {
    let path = config.path(name);
    std::os::unix::fs::symlink(config.file(target), &path).unwrap();
    path.display().to_string()
}

#[cfg(unix)]
#[test]
fn on_windows_a_link_to_a_program_type_is_refused_and_nothing_opens_either_way() {
    let config = Config::new("linked");
    let mut session = config.session("");
    as_on_windows(&mut session);
    let note = link(&config, "note.txt", "x.js");
    let refused = |session: &mut Session| {
        let outcome = open_with(session, json!({"path": note}));
        let error = outcome.expect_err("a link to a script was opened");
        assert_eq!(error.code(), 1003, "{error:?}");
        assert_eq!(error.kind(), "open_with.executable");
        assert!(error.message().contains("`.js`"), "{error:?}");
    };

    refused(&mut session);
    assert_eq!(config.captured("opener"), None);

    let called = Arc::new(Mutex::new(Vec::new()));
    let record = Arc::clone(&called);
    session
        .state_mut::<Opener>()
        .expect("the opener slot")
        .install_shell(move |path| {
            record.lock().unwrap().push(path.to_path_buf());
            Ok(())
        });
    refused(&mut session);
    assert_eq!(*called.lock().unwrap(), Vec::<PathBuf>::new());
}

#[cfg(unix)]
#[test]
fn on_windows_a_link_named_as_a_program_type_is_refused_whatever_it_leads_to() {
    let config = Config::new("named-link");
    let mut session = config.session("");
    as_on_windows(&mut session);
    let script = link(&config, "x.js", "note.txt");
    let error = session
        .dispatch("user.open_with", json!({"path": script}))
        .unwrap_err();
    assert_eq!(error.code(), 1003, "{error:?}");
    assert_eq!(error.kind(), "open_with.executable");
    assert_eq!(config.captured("opener"), None);
}

#[cfg(unix)]
#[test]
fn on_windows_a_link_to_a_document_opens_and_the_opener_gets_the_path_as_given() {
    let config = Config::new("document-link");
    let mut session = config.session("");
    as_on_windows(&mut session);
    let note = link(&config, "note.txt", "other.txt");
    open_with(&mut session, json!({"path": note})).unwrap();
    assert_eq!(config.captured("opener").unwrap(), [note]);
}

#[cfg(unix)]
#[test]
fn on_windows_the_rule_for_the_typed_name_takes_a_link_to_a_program_type() {
    let config = Config::new("ruled-link");
    let stub = config.stub("editor", 0, "");
    let mut session = config.session(&format!("[open_with.txt]\nrun = \"{stub}\"\n"));
    as_on_windows(&mut session);
    let note = link(&config, "note.txt", "x.js");
    open_with(&mut session, json!({"path": note})).unwrap();
    assert_eq!(config.captured("editor").unwrap(), [note]);
    assert_eq!(config.captured("opener"), None);
}

// The errors.

#[test]
fn a_path_that_is_not_there_is_1001_and_one_that_cannot_be_read_is_1003_and_nothing_starts() {
    let config = Config::new("errors");
    let stub = config.stub("viewer", 0, "");
    let mut session = config.session(&format!("[open_with.txt]\nrun = \"{stub}\"\n"));
    let absent = config.path("absent.txt").display().to_string();
    let error = session
        .dispatch("user.open_with", json!({"path": absent}))
        .unwrap_err();
    assert_eq!(error.code(), 1001, "{error:?}");
    assert_eq!(error.kind(), "fs.not_found");

    let locked = config.file("locked.txt");
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
    if fs::File::open(&locked).is_ok() {
        // Running as a user the mode does not bind: nothing to test.
        return;
    }
    let error = session
        .dispatch("user.open_with", json!({"path": locked}))
        .unwrap_err();
    assert_eq!(error.code(), 1003, "{error:?}");
    assert_eq!(error.kind(), "fs.unreadable");
    assert_eq!(config.captured("viewer"), None);
}

#[test]
fn without_a_path_no_document_is_1001_a_directory_1003_and_a_file_document_is_opened() {
    let config = Config::new("current");
    let stub = config.stub("viewer", 0, "");
    let mut session = config.session(&format!("[open_with.txt]\nrun = \"{stub}\"\n"));
    let error = session.dispatch("user.open_with", json!({})).unwrap_err();
    assert_eq!(error.code(), 1001, "{error:?}");
    assert_eq!(error.kind(), "doc.no_current");

    session
        .dispatch(
            "doc.open",
            json!({"path": config.path("folder").display().to_string()}),
        )
        .unwrap();
    let error = session.dispatch("user.open_with", json!({})).unwrap_err();
    assert_eq!(error.code(), 1003, "{error:?}");
    assert_eq!(error.kind(), "doc.not_a_file");
    assert_eq!(config.captured("viewer"), None);

    let file = config.file("notes.txt");
    session.dispatch("doc.open", json!({"path": file})).unwrap();
    open_with(&mut session, json!({})).unwrap();
    assert_eq!(config.captured("viewer").unwrap(), [file]);
}

// The layers.

#[test]
fn the_user_file_replaces_base_and_a_reload_reads_the_new_run_and_a_bad_rule_is_an_issue() {
    let config = Config::new("layers");
    let (base, user, later) = (
        config.stub("base", 0, ""),
        config.stub("user", 0, ""),
        config.stub("later", 0, ""),
    );
    fs::write(
        config.path("base.toml"),
        format!("[open_with.pdf]\nrun = \"{base}\"\n[open_with.png]\nrun = \"{base}\"\n"),
    )
    .unwrap();
    let mut session = config.session(&format!(
        "[open_with.pdf]\nrun = \"{user}\"\n\n[open_with.PNG]\nrun = \"x\"\n\n\
         [open_with.txt]\nrun = \"{user}\"\nmode = \"sideways\"\n"
    ));
    let file = config.file("a.pdf");
    open_with(&mut session, json!({"path": file})).unwrap();
    assert!(config.captured("user").is_some());
    assert_eq!(config.captured("base"), None);

    let issues = session.config_issues();
    let user_file = config.path("config.toml");
    let lines: Vec<Option<usize>> = issues
        .iter()
        .filter(|issue| issue.file == user_file)
        .map(|issue| issue.line)
        .collect();
    assert_eq!(lines, [Some(4), Some(9)], "{issues:?}");
    assert!(
        issues.iter().all(|i| !i.message.contains("unknown option")),
        "{issues:?}"
    );

    // The png rule of base.toml holds; the bad PNG one declared nothing.
    let png = config.file("a.png");
    open_with(&mut session, json!({"path": png})).unwrap();
    assert!(config.captured("base").is_some());

    config.write_config(&format!("[open_with.pdf]\nrun = \"{later}\"\n"));
    session.dispatch("config.reload", json!({})).unwrap();
    assert_eq!(session.config_issues(), []);
    open_with(&mut session, json!({"path": file})).unwrap();
    assert!(config.captured("later").is_some());
}

// The modes.

#[test]
fn a_foreground_rule_runs_between_leave_and_enter_and_the_result_is_the_exit_status() {
    let config = Config::new("foreground");
    let stub = config.stub("viewer", 3, "");
    let mut session = config.session(&format!(
        "[open_with.html]\nrun = \"{stub} -W\"\nmode = \"foreground\"\nstdin = \"none\"\n"
    ));
    assert_eq!(session.config_issues(), []);
    let log = Arc::new(Mutex::new(Vec::new()));
    let kept = Arc::clone(&log);
    let seen = config.path("viewer.args");
    session
        .state_mut::<Handoff>()
        .expect("the handoff slot")
        .install(Some(Box::new(move |program| {
            kept.lock().unwrap().push("leave".to_owned());
            program();
            let ran = seen.exists();
            kept.lock().unwrap().push(format!("ran={ran}"));
            kept.lock().unwrap().push("enter".to_owned());
            Ok(())
        })));
    let file = config.file("index.html");
    let result = open_with(&mut session, json!({"path": file})).unwrap();
    assert_eq!(result["exit"], 3, "{result}");
    assert_eq!(*log.lock().unwrap(), ["leave", "ran=true", "enter"]);
    assert_eq!(config.captured("viewer").unwrap(), ["-W".to_owned(), file]);
}

#[test]
fn an_async_rule_returns_a_running_handle_at_once_and_is_done_after_the_stub_ends() {
    let config = Config::new("async");
    let go = config.path("go");
    let stub = config.stub(
        "viewer",
        0,
        &format!("while [ ! -e '{}' ]; do sleep 0.05; done", go.display()),
    );
    let mut session = config.session(&format!("[open_with.pdf]\nrun = \"{stub}\"\n"));
    let file = config.file("a.pdf");
    let handle = session
        .dispatch("user.open_with", json!({"path": file}))
        .unwrap();
    assert_eq!(handle["state"], "running", "{handle}");
    let job = handle["job"].as_str().unwrap().to_owned();
    let status = session.dispatch("job.status", json!({"job": job})).unwrap();
    assert_eq!(status["state"], "running", "{status}");
    fs::write(&go, "").unwrap();
    session.wait_job(&job, Some(TIMEOUT)).unwrap();
    let status = session.dispatch("job.status", json!({"job": job})).unwrap();
    assert_eq!(status["state"], "done", "{status}");
}

/// What a rule asks for needs the pipe that the others do without.
#[test]
fn guard_a_rule_that_uses_the_output_or_is_a_filter_has_it_in_its_result() {
    let config = Config::new("kept");
    let stub = config.stub("viewer", 2, "echo out; echo err >&2");
    for fields in [
        "stdout = \"status\"",
        "mode = \"filter\"\ntimeout = \"20s\"",
    ] {
        let mut session = config.session(&format!("[open_with.pdf]\nrun = \"{stub}\"\n{fields}\n"));
        let file = config.file("a.pdf");
        let result = open_with(&mut session, json!({"path": file})).unwrap();
        assert_eq!(result["stdout"], "out\n", "{fields}: {result}");
        assert_eq!(result["stderr"], "err\n", "{fields}: {result}");
    }
}

// The command itself.

#[test]
fn a_declaration_named_open_with_replaces_the_shipped_command_and_takes_no_path() {
    let config = Config::new("declared");
    let rule = config.stub("rule", 0, "");
    let declared = config.stub("declared", 0, "");
    let mut session = config.session(&format!(
        "[open_with.pdf]\nrun = \"{rule}\"\n[commands.open_with]\nrun = \"{declared} --mine\"\n"
    ));
    let entries = discovered(&mut session, "user.open_with");
    assert_eq!(entries.len(), 1, "{entries:?}");
    let description = entries[0]["description"].as_str().unwrap();
    assert!(
        description.contains("[commands.open_with]"),
        "{description}"
    );

    open_with(&mut session, json!({})).unwrap();
    assert_eq!(config.captured("declared").unwrap(), ["--mine"]);
    assert_eq!(entries[0]["params"], json!([]), "no path is accepted");
    assert_eq!(config.captured("rule"), None);

    config.write_config("");
    session.dispatch("config.reload", json!({})).unwrap();
    let entries = discovered(&mut session, "user.open_with");
    assert_eq!(entries.len(), 1, "{entries:?}");
    let description = entries[0]["description"].as_str().unwrap();
    assert!(description.contains("opener"), "{description}");
    let names: Vec<&Value> = entries[0]["params"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| &p["name"])
        .collect();
    assert_eq!(names, ["path"]);
}

#[test]
fn the_shipped_command_is_listed_once_under_user() {
    let config = Config::new("listed");
    let mut session = config.session("");
    assert_eq!(discovered(&mut session, "user.open_with").len(), 1);
    session.dispatch("config.reload", json!({})).unwrap();
    assert_eq!(discovered(&mut session, "user.open_with").len(), 1);
}

// What is opened for the check, and what the program is given.

#[test]
fn a_directory_is_passed_on_and_a_named_pipe_is_1003_at_once_without_being_opened() {
    let config = Config::new("kinds");
    let stub = config.stub("viewer", 0, "");
    let mut session = config.session(&format!("[open_with.dir]\nrun = \"{stub}\"\n"));
    fs::create_dir(config.path("folder.dir")).unwrap();
    let folder = config.path("folder.dir").display().to_string();
    let result = open_with(&mut session, json!({"path": folder.clone()})).unwrap();
    assert_eq!(result["exit"], 0, "{result}");
    assert_eq!(config.captured("viewer").unwrap(), [folder]);
    fs::remove_file(config.path("viewer.args")).unwrap();

    let fifo = config.path("pipe.dir");
    let made = std::process::Command::new("mkfifo").arg(&fifo).status();
    if !made.is_ok_and(|status| status.success()) {
        return;
    }
    // Opening a pipe for reading waits for a writer: the call must not.
    let (sender, receiver) = std::sync::mpsc::channel();
    let path = fifo.display().to_string();
    std::thread::spawn(move || {
        let error = session
            .dispatch("user.open_with", json!({"path": path}))
            .unwrap_err();
        let _ = sender.send(error);
    });
    let error = receiver
        .recv_timeout(Duration::from_secs(5))
        .expect("the call blocked on the pipe");
    assert_eq!(error.code(), 1003, "{error:?}");
    assert_eq!(error.kind(), "fs.unreadable");
    assert_eq!(config.captured("viewer"), None);
}

#[test]
fn a_relative_path_that_starts_with_a_dash_reaches_the_program_as_an_absolute_one() {
    let config = Config::new("dash");
    let stub = config.stub("viewer", 0, "");
    let mut session = config.session(&format!("[open_with.pdf]\nrun = \"{stub}\"\n"));
    // With no document the path stays as typed, taken in the working
    // directory, which is this crate's.
    let name = format!("-x-{}.pdf", std::process::id());
    let here = std::env::current_dir().unwrap().join(&name);
    fs::write(&here, "text\n").unwrap();
    let result = open_with(&mut session, json!({"path": name}));
    let _ = fs::remove_file(&here);
    result.unwrap();
    let given = config.captured("viewer").unwrap();
    assert_eq!(given.len(), 1, "{given:?}");
    assert!(std::path::Path::new(&given[0]).is_absolute(), "{given:?}");
    assert!(given[0].ends_with(&name), "{given:?}");
}

#[test]
fn a_file_with_no_rule_goes_to_the_opener_in_the_slot_with_the_path_as_its_last_argument() {
    let config = Config::new("opener");
    let mut session = config.session("");
    let file = config.file("a b.pdf");
    let result = open_with(&mut session, json!({"path": file})).unwrap();
    assert_eq!(result["exit"], 0, "{result}");
    assert_eq!(config.captured("opener").unwrap(), [file]);
}

/// An opener that starts the application and ends leaves it the output it
/// has itself.
#[test]
fn the_job_ends_with_the_opener_and_not_with_the_application_it_left_behind() {
    let config = Config::new("forks");
    let mut session = config.session("");
    let (stay, gone) = (config.path("stay"), config.path("gone"));
    fs::write(&stay, "").unwrap();
    config.stub(
        "opener",
        4,
        &format!(
            "(n=0; while [ -e '{}' ] && [ $n -lt 1200 ]; do n=$((n + 1)); sleep 0.05; done\n\
             : > '{}') &\n\
             echo out; echo err >&2",
            stay.display(),
            gone.display()
        ),
    );
    let file = config.file("a.pdf");
    let result = open_with(&mut session, json!({"path": file}));
    let left = !gone.exists();
    fs::remove_file(stay).unwrap();
    // Its last file is written before the directory is removed.
    let limit = std::time::Instant::now() + Duration::from_secs(60);
    while !gone.exists() && std::time::Instant::now() < limit {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(
        result.unwrap(),
        json!({"exit": 4, "stdout": "", "stderr": "", "truncated": false})
    );
    assert!(left, "the job waited for the application");
}

#[test]
fn a_typed_path_that_is_not_there_is_named_absolute_and_a_typed_dash_stays_a_dash() {
    let config = Config::new("typed");
    let mut session = config.session("");
    let name = format!("absent-{}.pdf", std::process::id());
    let error = session
        .dispatch("user.open_with", json!({"path": name}))
        .unwrap_err();
    assert_eq!(error.kind(), "fs.not_found", "{error:?}");
    let named = error
        .data("path")
        .and_then(Value::as_str)
        .unwrap()
        .to_owned();
    assert!(std::path::Path::new(&named).is_absolute(), "{named}");
    assert!(named.ends_with(&name), "{named}");

    // `-` is standard input, not a file in the root: it is not joined.
    let error = session
        .dispatch("user.open_with", json!({"path": "-"}))
        .unwrap_err();
    assert_eq!(error.data("path"), Some(&json!("-")), "{error:?}");
}
