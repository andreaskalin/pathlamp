//! The viewer is ended while its terminal takes nothing of a frame, or only
//! some kilobytes at a time (end-past-a-stuck-terminal). One that takes
//! nothing does not keep it: it ends within seconds, after its last work, and
//! the settings of the terminal are what they were. One that is only slow
//! gets everything whole, however long that takes.
//!
//! The harness reads the terminal, and here it stops or is slow.

#![cfg(unix)]

mod common;
#[path = "../../pathlamp-core/tests/git_support/mod.rs"]
mod git_support;
#[path = "../../pathlamp-core/tests/git_waits_support/mod.rs"]
mod git_waits_support;
mod signals_common;

use std::fs;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use git_support::{Repo, clear_git_variables};
use git_waits_support::{Gits, put_git_in, status_waits};
use pathlamp_ptytest::{Reading, Signal};
use signals_common::{LARGE, TIMEOUT, Viewer, assert_ended_for, start, wide_text};

/// More than the viewer waits for a terminal that takes nothing, 1.5 s.
const LIMIT: Duration = Duration::from_secs(3);

/// The longest an end may take when the terminal takes nothing: that, and what
/// a slow machine needs besides (the Intel Mac on GitHub took over 3 s once).
const ENDED: Duration = Duration::from_secs(8);

/// How long a `ctl` waits for its answer before the viewer counts as held up.
const NO_ANSWER: Duration = Duration::from_secs(2);

/// The document's lines: a few screens of [`LARGE`].
const LINES: usize = 1000;

/// A repository with a document of which one screen is more than a terminal
/// holds, and in which `git status` waits for ever; and beside it what the
/// viewer needs.
struct Sandbox {
    // Dropped first: it ends what still runs in the repository.
    gits: Gits,
    repo: Repo,
}

