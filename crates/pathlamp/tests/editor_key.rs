//! `E` on the real binary in a PTY, in every shipped profile: it starts
//! the reader's editor on the file at the line the viewer is at, and the
//! viewer is there again at the same place afterwards. The editor is a
//! stub of the test's own, which waits for a line before it exits.

#![cfg(unix)]

mod common;

use std::fmt::Write as _;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::Duration;

use pathlamp_ptytest::{Harness, Options, Screen, Size};

/// Generous, so a loaded machine does not fail a test; every wait ends
/// as soon as its predicate holds.
const TIMEOUT: Duration = Duration::from_secs(20);

const SIZE: Size = Size { cols: 80, rows: 24 };

/// What the stub editor prints before it reads.
const PROMPT: &str = "QUOKKA>";

/// The line the viewer is at, as the status line says it: `44/200`.
fn line_at(screen: &Screen) -> Option<usize> {
    let status = screen.rows().last()?;
    let place = status.split_whitespace().find(|w| w.ends_with("/200"))?;
    place.strip_suffix("/200")?.parse().ok()
}

fn capital_e_opens_the_editor_and_the_viewer_comes_back(profile: &str) {
    let dir = common::scratch("cl-edk-", "/run/pathlamp/edk.sock");
    let root = fs::canonicalize(dir.path()).unwrap();
    fs::create_dir_all(root.join("run")).unwrap();
    fs::create_dir_all(root.join("bin")).unwrap();
    let document = root.join("doc.txt");
    let mut text = String::new();
    for n in 1..=200 {
        writeln!(text, "row {n:03} of the document").unwrap();
    }
    fs::write(&document, text).unwrap();
    let config = root.join("config.toml");
    fs::write(&config, "").unwrap();
    let arguments = root.join("vim.args");
    let editor = root.join("bin").join("vim");
    fs::write(
        &editor,
        format!(
            "#!/bin/sh\nprintf '%s\\n' \"$@\" > '{}'\nprintf '{PROMPT} '\nread line\n",
            arguments.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&editor, fs::Permissions::from_mode(0o755)).unwrap();

    let line = format!(
        "exec env -u VISUAL -u PATHLAMP_CONFIG -u PATHLAMP_SOCKET -u PATHLAMP_SESSION \
         -u XDG_CONFIG_HOME -u XDG_STATE_HOME -u XDG_CACHE_HOME \
         HOME='{root}' XDG_RUNTIME_DIR='{root}/run' EDITOR=vim \
         PATH='{root}/bin:/usr/bin:/bin' \
         '{binary}' --no-query --config '{config}' --keys {profile} '{document}:42'",
        root = root.display(),
        binary = env!("CARGO_BIN_EXE_pathlamp"),
        config = config.display(),
        document = document.display(),
    );
    let options = Options {
        no_query: false,
        ..Options::default()
    };
    let harness = Harness::spawn(Path::new("/bin/sh"), &["-c", &line], SIZE, options).unwrap();
    harness
        .wait_for(|s| s.contains("row 042 of the document"), TIMEOUT)
        .unwrap();
    // A page down, so that the line is not only the one opened at. The
    // status line says which line the viewer is at.
    harness.send_keys("\x1b[6~").unwrap();
    harness
        .wait_for(|s| line_at(s).is_some_and(|line| line > 42), TIMEOUT)
        .unwrap();
    let at = line_at(&harness.screen()).unwrap();
    let before = harness.screen().rows().to_vec();

    harness.send_keys("E").unwrap();
    harness
        .wait_for(|s| s.contains(PROMPT), TIMEOUT)
        .unwrap_or_else(|error| panic!("{profile}: the editor did not start: {error}"));
    assert_eq!(
        fs::read_to_string(&arguments).unwrap(),
        format!("+call cursor({at},1)\n{}\n", document.display())
    );
    harness.send_keys("done\r").unwrap();
    harness
        .wait_for(|s| s.rows() == before, TIMEOUT)
        .unwrap_or_else(|error| panic!("{profile}: the viewer is not as before: {error}"));
    harness.send_keys("q").unwrap();
    assert_eq!(harness.wait_exit(TIMEOUT).unwrap().exit_code(), 0);
}

#[test]
fn capital_e_opens_the_editor_in_the_vi_profile() {
    capital_e_opens_the_editor_and_the_viewer_comes_back("vi");
}

#[test]
fn capital_e_opens_the_editor_in_the_less_profile() {
    capital_e_opens_the_editor_and_the_viewer_comes_back("less");
}

#[test]
fn capital_e_opens_the_editor_in_the_emacs_profile() {
    capital_e_opens_the_editor_and_the_viewer_comes_back("emacs");
}
