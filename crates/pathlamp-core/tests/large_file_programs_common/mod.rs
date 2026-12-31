//! What the tests of hooks and user commands beside a large file share
//! (release 5, programs-wait-for-a-large-file): a directory of programs, and
//! a [`Reader`] whose session has them declared.
#![allow(dead_code)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::Instant;

use pathlamp_core::Session;
use pathlamp_core::config_files::{ConfigSpec, load};

use super::large_file_common::{Reader, WATCHDOG};

pub const COMMANDS: &str = "stdout = \"commands\"";

/// Programs, and the configuration that declares them.
pub struct Programs {
    dir: PathBuf,
    _tmp: tempfile::TempDir,
}

impl Programs {
    pub fn new() -> Programs {
        let tmp = tempfile::Builder::new()
            .prefix("pathlamp-large-programs-")
            .tempdir()
            .unwrap();
        let dir = fs::canonicalize(tmp.path()).unwrap();
        Programs { dir, _tmp: tmp }
    }

    pub fn path(&self, name: &str) -> String {
        self.dir.join(name).to_str().unwrap().to_owned()
    }

    /// An executable `#!/bin/sh` program running `body`; its path.
    pub fn program(&self, name: &str, body: &str) -> String {
        let path = self.dir.join(name);
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        self.path(name)
    }

    /// A program that prints `lines`.
    pub fn printing(&self, name: &str, lines: &[&str]) -> String {
        self.program(name, &format!("cat <<'END'\n{}\nEND", lines.join("\n")))
    }

    /// A reader with a loop and a change poster, whose `doc.read` jobs are
    /// held and whose configuration is `config`.
    pub fn reader(&self, config: &str) -> Reader {
        let file = self.dir.join("config.toml");
        fs::write(&file, config).unwrap();
        let session = Session::with_config(
            &[],
            load(ConfigSpec {
                file: Some(file),
                ..ConfigSpec::default()
            }),
        );
        assert_eq!(session.config_issues(), []);
        Reader::with(session, true)
    }
}

/// `[hooks."<event>"]` running `program`, with `fields` added.
pub fn hook(event: &str, program: &str, fields: &str) -> String {
    format!("[hooks.\"{event}\"]\nrun = \"{program}\"\n{fields}\n")
}

/// `[commands.<name>]` running `program`, with `fields` added.
pub fn command(name: &str, program: &str, fields: &str) -> String {
    format!("[commands.{name}]\nrun = \"{program}\"\n{fields}\n")
}

pub fn open_line(path: &str) -> String {
    format!("doc.open path='{path}'")
}

impl Reader {
    /// Turns the loop until `condition` holds.
    #[track_caller]
    pub fn until(&mut self, what: &str, mut condition: impl FnMut(&mut Reader) -> bool) {
        let give_up = Instant::now() + WATCHDOG;
        while !condition(self) {
            assert!(Instant::now() < give_up, "never: {what}");
            std::thread::yield_now();
            self.session.collect_jobs();
        }
    }
}
