//! Git is asked in the directory itself, also when the directory's name
//! is not UTF-8: `pathlamp run --wait git.status` there, as a black box,
//! with a home of its own.
//!
//! macOS refuses such names, so these tests are Linux's.

#![cfg(target_os = "linux")]

mod common;
#[path = "../../pathlamp-core/tests/git_support/mod.rs"]
mod git_support;

use std::ffi::{OsStr, OsString};
use std::fs;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use git_support::{clear_git_variables, fresh_dir, git_command};
use serde_json::Value;

/// A directory with a home and a runtime directory of its own.
struct Sandbox {
    base: PathBuf,
    _temp: tempfile::TempDir,
}

impl Sandbox {
    fn new(name: &str) -> Sandbox {
        let (temp, base) = fresh_dir(name);
        for sub in ["home", "run"] {
            fs::create_dir_all(base.join(sub)).unwrap();
        }
        Sandbox { base, _temp: temp }
    }

    /// A repository in the directory `name`, with `sub/kept.txt` and
    /// `was-<changed>` committed, and the new file `changed`. The file
    /// of its own in the commit shows when the index of one repository
    /// is read over the files of another.
    fn repository(&self, name: &[u8], changed: &str) -> PathBuf {
        let root = self.base.join(OsStr::from_bytes(name));
        fs::create_dir_all(root.join("sub")).unwrap();
        fs::write(root.join("sub/kept.txt"), "kept\n").unwrap();
        fs::write(root.join(format!("was-{changed}")), "was\n").unwrap();
        for args in [
            &["init", "-q", "-b", "main", "."][..],
            &["add", "-A"],
            &["commit", "-q", "-m", "Add kept"],
        ] {
            let done = git_command()
                .arg("-C")
                .arg(&root)
                .args(args)
                .env("HOME", self.base.join("home"))
                .output()
                .unwrap();
            assert!(done.status.success(), "git {args:?}: {done:?}");
        }
        fs::write(root.join(changed), "new\n").unwrap();
        root
    }

    fn pathlamp(&self, dir: &Path) -> Command {
        let mut command = common::pathlamp();
        clear_git_variables(&mut command);
        command
            .args(["run", "--wait", "git.status"])
            .current_dir(dir)
            .env("HOME", self.base.join("home"))
            .env("XDG_RUNTIME_DIR", self.base.join("run"))
            .env("XDG_CACHE_HOME", self.base.join("cache"))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env_remove("PATHLAMP_ROOT")
            .env_remove("PATHLAMP_SOCKET");
        command
    }
}

/// The status and the path of each entry of `git.status` run by
/// `command`, the path without the directories above it.
fn entries(mut command: Command) -> Vec<(String, String)> {
    let output = command.output().unwrap();
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let result: Value = serde_json::from_slice(&output.stdout).unwrap();
    result["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| {
            let path = Path::new(entry["path"].as_str().unwrap());
            (
                entry["status"].as_str().unwrap().to_owned(),
                path.file_name().unwrap().to_str().unwrap().to_owned(),
            )
        })
        .collect()
}

fn untracked(name: &str) -> Vec<(String, String)> {
    vec![("untracked".to_owned(), name.to_owned())]
}

const NAME: &[u8] = b"r\xff";

/// What [`NAME`] is when it is made text.
const TWIN: &str = "r\u{fffd}";

#[test]
fn git_status_lists_the_changes_at_the_top_of_a_directory_of_such_a_name() {
    let sandbox = Sandbox::new("utf-top");
    let root = sandbox.repository(NAME, "mine.txt");
    assert_eq!(entries(sandbox.pathlamp(&root)), untracked("mine.txt"));
}

#[test]
fn git_status_lists_the_changes_from_a_directory_below() {
    let sandbox = Sandbox::new("utf-below");
    let root = sandbox.repository(NAME, "mine.txt");
    assert_eq!(
        entries(sandbox.pathlamp(&root.join("sub"))),
        untracked("mine.txt")
    );
}

#[test]
fn the_twin_s_repository_never_answers() {
    let sandbox = Sandbox::new("utf-twin");
    let root = sandbox.repository(NAME, "mine.txt");
    sandbox.repository(TWIN.as_bytes(), "theirs.txt");
    for dir in [root.clone(), root.join("sub")] {
        assert_eq!(
            entries(sandbox.pathlamp(&dir)),
            untracked("mine.txt"),
            "in {dir:?}"
        );
    }
}

/// The directory of the git on `PATH` goes into a setting that git is
/// given (`core.hooksPath`), and the directory asked about into `-C`:
/// both with their own bytes.
#[test]
fn git_is_given_no_path_made_text() {
    let sandbox = Sandbox::new("utf-args");
    let root = sandbox.repository(NAME, "mine.txt");
    let bin = sandbox.base.join(OsStr::from_bytes(b"b\xff"));
    fs::create_dir_all(&bin).unwrap();
    let path = std::env::var_os("PATH").unwrap();
    let real = std::env::split_paths(&path)
        .map(|dir| dir.join("git"))
        .find(|git| git.is_absolute() && git.is_file())
        .expect("git on PATH");
    let script = format!(
        "#!/bin/sh\n\
         printf '%s\\n' \"$@\" >> '{base}/git.args'\n\
         exec '{real}' \"$@\"\n",
        base = sandbox.base.display(),
        real = real.display()
    );
    fs::write(bin.join("git"), script).unwrap();
    fs::set_permissions(bin.join("git"), fs::Permissions::from_mode(0o755)).unwrap();

    let mut command = sandbox.pathlamp(&root);
    let mut first = bin.clone().into_os_string();
    first.push(":");
    first.push(&path);
    command.env("PATH", first);
    assert_eq!(entries(command), untracked("mine.txt"));

    let given = fs::read(sandbox.base.join("git.args")).unwrap();
    let given: Vec<&[u8]> = given.split(|&byte| byte == b'\n').collect();
    let mut hooks = OsString::from("core.hooksPath=");
    hooks.push(bin.join("git/none"));
    let has = |wanted: &[u8]| given.iter().any(|arg| *arg == wanted);
    assert!(has(&hooks.into_vec()), "core.hooksPath");
    assert!(has(root.as_os_str().as_bytes()), "-C");
}
