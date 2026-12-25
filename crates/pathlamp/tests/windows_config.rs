//! Where the built binary finds the reader's configuration on Windows:
//! `%APPDATA%\pathlamp`, with no variable of pathlamp's set, and the
//! same one whatever `HOME` says. These tests only exist on Windows,
//! and run on the Windows CI job. Every child gets an `APPDATA` of the
//! test's own: the runner's is never read.
#![cfg(windows)]

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};

const PATHLAMP: &str = env!("CARGO_BIN_EXE_pathlamp");

/// How long to wait for one answer, a first start on a busy runner
/// included.
const DEADLINE: Duration = Duration::from_secs(30);

/// The error code of a method that there is none of.
const NO_SUCH_METHOD: i64 = -32601;

const HELLO: [&str; 3] = ["run", "user.hello", "--wait"];

/// A configuration that turns `view.wrap`, on by default, off, and
/// declares `user.hello`.
const OPTION_AND_COMMAND: &str = "view.wrap = false\n\
    [commands.hello]\n\
    run = \"cmd.exe /d /c echo hello-from-appdata\"\n\
    mode = \"filter\"\n\
    timeout = \"20s\"\n";

const BATCH: [&str; 2] = ["run", "--batch"];

/// The `APPDATA`, the `LOCALAPPDATA` and a `HOME` of one test.
struct Desk {
    dir: PathBuf,
    _temp: tempfile::TempDir,
}

impl Desk {
    fn new() -> Desk {
        let temp = tempfile::Builder::new()
            .prefix("cl-config-")
            .tempdir()
            .unwrap();
        let dir = temp.path().to_owned();
        for sub in ["appdata", "local", "home"] {
            fs::create_dir(dir.join(sub)).unwrap();
        }
        Desk { dir, _temp: temp }
    }

    fn appdata(&self) -> PathBuf {
        self.dir.join("appdata")
    }

    fn home(&self) -> PathBuf {
        self.dir.join("home")
    }

    /// The file `name` of the configuration directory under `APPDATA`.
    fn file(&self, name: &str) -> PathBuf {
        self.appdata().join("pathlamp").join(name)
    }

    fn write(&self, name: &str, text: &str) {
        write(&self.file(name), text);
    }

    /// `pathlamp` with `args`, with this `APPDATA` and with `HOME` and
    /// every other variable that names a configuration unset.
    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(PATHLAMP);
        command
            .args(args)
            .current_dir(&self.dir)
            .env("APPDATA", self.appdata())
            .env("LOCALAPPDATA", self.dir.join("local"))
            .env_remove("HOME")
            .env_remove("XDG_CONFIG_HOME")
            .env_remove("PATHLAMP_CONFIG")
            .env_remove("PATHLAMP");
        command
    }
}

/// Runs `command`, a `pathlamp run user.hello --wait`, to its end and
/// asserts what the program of the user command printed.
#[track_caller]
fn assert_hello(mut command: Command) {
    let child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || sender.send(child.wait_with_output()));
    let output = receiver
        .recv_timeout(DEADLINE)
        .expect("the command did not end in time")
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let result: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["exit"], 0, "{result}");
    let stdout = result["stdout"].as_str().unwrap();
    assert_eq!(stdout.trim(), "hello-from-appdata", "{result}");
}

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// A running `pathlamp run --batch`, asked one request at a time.
struct Core {
    child: Child,
    stdin: ChildStdin,
    answers: Receiver<String>,
    asked: u64,
}

impl Core {
    fn start(mut command: Command) -> Core {
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            // Read by nobody: a full pipe must not stop the child.
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let stdin = child.stdin.take().unwrap();
        let stdout = BufReader::new(child.stdout.take().unwrap());
        let (sender, answers) = mpsc::channel();
        thread::spawn(move || {
            for line in stdout.lines() {
                if line.map(|line| sender.send(line)).is_err() {
                    break;
                }
            }
        });
        Core {
            child,
            stdin,
            answers,
            asked: 0,
        }
    }

    /// The whole answer to one request.
    #[track_caller]
    fn answer(&mut self, method: &str, params: Value) -> Value {
        self.asked += 1;
        let request =
            json!({"jsonrpc": "2.0", "id": self.asked, "method": method, "params": params});
        writeln!(self.stdin, "{request}").unwrap();
        let line = self
            .answers
            .recv_timeout(DEADLINE)
            .unwrap_or_else(|error| panic!("no answer to {method}: {error}"));
        let answer: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(answer["id"], self.asked, "{answer}");
        answer
    }

    /// The result of a request that must succeed.
    #[track_caller]
    fn call(&mut self, method: &str, params: Value) -> Value {
        let answer = self.answer(method, params);
        answer
            .get("result")
            .unwrap_or_else(|| panic!("{method}: {answer}"))
            .clone()
    }

    /// Where the value of the option `name` came from, as
    /// `config.sources` reports it.
    #[track_caller]
    fn source(&mut self, name: &str) -> Value {
        let result = self.call("config.sources", json!({}));
        result["sources"]
            .as_array()
            .unwrap()
            .iter()
            .find(|source| source["name"] == name)
            .unwrap_or_else(|| panic!("no source of {name}: {result}"))
            .clone()
    }

