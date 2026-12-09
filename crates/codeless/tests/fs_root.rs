//! `codeless run fs.root` as a black box: the project root of a path
//! outside any git work tree is `CODELESS_ROOT`, else the working
//! directory. The variable is set on the child, as a test cannot change
//! its own environment safely.

mod common;

use std::fs;
use std::path::PathBuf;
use std::process::Stdio;

use serde_json::Value;

struct Sandbox {
    base: PathBuf,
    _dir: tempfile::TempDir,
}

impl Sandbox {
    fn new(name: &str) -> Sandbox {
        let dir = tempfile::Builder::new()
            .prefix(&format!("codeless-fs-root-{name}-"))
            .tempdir()
            .unwrap();
        for sub in ["work", "elsewhere", "project/.git", "project/src"] {
            fs::create_dir_all(dir.path().join(sub)).unwrap();
        }
        fs::write(dir.path().join("elsewhere/notes.md"), "# Notes\n").unwrap();
        fs::write(dir.path().join("project/src/main.rs"), "fn main() {}\n").unwrap();
        Sandbox {
            base: fs::canonicalize(dir.path()).unwrap(),
            _dir: dir,
        }
    }

    /// The `root` `codeless run fs.root path=<path>` answers, run in
    /// `work` with `CODELESS_ROOT` as given.
    fn root(&self, path: &str, variable: Option<&str>) -> String {
        let mut command = common::codeless();
        command
            .args(["run", "fs.root", &format!("path={path}")])
            .current_dir(self.base.join("work"))
            .env("XDG_RUNTIME_DIR", self.base.join("run"))
            .env_remove("CODELESS")
            .env_remove("CODELESS_ROOT")
            .env_remove("CODELESS_CONFIG")
            .env_remove("CODELESS_SOCKET")
            .stdin(Stdio::null());
        if let Some(variable) = variable {
            command.env("CODELESS_ROOT", variable);
        }
        let output = command.output().unwrap();
        assert_eq!(
            output.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let answer: Value = serde_json::from_slice(&output.stdout).unwrap();
        answer["root"].as_str().unwrap().to_owned()
    }
}

#[test]
fn a_file_in_a_git_work_tree_has_that_work_tree_as_its_root() {
    let sandbox = Sandbox::new("git");
    let file = sandbox.base.join("project/src/main.rs");
    assert_eq!(
        sandbox.root(file.to_str().unwrap(), None),
        sandbox.base.join("project").to_str().unwrap()
    );
}

#[test]
fn a_path_in_no_work_tree_has_codeless_root_as_its_root() {
    let sandbox = Sandbox::new("variable");
    let file = sandbox.base.join("elsewhere/notes.md");
    let wanted = sandbox.base.join("project");
    assert_eq!(
        sandbox.root(file.to_str().unwrap(), wanted.to_str()),
        wanted.to_str().unwrap()
    );
}

#[test]
fn a_path_in_no_work_tree_and_no_variable_has_the_working_directory() {
    let sandbox = Sandbox::new("cwd");
    let file = sandbox.base.join("elsewhere/notes.md");
    assert_eq!(
        sandbox.root(file.to_str().unwrap(), None),
        sandbox.base.join("work").to_str().unwrap()
    );
}
