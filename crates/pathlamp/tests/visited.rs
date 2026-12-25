//! The visited list across processes: `pathlamp run` twice with the same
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
            .prefix("cl-vis-")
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

/// The list is found by the root's canonical path, and so is the list a
/// file is put on.
#[cfg(unix)]
#[test]
fn a_file_is_on_the_list_of_a_root_named_by_a_link() {
    let sandbox = Sandbox::new();
    let link = sandbox.root.join("link");
    std::os::unix::fs::symlink(sandbox.root.join("home"), &link).unwrap();
    let file = sandbox.root.join("home/a.md");
    fs::write(&file, "# t\n").unwrap();
    let mut command = common::pathlamp();
    let output = command
        .args(["run", "--batch"])
        .current_dir(&sandbox.root)
        .env("PATHLAMP_ROOT", &link)
        .env("HOME", sandbox.root.join("home"))
        .env_remove("XDG_STATE_HOME")
        .env_remove("PATHLAMP_CONFIG")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .and_then(|mut child| {
            let open = serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "doc.open",
                "params": {"path": file}});
            let list = serde_json::json!({"jsonrpc": "2.0", "id": 2, "method": "nav.visited"});
            let mut stdin = child.stdin.take().unwrap();
            std::io::Write::write_all(&mut stdin, format!("{open}\n{list}\n").as_bytes())?;
            drop(stdin);
            child.wait_with_output()
        })
        .unwrap();
    let text = String::from_utf8(output.stdout).unwrap();
    let answers: Vec<Value> = text
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let listed = answers.iter().find(|answer| answer["id"] == 2).unwrap();
    assert_eq!(
        listed["result"]["entries"][0]["path"],
        file.to_str().unwrap(),
        "{text}"
    );
}
