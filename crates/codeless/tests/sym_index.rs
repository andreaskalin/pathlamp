//! `sym.index` and `sym.search` as a black box: `codeless run` across
//! processes that share only the cache, and a headless session over
//! its socket. Each test has a project, a cache directory and a home
//! directory of its own.

mod common;

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use codeless_platform::ipc::Stream;
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);

/// A project and everything a process is pointed at, in a fresh
/// directory that is removed on drop.
struct Sandbox(PathBuf);

impl Sandbox {
    fn new() -> Sandbox {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "cl-sym-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        for sub in ["project/.git", "home", "run"] {
            fs::create_dir_all(dir.join(sub)).unwrap();
        }
        Sandbox(fs::canonicalize(dir).unwrap())
    }

    fn root(&self) -> PathBuf {
        self.0.join("project")
    }

    fn path(&self, file: &str) -> String {
        self.root().join(file).to_string_lossy().into_owned()
    }

    fn write(&self, file: &str, content: &str) {
        let path = self.root().join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    /// `codeless ARGS` in the project, with the sandbox's cache, home
    /// and runtime directories.
    fn codeless(&self, args: &[&str]) -> Command {
        let mut command = common::codeless();
        command
            .args(args)
            .current_dir(self.root())
            .env("XDG_CACHE_HOME", self.0.join("xdg-cache"))
            .env("XDG_RUNTIME_DIR", self.0.join("run"))
            .env("HOME", self.0.join("home"))
            .env_remove("CODELESS")
            .env_remove("CODELESS_ROOT")
            .env_remove("CODELESS_CONFIG")
            .env_remove("CODELESS_SOCKET")
            .stdin(Stdio::null());
        command
    }

    /// The result `codeless ARGS` prints, which must succeed.
    fn result(&self, command: &mut Command) -> Value {
        let output = command.output().unwrap();
        assert_eq!(
            output.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice(&output.stdout)
            .unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&output.stdout)))
    }

    fn run(&self, args: &[&str]) -> Value {
        let mut all = vec!["run"];
        all.extend(args);
        self.result(&mut self.codeless(&all))
    }

    /// The cache files under the cache directory `cache`.
    fn cache_files(&self, cache: &str) -> Vec<PathBuf> {
        fs::read_dir(self.0.join(cache).join("codeless/index"))
            .map(|entries| entries.map(|entry| entry.unwrap().path()).collect())
            .unwrap_or_default()
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The project of the acceptance criteria: five files in three
/// languages, two defining `dispatch`, one ignored, one `.txt`.
fn project() -> Sandbox {
    let sandbox = Sandbox::new();
    sandbox.write(".gitignore", "build/\n");
    sandbox.write(
        "src/main.rs",
        "fn dispatch(command: &str) {\n    display(command);\n}\n\n\
         fn display(text: &str) {\n    let _ = text;\n}\n\n\
         fn main() {\n    dispatch(\"open\");\n}\n",
    );
    sandbox.write(
        "tools/run.py",
        "def dispatch(command):\n    return discard(command)\n\n\n\
         def discard(command):\n    return None\n",
    );
    sandbox.write(
        "server.go",
        "package server\n\nfunc Serve() {\n\thandle()\n}\n\nfunc handle() {\n}\n",
    );
    sandbox.write("build/gen.rs", "fn dispatch() {}\n");
    sandbox.write("notes.txt", "dispatch is defined twice\n");
    sandbox
}

/// What `sym.search` found, as `file:line name`, files relative to
/// the project.
fn found(sandbox: &Sandbox, result: &Value) -> Vec<String> {
    result["symbols"]
        .as_array()
        .unwrap_or_else(|| panic!("{result}"))
        .iter()
        .map(|symbol| {
            let path = Path::new(symbol["location"]["path"].as_str().unwrap());
            format!(
                "{}:{} {}",
                path.strip_prefix(sandbox.root()).unwrap().display(),
                symbol["location"]["pos"]["line"],
                symbol["name"].as_str().unwrap()
            )
        })
        .collect()
}

#[test]
fn run_sym_index_wait_indexes_the_project_and_a_second_run_takes_it_from_the_cache() {
    let sandbox = project();
    let root = sandbox.root();
    let path = format!("path={}", root.display());
    assert_eq!(
        sandbox.run(&["sym.index", &path, "--wait"]),
        json!({"root": root.to_str().unwrap(), "files": 4, "symbols": 11, "cached": 0})
    );
    assert_eq!(
        sandbox.run(&["sym.index", &path, "--wait"]),
        json!({"root": root.to_str().unwrap(), "files": 4, "symbols": 11, "cached": 4})
    );

    let files = sandbox.cache_files("xdg-cache");
    assert_eq!(files.len(), 1, "{files:?}");
    let cached: Value = serde_json::from_slice(&fs::read(&files[0]).unwrap()).unwrap();
    let entries = cached["files"].as_object().unwrap();
    assert_eq!(entries.len(), 4);
    for file in ["notes.txt", "server.go", "src/main.rs", "tools/run.py"] {
        let entry = &entries[&sandbox.path(file)];
        assert!(entry["mtime"].as_i64().unwrap() > 0, "{file}: {entry}");
        assert_eq!(
            entry["size"],
            fs::metadata(root.join(file)).unwrap().len(),
            "{file}"
        );
    }
    assert!(entries.get(&sandbox.path("build/gen.rs")).is_none());
}

#[test]
fn run_sym_search_in_another_process_answers_from_the_cache() {
    let sandbox = project();
    sandbox.run(&["sym.index", "--wait"]);
    let exact = sandbox.run(&["sym.search", "name=dispatch"]);
    assert_eq!(exact["complete"], true);
    assert_eq!(
        found(&sandbox, &exact),
        ["src/main.rs:1 dispatch", "tools/run.py:1 dispatch"]
    );
    let prefix = sandbox.run(&["sym.search", "name=dis", "match=prefix"]);
    assert_eq!(prefix["complete"], true);
    assert_eq!(
        found(&sandbox, &prefix),
        [
            "tools/run.py:5 discard",
            "src/main.rs:1 dispatch",
            "tools/run.py:1 dispatch",
            "src/main.rs:5 display"
        ]
    );
    assert_eq!(
        sandbox.run(&["sym.search", "name=zzz"]),
        json!({"symbols": [], "complete": true, "source": "none"})
    );
}

#[test]
fn run_sym_search_with_no_cache_finds_nothing_and_says_incomplete() {
    let sandbox = project();
    assert_eq!(
        sandbox.run(&["sym.search", "name=dispatch"]),
        json!({"symbols": [], "complete": false, "source": "none"})
    );
    assert_eq!(sandbox.cache_files("xdg-cache").len(), 0);
}

#[test]
fn run_sym_index_rebuild_reads_every_file_again() {
    let sandbox = project();
    sandbox.run(&["sym.index", "--wait"]);
    assert_eq!(
        sandbox.run(&["sym.index", "rebuild=true", "--wait"])["cached"],
        0
    );
    assert_eq!(sandbox.run(&["sym.index", "--wait"])["cached"], 4);
}

#[test]
fn without_xdg_cache_home_the_cache_is_under_the_home_directory() {
    let sandbox = project();
    let mut command = sandbox.codeless(&["run", "sym.index", "--wait"]);
    command.env_remove("XDG_CACHE_HOME");
    assert_eq!(sandbox.result(&mut command)["files"], 4);
    let under_home = if cfg!(target_os = "macos") {
        "home/Library/Caches"
    } else {
        "home/.cache"
    };
    assert_eq!(sandbox.cache_files(under_home).len(), 1);
    assert_eq!(sandbox.cache_files("xdg-cache").len(), 0);
}

fn until<T>(what: &str, mut condition: impl FnMut() -> Option<T>) -> T {
    let give_up = Instant::now() + TIMEOUT;
    loop {
        if let Some(found) = condition() {
            return found;
        }
        assert!(Instant::now() < give_up, "timed out waiting for {what}");
        std::thread::yield_now();
    }
}

/// A running `serve --headless` in the sandbox's project, killed on
/// drop.
struct Server {
    child: Child,
    socket: PathBuf,
}

impl Server {
    fn start(sandbox: &Sandbox) -> Server {
        let child = sandbox
            .codeless(&["serve", "--headless", "--session", "t1", "--size", "80x24"])
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let socket = sandbox.0.join("run/codeless/t1.sock");
        let mut server = Server { child, socket };
        let path = server.socket.clone();
        until("the socket to accept connections", || {
            assert!(
                server.child.try_wait().unwrap().is_none(),
                "the server exited early"
            );
            Stream::connect(&path).ok()
        });
        server
    }

    fn connect(&self) -> Client {
        let stream = Stream::connect(&self.socket).unwrap();
        Client {
            reader: BufReader::new(stream.try_clone().unwrap()),
            writer: stream,
            next: 1,
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// A raw JSON-RPC client: one request line out, lines in.
struct Client {
    reader: BufReader<Stream>,
    writer: Stream,
    next: u64,
}

impl Client {
    fn receive(&mut self) -> Value {
        let mut line = String::new();
        assert_ne!(self.reader.read_line(&mut line).unwrap(), 0, "end of file");
        serde_json::from_str(&line).unwrap_or_else(|e| panic!("{e}: {line:?}"))
    }

    /// The result of a call that must succeed, on a connection with no
    /// events between the request and its response.
    fn result(&mut self, method: &str, params: Value) -> Value {
        let id = self.next;
        self.next += 1;
        let request = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        writeln!(self.writer, "{request}").unwrap();
        self.writer.flush().unwrap();
        let response = self.receive();
        assert_eq!(response["id"], id, "{response}");
        assert!(response.get("error").is_none(), "{method}: {response}");
        response["result"].clone()
    }
}

#[test]
fn in_a_headless_session_sym_index_is_a_job_that_reports_progress_then_finishes() {
    let sandbox = Sandbox::new();
    for i in 0..60 {
        sandbox.write(&format!("f{i:02}.rs"), &format!("fn f{i:02}() {{}}\n"));
    }
    let server = Server::start(&sandbox);
    let mut subscriber = server.connect();
    subscriber.result("events.subscribe", json!({"patterns": ["sym.*"]}));
    let mut caller = server.connect();

    let handle = caller.result("sym.index", json!({}));
    assert_eq!(handle, json!({"job": "j1", "state": "running"}));

    let progressed = subscriber.receive();
    assert_eq!(
        progressed["params"]["name"], "sym.progressed",
        "{progressed}"
    );
    assert_eq!(
        progressed["params"]["data"],
        json!({"job": "j1", "progress": {"files": 50, "symbols": 50}})
    );
    let finished = subscriber.receive();
    assert_eq!(finished["params"]["name"], "sym.finished", "{finished}");
    assert_eq!(finished["params"]["data"]["state"], "done");
    assert_eq!(
        finished["params"]["data"]["result"],
        json!({"root": sandbox.root().to_str().unwrap(), "files": 60, "symbols": 60, "cached": 0})
    );

    let status = caller.result("job.status", json!({"job": "j1"}));
    assert_eq!(status["state"], "done");
    let search = caller.result("sym.search", json!({"name": "f07"}));
    assert_eq!(search["complete"], true);
    assert_eq!(found(&sandbox, &search), ["f07.rs:1 f07"]);

    let again =
        sandbox.result(&mut sandbox.codeless(&["ctl", "--session", "t1", "sym.index", "--wait"]));
    assert_eq!(again["files"], 60);
    assert_eq!(again["cached"], 60);
    assert_eq!(sandbox.cache_files("xdg-cache").len(), 1);
}

#[test]
fn a_headless_session_leaves_the_cache_to_the_job_and_then_takes_every_file_from_it() {
    let sandbox = project();
    sandbox.run(&["sym.index", "--wait"]);
    let server = Server::start(&sandbox);
    let mut caller = server.connect();
    assert_eq!(
        caller.result("sym.search", json!({"name": "dispatch"})),
        json!({"symbols": [], "complete": false, "source": "none"}),
        "the session's loop does not read the cache"
    );
    let indexed =
        sandbox.result(&mut sandbox.codeless(&["ctl", "--session", "t1", "sym.index", "--wait"]));
    assert_eq!(indexed["cached"], 4);
    let search = caller.result("sym.search", json!({"name": "dispatch"}));
    assert_eq!(search["complete"], true);
    assert_eq!(
        found(&sandbox, &search),
        ["src/main.rs:1 dispatch", "tools/run.py:1 dispatch"]
    );
}
