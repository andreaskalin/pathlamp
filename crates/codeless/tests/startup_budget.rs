//! Start-up within budget: the time from starting the real binary in a
//! PTY to its first frame, for a markdown and a Rust file of ordinary
//! size (100 KiB, 2 000 lines, generated here at run time), for the
//! markdown file on a pipe, and for a Rust file of 2 MiB, whose first
//! frame does not wait for its highlighting.
//!
//! **The first frame** is the moment the fixture's first line is on the
//! first document row and the status line shows the position; the
//! clock starts before [`Harness::spawn`]. The figure is the median of
//! [`RUNS`] runs, so one slow process start does not fail a test.
//!
//! **Thresholds.** The tests fail above 2 s, which a debug build on a
//! loaded machine stays well under, or above
//! `CODELESS_BENCH_FIRST_FRAME_MS` when it is set: `cargo xtask bench`
//! runs them on a release build with 200 ms. The target is 50 ms in
//! release, measured and recorded, not asserted.
//!
//! Each test prints its figures on lines that begin with `codeless: `,
//! which `cargo xtask bench` shows. The tests of this binary run one at
//! a time, as they time whole processes.

// `MIN_BYTES` is for `gen-large` to check; the sizes here are above it.
#[allow(dead_code)]
#[path = "../../../xtask/src/fixtures/ordinary.rs"]
mod ordinary;

mod common;

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use codeless_ptytest::{Harness, Options, Screen, Size};

const SIZE: Size = Size { cols: 80, rows: 24 };

/// How many times each first frame is measured; the median counts.
const RUNS: usize = 5;

/// The threshold when `CODELESS_BENCH_FIRST_FRAME_MS` is not set.
const DEFAULT_THRESHOLD: Duration = Duration::from_secs(2);

/// How long a wait may take before it is a failure of its own, well
/// above any threshold so that a slow first frame is reported as one.
const TIMEOUT: Duration = Duration::from_secs(30);

/// The ordinary size: 100 KiB.
const ORDINARY: usize = 100 * 1024;

/// The large size, for the proof that the first frame does not wait
/// for the highlighting: 2 MiB.
const LARGE: usize = 2 * 1024 * 1024;

fn codeless() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_codeless"))
}

/// Holds the tests of this binary to one at a time.
fn serial() -> MutexGuard<'static, ()> {
    static SERIAL: Mutex<()> = Mutex::new(());
    SERIAL.lock().unwrap_or_else(|e| e.into_inner())
}

/// The threshold every first frame is held to.
fn threshold() -> Duration {
    match std::env::var("CODELESS_BENCH_FIRST_FRAME_MS") {
        Ok(ms) => Duration::from_millis(
            ms.parse()
                .unwrap_or_else(|_| panic!("CODELESS_BENCH_FIRST_FRAME_MS is not a number: {ms}")),
        ),
        Err(_) => DEFAULT_THRESHOLD,
    }
}

/// The build this test and the binary were made by.
fn build() -> &'static str {
    if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    }
}

/// A generated fixture in a private directory, removed on drop.
struct Fixture {
    dir: PathBuf,
    path: PathBuf,
    bytes: usize,
    lines: usize,
    first_line: String,
}

impl Fixture {
    fn new(name: &str, text: String) -> Fixture {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "cl-startup-budget-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        fs::write(&path, &text).unwrap();
        Fixture {
            path,
            dir,
            bytes: text.len(),
            lines: text.lines().count(),
            first_line: text.lines().next().unwrap_or_default().to_owned(),
        }
    }

    fn markdown(bytes: usize) -> Fixture {
        Fixture::new("ordinary.md", ordinary::markdown(bytes))
    }

    fn rust(bytes: usize) -> Fixture {
        Fixture::new("ordinary.rs", ordinary::rust(bytes))
    }

    fn path(&self) -> &str {
        self.path.to_str().unwrap()
    }

