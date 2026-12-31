//! The pseudo-terminal harness, driving the real `pathlamp` binary and
//! the `pathlamp-pty-probe` fixture.

#[cfg(unix)]
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
#[cfg(unix)]
use std::sync::mpsc;
use std::time::{Duration, Instant};

#[cfg(unix)]
use pathlamp_ptytest::Reading;
use pathlamp_ptytest::{Error, Harness, Modes, Options, Screen, Signal, Size};

/// Generous, so a loaded CI machine does not fail a test; every wait
/// ends as soon as its predicate holds.
const TIMEOUT: Duration = Duration::from_secs(10);

const SIZE: Size = Size { cols: 80, rows: 24 };

/// Wide enough for a row to hold a temporary home under a macOS
/// runner's long `$TMPDIR` without wrapping.
const WIDE: Size = Size {
    cols: 240,
    rows: 24,
};

fn probe() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_pathlamp-pty-probe"))
}

/// The real `pathlamp` binary, built on first use into the same target
/// directory and profile as this test.
fn pathlamp() -> &'static Path {
    static BIN: OnceLock<PathBuf> = OnceLock::new();
    BIN.get_or_init(|| {
        let profile_dir = std::env::current_exe()
            .unwrap()
            .parent()
            .and_then(Path::parent)
            .unwrap()
            .to_path_buf();
        let target_dir = Path::new(env!("CARGO_TARGET_TMPDIR")).parent().unwrap();
        let mut build = Command::new(env!("CARGO"));
        build.args(["build", "--quiet", "-p", "pathlamp", "--bin", "pathlamp"]);
        build.arg("--target-dir").arg(target_dir);
        if profile_dir
            .file_name()
            .is_some_and(|name| name == "release")
        {
            build.arg("--release");
        }
        if let Some(triple) = profile_dir
            .parent()
            .filter(|parent| *parent != target_dir)
            .and_then(Path::file_name)
        {
            build.arg("--target").arg(triple);
        }
        assert!(
            build.status().unwrap().success(),
            "building pathlamp failed"
        );
        profile_dir.join(format!("pathlamp{}", std::env::consts::EXE_SUFFIX))
    })
}

fn spawn_probe() -> Harness {
    let harness = Harness::spawn(probe(), &[], SIZE, Options::default()).unwrap();
    harness
        .wait_for(|s| s.contains("size 80x24"), TIMEOUT)
        .unwrap();
    harness
}

/// The probe prints one line per event; a screen "has" an event when
/// one of its rows is exactly that line.
fn has_line(screen: &Screen, line: &str) -> bool {
    screen.rows().iter().any(|row| row == line)
}

#[test]
fn spawn_runs_the_real_pathlamp_binary_and_shows_its_help() {
    // Tall enough that the whole help text fits and its first line stays
    // on the screen as subcommands and lines are added.
    let size = Size {
        cols: 80,
        rows: 100,
    };
    let harness = Harness::spawn(pathlamp(), &["--help"], size, Options::default()).unwrap();
    // The help arrives in pieces: wait for the option checked too, or the
    // check races the child's output on a loaded machine.
    harness
        .wait_for(
            |s| s.rows()[0].starts_with("A read-only terminal viewer") && s.contains("--no-query"),
            TIMEOUT,
        )
        .unwrap();
}

#[test]
fn the_child_sees_exactly_the_documented_environment() {
    // `env` is not pathlamp, so it gets no --no-query.
    let options = Options {
        no_query: false,
        ..Options::default()
    };
    let harness = Harness::spawn(Path::new("/usr/bin/env"), &[], WIDE, options).unwrap();
    let screen = harness.wait_for(|s| s.contains("TZ="), TIMEOUT).unwrap();
    let mut vars: Vec<&str> = screen
        .rows()
        .iter()
        .filter_map(|row| row.split_once('=').map(|(name, _)| name))
        .collect();
    vars.sort_unstable();
    assert_eq!(
        vars,
        ["COLORTERM", "HOME", "LANG", "SHELL", "TERM", "TZ"],
        "{screen}"
    );
    for line in [
        "COLORTERM=truecolor",
        "LANG=C.UTF-8",
        "SHELL=/bin/sh",
        "TERM=xterm-256color",
        "TZ=UTC",
    ] {
        assert!(has_line(&screen, line), "{line} missing:\n{screen}");
    }
    let home = screen
        .rows()
        .iter()
        .find_map(|row| row.strip_prefix("HOME="))
        .unwrap()
        .to_string();
    assert!(Path::new(&home).is_dir(), "HOME={home} is not a directory");
    assert_ne!(Some(home.as_str()), std::env::var("HOME").ok().as_deref());
}

