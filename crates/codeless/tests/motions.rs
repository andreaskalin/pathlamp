//! The motions on the real binary: `keys.feed` under `codeless run`
//! reaches the view command, which needs a client, and `codeless FILE`
//! on a terminal moves on `space`, `G` and `g g`.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use codeless_ptytest::{Harness, Options, Size};
use serde_json::Value;

const TIMEOUT: Duration = Duration::from_secs(10);
const SIZE: Size = Size { cols: 80, rows: 24 };

fn codeless() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_codeless"))
}

fn fixture(name: &str) -> PathBuf {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
        .join(name)
        .canonicalize()
        .unwrap()
}

#[test]
fn keys_feed_g_g_under_codeless_run_dispatches_the_bound_view_command() {
    let output = Command::new(codeless())
        .args(["run", "keys.feed", "keys=g g"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    let result: Value = serde_json::from_slice(&output.stdout).unwrap();
    let ran = &result["dispatched"][0];
    assert_eq!(ran["command"], "view.goto target=line value=1");
    // `codeless run` has no client, so the view command has no view.
    assert_eq!(ran["error"]["code"], 1006);
    assert_eq!(ran["error"]["data"]["kind"], "view.no_client");
}

#[test]
fn space_g_and_g_g_move_the_document_on_a_terminal() {
    let file = fixture("fixtures/markdown/prompt.md");
    let harness = Harness::spawn(
        codeless(),
        &[file.to_str().unwrap()],
        SIZE,
        Options::default(),
    )
    .unwrap();
    let first = "We've discussed a tool for viewing files";
    harness.wait_for(|s| s.contains(first), TIMEOUT).unwrap();

    harness.send_keys(" ").unwrap();
    harness.wait_for(|s| !s.contains(first), TIMEOUT).unwrap();

    harness.send_keys("G").unwrap();
    harness
        .wait_for(
            |s| s.contains("The script engine can combine modules"),
            TIMEOUT,
        )
        .unwrap();

    harness.send_keys("gg").unwrap();
    harness.wait_for(|s| s.contains(first), TIMEOUT).unwrap();

    harness.send_keys("q").unwrap();
    assert_eq!(harness.wait_exit(TIMEOUT).unwrap().exit_code(), 0);
}
