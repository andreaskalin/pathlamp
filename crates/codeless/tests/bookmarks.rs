//! Bookmarks across processes: `codeless run` twice with the same
//! `XDG_STATE_HOME` in the same project lists what the first set;
//! another project, or a home with no state directory, does not.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

use serde_json::Value;

/// Two projects, a state directory and a home, in a fresh directory
/// removed on drop.
struct Sandbox(PathBuf);

impl Sandbox {
    fn new() -> Sandbox {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "cl-bookmarks-run-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        for sub in ["one/.git", "one/docs", "two/.git", "home", "run"] {
            fs::create_dir_all(dir.join(sub)).unwrap();
        }
        Sandbox(fs::canonicalize(dir).unwrap())
    }

    /// `codeless run ARGS` in `project`, whose state lies in `state`
    /// when it is given.
    fn run(&self, project: &str, state: Option<&str>, args: &[&str]) -> Value {
        let mut command = Command::new(env!("CARGO_BIN_EXE_codeless"));
        command
            .arg("run")
            .args(args)
            .current_dir(self.0.join(project))
            .env("XDG_CACHE_HOME", self.0.join("xdg-cache"))
            .env("XDG_RUNTIME_DIR", self.0.join("run"))
            .env("HOME", self.0.join("home"))
            .env_remove("XDG_STATE_HOME")
            .env_remove("CODELESS")
            .env_remove("CODELESS_ROOT")
            .env_remove("CODELESS_CONFIG")
            .env_remove("CODELESS_SOCKET")
            .stdin(Stdio::null());
        if let Some(state) = state {
            command.env("XDG_STATE_HOME", self.0.join(state));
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

    fn names(&self, project: &str, state: Option<&str>) -> Vec<String> {
        let list = self.run(project, state, &["bookmark.list"]);
        list["bookmarks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|b| b["name"].as_str().unwrap().to_owned())
            .collect()
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_bookmark_set_in_one_process_is_listed_in_the_next_for_the_same_root_only() {
    let sandbox = Sandbox::new();
    sandbox.run(
        "one",
        Some("state"),
        &["bookmark.set", "name=docs", "path=docs"],
    );
    assert_eq!(sandbox.names("one", Some("state")), ["docs"]);
    assert_eq!(sandbox.names("two", Some("state")), Vec::<String>::new());
}

#[test]
fn without_a_state_directory_override_the_state_is_kept_under_the_home_directory() {
    let sandbox = Sandbox::new();
    sandbox.run("one", None, &["bookmark.set", "name=docs", "path=docs"]);
    assert_eq!(sandbox.names("one", None), ["docs"]);
    assert!(sandbox.0.join("home/.local/state").exists());
}
