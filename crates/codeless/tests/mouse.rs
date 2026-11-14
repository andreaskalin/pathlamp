//! Mouse reporting in the viewer, on the real binary in a PTY: the three
//! modes (1000, 1002, 1006, never 1003) are turned on at start and off
//! however codeless ends, `--mouse=never` and the option `term.mouse`
//! keep them off, and `codeless ctl term.mouse` reports and changes
//! them. Verified on the bytes codeless writes.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use codeless_ptytest::{Harness, Options, Screen, Signal, Size};
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(10);
const SIZE: Size = Size { cols: 80, rows: 24 };

const MOUSE_ON: &str = "\x1b[?1000h\x1b[?1002h\x1b[?1006h";
const MOUSE_OFF: &str = "\x1b[?1006l\x1b[?1002l\x1b[?1000l";

fn codeless() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_codeless"))
}

fn fixture() -> PathBuf {
    Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/markdown/blocks.md"
    ))
    .canonicalize()
    .unwrap()
}

/// A private directory for the socket and configuration files, removed
/// on drop.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Scratch {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "cl-mouse-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }

    /// `codeless ctl --session NAME ARGS…` against this runtime
    /// directory.
    fn ctl(&self, session: &str, args: &[&str]) -> Output {
        common::command(codeless())
            .args(["ctl", "--session", session])
            .args(args)
            .env("XDG_RUNTIME_DIR", &self.0)
            .output()
            .unwrap()
    }

    /// `ctl`'s result, which must have succeeded.
    fn ctl_result(&self, session: &str, args: &[&str]) -> Value {
        let output = self.ctl(session, args);
        assert_eq!(output.status.code(), Some(0), "{args:?}: {output:?}");
        serde_json::from_slice(&output.stdout).unwrap()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn status_line(screen: &Screen) -> String {
    screen.rows().last().unwrap().clone()
}

/// The viewer on the fixture with `args`, as the direct child, once its
/// first frame is up.
fn view(scratch: &Scratch, args: &str) -> Harness {
    let line = format!(
        "XDG_RUNTIME_DIR='{}' exec '{}' --no-query {args} '{}'",
        scratch.0.display(),
        codeless().display(),
        fixture().display()
    );
    let options = Options {
        no_query: false,
        ..Options::default()
    };
    let harness = Harness::spawn(Path::new("/bin/sh"), &["-c", &line], SIZE, options).unwrap();
    harness
        .wait_for(|s| !status_line(s).is_empty(), TIMEOUT)
        .unwrap();
    harness
}

fn written(harness: &Harness) -> String {
    String::from_utf8_lossy(&harness.output()).into_owned()
}

fn quit(harness: &Harness) {
    harness.send_keys("q").unwrap();
    assert_eq!(harness.wait_exit(TIMEOUT).unwrap().exit_code(), 0);
}

/// The modes were turned on once, then cleared once, after.
fn assert_on_then_off(bytes: &str) {
    assert_eq!(bytes.matches(MOUSE_ON).count(), 1, "{bytes:?}");
    assert_eq!(bytes.matches(MOUSE_OFF).count(), 1, "{bytes:?}");
    assert!(
        bytes.find(MOUSE_ON).unwrap() < bytes.find(MOUSE_OFF).unwrap(),
        "{bytes:?}"
    );
}

/// No mouse mode at all, on or off, and never 1003.
fn assert_no_mouse_mode(bytes: &str) {
    for mode in ["1000", "1002", "1003", "1006"] {
        assert!(
            !bytes.contains(&format!("\x1b[?{mode}")),
            "{mode}: {bytes:?}"
        );
    }
}

#[test]
fn starting_turns_on_exactly_modes_1000_1002_and_1006_and_never_1003() {
    let scratch = Scratch::new();
    let harness = view(&scratch, "--no-socket");
    let bytes = written(&harness);
    assert_eq!(bytes.matches(MOUSE_ON).count(), 1, "{bytes:?}");
    assert!(!bytes.contains("1003"), "{bytes:?}");
    assert!(!bytes.contains(MOUSE_OFF), "{bytes:?}");
    quit(&harness);
}

#[test]
fn q_clears_the_three_modes() {
    let scratch = Scratch::new();
    let harness = view(&scratch, "--no-socket");
    quit(&harness);
    assert_on_then_off(&written(&harness));
}

#[test]
fn sigterm_clears_the_three_modes() {
    let scratch = Scratch::new();
    let harness = view(&scratch, "--no-socket");
    harness.signal(Signal::Term).unwrap();
    assert_eq!(harness.wait_exit(TIMEOUT).unwrap().exit_code(), 128 + 15);
    assert_on_then_off(&written(&harness));
}

#[test]
fn sighup_clears_the_three_modes() {
    let scratch = Scratch::new();
    let harness = view(&scratch, "--no-socket");
    harness.signal(Signal::Hup).unwrap();
    assert_eq!(harness.wait_exit(TIMEOUT).unwrap().exit_code(), 128 + 1);
    assert_on_then_off(&written(&harness));
}

#[cfg(debug_assertions)]
#[test]
fn a_panic_clears_the_three_modes() {
    let harness = Harness::spawn(codeless(), &["--debug-panic"], SIZE, Options::default()).unwrap();
    assert_eq!(harness.wait_exit(TIMEOUT).unwrap().exit_code(), 101);
    assert_on_then_off(&written(&harness));
}

#[test]
fn mouse_never_writes_no_mouse_mode_at_all() {
    let scratch = Scratch::new();
    for args in ["--no-socket --mouse=never", "--no-socket --mouse never"] {
        let harness = view(&scratch, args);
        quit(&harness);
        assert_no_mouse_mode(&written(&harness));
    }
}

#[test]
fn mouse_auto_turns_the_modes_on_and_off_as_without_it() {
    let scratch = Scratch::new();
    let harness = view(&scratch, "--no-socket --mouse=auto");
    quit(&harness);
    assert_on_then_off(&written(&harness));
}

#[test]
fn the_option_term_mouse_never_writes_no_mouse_mode_at_all() {
    let scratch = Scratch::new();
    let config = scratch.0.join("config.toml");
    fs::write(&config, "term.mouse = \"never\"\n").unwrap();
    let from_file = view(
        &scratch,
        &format!("--no-socket --config '{}'", config.display()),
    );
    quit(&from_file);
    assert_no_mouse_mode(&written(&from_file));

    let from_set = view(&scratch, "--no-socket --set term.mouse=never");
    quit(&from_set);
    assert_no_mouse_mode(&written(&from_set));
}

#[test]
fn ctl_term_mouse_reports_reporting_on() {
    let scratch = Scratch::new();
    let harness = view(&scratch, "--session m1");
    assert_eq!(
        scratch.ctl_result("m1", &["term.mouse"]),
        json!({ "enabled": true })
    );
    quit(&harness);
}

#[test]
fn ctl_term_mouse_enabled_false_clears_the_modes_and_reports_off() {
    let scratch = Scratch::new();
    let harness = view(&scratch, "--session m2");
    assert_eq!(
        scratch.ctl_result("m2", &["term.mouse", "enabled=false"]),
        json!({ "enabled": false })
    );
    harness
        .wait_for_output(
            |bytes| String::from_utf8_lossy(bytes).contains(MOUSE_OFF),
            TIMEOUT,
        )
        .unwrap();
    assert_eq!(
        scratch.ctl_result("m2", &["term.mouse"]),
        json!({ "enabled": false })
    );
    quit(&harness);
    // Already off: quitting clears nothing more.
    assert_on_then_off(&written(&harness));
}

#[test]
fn ctl_term_mouse_under_mouse_never_reports_off_and_refuses_on_with_1004() {
    let scratch = Scratch::new();
    let harness = view(&scratch, "--session m3 --mouse=never");
    assert_eq!(
        scratch.ctl_result("m3", &["term.mouse"]),
        json!({ "enabled": false })
    );
    let refused = scratch.ctl("m3", &["term.mouse", "enabled=true"]);
    assert_eq!(refused.status.code(), Some(1), "{refused:?}");
    let error: Value = serde_json::from_slice(&refused.stderr).unwrap();
    assert_eq!(error["code"], 1004, "{error}");
    assert_eq!(error["data"]["kind"], "term.mouse_never");
    quit(&harness);
    assert_no_mouse_mode(&written(&harness));
}

/// `/bin/sh` as an interactive shell with job control, once it prompts.
fn job_control_shell() -> Harness {
    let options = Options {
        no_query: false,
        ..Options::default()
    };
    let harness = Harness::spawn(
        Path::new("/bin/sh"),
        &["+o", "emacs", "+o", "vi", "-i"],
        SIZE,
        options,
    )
    .unwrap();
    harness.wait_for(prompt_last, TIMEOUT).unwrap();
    harness
}

/// Whether the shell's prompt (`$`, or `#` for root) is the last line
/// with anything on it.
fn prompt_last(screen: &Screen) -> bool {
    screen
        .rows()
        .iter()
        .rev()
        .find(|row| !row.is_empty())
        .is_some_and(|row| row.ends_with(['$', '#']))
}

#[test]
fn suspending_clears_the_modes_and_resuming_turns_them_on_again() {
    let harness = job_control_shell();
    let line = format!(
        "'{}' --no-query --no-socket '{}'\r",
        codeless().display(),
        fixture().display()
    );
    harness.send_keys(&line).unwrap();
    harness
        .wait_for_output(
            |bytes| String::from_utf8_lossy(bytes).contains(MOUSE_ON),
            TIMEOUT,
        )
        .unwrap();
    harness.send_raw(&[0x1a]).unwrap();
    harness
        .wait_for(|s| s.contains("Stopped") && prompt_last(s), TIMEOUT)
        .unwrap();
    assert_on_then_off(&written(&harness));
    harness.send_keys("fg\r").unwrap();
    harness
        .wait_for_output(
            |bytes| String::from_utf8_lossy(bytes).matches(MOUSE_ON).count() == 2,
            TIMEOUT,
        )
        .unwrap();
    harness.send_keys("q").unwrap();
    let bytes = harness
        .wait_for_output(
            |bytes| String::from_utf8_lossy(bytes).matches(MOUSE_OFF).count() == 2,
            TIMEOUT,
        )
        .unwrap();
    let bytes = String::from_utf8_lossy(&bytes);
    assert!(
        bytes.rfind(MOUSE_ON).unwrap() < bytes.rfind(MOUSE_OFF).unwrap(),
        "{bytes:?}"
    );
}

const ALT_SCREEN_LEAVE: &str = "\x1b[?1049l";

#[test]
fn ctl_term_mouse_toggles_without_leaving_the_alternate_screen() {
    let scratch = Scratch::new();
    let harness = view(&scratch, "--session m4");
    let mouse = |args: &[&str]| scratch.ctl_result("m4", &[&["term.mouse"], args].concat());
    let count = |sequence: &str| written(&harness).matches(sequence).count();

    // Reporting state writes nothing.
    assert_eq!(mouse(&[]), json!({ "enabled": true }));
    assert_eq!(count(MOUSE_OFF), 0);
    assert_eq!(count(MOUSE_ON), 1);

    assert_eq!(mouse(&["enabled=false"]), json!({ "enabled": false }));
    harness
        .wait_for_output(
            |bytes| String::from_utf8_lossy(bytes).contains(MOUSE_OFF),
            TIMEOUT,
        )
        .unwrap();
    // The second one is a no-op that succeeds.
    assert_eq!(mouse(&["enabled=false"]), json!({ "enabled": false }));
    assert_eq!(mouse(&[]), json!({ "enabled": false }));
    assert_eq!(count(MOUSE_OFF), 1);

    // Back on: exactly the startup request, never 1003.
    assert_eq!(mouse(&["enabled=true"]), json!({ "enabled": true }));
    harness
        .wait_for_output(
            |bytes| String::from_utf8_lossy(bytes).matches(MOUSE_ON).count() == 2,
            TIMEOUT,
        )
        .unwrap();
    assert_eq!(mouse(&["enabled=true"]), json!({ "enabled": true }));
    assert_eq!(count(MOUSE_ON), 2);
    assert_eq!(count(MOUSE_OFF), 1);
    let bytes = written(&harness);
    assert!(!bytes.contains("1003"), "{bytes:?}");
    assert!(!bytes.contains(ALT_SCREEN_LEAVE), "{bytes:?}");
    quit(&harness);
}

#[test]
fn ctl_term_mouse_toggle_flips_the_state_and_returns_it() {
    let scratch = Scratch::new();
    let harness = view(&scratch, "--session m7");
    let toggle = || scratch.ctl_result("m7", &["term.mouse", "toggle=true"]);
    assert_eq!(toggle(), json!({ "enabled": false }));
    harness
        .wait_for_output(
            |bytes| String::from_utf8_lossy(bytes).contains(MOUSE_OFF),
            TIMEOUT,
        )
        .unwrap();
    assert_eq!(
        scratch.ctl_result("m7", &["term.mouse"]),
        json!({ "enabled": false })
    );
    assert_eq!(toggle(), json!({ "enabled": true }));
    harness
        .wait_for_output(
            |bytes| String::from_utf8_lossy(bytes).matches(MOUSE_ON).count() == 2,
            TIMEOUT,
        )
        .unwrap();
    quit(&harness);
}

#[test]
fn ctl_term_mouse_toggle_with_enabled_is_invalid_params_and_changes_nothing() {
    let scratch = Scratch::new();
    let harness = view(&scratch, "--session m8");
    let refused = scratch.ctl("m8", &["term.mouse", "toggle=true", "enabled=false"]);
    assert_eq!(refused.status.code(), Some(1), "{refused:?}");
    let error: Value = serde_json::from_slice(&refused.stderr).unwrap();
    assert_eq!(error["code"], -32602, "{error}");
    assert_eq!(
        scratch.ctl_result("m8", &["term.mouse"]),
        json!({ "enabled": true })
    );
    quit(&harness);
}

#[test]
fn ctl_term_mouse_toggle_under_mouse_never_is_refused_with_1004() {
    let scratch = Scratch::new();
    let harness = view(&scratch, "--session m9 --mouse=never");
    let refused = scratch.ctl("m9", &["term.mouse", "toggle=true"]);
    assert_eq!(refused.status.code(), Some(1), "{refused:?}");
    let error: Value = serde_json::from_slice(&refused.stderr).unwrap();
    assert_eq!(error["code"], 1004, "{error}");
    assert_eq!(error["data"]["kind"], "term.mouse_never");
    quit(&harness);
}

#[test]
fn the_status_line_shows_mouse_then_mouse_off_after_ctl_releases_it() {
    let scratch = Scratch::new();
    let harness = view(&scratch, "--session m5");
    harness
        .wait_for(|s| status_line(s).contains("mouse  "), TIMEOUT)
        .unwrap();
    scratch.ctl_result("m5", &["term.mouse", "enabled=false"]);
    harness
        .wait_for(|s| status_line(s).contains("mouse off  "), TIMEOUT)
        .unwrap();
    scratch.ctl_result("m5", &["term.mouse", "enabled=true"]);
    harness
        .wait_for(
            |s| status_line(s).contains("mouse  ") && !status_line(s).contains("mouse off"),
            TIMEOUT,
        )
        .unwrap();
    quit(&harness);
}

/// The status line once the mouse indicator has settled on `word`,
/// which is `mouse` or `mouse off`.
fn indicator(harness: &Harness, word: &str) -> String {
    let at = |s: &Screen| status_line(s).contains(&format!("{word}  "));
    harness
        .wait_for(
            |s| at(s) && (word == "mouse off" || !status_line(s).contains("mouse off")),
            TIMEOUT,
        )
        .unwrap();
    status_line(&harness.screen())
}

#[test]
fn the_key_m_releases_and_takes_back_the_mouse_in_every_profile() {
    for (index, profile) in ["vi", "emacs", "less"].into_iter().enumerate() {
        let scratch = Scratch::new();
        let session = format!("mk{index}");
        let harness = view(
            &scratch,
            &format!("--session {session} --profile {profile}"),
        );
        indicator(&harness, "mouse");
        harness.send_keys("M").unwrap();
        indicator(&harness, "mouse off");
        assert_eq!(
            scratch.ctl_result(&session, &["term.mouse"]),
            json!({ "enabled": false }),
            "{profile}"
        );
        harness.send_keys("M").unwrap();
        indicator(&harness, "mouse");
        assert_eq!(
            scratch.ctl_result(&session, &["term.mouse"]),
            json!({ "enabled": true }),
            "{profile}"
        );
        quit(&harness);
    }
}

#[test]
fn keys_feed_m_toggles_the_mouse_and_the_status_line_follows_in_the_next_render() {
    let scratch = Scratch::new();
    let harness = view(&scratch, "--session mf");
    let last_line = || {
        let rendered = scratch.ctl_result("mf", &["view.render"]);
        rendered["lines"]
            .as_array()
            .unwrap()
            .last()
            .unwrap()
            .as_str()
            .unwrap()
            .to_owned()
    };
    assert!(last_line().contains("mouse  "), "{}", last_line());
    scratch.ctl_result("mf", &["keys.feed", "keys=M"]);
    assert!(last_line().contains("mouse off  "), "{}", last_line());
    scratch.ctl_result("mf", &["keys.feed", "keys=M"]);
    assert!(
        last_line().contains("mouse  ") && !last_line().contains("mouse off"),
        "{}",
        last_line()
    );
    quit(&harness);
}

#[test]
fn the_key_and_the_command_leave_the_same_status_line() {
    let scratch = Scratch::new();
    let harness = view(&scratch, "--session md");
    harness.send_keys("M").unwrap();
    let by_key = indicator(&harness, "mouse off");
    scratch.ctl_result("md", &["term.mouse", "enabled=true"]);
    indicator(&harness, "mouse");
    scratch.ctl_result("md", &["term.mouse", "enabled=false"]);
    assert_eq!(indicator(&harness, "mouse off"), by_key);
    quit(&harness);
}

#[test]
fn the_key_m_under_mouse_never_does_nothing_observable() {
    let scratch = Scratch::new();
    let harness = view(&scratch, "--session mn --mouse=never");
    let before = indicator(&harness, "no mouse");
    harness.send_keys("M").unwrap();
    // The refusal, were it shown, is drawn within a frame of the key.
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(status_line(&harness.screen()), before);
    quit(&harness);
    assert_no_mouse_mode(&written(&harness));
}

#[test]
fn the_status_line_shows_no_mouse_under_mouse_never() {
    let scratch = Scratch::new();
    let harness = view(&scratch, "--session m6 --mouse=never");
    harness
        .wait_for(|s| status_line(s).contains("no mouse  "), TIMEOUT)
        .unwrap();
    quit(&harness);
}
