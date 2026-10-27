//! The visited list across processes: `codeless run` twice with the same
//! `XDG_STATE_HOME` in the same project lists the first run's files;
//! another project does not.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

use serde_json::Value;

struct Sandbox(PathBuf);

impl Sandbox {
    fn new() -> Sandbox {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "cl-visited-run-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        for sub in ["one/.git", "two/.git", "home", "run"] {
            fs::create_dir_all(dir.join(sub)).unwrap();
        }
        for file in ["one/a.md", "one/b.md", "two/c.md"] {
            fs::write(dir.join(file), "# t\n").unwrap();
        }
        Sandbox(fs::canonicalize(dir).unwrap())
    }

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

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn files_opened_in_one_process_are_listed_in_the_next_for_the_same_root_only() {
    let sandbox = Sandbox::new();
    sandbox.run("one", Some("state"), &["doc.open", "path=a.md"]);
    sandbox.run("one", Some("state"), &["doc.open", "path=b.md"]);
    sandbox.run("two", Some("state"), &["doc.open", "path=c.md"]);
    let one = sandbox.0.join("one");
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
