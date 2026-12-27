//! What the tests of pipes that the reader types share (story
//! process-substitution-opens): a private directory, pipes the test
//! writes to when it chooses, a served session and a viewer on a
//! terminal.
//!
//! Every wait has a limit. A command that never answers holds only a
//! thread of the test, which ends with the server; every program is
//! killed by its process id and reaped on drop. A pipe's writer is held
//! by the test ([`Feed`]), so no `cat` behind a `<(…)` outlives it.
#![allow(dead_code)]

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use pathlamp_ptytest::{Harness, Options, Size};
use pathlamp_rpc::client::Client;
use serde_json::{Value, json};

use crate::common;

/// A state that has not come by now is taken never to.
pub const LIMIT: Duration = Duration::from_secs(20);
/// A command that has not answered by now is taken to wait for a pipe.
pub const ANSWER: Duration = Duration::from_secs(8);
/// Wide enough for a path under a macOS runner's long `$TMPDIR`.
pub const SIZE: Size = Size {
    cols: 200,
    rows: 24,
};

/// Waits until `found` gives something, for `LIMIT` at most.
#[track_caller]
pub fn until<T>(what: &str, mut found: impl FnMut() -> Option<T>) -> T {
    let give_up = Instant::now() + LIMIT;
    loop {
        if let Some(found) = found() {
            return found;
        }
        assert!(Instant::now() < give_up, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// A child that is killed and reaped on drop.
pub struct Killed(pub Child);

impl Drop for Killed {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl Killed {
    /// The exit status, which must come within `LIMIT`.
    #[track_caller]
    pub fn exit(&mut self, what: &str) -> Option<i32> {
        let status = until(&format!("the end of {what}"), || self.0.try_wait().unwrap());
        status.code()
    }
}

/// A private directory with `run/` for the socket and `work/`, where the
/// programs run and the pipes are; removed on drop.
pub struct Place {
    base: PathBuf,
    _dir: tempfile::TempDir,
}

impl Place {
    pub fn new() -> Place {
        let dir = common::scratch("cl-tp-", "/run/pathlamp/t1.sock");
        let base = fs::canonicalize(dir.path()).unwrap();
        fs::create_dir(base.join("run")).unwrap();
        fs::create_dir(base.join("work")).unwrap();
        fs::write(base.join("work/other.md"), "# Other\n\nbeside\n").unwrap();
        Place { base, _dir: dir }
    }

    pub fn work(&self) -> PathBuf {
        self.base.join("work")
    }

    /// The absolute path of `name` in the working directory.
    pub fn path(&self, name: &str) -> String {
        self.work().join(name).to_str().unwrap().to_owned()
    }

    pub fn write(&self, name: &str, text: &str) {
        fs::write(self.path(name), text).unwrap();
    }

    /// Makes the named pipe `name`, which nobody has open.
    pub fn pipe(&self, name: &str) -> String {
        let path = self.path(name);
        mkfifo(&path);
        path
    }

    /// Makes the named pipe `name` with its writer.
    pub fn feed(&self, name: &str) -> (String, Feed) {
        let path = self.pipe(name);
        let feed = Feed::on(&path);
        (path, feed)
    }

    /// `program` in the working directory, in an isolated environment.
    /// `$P` is the binary.
    pub fn command(&self, program: impl AsRef<Path>) -> Command {
        let mut command = common::command(program);
        command
            .env("XDG_RUNTIME_DIR", self.base.join("run"))
            .env("P", env!("CARGO_BIN_EXE_pathlamp"))
            .env_remove("PATHLAMP_SOCKET")
            .env_remove("PATHLAMP_ROOT")
            .env_remove("COLUMNS")
            .current_dir(self.work());
        command
    }

    /// `script` run by `bash`, whose `<(…)` the story is about: the exit
    /// status, standard output and standard error. Its standard input is
    /// `input`, ended.
    #[track_caller]
    pub fn bash(&self, script: &str, input: &str) -> (Option<i32>, String, String) {
        let (out, err) = (self.base.join("out"), self.base.join("err"));
        let mut child = Killed(
            self.command("bash")
                .args(["-c", script])
                .stdin(Stdio::piped())
                .stdout(File::create(&out).unwrap())
                .stderr(File::create(&err).unwrap())
                .spawn()
                .unwrap(),
        );
        // Smaller than a pipe holds; a program that does not read it may
        // have ended already.
        let _ = child.0.stdin.take().unwrap().write_all(input.as_bytes());
        let code = child.exit(script);
        let read = |path| fs::read_to_string(path).unwrap();
        (code, read(&out), read(&err))
    }

    /// The viewer on a terminal: `line` run by `bash` in the working
    /// directory. `$V` is the binary with `--no-query`. `$V` with
    /// `exec`, so that the harness has the viewer itself.
    pub fn view(&self, line: &str) -> Harness {
        let options = Options {
            no_query: false,
            env: vec![
                (
                    "XDG_RUNTIME_DIR".to_owned(),
                    self.base.join("run").to_str().unwrap().to_owned(),
                ),
                (
                    "V".to_owned(),
                    format!("{} --no-query", env!("CARGO_BIN_EXE_pathlamp")),
                ),
                ("WORK".to_owned(), self.work().to_str().unwrap().to_owned()),
                ("PATH".to_owned(), "/usr/bin:/bin".to_owned()),
            ],
            ..Options::default()
        };
        let line = format!("cd \"$WORK\"; {line}");
        Harness::spawn(Path::new("/bin/bash"), &["-c", &line], SIZE, options).unwrap()
    }

    pub fn socket(&self) -> PathBuf {
        self.base.join("run/pathlamp/t1.sock")
    }
}

pub fn mkfifo(path: &str) {
    let made = Command::new("mkfifo").arg(path).status().unwrap();
    assert!(made.success());
}

/// The writing end of a named pipe, held by the test: the pipe ends when
/// it is dropped. It is opened for reading too, and never read, so that
/// opening it waits for nobody, nor does a reader that opens the pipe.
pub struct Feed(File);

impl Feed {
    pub fn on(path: &str) -> Feed {
        Feed(
            OpenOptions::new()
                .read(true)
                .write(true)
                .open(path)
                .unwrap(),
        )
    }

    /// The bytes are in the pipe when this returns.
    pub fn write(&mut self, text: impl AsRef<[u8]>) {
        self.0.write_all(text.as_ref()).unwrap();
    }
}

/// A writer that waits for a reader: a shell blocked opening `pipe`,
/// which then writes `text` and ends.
pub fn waiting_writer(place: &Place, pipe: &str, text: &str) -> Killed {
    Killed(
        place
            .command("/bin/sh")
            .args(["-c", "printf '%s' \"$2\" > \"$1\"", "sh", pipe, text])
            .stdin(Stdio::null())
            .spawn()
            .unwrap(),
    )
}

/// Whether nobody has the named pipe `path` open for reading, nor waits
/// in an open of it: a writer that does not wait is then refused.
pub fn nobody_reads(path: &str) -> bool {
    const O_NONBLOCK: i32 = if cfg!(target_os = "linux") {
        0o4000
    } else {
        0x4
    };
    /// "No such device or address", on Linux and on the BSDs.
    const ENXIO: i32 = 6;
    match OpenOptions::new()
        .write(true)
        .custom_flags(O_NONBLOCK)
        .open(path)
    {
        Ok(_) => false,
        Err(error) => {
            assert_eq!(error.raw_os_error(), Some(ENXIO), "{path}: {error}");
            true
        }
    }
}

/// A session served headless, its standard input a pipe the test holds.
pub struct Server {
    child: Killed,
    pub stdin: Option<ChildStdin>,
    socket: PathBuf,
}

/// Lines of `bash` that give a server the pipe of a `<(…)` as `/dev/fd/N`,
/// which passes on what is written to the named pipe `from`. The shell
/// opens `from` itself, so the `cat` ends when its writer does.
pub fn substitution(fd: u8, from: &str) -> String {
    format!("exec 8< '{from}'; exec {fd}< <(exec cat <&8); exec 8<&-; ")
}

impl Server {
    /// Started by `bash`, which runs `before` first.
    pub fn start_after(place: &Place, before: &str) -> Server {
        let script = format!("{before}exec \"$P\" serve --headless --session t1 --size 200x24");
        let mut child = Killed(
            place
                .command("bash")
                .args(["-c", &script])
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .spawn()
                .unwrap(),
        );
        let stdin = child.0.stdin.take();
        let mut server = Server {
            child,
            stdin,
            socket: place.socket(),
        };
        until("the socket", || {
            let ended = server.child.0.try_wait().unwrap();
            assert!(ended.is_none(), "the server ended: {ended:?}");
            Client::connect(&server.socket).ok()
        });
        server
    }

    pub fn start(place: &Place) -> Server {
        Server::start_after(place, "")
    }

    /// The answer to a command, its result or its error object; an `Err`
    /// when it has not come within `ANSWER`.
    pub fn answer(&self, method: &str, params: Value) -> Result<Result<Value, Value>, String> {
        ask(&self.socket, method, params)
    }

    /// The result of a command that succeeds.
    #[track_caller]
    pub fn result(&self, method: &str, params: Value) -> Value {
        let asked = format!("{method} {params}");
        match self.answer(method, params) {
            Ok(Ok(result)) => result,
            Ok(Err(error)) => panic!("{asked} failed: {error}"),
            Err(silent) => panic!("{silent}"),
        }
    }

    /// The error object of a command that is refused.
    #[track_caller]
    pub fn error(&self, method: &str, params: Value) -> Value {
        let asked = format!("{method} {params}");
        match self.answer(method, params) {
            Ok(Ok(result)) => panic!("{asked} was not refused: {result}"),
            Ok(Err(error)) => error,
            Err(silent) => panic!("{silent}"),
        }
    }

    #[track_caller]
    pub fn open(&self, path: &str) -> Value {
        self.result("doc.open", json!({ "path": path }))
    }

    #[track_caller]
    pub fn info(&self, path: &str) -> Value {
        self.result("doc.info", json!({ "path": path }))
    }

    /// The text of the open document `path`.
    #[track_caller]
    pub fn text(&self, path: &str) -> String {
        let text = self.result("doc.text", json!({ "path": path }));
        text["text"].as_str().unwrap().to_owned()
    }

    /// Waits until the open document `path` is `text`.
    #[track_caller]
    pub fn shows(&self, path: &str, text: &str) {
        let give_up = Instant::now() + LIMIT;
        loop {
            let shown = self.text(path);
            if shown == text {
                return;
            }
            assert!(
                Instant::now() < give_up,
                "`{path}` never showed {text:?}, but {shown:?}"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Waits until the pipe at `path` has been read to its end.
    #[track_caller]
    pub fn complete(&self, path: &str) {
        until(&format!("the end of {path}"), || {
            (self.info(path)["complete"] == true).then_some(())
        });
    }

    /// The path of the current document.
    #[track_caller]
    pub fn current(&self) -> Value {
        self.result("session.info", json!({}))["current"].clone()
    }

    /// The paths of the open documents, sorted.
    #[track_caller]
    pub fn open_paths(&self) -> Vec<String> {
        let list = self.result("doc.list", json!({}));
        let mut paths: Vec<String> = list["documents"]
            .as_array()
            .unwrap()
            .iter()
            .map(|document| document["path"].as_str().unwrap().to_owned())
            .collect();
        paths.sort();
        paths
    }

    /// The paths of the history, oldest first.
    #[track_caller]
    pub fn history(&self) -> Vec<String> {
        self.result("nav.history", json!({}))["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["location"]["path"].as_str().unwrap().to_owned())
            .collect()
    }

    /// Writes to the server's standard input.
    pub fn write_stdin(&mut self, text: &str) {
        let stdin = self.stdin.as_mut().expect("standard input is open");
        stdin.write_all(text.as_bytes()).unwrap();
        stdin.flush().unwrap();
    }

    #[track_caller]
    pub fn exit(&mut self) -> Option<i32> {
        self.child.exit("the server")
    }
}

/// Asks the session at `socket`, on a thread that is left behind when no
/// answer comes: it ends with the session.
pub fn ask(socket: &Path, method: &str, params: Value) -> Result<Result<Value, Value>, String> {
    let asked = format!("{method} {params}");
    let (sender, answer) = mpsc::channel();
    let (socket, method) = (socket.to_owned(), method.to_owned());
    std::thread::spawn(move || {
        let answer = Client::connect(&socket).and_then(|mut client| client.call(&method, params));
        let _ = sender.send(answer);
    });
    match answer.recv_timeout(ANSWER) {
        Ok(Ok(answer)) => Ok(answer),
        Ok(Err(error)) => Err(format!("{asked}: no answer: {error}")),
        Err(_) => Err(format!("{asked} did not answer within {ANSWER:?}")),
    }
}

/// Asserts that `error` has this code and kind.
#[track_caller]
pub fn assert_error(error: &Value, code: i64, kind: &str) {
    assert_eq!(error["code"], code, "{error}");
    assert_eq!(error["data"]["kind"], kind, "{error}");
}

/// Asserts that `error` says that what is at `path` is a `what` and was
/// not read, as for a link to one.
#[track_caller]
pub fn assert_says(error: &Value, path: &str, what: &str) {
    assert_error(error, 1003, "doc.unreadable");
    assert_eq!(error["data"]["path"], path, "{error}");
    assert_eq!(
        error["message"],
        format!("cannot read `{path}`: is a {what}"),
        "{error}"
    );
}