#[test]
fn a_bare_environment_has_no_terminal_variables_and_takes_what_is_added() {
    let options = Options {
        no_query: false,
        bare: true,
        env: vec![("ADDED".into(), "yes".into())],
        ..Options::default()
    };
    let harness = Harness::spawn(Path::new("/usr/bin/env"), &[], WIDE, options).unwrap();
    harness.wait_exit(TIMEOUT).unwrap();
    let screen = harness.screen();
    let mut names: Vec<&str> = screen
        .rows()
        .iter()
        .filter_map(|row| row.split_once('=').map(|(name, _)| name))
        .collect();
    names.sort_unstable();
    assert_eq!(names, ["ADDED", "HOME", "SHELL", "TZ"], "{screen}");
}

#[test]
fn the_temporary_home_is_removed_when_the_harness_is_dropped() {
    let harness = Harness::spawn(probe(), &[], SIZE, Options::default()).unwrap();
    let home = harness.home().to_path_buf();
    assert!(home.is_dir());
    drop(harness);
    assert!(!home.exists());
}

#[test]
fn a_key_sent_is_observed_on_the_screen_without_sleeping() {
    let harness = spawn_probe();
    harness.send_keys("a").unwrap();
    harness.wait_for(|s| has_line(s, "key a"), TIMEOUT).unwrap();
}

#[test]
fn resize_changes_the_size_the_child_sees() {
    let harness = spawn_probe();
    harness
        .resize(Size {
            cols: 100,
            rows: 30,
        })
        .unwrap();
    let screen = harness
        .wait_for(|s| has_line(s, "size 100x30"), TIMEOUT)
        .unwrap();
    assert_eq!(
        screen.size(),
        Size {
            cols: 100,
            rows: 30
        }
    );
}

#[test]
fn a_wait_on_a_child_that_never_redraws_times_out_with_the_screen() {
    // `run --batch` waits on its input and draws nothing, resize or not.
    let harness =
        Harness::spawn(pathlamp(), &["run", "--batch"], SIZE, Options::default()).unwrap();
    harness
        .resize(Size {
            cols: 100,
            rows: 30,
        })
        .unwrap();
    let timeout = Duration::from_millis(300);
    let started = Instant::now();
    let error = harness
        .wait_for(|s| s.contains("never drawn"), timeout)
        .unwrap_err();
    assert!(started.elapsed() < TIMEOUT, "the wait overran its timeout");
    let Error::Timeout { screen, .. } = &error else {
        panic!("expected a timeout, got {error}");
    };
    assert_eq!(
        screen.size(),
        Size {
            cols: 100,
            rows: 30
        }
    );
    assert!(error.to_string().contains("screen"), "{error}");
}

#[test]
fn a_wait_ends_with_an_error_when_the_child_exits_first() {
    let harness = Harness::spawn(pathlamp(), &["--help"], SIZE, Options::default()).unwrap();
    let error = harness
        .wait_for(|s| s.contains("never drawn"), TIMEOUT)
        .unwrap_err();
    assert!(matches!(error, Error::Exited { .. }), "{error}");
}

#[test]
fn tstp_stops_the_child_and_cont_resumes_it() {
    let harness = spawn_probe();
    harness.signal(Signal::Tstp).unwrap();
    harness
        .wait_for(|s| has_line(s, "tstp: stopping"), TIMEOUT)
        .unwrap();
    harness.wait_stopped(TIMEOUT).unwrap();
    harness.signal(Signal::Cont).unwrap();
    harness
        .wait_for(|s| has_line(s, "resumed") && has_line(s, "cont"), TIMEOUT)
        .unwrap();
    harness.send_keys("b").unwrap();
    harness.wait_for(|s| has_line(s, "key b"), TIMEOUT).unwrap();
}

#[test]
fn the_byte_at_a_time_helper_reassembles_a_split_csi_like_a_whole_one() {
    // Ctrl+Up: CSI 1;5A, then a plain key to mark the end.
    let csi = b"\x1b[1;5A";
    let whole = spawn_probe();
    whole.send_raw(csi).unwrap();
    whole.send_keys("z").unwrap();
    let split = spawn_probe();
    split.send_bytewise(csi).unwrap();
    split.send_keys("z").unwrap();

    let done = |s: &Screen| has_line(s, "key z");
    let whole = whole.wait_for(done, TIMEOUT).unwrap();
    let split = split.wait_for(done, TIMEOUT).unwrap();
    assert!(has_line(&whole, "csi 1;5A"), "{whole}");
    assert_eq!(split.to_string(), whole.to_string());
}

