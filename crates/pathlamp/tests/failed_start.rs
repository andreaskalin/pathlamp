//! A viewer that fails to take the terminal has given it back when it ends.
//! Story lifecycle-half-entered. The failure is injected by a hook of debug
//! builds, `PATHLAMP_DEBUG_FAIL_ENTER`.

#![cfg(all(unix, debug_assertions))]

use std::fs;
use std::path::Path;
use std::time::Duration;

use pathlamp_ptytest::{Harness, Modes, Options, Size};

const TIMEOUT: Duration = Duration::from_secs(20);

const SIZE: Size = Size { cols: 80, rows: 24 };

#[test]
fn an_error_after_raw_mode_is_taken_gives_the_terminal_back_and_is_said() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("a.md");
    fs::write(&file, "# A\n").unwrap();
    let env = |name: &str, value: &Path| (name.to_owned(), value.display().to_string());
    let options = Options {
        env: vec![
            env("PATHLAMP_DEBUG_FAIL_ENTER", Path::new("1")),
            env("XDG_RUNTIME_DIR", dir.path()),
            env("XDG_STATE_HOME", &dir.path().join("state")),
            env("XDG_CONFIG_HOME", &dir.path().join("config")),
            env("XDG_CACHE_HOME", &dir.path().join("cache")),
        ],
        ..Options::default()
    };
    let program = Path::new(env!("CARGO_BIN_EXE_pathlamp"));
    let file = file.display().to_string();
    let harness = Harness::spawn(program, &[&file], SIZE, options).unwrap();
    let status = harness.wait_exit(TIMEOUT).unwrap();
    let output = String::from_utf8_lossy(&harness.output()).into_owned();
    assert_eq!(status.exit_code(), 1, "{output:?}");
    let restored = Modes {
        raw: false,
        alternate_screen: false,
        cursor_visible: true,
        bracketed_paste: false,
    };
    assert_eq!(harness.modes().unwrap(), restored, "{output:?}");
    // On the shell's screen, not on the one that was left.
    let (_, after) = output.rsplit_once("\x1b[?1049l").expect("left");
    assert!(after.contains("injected failure"), "{output:?}");
}
