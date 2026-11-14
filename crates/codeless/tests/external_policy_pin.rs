//! Regression pins for the external URL policy: what holds today and must
//! keep holding. They are not red tests. The spies are the ones of
//! `external_policy.rs`; the first test proves they would notice a spawn,
//! so that "nothing was started" there is not vacuous.

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

const BROWSERS: [&str; 8] = [
    "xdg-open",
    "open",
    "sensible-browser",
    "x-www-browser",
    "firefox",
    "wslview",
    "start",
    "cmd.exe",
];

fn codeless() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_codeless"))
}

struct Rig(PathBuf);

impl Rig {
    fn new() -> Rig {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "cl-extpin-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(dir.join("bin")).unwrap();
        fs::create_dir_all(dir.join("marks")).unwrap();
        let rig = Rig(dir);
        for name in BROWSERS {
            let body = format!("echo \"$0 $*\" >> '{}/marks/{name}'", rig.0.display());
            rig.script(&format!("bin/{name}"), &body);
        }
        rig
    }

    fn script(&self, name: &str, body: &str) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    fn path_var(&self) -> String {
        format!("{}/bin:/usr/bin:/bin", self.0.display())
    }

    fn started(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(self.0.join("marks"))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    fn ctl(&self, args: &[&str]) -> Output {
        common::command(codeless())
            .args(["ctl", "--session", "pin"])
            .args(args)
            .env("XDG_RUNTIME_DIR", &self.0)
            .output()
            .unwrap()
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Headless(Child);

impl Drop for Headless {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Runs a script a test has just written. Another test's thread may
/// be between `fork` and `exec` with the script still open for
/// writing, and the kernel then refuses to run it ("text file busy"):
/// try again until that thread has gone on.
fn run(command: &mut Command) -> std::process::ExitStatus {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        match command.status() {
            Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy => {
                assert!(Instant::now() < deadline, "the script stayed busy");
                std::thread::sleep(Duration::from_millis(10));
            }
            status => return status.unwrap(),
        }
    }
}

#[test]
fn the_spy_browsers_record_a_spawn_by_name_on_the_path() {
    let rig = Rig::new();
    for name in BROWSERS {
        let status = run(Command::new(name)
            .arg("https://example.org")
            .env("PATH", rig.path_var()));
        assert!(status.success(), "{name}");
    }
    assert_eq!(rig.started().len(), BROWSERS.len());
}

#[test]
fn the_argument_spy_tells_a_newline_in_one_argument_from_two_arguments() {
    let rig = Rig::new();
    let out = rig.0.join("out");
    let spy = rig.script(
        "spy.sh",
        &format!(
            "for a in \"$@\"; do printf '%s\\0' \"$a\"; done > '{out}.args'\n\
             printf '%s' \"$#\" > '{out}'",
            out = out.display()
        ),
    );
    assert!(run(Command::new(&spy).args(["a\nb", "", "-x y"])).success());
    assert_eq!(fs::read_to_string(&out).unwrap(), "3");
    assert_eq!(
        fs::read(format!("{}.args", out.display())).unwrap(),
        b"a\nb\0\0-x y\0"
    );
}

#[test]
fn nav_follow_on_an_external_url_reports_it_and_copies_and_spawns_nothing() {
    let rig = Rig::new();
    let sink = rig.script("sink.sh", "cat > \"$1\"");
    let clip = rig.0.join("clip");
    let doc = rig.0.join("d.md");
    fs::write(&doc, "[x](https://example.org/a)\n").unwrap();
    let policy = format!("clipboard=command:{} {}", sink.display(), clip.display());
    let server = common::command(codeless())
        .args([
            "serve",
            "--headless",
            "--session",
            "pin",
            "--size",
            "100x30",
        ])
        .args(["--set", &policy])
        .env("XDG_RUNTIME_DIR", &rig.0)
        .env("PATH", rig.path_var())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let _server = Headless(server);
    let give_up = Instant::now() + Duration::from_secs(10);
    while rig.ctl(&["rpc.ping"]).status.code() != Some(0) {
        assert!(Instant::now() < give_up, "the server did not come up");
        std::thread::sleep(Duration::from_millis(20));
    }
    let opened = rig.ctl(&["doc.open", &format!("path={}", doc.display())]);
    assert_eq!(opened.status.code(), Some(0), "{opened:?}");
    let followed = rig.ctl(&["nav.follow", "link=l1"]);
    assert_eq!(followed.status.code(), Some(0), "{followed:?}");
    let result: Value = serde_json::from_slice(&followed.stdout).unwrap();
    assert_eq!(result["kind"], "external");
    assert_eq!(result["url"], json!("https://example.org/a"));
    std::thread::sleep(Duration::from_millis(700));
    assert!(!clip.exists(), "nav.follow copied");
    assert!(rig.started().is_empty(), "{:?}", rig.started());
}