#[test]
fn two_runs_of_the_same_script_give_byte_identical_snapshots() {
    fn script() -> String {
        let harness = spawn_probe();
        harness.send_keys("hi").unwrap();
        harness.send_raw(b"\x1b[A").unwrap();
        // Input and signals reach the probe on different threads; wait
        // so the resize report cannot overtake the key reports.
        harness.wait_for(|s| has_line(s, "csi A"), TIMEOUT).unwrap();
        harness.resize(Size { cols: 60, rows: 12 }).unwrap();
        harness
            .wait_for(|s| has_line(s, "size 60x12"), TIMEOUT)
            .unwrap();
        harness.send_keys("!").unwrap();
        harness
            .wait_for(|s| has_line(s, "key !"), TIMEOUT)
            .unwrap()
            .to_string()
    }
    let first = script();
    let second = script();
    assert_eq!(first.as_bytes(), second.as_bytes());
    assert!(!first.contains(&std::process::id().to_string()));
}

#[test]
fn q_ends_the_probe_and_the_harness_sees_the_exit() {
    let harness = spawn_probe();
    harness.send_keys("q").unwrap();
    let status = harness.wait_exit(TIMEOUT).unwrap();
    assert!(status.success(), "{status:?}");
}

#[test]
fn dropping_the_harness_kills_and_reaps_the_child() {
    let harness = spawn_probe();
    let pid = harness.pid();
    drop(harness);
    let error = pathlamp_platform::signals::send(pid, Signal::Cont).unwrap_err();
    assert_eq!(error.raw_os_error(), Some(3), "expected ESRCH: {error}");
}

#[test]
fn a_fresh_terminal_is_in_the_modes_a_shell_expects() {
    // `sleep` changes no mode, and stays long enough to be read.
    let options = Options {
        no_query: false,
        ..Options::default()
    };
    let harness = Harness::spawn(Path::new("/bin/sleep"), &["60"], SIZE, options).unwrap();
    assert_eq!(harness.modes().unwrap(), COOKED);
}

#[test]
fn raw_mode_set_by_the_child_is_read_back_from_the_pty() {
    let harness = spawn_probe();
    let modes = harness.modes().unwrap();
    assert!(modes.raw, "{modes:?}");
}

#[test]
fn raw_mode_is_read_back_after_the_child_restored_it_and_exited() {
    let harness = spawn_probe();
    harness.send_keys("q").unwrap();
    harness.wait_exit(TIMEOUT).unwrap();
    assert_eq!(harness.modes().unwrap(), COOKED);
}

#[test]
fn raw_mode_left_behind_by_a_child_killed_mid_run_is_still_seen_after_exit() {
    // The probe does not handle SIGTERM: it dies in raw mode. This is
    // the control for every "modes restored" test: a mode left broken
    // is observable after the child is gone, not reset by the kernel.
    let harness = spawn_probe();
    harness.signal(Signal::Term).unwrap();
    harness.wait_exit(TIMEOUT).unwrap();
    let modes = harness.modes().unwrap();
    assert!(modes.raw, "{modes:?}");
}

#[test]
fn screen_modes_are_read_from_what_the_child_wrote() {
    let options = Options {
        no_query: false,
        ..Options::default()
    };
    let harness = Harness::spawn(
        Path::new("/usr/bin/printf"),
        &[r"\033[?1049h\033[?25l\033[?2004hdone"],
        SIZE,
        options,
    )
    .unwrap();
    harness.wait_exit(TIMEOUT).unwrap();
    let modes = harness.modes().unwrap();
    assert_eq!(
        modes,
        Modes {
            raw: false,
            alternate_screen: true,
            cursor_visible: false,
            bracketed_paste: true,
        }
    );
}

const COOKED: Modes = Modes {
    raw: false,
    alternate_screen: false,
    cursor_visible: true,
    bracketed_paste: false,
};

/// `/bin/sh` as an interactive shell with job control, line editing
/// off (so the shell reads in canonical mode), once it shows a prompt.
fn spawn_job_control_shell() -> Harness {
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
    harness
        .wait_for(
            |s| s.rows().iter().any(|row| row.ends_with(['$', '#'])),
            TIMEOUT,
        )
        .unwrap();
    harness
}

#[test]
fn a_signal_reaches_the_foreground_job_of_a_job_control_shell() {
    let harness = spawn_job_control_shell();
    harness
        .send_keys(&format!("'{}'\r", probe().display()))
        .unwrap();
    harness
        .wait_for(|s| has_line(s, "size 80x24"), TIMEOUT)
        .unwrap();
    harness.signal_foreground(Signal::Cont).unwrap();
    harness.wait_for(|s| has_line(s, "cont"), TIMEOUT).unwrap();
    harness.send_keys("q").unwrap();
}

