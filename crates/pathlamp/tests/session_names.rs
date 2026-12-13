//! Session names as a black box: the default made from the project
//! folder, `NAME-2` when it is taken, `session.rename` on a running
//! session, every exit removing the socket under its new name, and
//! `session.list` saying what each session shows. The real binary, its
//! socket in a private runtime directory.

#![cfg(unix)]

mod common;

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

use pathlamp_platform::ipc::{Listener, Stream};
use pathlamp_platform::signals::{self, Signal};
use pathlamp_ptytest::{Harness, Options, Size};
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);
const SIZE: Size = Size { cols: 80, rows: 24 };
const FOLDER: &str = "my project";
/// How long `user.hold` holds a session's main loop: two seconds and
/// more, so that a `pathlamp ctl session.list` spawned under load still
/// runs while it is held.
const HOLD: Duration = Duration::from_secs(4);

fn pathlamp() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_pathlamp"))
}

fn until<T>(what: &str, mut condition: impl FnMut() -> Option<T>) -> T {
    let give_up = Instant::now() + TIMEOUT;
    loop {
        if let Some(found) = condition() {
            return found;
        }
        assert!(Instant::now() < give_up, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// A private directory: the runtime directory (`run`), a configuration
/// (`config.toml`) and the project folder `my project` (a git work
/// tree with a `README.md`).
struct Rig {
    root: PathBuf,
    _dir: tempfile::TempDir,
}

impl Rig {
    fn new() -> Rig {
        let dir = tempfile::Builder::new().prefix("cl-sn-").tempdir().unwrap();
        let root = fs::canonicalize(dir.path()).unwrap();
        fs::create_dir_all(root.join("run")).unwrap();
        fs::create_dir_all(root.join(FOLDER).join(".git")).unwrap();
        fs::write(root.join(FOLDER).join("README.md"), "# Read me\n").unwrap();
        fs::write(root.join(FOLDER).join("NOTES.md"), "# Notes\n").unwrap();
        fs::write(root.join("config.toml"), "").unwrap();
        Rig { root, _dir: dir }
    }

    fn project(&self) -> PathBuf {
        self.root.join(FOLDER)
    }

    fn file(&self, name: &str) -> PathBuf {
        self.project().join(name)
    }

    fn sockets(&self) -> PathBuf {
        self.root.join("run").join("pathlamp")
    }

    fn socket(&self, name: &str) -> PathBuf {
        self.sockets().join(format!("{name}.sock"))
    }

    /// The names of the socket files in the runtime directory, sorted.
    fn socket_files(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(self.sockets())
            .map(|dir| {
                dir.filter_map(Result::ok)
                    .filter_map(|e| e.file_name().into_string().ok())
                    .filter(|name| name.ends_with(".sock"))
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        names
    }

    /// The names of the sessions' lock files in the runtime directory,
    /// sorted: every `NAME.lock`, not the directory's own `.lock`.
    fn lock_files(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(self.sockets())
            .map(|dir| {
                dir.filter_map(Result::ok)
                    .filter_map(|e| e.file_name().into_string().ok())
                    .filter(|name| name.ends_with(".lock") && name != ".lock")
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        names
    }

    /// Declares the user command `user.env`, which prints the session's
    /// name and socket and whether that socket exists, and `user.hold`,
    /// which holds the main loop for [`HOLD`] once `held` exists.
    fn declare_commands(&self) {
        let env = self.root.join("env.sh");
        fs::write(
            &env,
            "#!/bin/sh\nif [ -S \"$PATHLAMP_SOCKET\" ]; then e=exists; else e=missing; fi\n\
             printf '%s|%s|%s' \"$PATHLAMP_SESSION\" \"$PATHLAMP_SOCKET\" \"$e\"\n",
        )
        .unwrap();
        let hold = self.root.join("hold.sh");
        fs::write(
            &hold,
            format!(
                "#!/bin/sh\ntouch '{}'\nexec sleep {}\n",
                self.root.join("held").display(),
                HOLD.as_secs()
            ),
        )
        .unwrap();
        for program in [&env, &hold] {
            fs::set_permissions(program, fs::Permissions::from_mode(0o755)).unwrap();
        }
        fs::write(
            self.root.join("config.toml"),
            format!(
                "[commands.env]\nrun = \"{}\"\nstdin = \"none\"\n\n\
                 [commands.hold]\nrun = \"{}\"\nmode = \"foreground\"\n",
                env.display(),
                hold.display()
            ),
        )
        .unwrap();
    }

    /// `pathlamp ARGS` with this configuration and runtime directory,
    /// in `dir`.
    fn command(&self, dir: &Path, args: &[&str]) -> Command {
        let mut command = common::pathlamp();
        command
            .arg("--config")
            .arg(self.root.join("config.toml"))
            .args(args)
            .env("XDG_RUNTIME_DIR", self.root.join("run"))
            .env_remove("PATHLAMP_SOCKET")
            .env_remove("PATHLAMP_SESSION")
            .env_remove("PATHLAMP_ROOT")
            .current_dir(dir);
        command
    }

    /// `serve --headless` in `dir` with `args` after `--size`; once it
    /// accepts as `expected`.
    fn serve_in(&self, dir: &Path, args: &[&str], expected: &str) -> Served {
        let mut all = vec!["serve", "--headless", "--size", "80x24"];
        all.extend_from_slice(args);
        let child = self
            .command(dir, &all)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut served = Served(child);
        let socket = self.socket(expected);
        until(&format!("the session {expected}"), || {
            assert!(
                served.0.try_wait().unwrap().is_none(),
                "the server exited early"
            );
            Stream::connect(&socket).ok()
        });
        served
    }

    /// `serve --headless` in the project folder, named by default.
    fn serve(&self, expected: &str) -> Served {
        self.serve_in(&self.project(), &[], expected)
    }

    /// `pathlamp ctl ARGS`.
    fn ctl(&self, args: &[&str]) -> Output {
        common::pathlamp()
            .arg("ctl")
            .args(args)
            .env("XDG_RUNTIME_DIR", self.root.join("run"))
            .env_remove("PATHLAMP_SOCKET")
            .output()
            .unwrap()
    }

    /// `pathlamp ctl --session NAME ARGS`, which must succeed; its result.
    fn ask(&self, name: &str, args: &[&str]) -> Value {
        let mut all = vec!["--session", name];
        all.extend_from_slice(args);
        let output = self.ctl(&all);
        assert_eq!(
            output.status.code(),
            Some(0),
            "{name} {args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice(&output.stdout).unwrap()
    }

    /// `pathlamp ctl --session NAME ARGS`, which must fail with status
    /// 1; its error object.
    fn refused(&self, name: &str, args: &[&str]) -> Value {
        let mut all = vec!["--session", name];
        all.extend_from_slice(args);
        let output = self.ctl(&all);
        assert_eq!(
            output.status.code(),
            Some(1),
            "{name} {args:?}: {}",
            String::from_utf8_lossy(&output.stdout)
        );
        serde_json::from_slice(&output.stderr).unwrap()
    }

    /// The viewer on `file`, started in `dir`, once its first frame is up.
    fn view(&self, dir: &Path, file: &Path) -> Harness {
        let line = format!(
            "cd '{dir}' && XDG_RUNTIME_DIR='{run}' exec env -u PATHLAMP_SOCKET -u PATHLAMP_SESSION \
             -u PATHLAMP_ROOT '{bin}' --no-query --config '{config}' '{file}'",
            dir = dir.display(),
            run = self.root.join("run").display(),
            bin = pathlamp().display(),
            config = self.root.join("config.toml").display(),
            file = file.display(),
        );
        let options = Options {
            no_query: false,
            ..Options::default()
        };
        let harness = Harness::spawn(Path::new("/bin/sh"), &["-c", &line], SIZE, options).unwrap();
        harness
            .wait_for(|s| s.contains("Read me"), TIMEOUT)
            .unwrap();
        harness
    }
}

/// A running `serve --headless`, killed on drop.
struct Served(Child);

impl Served {
    fn close(mut self, rig: &Rig, name: &str) {
        rig.ask(name, &["session.close"]);
        let status = until("the server to exit", || self.0.try_wait().unwrap());
        assert!(status.success(), "{status:?}");
    }
}

impl Drop for Served {
    fn drop(&mut self) {
        if self.0.try_wait().unwrap().is_none() {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

/// A raw JSON-RPC connection.
struct Connection {
    reader: BufReader<Stream>,
    writer: Stream,
}

impl Connection {
    fn open(socket: &Path) -> Connection {
        let stream = Stream::connect(socket).unwrap();
        Connection {
            reader: BufReader::new(stream.try_clone().unwrap()),
            writer: stream,
        }
    }

    fn call(&mut self, method: &str, params: Value) -> Value {
        let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
        writeln!(self.writer, "{request}").unwrap();
        self.writer.flush().unwrap();
        let mut line = String::new();
        self.reader.read_line(&mut line).unwrap();
        let response: Value = serde_json::from_str(&line).unwrap();
        assert!(response.get("error").is_none(), "{method}: {response}");
        response["result"].clone()
    }
}

// The default name.

#[test]
fn a_viewer_started_in_a_project_folder_is_named_after_it() {
    let rig = Rig::new();
    let harness = rig.view(&rig.project(), &rig.file("README.md"));
    let socket = rig.socket("my-project");
    until("the socket", || Stream::connect(&socket).ok());
    assert_eq!(
        rig.ask("my-project", &["session.info"])["name"],
        "my-project"
    );
    harness.send_keys("q").unwrap();
    harness.wait_exit(TIMEOUT).unwrap();
}

#[test]
fn a_viewer_is_named_after_the_project_of_its_file_not_the_working_directory() {
    let rig = Rig::new();
    let elsewhere = rig.root.join("else where");
    fs::create_dir_all(&elsewhere).unwrap();
    let harness = rig.view(&elsewhere, &rig.file("README.md"));
    let socket = rig.socket("my-project");
    until("the socket", || Stream::connect(&socket).ok());
    assert_eq!(rig.socket_files(), ["my-project.sock"]);
    harness.send_keys("q").unwrap();
    harness.wait_exit(TIMEOUT).unwrap();
}

#[test]
fn serve_names_the_second_session_name_2_and_a_freed_name_is_used_again() {
    let rig = Rig::new();
    let first = rig.serve("my-project");
    let _second = rig.serve("my-project-2");
    assert_eq!(
        rig.ask("my-project-2", &["session.info"])["name"],
        "my-project-2"
    );
    assert_eq!(
        rig.ask("my-project", &["session.info"])["name"],
        "my-project"
    );
    first.close(&rig, "my-project");
    let _third = rig.serve("my-project");
    assert_eq!(
        rig.ask("my-project", &["session.info"])["name"],
        "my-project"
    );
    assert_eq!(rig.socket_files(), ["my-project-2.sock", "my-project.sock"]);
}

#[test]
fn twenty_sessions_started_at_once_in_one_folder_have_twenty_names() {
    let rig = Rig::new();
    let children: Vec<Served> = (0..20)
        .map(|_| {
            Served(
                rig.command(&rig.project(), &["serve", "--headless", "--size", "80x24"])
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
                    .unwrap(),
            )
        })
        .collect();
    let names = until("twenty sockets", || {
        let names = rig.socket_files();
        (names.len() == 20).then_some(names)
    });
    for file in &names {
        let name = file.strip_suffix(".sock").unwrap();
        let socket = rig.socket(name);
        until("the session to accept", || Stream::connect(&socket).ok());
        assert_eq!(rig.ask(name, &["session.info"])["name"], name);
    }
    assert!(names.contains(&"my-project.sock".to_owned()), "{names:?}");
    assert!(
        names.contains(&"my-project-20.sock".to_owned()),
        "{names:?}"
    );
    drop(children);
}

#[test]
fn a_session_name_given_and_taken_fails_and_names_no_other_session() {
    let rig = Rig::new();
    let _review = rig.serve_in(&rig.project(), &["--session", "review"], "review");
    let output = rig
        .command(
            &rig.project(),
            &[
                "serve",
                "--headless",
                "--size",
                "80x24",
                "--session",
                "review",
            ],
        )
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_ne!(output.status.code(), Some(0));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("already running"), "{stderr}");
    assert!(!stderr.contains("review-2"), "{stderr}");
    assert_eq!(rig.socket_files(), ["review.sock"]);
}

/// A session whose socket refuses connections, as a suspended viewer's
/// with a full accept queue does on macOS: a listener that holds its
/// lock file, `my-project.lock`, its socket file replaced by one nobody
/// listens at. A new session neither takes its name by default nor
/// when asked for it.
#[test]
fn a_session_whose_socket_refuses_but_whose_lock_file_is_held_keeps_its_name() {
    let rig = Rig::new();
    fs::create_dir_all(rig.sockets()).unwrap();
    fs::set_permissions(rig.sockets(), fs::Permissions::from_mode(0o700)).unwrap();
    let socket = rig.socket("my-project");
    let suspended = Listener::bind(&socket).unwrap();
    fs::remove_file(&socket).unwrap();
    drop(UnixListener::bind(&socket).unwrap());

    let _second = rig.serve("my-project-2");
    let mut asking = Served(
        rig.command(
            &rig.project(),
            &[
                "serve",
                "--headless",
                "--size",
                "80x24",
                "--session",
                "my-project",
            ],
        )
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap(),
    );
    let status = until("the refused server to exit", || {
        asking.0.try_wait().unwrap()
    });
    assert_ne!(status.code(), Some(0));
    let mut stderr = String::new();
    std::io::Read::read_to_string(&mut asking.0.stderr.take().unwrap(), &mut stderr).unwrap();
    assert!(stderr.contains("already running"), "{stderr}");
    assert!(socket.exists(), "the refusing socket is left alone");
    drop(suspended);
}

// Renaming.

#[test]
fn a_rename_moves_the_session_to_the_new_name_and_keeps_the_connection() {
    let rig = Rig::new();
    rig.declare_commands();
    let _served = rig.serve("my-project");
    let mut connection = Connection::open(&rig.socket("my-project"));
    let renamed = connection.call("session.rename", json!({"name": "review"}));
    assert_eq!(
        renamed,
        json!({"name": "review", "socket": rig.socket("review").to_string_lossy()})
    );
    assert_eq!(connection.call("rpc.ping", json!({})), json!({}));
    assert_eq!(rig.ask("review", &["session.info"])["name"], "review");
    assert_eq!(
        rig.ctl(&["--session", "my-project", "session.info"])
            .status
            .code(),
        Some(3)
    );
    assert_eq!(rig.socket_files(), ["review.sock"]);

    let ran = rig.ask("review", &["--wait", "user.env"]);
    assert_eq!(
        ran["stdout"],
        format!("review|{}|exists", rig.socket("review").display())
    );
}

#[test]
fn a_rename_to_a_running_session_is_1003_and_both_keep_their_names() {
    let rig = Rig::new();
    let _mine = rig.serve("my-project");
    let _other = rig.serve_in(&rig.project(), &["--session", "other"], "other");
    let error = rig.refused("my-project", &["session.rename", "name=other"]);
    assert_eq!(error["code"], 1003, "{error}");
    assert_eq!(error["data"]["kind"], "session.name_taken", "{error}");
    assert_eq!(
        rig.ask("my-project", &["session.info"])["name"],
        "my-project"
    );
    assert_eq!(rig.ask("other", &["session.info"])["name"], "other");
}

#[test]
fn a_rename_to_a_name_whose_socket_path_holds_a_stray_file_is_1003() {
    let rig = Rig::new();
    let _mine = rig.serve("my-project");
    fs::write(rig.socket("stray"), "keep").unwrap();
    let error = rig.refused("my-project", &["session.rename", "name=stray"]);
    assert_eq!(error["code"], 1003, "{error}");
    assert_eq!(error["data"]["kind"], "session.name_taken", "{error}");
    assert_eq!(fs::read_to_string(rig.socket("stray")).unwrap(), "keep");
    assert_eq!(
        rig.ask("my-project", &["session.info"])["name"],
        "my-project"
    );
}

#[test]
fn a_rename_to_a_name_that_is_not_a_plain_file_name_is_1001_and_the_own_name_changes_nothing() {
    let rig = Rig::new();
    let _mine = rig.serve("my-project");
    for name in ["name=a/b", "name=..", "name="] {
        let error = rig.refused("my-project", &["session.rename", name]);
        assert_eq!(error["code"], 1001, "{name}: {error}");
    }
    let same = rig.ask("my-project", &["session.rename", "name=my-project"]);
    assert_eq!(
        same,
        json!({"name": "my-project", "socket": rig.socket("my-project").to_string_lossy()})
    );
    assert_eq!(rig.socket_files(), ["my-project.sock"]);
}

#[test]
fn a_rename_without_a_socket_is_1004() {
    let rig = Rig::new();
    let output = rig
        .command(&rig.project(), &["run", "session.rename", "name=x"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let error: Value = serde_json::from_slice(&output.stderr).unwrap();
    assert_eq!(error["code"], 1004, "{error}");
}

// Exits after a rename.

/// A viewer in the project folder renamed to `renamed`.
fn renamed_viewer(rig: &Rig) -> Harness {
    let harness = rig.view(&rig.project(), &rig.file("README.md"));
    let socket = rig.socket("my-project");
    until("the socket", || Stream::connect(&socket).ok());
    rig.ask("my-project", &["session.rename", "name=renamed"]);
    assert_eq!(rig.socket_files(), ["renamed.sock"]);
    assert_eq!(rig.lock_files(), ["renamed.lock"]);
    harness
}

#[test]
fn quitting_a_renamed_viewer_removes_its_socket_and_leaves_one_bound_since_under_the_old_name() {
    let rig = Rig::new();
    let harness = renamed_viewer(&rig);
    let _since = rig.serve_in(&rig.project(), &["--session", "my-project"], "my-project");
    harness.send_keys("q").unwrap();
    assert_eq!(harness.wait_exit(TIMEOUT).unwrap().exit_code(), 0);
    assert_eq!(rig.socket_files(), ["my-project.sock"]);
    assert_eq!(rig.lock_files(), ["my-project.lock"]);
    assert_eq!(
        rig.ask("my-project", &["session.info"])["name"],
        "my-project"
    );
}

#[test]
fn session_close_on_a_renamed_session_removes_its_socket() {
    let rig = Rig::new();
    let served = rig.serve("my-project");
    rig.ask("my-project", &["session.rename", "name=renamed"]);
    assert_eq!(rig.lock_files(), ["renamed.lock"]);
    served.close(&rig, "renamed");
    assert!(rig.socket_files().is_empty(), "{:?}", rig.socket_files());
    assert!(rig.lock_files().is_empty(), "{:?}", rig.lock_files());
}

#[test]
fn sigterm_on_a_renamed_viewer_removes_its_socket() {
    let rig = Rig::new();
    let harness = renamed_viewer(&rig);
    harness.signal(Signal::Term).unwrap();
    harness.wait_exit(TIMEOUT).unwrap();
    assert!(rig.socket_files().is_empty(), "{:?}", rig.socket_files());
    assert!(rig.lock_files().is_empty(), "{:?}", rig.lock_files());
}

#[test]
fn sighup_on_a_renamed_viewer_removes_its_socket() {
    let rig = Rig::new();
    let harness = renamed_viewer(&rig);
    harness.signal(Signal::Hup).unwrap();
    harness.wait_exit(TIMEOUT).unwrap();
    assert!(rig.socket_files().is_empty(), "{:?}", rig.socket_files());
    assert!(rig.lock_files().is_empty(), "{:?}", rig.lock_files());
}

#[test]
fn sigterm_on_a_renamed_headless_session_removes_its_socket() {
    let rig = Rig::new();
    let mut served = rig.serve("my-project");
    rig.ask("my-project", &["session.rename", "name=renamed"]);
    assert_eq!(rig.lock_files(), ["renamed.lock"]);
    signals::send(served.0.id(), Signal::Term).unwrap();
    until("the server to exit", || served.0.try_wait().unwrap());
    assert!(rig.socket_files().is_empty(), "{:?}", rig.socket_files());
    assert!(rig.lock_files().is_empty(), "{:?}", rig.lock_files());
}

// What session.info and session.list say.

#[test]
fn session_info_has_the_root_of_the_current_document() {
    let rig = Rig::new();
    let elsewhere = rig.root.join("elsewhere");
    fs::create_dir_all(&elsewhere).unwrap();
    let _served = rig.serve_in(&elsewhere, &["--session", "s"], "s");
    assert_eq!(
        rig.ask("s", &["session.info"])["root"],
        elsewhere.display().to_string()
    );
    let readme = rig.file("README.md");
    rig.ask("s", &["doc.open", &format!("path={}", readme.display())]);
    assert_eq!(
        rig.ask("s", &["session.info"])["root"],
        rig.project().display().to_string()
    );
}

#[test]
fn session_list_says_what_each_of_three_sessions_shows() {
    let rig = Rig::new();
    let _a = rig.serve("my-project");
    let _b = rig.serve("my-project-2");
    let _c = rig.serve("my-project-3");
    assert_eq!(
        rig.lock_files(),
        ["my-project-2.lock", "my-project-3.lock", "my-project.lock"]
    );
    let readme = rig.file("README.md");
    let notes = rig.file("NOTES.md");
    rig.ask(
        "my-project",
        &["doc.open", &format!("path={}", readme.display())],
    );
    rig.ask(
        "my-project-2",
        &["doc.open", &format!("path={}", notes.display())],
    );
    let listed = rig.ask("my-project", &["session.list"]);
    let root = rig.project().display().to_string();
    assert_eq!(
        listed,
        json!({"sessions": [
            {"name": "my-project", "socket": rig.socket("my-project").to_string_lossy(),
             "root": root, "current": readme.display().to_string()},
            {"name": "my-project-2", "socket": rig.socket("my-project-2").to_string_lossy(),
             "root": root, "current": notes.display().to_string()},
            {"name": "my-project-3", "socket": rig.socket("my-project-3").to_string_lossy(),
             "root": root, "current": null},
        ]})
    );
}

#[test]
fn a_session_whose_main_loop_is_held_is_listed_with_name_and_socket_only_and_quickly() {
    let rig = Rig::new();
    rig.declare_commands();
    let _held = rig.serve_in(&rig.project(), &["--session", "held"], "held");
    let _free = rig.serve_in(&rig.project(), &["--session", "free"], "free");
    let mut hold = common::pathlamp()
        .args(["ctl", "--session", "held", "user.hold"])
        .env("XDG_RUNTIME_DIR", rig.root.join("run"))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let marker = rig.root.join("held");
    until("the main loop to be held", || marker.exists().then_some(()));
    // The listing itself, timed in this process: a spawned `pathlamp
    // ctl` would add its start-up, which a loaded machine stretches.
    let started = Instant::now();
    let direct = pathlamp_rpc::client::session_list_result(&rig.sockets());
    let took = started.elapsed();
    let listed = rig.ask("free", &["session.list"]);
    let _ = hold.wait();
    assert!(took < Duration::from_millis(1500), "took {took:?}");
    assert_eq!(direct, listed, "pathlamp ctl lists as the client does");
    assert_eq!(
        listed["sessions"][0],
        json!({"name": "free", "socket": rig.socket("free").to_string_lossy(),
               "root": rig.project().display().to_string(), "current": null})
    );
    assert_eq!(
        listed["sessions"][1],
        json!({"name": "held", "socket": rig.socket("held").to_string_lossy()})
    );
}
