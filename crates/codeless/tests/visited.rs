//! The visited list across processes: `codeless run` twice with the same
//! `XDG_STATE_HOME` in the same project lists the first run's files;
//! another project does not.

mod common;

use std::fs;
use std::path::PathBuf;
use std::process::Stdio;

use serde_json::Value;

struct Sandbox {
    root: PathBuf,
    _dir: tempfile::TempDir,
}

impl Sandbox {
    fn new() -> Sandbox {
        let dir = tempfile::Builder::new()
            .prefix("codeless-visited-run-")
            .tempdir()
            .unwrap();
        for sub in ["one/.git", "two/.git", "home", "run"] {
            fs::create_dir_all(dir.path().join(sub)).unwrap();
        }
        for file in ["one/a.md", "one/b.md", "two/c.md"] {
            fs::write(dir.path().join(file), "# t\n").unwrap();
        }
        Sandbox {
            root: fs::canonicalize(dir.path()).unwrap(),
            _dir: dir,
        }
    }

    fn run(&self, project: &str, state: Option<&str>, args: &[&str]) -> Value {
        let mut command = common::codeless();
        command
            .arg("run")
            .args(args)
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

    fn visited(&self, project: &str, state: Option<&str>) -> Vec<String> {
        let list = self.run(project, state, &["nav.visited"]);
        list["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["path"].as_str().unwrap().to_owned())
            .collect()
    }
}

#[test]
fn files_opened_in_one_process_are_listed_in_the_next_for_the_same_root_only() {
    let sandbox = Sandbox::new();
    sandbox.run("one", Some("state"), &["doc.open", "path=a.md"]);
    sandbox.run("one", Some("state"), &["doc.open", "path=b.md"]);
    sandbox.run("two", Some("state"), &["doc.open", "path=c.md"]);
    let one = sandbox.root.join("one");
    assert_eq!(
        sandbox.visited("one", Some("state")),
        [
            one.join("b.md").to_string_lossy().into_owned(),
            one.join("a.md").to_string_lossy().into_owned()
        ]
    );
    assert_eq!(sandbox.visited("two", Some("state")).len(), 1);
}

#[test]
fn with_no_state_directory_variable_the_list_is_kept_under_the_home_directory() {
    let sandbox = Sandbox::new();
    sandbox.run("one", None, &["doc.open", "path=a.md"]);
    assert_eq!(sandbox.visited("one", None).len(), 1);
}

#[test]
fn ctl_style_listing_is_the_entries_array() {
    let sandbox = Sandbox::new();
    sandbox.run("one", Some("state"), &["doc.open", "path=a.md"]);
    let list = sandbox.run("one", Some("state"), &["nav.visited"]);
    assert!(list["entries"][0]["last_visited_at"].as_u64().unwrap() > 0);
}
