//! The search history across processes: `codeless run` twice with the
//! same `XDG_STATE_HOME` and project sees the earlier searches; another
//! project, or a home with no state directory, does not; and the
//! earlier search can be recalled by the later process.

mod common;

use std::fs;
use std::path::PathBuf;
use std::process::Stdio;

use serde_json::Value;

/// Two projects, a state directory and a home, in a fresh directory
/// removed on drop.
struct Sandbox {
    root: PathBuf,
    _dir: tempfile::TempDir,
}

impl Sandbox {
    fn new() -> Sandbox {
        let dir = tempfile::Builder::new()
            .prefix("codeless-history-")
            .tempdir()
            .unwrap();
        for sub in ["one/.git", "two/.git", "home", "run"] {
            fs::create_dir_all(dir.path().join(sub)).unwrap();
        }
        fs::write(dir.path().join("one/main.rs"), "fn main() {}\n").unwrap();
        Sandbox {
            root: fs::canonicalize(dir.path()).unwrap(),
            _dir: dir,
        }
    }

    /// `codeless run ARGS` in `project`, whose state lies in `state`
    /// when it is given; a job is waited for.
    fn run(&self, project: &str, state: Option<&str>, args: &[&str]) -> Value {
        let mut command = common::codeless();
        command
            .arg("run")
            .args(args)
            .arg("--wait")
            .current_dir(self.root.join(project))
            .env("XDG_CACHE_HOME", self.root.join("xdg-cache"))
            .env("XDG_RUNTIME_DIR", self.root.join("run"))
            .env("HOME", self.root.join("home"))
            .env_remove("XDG_STATE_HOME")
            .env_remove("CODELESS")
            .env_remove("CODELESS_ROOT")
            .env_remove("CODELESS_CONFIG")
            .env_remove("CODELESS_SOCKET")
            .stdin(Stdio::null());
        if let Some(state) = state {
            command.env("XDG_STATE_HOME", self.root.join(state));
        }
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

    fn patterns(&self, project: &str, state: Option<&str>) -> Vec<String> {
        let history = self.run(project, state, &["search.history"]);
        history["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["pattern"].as_str().unwrap().to_owned())
            .collect()
    }
}

#[test]
fn a_later_process_sees_the_earlier_searches_of_the_same_project_only() {
    let sandbox = Sandbox::new();
    sandbox.run("one", Some("state"), &["search.tree", "pattern=fn main"]);
    assert_eq!(sandbox.patterns("one", Some("state")), ["fn main"]);
    assert_eq!(sandbox.patterns("two", Some("state")), Vec::<String>::new());
}

#[test]
fn a_later_process_can_recall_an_earlier_search() {
    let sandbox = Sandbox::new();
    let first = sandbox.run("one", Some("state"), &["search.tree", "pattern=fn main"]);
    let again = sandbox.run("one", Some("state"), &["search.recall", "index=0"]);
    assert_eq!(first["matches"], 1);
    assert_eq!(again, first);
}

#[test]
fn without_xdg_state_home_the_history_is_kept_under_the_home_directory() {
    let sandbox = Sandbox::new();
    sandbox.run("one", None, &["search.tree", "pattern=fn main"]);
    assert_eq!(sandbox.patterns("one", None), ["fn main"]);
}
