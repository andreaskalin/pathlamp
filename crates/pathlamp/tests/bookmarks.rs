//! Bookmarks across processes: `pathlamp run` twice with the same
//! `XDG_STATE_HOME` in the same project lists what the first set;
//! another project, or a home with no state directory, does not.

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
        let dir = tempfile::Builder::new().prefix("cl-bm-").tempdir().unwrap();
        for sub in ["one/.git", "one/docs", "two/.git", "home", "run"] {
            fs::create_dir_all(dir.path().join(sub)).unwrap();
        }
        Sandbox {
            root: fs::canonicalize(dir.path()).unwrap(),
            _dir: dir,
        }
    }

    /// `pathlamp run ARGS` in `project`, whose state lies in `state`
    /// when it is given.
    fn run(&self, project: &str, state: Option<&str>, args: &[&str]) -> Value {
        let mut command = common::pathlamp();
        command
            .arg("run")
            .args(args)
            .current_dir(self.root.join(project))
            .env("XDG_CACHE_HOME", self.root.join("xdg-cache"))
            .env("XDG_RUNTIME_DIR", self.root.join("run"))
            .env("HOME", self.root.join("home"))
            .env_remove("XDG_STATE_HOME")
            .env_remove("PATHLAMP")
            .env_remove("PATHLAMP_ROOT")
            .env_remove("PATHLAMP_CONFIG")
            .env_remove("PATHLAMP_SOCKET")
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
    // Where the platform keeps state without `XDG_STATE_HOME`, as
    // `pathlamp-platform`'s `dirs` says.
    let state = if cfg!(target_os = "macos") {
        "home/Library/Application Support"
    } else {
        "home/.local/state"
    };
    assert!(sandbox.root.join(state).exists());
}
