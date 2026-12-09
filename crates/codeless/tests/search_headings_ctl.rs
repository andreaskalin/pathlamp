//! `search.headings` as a black box: `codeless ctl doc.open`, then
//! `codeless ctl search.headings`, against a headless server.

mod common;

use std::path::PathBuf;
use std::process::{Child, Stdio};
use std::time::{Duration, Instant};

use serde_json::Value;

struct Server {
    child: Child,
    _runtime: tempfile::TempDir,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn ctl(runtime: &PathBuf, args: &[&str]) -> std::process::Output {
    common::codeless()
        .args(["ctl", "--session", "sh"])
        .args(args)
        .env("XDG_RUNTIME_DIR", runtime)
        .env_remove("CODELESS_SOCKET")
        .output()
        .unwrap()
}

#[test]
fn ctl_opens_a_document_and_lists_its_ranked_headings() {
    let dir = tempfile::Builder::new()
        .prefix("codeless-headings-")
        .tempdir()
        .unwrap();
    let runtime = dir.path().to_path_buf();
    let doc = runtime.join("doc.md");
    std::fs::write(&doc, "# Top\n\n## Refinement\n\n## Acceptance criteria\n").unwrap();
    let child = common::codeless()
        .args(["serve", "--headless", "--session", "sh", "--size", "100x30"])
        .env("XDG_RUNTIME_DIR", &runtime)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let _server = Server {
        child,
        _runtime: dir,
    };
    let give_up = Instant::now() + Duration::from_secs(20);
    while ctl(&runtime, &["rpc.ping"]).status.code() != Some(0) {
        assert!(Instant::now() < give_up, "the server never answered");
        std::thread::sleep(Duration::from_millis(20));
    }
    let path = format!("path={}", doc.display());
    assert_eq!(ctl(&runtime, &["doc.open", &path]).status.code(), Some(0));
    let output = ctl(&runtime, &["search.headings", "pattern=refine"]);
    assert_eq!(output.status.code(), Some(0));
    let answer: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(answer["complete"], true);
    assert_eq!(answer["headings"][0]["text"], "Refinement");
}