#[test]
fn the_line_discipline_can_be_reset_from_outside_as_a_shell_would() {
    let harness = spawn_probe();
    assert!(harness.modes().unwrap().raw);
    harness.set_cooked().unwrap();
    assert!(!harness.modes().unwrap().raw);
}

/// Set in the copy of this test binary that
/// [`harnesses_spawn_concurrently_when_the_test_process_has_no_shell`]
/// starts, to make that copy do the spawning.
const SPAWN_CONCURRENTLY: &str = "PATHLAMP_PTYTEST_SPAWN_CONCURRENTLY";

/// A CI job usually has no `SHELL`, and then building a
/// `portable-pty` command consults the password database, whose
/// lookup is not thread-safe under musl, and on macOS opening the
/// terminal is not either. Tests start harnesses from many threads at
/// once; that must neither fail nor corrupt the test process.
/// The test runs itself again without `SHELL`, as CI does, and the
/// copy spawns harnesses from many threads.
#[test]
fn harnesses_spawn_concurrently_when_the_test_process_has_no_shell() {
    if std::env::var_os(SPAWN_CONCURRENTLY).is_some() {
        for _ in 0..4 {
            std::thread::scope(|scope| {
                for _ in 0..16 {
                    scope.spawn(|| Harness::spawn(probe(), &[], SIZE, Options::default()).unwrap());
                }
            });
        }
        return;
    }
    let output = Command::new(std::env::current_exe().unwrap())
        .args([
            "harnesses_spawn_concurrently_when_the_test_process_has_no_shell",
            "--exact",
        ])
        .env_remove("SHELL")
        .env(SPAWN_CONCURRENTLY, "1")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{:?}\n{}\n{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn the_raw_output_keeps_what_the_screen_model_swallows() {
    // A query a terminal answers leaves nothing on the screen; a test
    // standing in for that terminal needs the bytes themselves.
    let options = Options {
        no_query: false,
        ..Options::default()
    };
    let harness = Harness::spawn(
        Path::new("/bin/sh"),
        &["-c", "printf '\\033[cdone'"],
        SIZE,
        options,
    )
    .unwrap();
    let output = harness
        .wait_for_output(|bytes| bytes.ends_with(b"done"), TIMEOUT)
        .unwrap();
    assert_eq!(output, b"\x1b[cdone");
    assert_eq!(harness.output(), output);
    assert!(!harness.screen().contains("[c"));
}

/// Runs `script` in a shell in the harness, with no flags added.
fn spawn_sh(script: &str) -> Harness {
    let options = Options {
        no_query: false,
        ..Options::default()
    };
    Harness::spawn("/bin/sh", &["-c", script], SIZE, options).unwrap()
}

#[test]
fn a_replacement_character_takes_one_column_and_leaves_no_stale_cell() {
    // Draw a row, then a run containing U+FFFD at the start, then a
    // cursor-addressed run that skips the unchanged cell between them,
    // as a client's frame diff does.
    let harness = spawn_sh(
        "printf '\\033[2J\\033[1;1H0123456789\\033[1;1Ha\\357\\277\\275b\\033[1;5Hxyz'; cat",
    );
    let screen = harness.wait_for(|s| s.contains("xyz"), TIMEOUT).unwrap();
    assert_eq!(screen.rows()[0], "a\u{fffd}b3xyz789", "{screen}");
}

#[test]
fn a_replacement_character_split_across_reads_still_takes_one_column() {
    let harness = spawn_sh(
        "printf '\\033[2J\\033[1;1H0123456789\\033[1;1Ha\\357'; sleep 0.3; \
         printf '\\277'; sleep 0.3; printf '\\275b\\033[1;5Hxyz'; cat",
    );
    let screen = harness.wait_for(|s| s.contains("xyz"), TIMEOUT).unwrap();
    assert_eq!(screen.rows()[0], "a\u{fffd}b3xyz789", "{screen}");
}

/// Longer than any system's buffer for a terminal.
#[cfg(unix)]
const LONG: usize = 300_000;

#[cfg(unix)]
fn write_long() -> Harness {
    spawn_sh(&format!(
        "read go; /usr/bin/awk 'BEGIN {{ for (i = 0; i < {LONG} / 100; i++) printf \"%0100d\", i }}'"
    ))
}

#[test]
#[cfg(unix)]
fn a_terminal_that_is_not_read_holds_its_child_up_until_it_is_read() {
    let harness = write_long();
    harness.read(Reading::Nothing);
    harness.send_keys("\r").unwrap();
    assert!(harness.wait_ended(Duration::from_millis(500)).is_err());
    assert!(harness.output().len() < 10_000);
    harness.read(Reading::All);
    assert!(harness.wait_exit(TIMEOUT).unwrap().success());
    assert!(harness.output().len() >= LONG);
}

#[test]
#[cfg(unix)]
fn a_slow_terminal_takes_everything_at_its_pace() {
    let harness = write_long();
    harness.read(Reading::Slowly {
        bytes: 1000,
        pause: Duration::from_millis(5),
    });
    let start = Instant::now();
    harness.send_keys("\r").unwrap();
    // A limit of its own: each of the pauses takes longer than asked on
    // a loaded runner (an arm64 Mac), all of them more than `TIMEOUT`.
    let limit = Duration::from_secs(60);
    assert!(harness.wait_exit(limit).unwrap().success());
    assert!(harness.output().len() >= LONG);
    // One of the pauses may have begun before.
    assert!(start.elapsed() >= Duration::from_millis(5) * (LONG as u32 / 1000 - 1));
}

#[test]
#[cfg(unix)]
fn the_settings_say_of_every_change_whether_it_was_undone() {
    let harness = spawn_sh(
        "echo one; read go; /bin/stty -ixon; echo two; read go; /bin/stty ixon; echo three; read go",
    );
    let mut settings = Vec::new();
    for line in ["one", "two", "three"] {
        harness.wait_for(|s| has_line(s, line), TIMEOUT).unwrap();
        settings.push(harness.settings().unwrap());
        harness.send_keys("\r").unwrap();
    }
    assert_ne!(settings[0], settings[1]);
    assert_eq!(settings[0], settings[2]);
}

/// A child that, once told to, writes far more than a terminal's buffer
/// holds, then "END", then a word to a named pipe, outside the terminal;
/// and then nothing more.
#[cfg(unix)]
struct WritesLong {
    harness: Harness,
    written: mpsc::Receiver<()>,
    _dir: tempfile::TempDir,
}

#[cfg(unix)]
impl WritesLong {
    fn new() -> WritesLong {
        let dir = tempfile::tempdir().unwrap();
        let done = dir.path().join("done");
        let made = Command::new("/usr/bin/mkfifo").arg(&done).status().unwrap();
        assert!(made.success());
        let harness = spawn_sh(&format!(
            "read go; /usr/bin/awk 'BEGIN {{ for (i = 0; i < {LONG} / 100; i++) printf \"%0100d\", i }}'; \
             printf '\\nEND'; echo done > '{}'; read rest",
            done.display()
        ));
        let (sender, written) = mpsc::channel();
        std::thread::spawn(move || {
            if std::fs::read(done).is_ok() {
                let _ = sender.send(());
            }
        });
        WritesLong {
            harness,
            written,
            _dir: dir,
        }
    }

    /// What a predicate does that asks the child for something while it
    /// writes: returns once all is written, or panics after [`TIMEOUT`].
    /// Also waits until the harness has taken all of it, so that no
    /// output is left to come.
    fn write_all_now(&self) {
        self.harness.send_keys("\r").unwrap();
        self.written
            .recv_timeout(TIMEOUT)
            .expect("the child was not read while the predicate waited");
        let give_up = Instant::now() + TIMEOUT;
        while !self.harness.output().ends_with(b"END") {
            assert!(Instant::now() < give_up, "the end was never read");
            std::thread::yield_now();
        }
    }
}

/// Longer than the predicate's own limits.
#[cfg(unix)]
const OUTER: Duration = Duration::from_secs(60);

#[test]
#[cfg(unix)]
fn the_child_is_read_while_a_screen_predicate_waits_on_it() {
    let child = WritesLong::new();
    let asked = Cell::new(false);
    // All that the child writes comes during the first question, which
    // says no: the next one must follow, with nothing more to wake it.
    let screen = child
        .harness
        .wait_for(
            |s| {
                if !asked.replace(true) {
                    child.write_all_now();
                    return false;
                }
                s.contains("END")
            },
            OUTER,
        )
        .unwrap();
    assert!(screen.contains("END"), "{screen}");
}

#[test]
#[cfg(unix)]
fn the_child_is_read_while_an_output_predicate_waits_on_it() {
    let child = WritesLong::new();
    let asked = Cell::new(false);
    let output = child
        .harness
        .wait_for_output(
            |bytes| {
                if !asked.replace(true) {
                    child.write_all_now();
                    return false;
                }
                bytes.ends_with(b"END")
            },
            OUTER,
        )
        .unwrap();
    assert!(output.len() >= LONG);
    assert_eq!(output, child.harness.output());
}
