//! The viewer's name in the terminal title (ext 3, session-title), on
//! the real binary in a PTY: with `TERM=xterm-256color` a viewer named
//! `review` showing `lib.rs` pushes the reader's title on xterm's title
//! stack, writes `ESC ] 2 ; pathlamp: review · lib.rs ST`, and pops the
//! stack on quit; with `view.title = false` in its configuration it
//! writes none of those. The configuration is the one of a private
//! `XDG_CONFIG_HOME`, and the socket goes to a private runtime
//! directory.

#![cfg(unix)]

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use pathlamp_ptytest::{Harness, Options, Size};

const TIMEOUT: Duration = Duration::from_secs(20);
const SIZE: Size = Size { cols: 80, rows: 24 };

/// Pushes the window title on xterm's title stack.
const PUSH: &str = "\x1b[22;2t";
/// Pops it.
const POP: &str = "\x1b[23;2t";
/// The title of a viewer named `review` showing `lib.rs`.
const TITLE: &str = "\x1b]2;pathlamp: review · lib.rs\x1b\\";

fn pathlamp() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_pathlamp"))
}

/// A private directory: the runtime directory (`run`), the
/// configuration directory (`config/pathlamp/config.toml`, holding
/// `config`) and `lib.rs`.
struct Rig {
    root: PathBuf,
    _dir: tempfile::TempDir,
}

impl Rig {
    fn new(config: &str) -> Rig {
        let dir = common::scratch("st-", "/run/pathlamp/review.sock");
        let root = fs::canonicalize(dir.path()).unwrap();
        fs::create_dir_all(root.join("run")).unwrap();
        fs::create_dir_all(root.join("config").join("pathlamp")).unwrap();
        fs::write(
            root.join("config").join("pathlamp").join("config.toml"),
            config,
        )
        .unwrap();
        fs::write(root.join("lib.rs"), "fn lib() {}\n").unwrap();
        Rig { root, _dir: dir }
    }

    /// Every byte the viewer `review` on `lib.rs` wrote, from its start
    /// to its exit after `q`.
    fn view_and_quit(&self) -> String {
        let line = format!(
            "cd '{root}' && XDG_RUNTIME_DIR='{root}/run' XDG_CONFIG_HOME='{root}/config' \
             exec env -u PATHLAMP_CONFIG -u PATHLAMP_SOCKET -u PATHLAMP_SESSION -u PATHLAMP_ROOT \
             '{bin}' --no-query --session review lib.rs",
            root = self.root.display(),
            bin = pathlamp().display(),
        );
        let options = Options {
            no_query: false,
            ..Options::default()
        };
        assert_eq!(options.term, "xterm-256color");
        let harness = Harness::spawn(Path::new("/bin/sh"), &["-c", &line], SIZE, options).unwrap();
        harness
            .wait_for(|s| s.contains("fn lib()"), TIMEOUT)
            .unwrap_or_else(|e| panic!("the first frame: {e:?}\n{}", harness.screen()));
        harness.send_keys("q").unwrap();
        let status = harness.wait_exit(TIMEOUT).unwrap();
        assert!(status.success(), "{status:?}\n{}", harness.screen());
        String::from_utf8_lossy(&harness.output()).into_owned()
    }
}

#[test]
fn the_viewer_pushes_the_stack_writes_its_title_once_and_pops_on_quit() {
    let bytes = Rig::new("").view_and_quit();
    assert_eq!(bytes.matches(PUSH).count(), 1, "{bytes:?}");
    assert_eq!(bytes.matches(TITLE).count(), 1, "{bytes:?}");
    assert_eq!(bytes.matches(POP).count(), 1, "{bytes:?}");
    let push = bytes.find(PUSH).unwrap();
    let title = bytes.find(TITLE).unwrap();
    let pop = bytes.find(POP).unwrap();
    assert!(push < title && title < pop, "{bytes:?}");
}

#[test]
fn with_view_title_false_the_viewer_writes_no_title_and_no_stack_sequence() {
    // The control: the same viewer without the option writes a title.
    let control = Rig::new("").view_and_quit();
    assert!(control.contains(TITLE), "{control:?}");
    let bytes = Rig::new("[view]\ntitle = false\n").view_and_quit();
    assert!(!bytes.contains("\x1b]2;"), "{bytes:?}");
    assert!(!bytes.contains(PUSH) && !bytes.contains(POP), "{bytes:?}");
}
