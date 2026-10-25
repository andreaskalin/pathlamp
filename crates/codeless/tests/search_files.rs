//! `search.files` as a black box: `codeless ctl --wait` against a
//! headless session over its socket (the milestone demo), and
//! `codeless run`, which has no loop, in a throwaway project holding
//! `docs/architecture.md`, `docs/command-api.md` and `src/main.rs`.

use std::fs;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use codeless_platform::ipc::Stream;
use serde_json::Value;

const TIMEOUT: Duration = Duration::from_secs(20);

/// A project and the runtime and home directories its processes are
/// pointed at, in a fresh directory removed on drop.
struct Sandbox(PathBuf);

impl Sandbox {
    fn new() -> Sandbox {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "cl-files-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        for sub in ["project/.git", "home", "run"] {
            fs::create_dir_all(dir.join(sub)).unwrap();
        }
        let sandbox = Sandbox(fs::canonicalize(dir).unwrap());
        sandbox.write("docs/architecture.md", "# Architecture\n");
        sandbox.write("docs/command-api.md", "# Command API\n");
        sandbox.write("src/main.rs", "fn main() {}\n");
        sandbox
    }

    fn root(&self) -> PathBuf {
        self.0.join("project")
    }

    fn write(&self, file: &str, content: &str) {
        let path = self.root().join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    /// `codeless ARGS` in the project.
    fn codeless(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_codeless"));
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
    fn result(&self, args: &[&str]) -> Value {
        let output = self.codeless(args).output().unwrap();
        assert_eq!(
            output.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice(&output.stdout)
            .unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&output.stdout)))
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A running `serve --headless` in the sandbox's project, killed on
/// drop.
struct Server(Child);

impl Server {
    fn start(sandbox: &Sandbox) -> Server {
        let child = sandbox
            .codeless(&["serve", "--headless", "--session", "f1", "--size", "80x24"])
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let mut server = Server(child);
        let socket = sandbox.0.join("run/codeless/f1.sock");
        let give_up = Instant::now() + TIMEOUT;
        while Stream::connect(&socket).is_err() {
            assert!(
                server.0.try_wait().unwrap().is_none(),
                "the server exited early"
            );
            assert!(Instant::now() < give_up, "the server did not come up");
            std::thread::yield_now();
        }
        server
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn ctl_wait_prints_the_final_list_with_the_best_match_first() {
    let sandbox = Sandbox::new();
    let _server = Server::start(&sandbox);
    let result = sandbox.result(&[
        "ctl",
        "--session",
        "f1",
        "search.files",
        "pattern=arch",
        "--wait",
    ]);
    assert_eq!(
        result["matches"][0]["path"], "docs/architecture.md",
        "{result}"
    );
    assert_eq!(result["complete"], true);
    assert_eq!(result["files"], 3);
}

#[test]
fn run_prints_the_same_list_complete_with_no_job() {
    let sandbox = Sandbox::new();
    let result = sandbox.result(&["run", "search.files", "pattern=arch"]);
    assert_eq!(
        result["matches"][0]["path"], "docs/architecture.md",
        "{result}"
    );
    assert_eq!(result["complete"], true);
    assert_eq!(result["files"], 3);
    assert!(result.get("job").is_none(), "{result}");
    assert_eq!(result["root"], sandbox.root().to_string_lossy().as_ref());
}

#[test]
fn a_list_above_the_scoring_threshold_answers_with_a_job_and_wait_prints_the_complete_matches() {
    let sandbox = Sandbox::new();
    // More files than `search.files` scores on the main loop (2 000).
    for n in 0..2500 {
        sandbox.write(&format!("gen/{}/file{n}.txt", n % 50), "");
    }
    let _server = Server::start(&sandbox);
    let ctl = |pattern: &str, wait: bool| {
        let pattern = format!("pattern={pattern}");
        let mut args = vec!["ctl", "--session", "f1", "search.files", pattern.as_str()];
        if wait {
            args.push("--wait");
        }
        sandbox.result(&args)
    };
    let walked = ctl("", true);
    assert_eq!(walked["files"], 2503, "{}", walked["files"]);
    assert_eq!(walked["complete"], true);
    let handle = ctl("arch", false);
    assert_eq!(handle["state"], "running", "{handle}");
    assert!(handle["job"].is_string(), "{handle}");
    assert_eq!(handle["files"], 2503);
    let done = ctl("arch", true);
    assert_eq!(done["matches"][0]["path"], "docs/architecture.md", "{done}");
    assert_eq!(done["complete"], true);
    assert_eq!(done["files"], 2503);
    assert!(done.get("job").is_none(), "{done}");
}
