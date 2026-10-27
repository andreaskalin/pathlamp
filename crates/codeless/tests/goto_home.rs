//! `nav.goto path=~/…` as a black box: `HOME` is set on the `codeless
//! run` child, since a test cannot change its own environment safely.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use serde_json::Value;

struct Sandbox(PathBuf);

impl Sandbox {
    fn new() -> Sandbox {
        let dir = fs::canonicalize(std::env::temp_dir())
            .unwrap()
            .join(format!("cl-goto-home-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("home/some")).unwrap();
        fs::create_dir_all(dir.join("work")).unwrap();
        fs::write(dir.join("home/some/file.md"), "# Home file\n").unwrap();
        Sandbox(dir)
    }

    fn run(&self, path: &str) -> std::process::Output {
        Command::new(env!("CARGO_BIN_EXE_codeless"))
            .args(["run", "nav.goto", path])
            .current_dir(self.0.join("work"))
            .env("HOME", self.0.join("home"))
            .env("XDG_RUNTIME_DIR", self.0.join("run"))
            .env_remove("CODELESS")
            .env_remove("CODELESS_ROOT")
            .env_remove("CODELESS_CONFIG")
            .env_remove("CODELESS_SOCKET")
            .stdin(Stdio::null())
            .output()
            .unwrap()
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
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
        sandbox.0.join("home/some/file.md").to_str().unwrap()
    );
}