/// A program that is ended when the test is over.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl Sandbox {
    fn new() -> Sandbox {
        let mut repo = Repo::new("stk");
        common::assert_fits(repo.base(), "/run/pathlamp/t1.sock");
        repo.write("f.txt", b"one\n");
        repo.commit("Add f");
        repo.write("wide.txt", wide_text(LINES).as_bytes());
        status_waits(&repo.root(), "f.txt");
        for sub in ["home", "run", "bin"] {
            fs::create_dir(repo.base().join(sub)).unwrap();
        }
        put_git_in(&repo.base().join("bin"));
        let gits = Gits::new(repo.base());
        Sandbox { gits, repo }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.repo.base().join(name)
    }

    fn socket(&self) -> PathBuf {
        self.path("run/pathlamp/t1.sock")
    }

    fn environment(&self) -> Vec<(String, String)> {
        let path = std::env::var("PATH").unwrap();
        let text = |name: &str| self.path(name).display().to_string();
        [
            ("PATH", format!("{}:{path}", text("bin"))),
            ("HOME", text("home")),
            ("XDG_RUNTIME_DIR", text("run")),
            ("GIT_CONFIG_NOSYSTEM", "1".to_owned()),
        ]
        .map(|(name, value)| (name.to_owned(), value))
        .into()
    }

    /// The viewer on the document as the session `t1`, once it shows all of it.
    fn viewer(&self) -> Viewer {
        let file = self.repo.path("wide.txt");
        let args = ["--no-query", "--session", "t1", &file];
        let viewer = start(&args, &self.environment(), LARGE);
        // The last line of the screen, and so the end of the first frame.
        viewer.wait_for(&format!("1/{LINES}"));
        viewer
    }

    /// `pathlamp ctl --session t1 METHOD`, started; its answer is dropped.
    fn ctl(&self, method: &str) -> Running {
        let mut command: Command = common::pathlamp();
        clear_git_variables(&mut command);
        command
            .args(["ctl", "--session", "t1", method])
            .current_dir(self.repo.root())
            .envs(self.environment())
            .env_remove("PATHLAMP_ROOT")
            .env_remove("PATHLAMP_SOCKET")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        Running(command.spawn().unwrap())
    }

    /// Whether the viewer answers a command within `patience`, which its main
    /// loop does.
    fn answers(&self, method: &str, patience: Duration) -> bool {
        let mut ctl = self.ctl(method);
        let give_up = Instant::now() + patience;
        loop {
            if let Some(status) = ctl.0.try_wait().unwrap() {
                assert!(status.success(), "{method}: {status}");
                return true;
            }
            if Instant::now() >= give_up {
                return false;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Has the terminal take nothing more, and the viewer draw until it is
    /// held up by that.
    fn hold_up(&self, viewer: &Viewer) {
        viewer.harness.read(Reading::Nothing);
        viewer.harness.send_keys("G").unwrap();
        let give_up = Instant::now() + TIMEOUT;
        while self.answers("doc.list", NO_ANSWER) {
            assert!(Instant::now() < give_up, "the terminal took the frame");
        }
    }
}

/// What `ps` tells of the process `pid`: its state, what it waits for in the
/// system, and the time it has worked.
fn state_of(pid: u32) -> String {
    let told = Command::new("ps")
        .args(["-o", "pid,ppid,stat,wchan,time,command", "-p"])
        .arg(pid.to_string())
        .output();
    match told {
        Ok(told) => String::from_utf8_lossy(&told.stdout).into_owned(),
        Err(error) => format!("ps: {error}"),
    }
}

/// The viewer, with a git that waits, is held up by its terminal; after
/// `signal` it has soon ended as it always does for that, and has done its
/// last work.
#[track_caller]
fn assert_ends_past_the_terminal(signal: Signal) {
    let sandbox = Sandbox::new();
    let viewer = sandbox.viewer();
    assert!(sandbox.answers("git.status", TIMEOUT));
    sandbox.gits.wait_for("status");
    assert!(sandbox.socket().exists());
    sandbox.hold_up(&viewer);

    let sent = Instant::now();
    viewer.harness.signal(signal).unwrap();
    let Ok(status) = viewer.harness.wait_ended(ENDED) else {
        let waited = sent.elapsed();
        // The terminal reads again: one that ends now was held up by it.
        let told = state_of(viewer.harness.pid());
        let socket = sandbox.socket().exists();
        viewer.harness.read(Reading::All);
        let then = viewer.harness.wait_ended(TIMEOUT).map(|_| sent.elapsed());
        panic!(
            "{signal:?}: the viewer runs on after {waited:?}, its socket file there: {socket}; \
             when the terminal reads again it has ended after {then:?}:\n{told}"
        );
    };
    assert_ended_for(signal, &status);
    assert_eq!(viewer.harness.settings().unwrap(), viewer.before);
    assert!(!sandbox.socket().exists(), "the socket file is left");
    sandbox.gits.assert_none_left("the viewer");
}

#[test]
fn sigterm_ends_a_viewer_whose_terminal_takes_nothing() {
    assert_ends_past_the_terminal(Signal::Term);
}

#[test]
fn sighup_ends_a_viewer_whose_terminal_takes_nothing() {
    assert_ends_past_the_terminal(Signal::Hup);
}

#[test]
fn sigint_ends_a_viewer_whose_terminal_takes_nothing() {
    assert_ends_past_the_terminal(Signal::Int);
}

/// The viewer takes the terminal again for a SIGCONT, which waits for the
/// terminal too.
#[test]
fn sigterm_ends_a_viewer_that_was_continued_while_its_terminal_takes_nothing() {
    let sandbox = Sandbox::new();
    let viewer = sandbox.viewer();
    sandbox.hold_up(&viewer);
    viewer.harness.signal(Signal::Cont).unwrap();
    // Time to handle it, or it would come after the other.
    std::thread::sleep(Duration::from_millis(300));
    viewer.harness.signal(Signal::Term).unwrap();
    let status = viewer.harness.wait_ended(ENDED).unwrap();
    assert_ended_for(Signal::Term, &status);
    assert_eq!(viewer.harness.settings().unwrap(), viewer.before);
    assert!(!sandbox.socket().exists(), "the socket file is left");
}

/// A terminal that reads again before the end has waited out one that takes
/// nothing gets everything: the screen is left, not only raw mode. That the
/// signal thread does not wait for the terminal is for the test above to say
/// (`sigterm_ends_a_viewer_that_was_continued_while_its_terminal_takes_nothing`),
/// which has it never read; here reading again would free that thread too.
#[test]
fn guard_a_continued_viewer_ended_by_sigterm_gives_back_a_terminal_that_reads_again() {
    let sandbox = Sandbox::new();
    let viewer = sandbox.viewer();
    sandbox.hold_up(&viewer);
    viewer.harness.signal(Signal::Cont).unwrap();
    // Time to handle it, or it would come after the other.
    std::thread::sleep(Duration::from_millis(300));
    viewer.harness.signal(Signal::Term).unwrap();
    viewer.harness.read(Reading::All);
    let status = viewer.harness.wait_ended(ENDED).unwrap();
    // All that it wrote, which the screen modes come from.
    viewer.harness.wait_exit(TIMEOUT).unwrap();
    assert_ended_for(Signal::Term, &status);
    assert_eq!(viewer.harness.settings().unwrap(), viewer.before);
    let modes = viewer.harness.modes().unwrap();
    assert!(!modes.alternate_screen, "{modes:?}");
    assert!(modes.cursor_visible && !modes.bracketed_paste, "{modes:?}");
}

/// As before SIGQUIT gave the terminal back: whatever else it does, it ends
/// such a viewer.
#[test]
fn guard_sigquit_ends_a_viewer_whose_terminal_takes_nothing() {
    let sandbox = Sandbox::new();
    let viewer = sandbox.viewer();
    sandbox.hold_up(&viewer);
    viewer.harness.signal(Signal::Quit).unwrap();
    let status = viewer.harness.wait_ended(ENDED).unwrap();
    assert_ended_for(Signal::Quit, &status);
}

const LEAVE: &[u8] = b"\x1b[?1049l";

/// A serial line of 9600 baud, 960 bytes in a second.
const AS_A_SERIAL_LINE: Reading = Reading::Slowly {
    bytes: 96,
    pause: Duration::from_millis(100),
};

/// It counts as one that takes something. That the end still waits after
/// more than its limit is enough to see: then the terminal is fast again.
#[test]
fn sigterm_waits_for_a_frame_that_a_serial_line_takes() {
    let sandbox = Sandbox::new();
    let viewer = sandbox.viewer();
    viewer.harness.read(AS_A_SERIAL_LINE);
    let before = viewer.harness.output().len();
    viewer.harness.send_keys("G").unwrap();
    let begun = |output: &[u8]| output.len() > before + 500;
    viewer.harness.wait_for_output(begun, TIMEOUT).unwrap();
    viewer.harness.signal(Signal::Term).unwrap();
    std::thread::sleep(LIMIT + Duration::from_millis(500));
    viewer.harness.read(Reading::All);
    let status = viewer.harness.wait_exit(TIMEOUT).unwrap();
    assert_ended_for(Signal::Term, &status);
    viewer.assert_given_back();
    assert_shows_the_end(&viewer);
}

/// The frame came to its end: the last line was on the screen that the
/// viewer left.
#[track_caller]
fn assert_shows_the_end(viewer: &Viewer) {
    let output = viewer.harness.output();
    let left = output.windows(LEAVE.len()).position(|part| part == LEAVE);
    let mut terminal = vt100::Parser::new(LARGE.rows, LARGE.cols, 0);
    terminal.process(&output[..left.unwrap()]);
    let screen = terminal.screen().contents();
    let text = wide_text(LINES);
    let last = text.lines().last().unwrap().trim_end();
    assert!(screen.contains(last), "the frame was cut off");
}

/// 20 kB in a second.
const SLOWLY: Reading = Reading::Slowly {
    bytes: 2048,
    pause: Duration::from_millis(100),
};

/// The viewer is sent `signal` while its terminal takes a frame slowly, for
/// longer than the end would wait for one that takes nothing.
#[track_caller]
fn assert_a_slow_terminal_gets_everything(signal: Signal) {
    let sandbox = Sandbox::new();
    let viewer = sandbox.viewer();
    assert!(sandbox.answers("git.status", TIMEOUT));
    sandbox.gits.wait_for("status");
    viewer.harness.read(SLOWLY);
    let before = viewer.harness.output().len();
    viewer.harness.send_keys("G").unwrap();
    let begun = |output: &[u8]| output.len() > before + 4000;
    viewer.harness.wait_for_output(begun, TIMEOUT).unwrap();
    let sent = Instant::now();
    viewer.harness.signal(signal).unwrap();
    let status = viewer.harness.wait_ended(TIMEOUT).unwrap();
    let took = sent.elapsed();
    viewer.harness.read(Reading::All);
    viewer.harness.wait_exit(TIMEOUT).unwrap();

    assert_ended_for(signal, &status);
    viewer.assert_given_back();
    assert_shows_the_end(&viewer);
    assert!(took > LIMIT, "too fast to say anything: {took:?}");
    assert!(!sandbox.socket().exists(), "the socket file is left");
    sandbox.gits.assert_none_left("the viewer");
}

#[test]
fn guard_sigterm_waits_for_a_frame_that_a_slow_terminal_takes() {
    assert_a_slow_terminal_gets_everything(Signal::Term);
}

#[test]
fn guard_sighup_waits_for_a_frame_that_a_slow_terminal_takes() {
    assert_a_slow_terminal_gets_everything(Signal::Hup);
}

#[test]
fn sigint_waits_for_a_frame_that_a_slow_terminal_takes() {
    assert_a_slow_terminal_gets_everything(Signal::Int);
}

#[test]
fn sigquit_waits_for_a_frame_that_a_slow_terminal_takes() {
    assert_a_slow_terminal_gets_everything(Signal::Quit);
}

/// The frame and what gives the terminal back past it both wait for room.
/// The rest of the frame is not to come second, on the shell's screen.
#[test]
fn a_terminal_that_takes_something_again_after_the_limit_shows_no_frame_to_the_shell() {
    let sandbox = Sandbox::new();
    for _ in 0..3 {
        let viewer = sandbox.viewer();
        sandbox.hold_up(&viewer);
        viewer.harness.signal(Signal::Term).unwrap();
        // The limit is over, and the viewer has not given up on its last words.
        std::thread::sleep(Duration::from_millis(1650));
        viewer.harness.read(Reading::All);
        let status = viewer.harness.wait_exit(TIMEOUT).unwrap();
        assert_ended_for(Signal::Term, &status);
        let output = viewer.harness.output();
        let left = output.windows(LEAVE.len()).rposition(|part| part == LEAVE);
        let after = String::from_utf8_lossy(&output[left.unwrap() + LEAVE.len()..]);
        assert_eq!(after, "\x1b[?25h");
        // Not `assert_given_back`: what forces the terminal back begins with
        // the end of a string, whether or not one was cut off.
        let modes = viewer.harness.modes().unwrap();
        assert!(!modes.raw && !modes.alternate_screen && !modes.bracketed_paste);
        assert!(modes.cursor_visible);
    }
}