    /// Asserts that `view.wrap` is off, by the file `path`.
    #[track_caller]
    fn assert_wrap_is_off_by(&mut self, path: &Path) {
        let source = self.source("view.wrap");
        assert_eq!(source["layer"], "user", "{source}");
        assert_eq!(source["file"], path.display().to_string(), "{source}");
        assert_eq!(self.value("view.wrap"), json!(false));
    }

    #[track_caller]
    fn value(&mut self, name: &str) -> Value {
        self.call("config.get", json!({"name": name}))
    }
}

impl Drop for Core {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn with_home_unset_an_option_and_a_user_command_in_appdata_work() {
    let desk = Desk::new();
    desk.write("config.toml", OPTION_AND_COMMAND);
    let mut core = Core::start(desk.command(&BATCH));
    core.assert_wrap_is_off_by(&desk.file("config.toml"));
    assert_hello(desk.command(&HELLO));
}

#[test]
fn with_home_naming_another_configuration_the_one_in_appdata_is_read() {
    let desk = Desk::new();
    desk.write("config.toml", OPTION_AND_COMMAND);
    write(
        &desk.home().join(".config/pathlamp/config.toml"),
        "view.wrap = true\ntui.breadcrumbs = false\n\
         [commands.other]\nrun = \"cmd.exe /d /c echo other\"\n",
    );
    let mut command = desk.command(&BATCH);
    command.env("HOME", desk.home());
    let mut core = Core::start(command);
    core.assert_wrap_is_off_by(&desk.file("config.toml"));
    let mut command = desk.command(&HELLO);
    command.env("HOME", desk.home());
    assert_hello(command);
    assert_eq!(core.source("tui.breadcrumbs")["layer"], "built-in");
    let other = core.answer("user.other", json!({}));
    assert_eq!(other["error"]["code"], NO_SUCH_METHOD, "{other}");
}

#[test]
fn with_no_appdata_a_configuration_under_home_is_not_read() {
    let desk = Desk::new();
    write(
        &desk.home().join(".config/pathlamp/config.toml"),
        "view.wrap = false\n",
    );
    for appdata in [None, Some(""), Some("relative")] {
        // Where a relative `APPDATA` would lead from the working
        // directory.
        write(
            &desk.dir.join("relative/pathlamp/config.toml"),
            "view.wrap = false\n",
        );
        let mut command = desk.command(&BATCH);
        command.env("HOME", desk.home());
        match appdata {
            Some(value) => command.env("APPDATA", value),
            None => command.env_remove("APPDATA"),
        };
        let mut core = Core::start(command);
        assert_eq!(core.source("view.wrap")["layer"], "built-in", "{appdata:?}");
    }
}

#[test]
fn config_reload_reads_the_file_in_appdata_again() {
    let desk = Desk::new();
    // There is no file yet when the core starts.
    let mut core = Core::start(desk.command(&BATCH));
    assert_eq!(core.value("view.wrap"), json!(true));
    let before = core.answer("user.hello", json!({}));
    assert_eq!(before["error"]["code"], NO_SUCH_METHOD, "{before}");
    desk.write("config.toml", OPTION_AND_COMMAND);
    let reloaded = core.call("config.reload", json!({}));
    assert_eq!(reloaded["failures"], json!([]), "{reloaded}");
    core.assert_wrap_is_off_by(&desk.file("config.toml"));
    // Declared now; what it prints is another test's.
    core.call("user.hello", json!({}));
}

#[test]
fn the_files_beside_it_are_read_from_appdata_too() {
    let desk = Desk::new();
    desk.write("base.toml", "tui.breadcrumbs = false\n");
    desk.write("profiles/work.toml", "view.wrap = false\n");
    // Each is wrong, so that reading it is reported by name.
    desk.write("editors.toml", "= not TOML\n");
    desk.write("rules/nolanguage.toml", "");
    let mut core = Core::start(desk.command(&["run", "--batch", "--profile", "work"]));
    for (name, layer, file) in [
        ("tui.breadcrumbs", "base", "base.toml"),
        ("view.wrap", "profile", "profiles/work.toml"),
    ] {
        let source = core.source(name);
        assert_eq!(source["layer"], layer, "{source}");
        let read = source["file"].as_str().unwrap();
        assert_eq!(Path::new(read), desk.file(file), "{source}");
    }
    let reloaded = core.call("config.reload", json!({}));
    let failed: Vec<&Path> = reloaded["failures"]
        .as_array()
        .unwrap()
        .iter()
        .map(|failure| Path::new(failure["file"].as_str().unwrap()))
        .collect();
    for name in ["editors.toml", "rules/nolanguage.toml"] {
        assert!(failed.contains(&desk.file(name).as_path()), "{reloaded}");
    }
}

#[test]
fn pathlamp_config_and_xdg_config_home_still_come_before_appdata() {
    let desk = Desk::new();
    desk.write("config.toml", "view.wrap = true\n");
    let named = desk.dir.join("named.toml");
    write(&named, "view.wrap = false\n");
    let mut command = desk.command(&BATCH);
    command.env("PATHLAMP_CONFIG", &named);
    Core::start(command).assert_wrap_is_off_by(&named);

    let xdg = desk.dir.join("xdg");
    let under_xdg = xdg.join("pathlamp").join("config.toml");
    write(&under_xdg, "view.wrap = false\n");
    let mut command = desk.command(&BATCH);
    command.env("XDG_CONFIG_HOME", &xdg);
    Core::start(command).assert_wrap_is_off_by(&under_xdg);
}
