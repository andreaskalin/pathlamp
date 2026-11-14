//! `CODELESS_SOCKET` and `CODELESS_SESSION` reach every program codeless
//! starts, not only user commands and hooks: the link opener of
//! `nav.external_command` and the program `clip.copy` pipes to. The real
//! binary, with spy programs that write their environment to a file. Every
//! test hands codeless an outer `CODELESS_SOCKET` and `CODELESS_SESSION`
//! of the wrong value, so a program that sees them did not get the
//! session's own, and with no socket neither may be seen.

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use codeless_ptytest::{Harness, Options, Size};

const TIMEOUT: Duration = Duration::from_secs(10);
const SIZE: Size = Size {
    cols: 120,
    rows: 24,
};
const SIGNALS: [&str; 4] = ["SSH_CONNECTION", "SSH_TTY", "DISPLAY", "WAYLAND_DISPLAY"];
/// What a program started without the session's own values would see.
const OUTER: [(&str, &str); 2] = [
    ("CODELESS_SOCKET", "/outer.sock"),
    ("CODELESS_SESSION", "outer"),
];

fn codeless() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_codeless"))
}

/// A private runtime directory with the spies, removed on drop.
struct Rig(PathBuf);

impl Rig {
    fn new() -> Rig {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "cl-sockprog-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir).unwrap();
        Rig(dir)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    fn socket(&self, session: &str) -> PathBuf {
        self.0.join("codeless").join(format!("{session}.sock"))
    }

    /// A program that writes `socket|session` (`unset` for one that is
    /// not in its environment) to the file `env` next to it, whole.
    fn spy(&self) -> PathBuf {
        let path = self.path("spy.sh");
        let out = self.path("env");
        let body = format!(
            "#!/bin/sh\ncat > /dev/null < /dev/null\n\
             printf '%s|%s' \"${{CODELESS_SOCKET-unset}}\" \"${{CODELESS_SESSION-unset}}\" > '{out}.tmp'\n\
             mv '{out}.tmp' '{out}'\n",
            out = out.display()
        );
        fs::write(&path, body).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    /// Waits for the spy to have run, then what it saw.
    fn seen(&self) -> String {
        let out = self.path("env");
        let give_up = Instant::now() + TIMEOUT;
        loop {
            if let Ok(text) = fs::read_to_string(&out) {
                return text;
            }
            assert!(Instant::now() < give_up, "the program never ran");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn ctl(&self, session: &str, args: &[&str]) -> std::process::Output {
        common::command(codeless())
            .args(["ctl", "--session", session])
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

/// The viewer on a document that is one link, set to start the spy for it,
/// once its first frame is up. `args` come before the file.
fn viewer(rig: &Rig, args: &str) -> Harness {
    let doc = rig.path("d.md");
    let mut text = String::from("[x](https://example.org/)\n");
    for n in 1..=30 {
        text.push_str(&format!("\nparagraph {n}\n"));
    }
    fs::write(&doc, text).unwrap();
    let unset: String = SIGNALS.iter().map(|name| format!(" -u {name}")).collect();
    let outer: String = OUTER.iter().map(|(n, v)| format!(" {n}={v}")).collect();
    let line = format!(
        "XDG_RUNTIME_DIR='{dir}' exec env{unset}{outer} '{bin}' --no-query \
         --set nav.external_open=command --set 'nav.external_command={spy}' {args} '{doc}'",
        dir = rig.0.display(),
        bin = codeless().display(),
        spy = rig.spy().display(),
        doc = doc.display(),
    );
    let options = Options {
        no_query: false,
        ..Options::default()
    };
    let harness = Harness::spawn(Path::new("/bin/sh"), &["-c", &line], SIZE, options).unwrap();
    harness
        .wait_for(|s| s.rows().iter().any(|r| !r.is_empty()), TIMEOUT)
        .unwrap();
    harness
}

/// Focuses the first link and follows it.
fn follow(harness: &Harness) {
    harness.send_keys("\t").unwrap();
    harness.send_keys("\r").unwrap();
}

#[test]
fn the_link_opener_gets_the_sessions_socket_and_name() {
    let rig = Rig::new();
    let harness = viewer(&rig, "--session l1");
    follow(&harness);
    assert_eq!(
        rig.seen(),
        format!("{}|l1", rig.socket("l1").display()),
        "the opener's environment"
    );
}

#[test]
fn the_link_opener_gets_neither_with_no_socket_not_even_those_codeless_inherited() {
    let rig = Rig::new();
    let harness = viewer(&rig, "--no-socket");
    follow(&harness);
    assert_eq!(rig.seen(), "unset|unset");
}

/// A headless server with the clipboard policy a command that runs the
/// spy, and the outer variables in its own environment.
struct Headless(Child);

impl Headless {
    fn start(rig: &Rig, session: &str) -> Headless {
        let policy = format!("clipboard=command:{}", rig.spy().display());
        let mut command = common::command(codeless());
        command.args([
            "serve",
            "--headless",
            "--session",
            session,
            "--size",
            "100x30",
            "--set",
            &policy,
        ]);
        for name in SIGNALS {
            command.env_remove(name);
        }
        let child = command
            .envs(OUTER)
            .env("XDG_RUNTIME_DIR", &rig.0)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let server = Headless(child);
        let give_up = Instant::now() + TIMEOUT;
        while rig.ctl(session, &["rpc.ping"]).status.code() != Some(0) {
            assert!(Instant::now() < give_up, "the server did not come up");
            std::thread::sleep(Duration::from_millis(20));
        }
        server
    }
}

impl Drop for Headless {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn the_clipboard_program_gets_the_sessions_socket_and_name() {
    let rig = Rig::new();
    let _server = Headless::start(&rig, "c1");
    let output = rig.ctl("c1", &["clip.copy", "text=hello"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(rig.seen(), format!("{}|c1", rig.socket("c1").display()));
}

#[test]
fn the_clipboard_program_gets_neither_with_no_socket_not_even_those_codeless_inherited() {
    let rig = Rig::new();
    let policy = format!("clipboard=command:{}", rig.spy().display());
    let output = common::command(codeless())
        .args(["run", "--set", &policy, "clip.copy", "text=hello"])
        .envs(OUTER)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(rig.seen(), "unset|unset");
}