    /// The figure's line: `codeless: <what> after N ms, <kind>, ...`.
    fn report(&self, what: &str, kind: &str, took: Duration) -> String {
        format!(
            "codeless: {what} after {} ms, {kind}, {} bytes, {} lines, {}",
            took.as_millis(),
            self.bytes,
            self.lines,
            build()
        )
    }

    /// Whether `screen` is the first frame of this fixture: its first
    /// line on the first document row, below the breadcrumbs bar, and
    /// the position in the status line.
    fn shown(&self, screen: &Screen) -> bool {
        let rows = screen.rows();
        let status = rows.last().unwrap();
        !self.first_line.is_empty()
            && rows[1].contains(&self.first_line)
            && status.contains("1/")
            && status.ends_with('%')
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

/// How the viewer is started on a fixture.
#[derive(Clone, Copy)]
enum Start {
    /// `codeless FILE`.
    File,
    /// `cat FILE | codeless`, through `sh -c`.
    Pipe,
}

/// The time from before the spawn to the first frame, once.
fn first_frame_once(fixture: &Fixture, start: Start) -> Duration {
    let started = Instant::now();
    let harness = match start {
        Start::File => Harness::spawn(codeless(), &[fixture.path()], SIZE, Options::default()),
        Start::Pipe => {
            let line = format!(
                "cat '{}' | exec '{}' --no-query",
                fixture.path(),
                codeless().display()
            );
            Harness::spawn(
                Path::new("/bin/sh"),
                &["-c", &line],
                SIZE,
                Options {
                    no_query: false,
                    ..Options::default()
                },
            )
        }
    }
    .unwrap();
    harness
        .wait_for(|screen| fixture.shown(screen), TIMEOUT)
        .unwrap_or_else(|e| panic!("no first frame of {}: {e}", fixture.path()));
    started.elapsed()
}

/// The median of [`RUNS`] first frames.
fn first_frame(fixture: &Fixture, start: Start) -> Duration {
    let mut runs: Vec<Duration> = (0..RUNS)
        .map(|_| first_frame_once(fixture, start))
        .collect();
    runs.sort();
    runs[RUNS / 2]
}

/// Asserts that `took` is within the threshold, with the figure's line.
fn assert_within_threshold(took: Duration, line: &str) {
    let threshold = threshold();
    assert!(
        took <= threshold,
        "{line}: above the threshold of {} ms",
        threshold.as_millis()
    );
}

/// Measures, prints and asserts one fixture's first frame.
fn measure(fixture: &Fixture, start: Start, kind: &str) -> Duration {
    let took = first_frame(fixture, start);
    let line = fixture.report("first frame", kind, took);
    println!("{line}");
    assert_within_threshold(took, &line);
    took
}

#[test]
fn the_conditions_are_printed_and_the_home_is_isolated() {
    let _serial = serial();
    let options = Options::default();
    let harness = Harness::spawn(
        Path::new("/bin/sh"),
        &[
            "-c",
            "echo \"TERM=$TERM COLORTERM=$COLORTERM LANG=$LANG TZ=$TZ\"; echo \"$HOME\"",
        ],
        SIZE,
        Options {
            no_query: false,
            ..options.clone()
        },
    )
    .unwrap();
    assert_eq!(harness.wait_exit(TIMEOUT).unwrap().exit_code(), 0);
    let screen = harness.screen();
    let environment = screen.rows()[0].clone();
    assert_eq!(
        environment,
        format!(
            "TERM={} COLORTERM={} LANG=C.UTF-8 TZ=UTC",
            options.term, options.colorterm
        ),
        "{screen}"
    );
    let home = Path::new(&screen.rows()[1]);
    assert_eq!(home, harness.home(), "{screen}");
    assert!(home.starts_with(std::env::temp_dir()), "{screen}");
    assert_ne!(
        Some(home.as_os_str()),
        std::env::var_os("HOME").as_deref(),
        "{screen}"
    );
    assert!(options.no_query);
    println!(
        "codeless: conditions: {environment}, {}x{}, --no-query, an isolated HOME, {}, \
         threshold {} ms, median of {RUNS}",
        SIZE.cols,
        SIZE.rows,
        build(),
        threshold().as_millis()
    );
}

#[test]
fn a_markdown_file_of_ordinary_size_shows_its_first_frame_within_the_threshold() {
    let _serial = serial();
    let fixture = Fixture::markdown(ORDINARY);
    assert_eq!((fixture.bytes, fixture.lines), (ORDINARY, 2000));
    measure(&fixture, Start::File, "markdown");
}

#[test]
fn a_rust_file_of_ordinary_size_shows_its_first_frame_within_the_threshold() {
    let _serial = serial();
    let fixture = Fixture::rust(ORDINARY);
    assert_eq!((fixture.bytes, fixture.lines), (ORDINARY, 2000));
    measure(&fixture, Start::File, "rust");
}

#[test]
fn a_markdown_file_on_a_pipe_shows_its_first_frame_within_the_threshold() {
    let _serial = serial();
    let fixture = Fixture::markdown(ORDINARY);
    assert_eq!((fixture.bytes, fixture.lines), (ORDINARY, 2000));
    measure(&fixture, Start::Pipe, "markdown on a pipe");
}

/// A first frame that waited for the highlighting would grow with the
/// file. `codeless render --color=always` waits for the whole job, so
/// it takes longer than the viewer's first frame of the same file.
#[test]
fn a_large_rust_file_shows_its_first_frame_before_its_highlighting_is_done() {
    let _serial = serial();
    let ordinary = Fixture::rust(ORDINARY);
    let large = Fixture::rust(LARGE);
    assert_eq!(large.bytes, LARGE);
    let small = first_frame(&ordinary, Start::File);
    let took = measure(&large, Start::File, "rust");
    println!(
        "codeless: first frame factor, {} bytes against {} bytes: {:.2} ({} ms against {} ms)",
        large.bytes,
        ordinary.bytes,
        took.as_secs_f64() / small.as_secs_f64(),
        took.as_millis(),
        small.as_millis()
    );

    let (rendered, done) = render_colored(&large);
    let line = if done {
        large.report("render --color=always", "rust", rendered)
    } else {
        large.report("render --color=always stopped, not done", "rust", rendered)
    };
    println!("{line}");
    assert!(
        rendered > took,
        "{line}: not longer than the first frame of {} ms",
        took.as_millis()
    );
}

/// How long `codeless render --color=always` of the large file may run
/// before it is stopped: a release build takes 3 to 6 s, a debug build
/// half a minute, and once it has run this long it has taken longer
/// than the first frame.
const RENDER_LIMIT: Duration = Duration::from_secs(10);

/// The time `codeless render --color=always` of `fixture` takes, and
/// whether it was done within [`RENDER_LIMIT`]; if it was, its output
/// is checked to be in colour.
fn render_colored(fixture: &Fixture) -> (Duration, bool) {
    let started = Instant::now();
    let mut child = common::command(codeless())
        .args(["render", "--color=always", "--width", "80", fixture.path()])
        .env_clear()
        .env("HOME", &fixture.dir)
        .env("LANG", "C.UTF-8")
        .env("TZ", "UTC")
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut stdout = child.stdout.take().unwrap();
    let (sender, receiver) = mpsc::channel();
    let reader = thread::spawn(move || {
        let mut bytes = Vec::new();
        let read = stdout.read_to_end(&mut bytes);
        let _ = sender.send(());
        read.map(|_| bytes)
    });
    let done = receiver.recv_timeout(RENDER_LIMIT).is_ok();
    if !done {
        child.kill().unwrap();
    }
    let status = child.wait().unwrap();
    let rendered = started.elapsed();
    let bytes = reader.join().unwrap().unwrap();
    if done {
        assert!(status.success(), "{status:?}");
        assert!(
            bytes.windows(2).any(|w| w == b"\x1b["),
            "the render is in colour"
        );
    }
    (rendered, done)
}
