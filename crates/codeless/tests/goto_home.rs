//! `nav.goto path=~/…` as a black box: `HOME` is set on the `codeless
//! run` child, since a test cannot change its own environment safely.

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
            .prefix("codeless-goto-home-")
            .tempdir()
            .unwrap();
        fs::create_dir_all(dir.path().join("home/some")).unwrap();
        fs::create_dir_all(dir.path().join("work")).unwrap();
        fs::write(dir.path().join("home/some/file.md"), "# Home file\n").unwrap();
        Sandbox {
            root: fs::canonicalize(dir.path()).unwrap(),
            _dir: dir,
        }
    }

    fn run(&self, path: &str) -> std::process::Output {
        common::codeless()
            .args(["run", "nav.goto", path])
            .current_dir(self.root.join("work"))
            .env("HOME", self.root.join("home"))
            .env("XDG_RUNTIME_DIR", self.root.join("run"))
            .env_remove("CODELESS")
            .env_remove("CODELESS_ROOT")
            .env_remove("CODELESS_CONFIG")
            .env_remove("CODELESS_SOCKET")
            .stdin(Stdio::null())
            .output()
            .unwrap()
    }
}

#[test]
fn nav_goto_a_tilde_path_opens_the_file_under_home() {
    let sandbox = Sandbox::new();
    let output = sandbox.run("path=~/some/file.md");
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let at: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        at["path"],
        sandbox.root.join("home/some/file.md").to_str().unwrap()
    );
}
