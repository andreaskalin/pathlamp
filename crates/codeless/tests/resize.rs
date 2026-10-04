//! Resize and redraw on the real binary in a PTY: every resize is a
//! full redraw at the size the terminal has now, and input queued
//! behind a resize (an et reconnect replaying keystrokes) is ordinary
//! input.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use codeless_ptytest::{Harness, Options, Screen, Size};

const TIMEOUT: Duration = Duration::from_secs(10);

const NARROW: Size = Size { cols: 80, rows: 24 };
const WIDE: Size = Size {
    cols: 120,
    rows: 30,
};

/// A heading of 100 characters (with its marker): wraps at 80 columns,
/// not at 120.
const HEADING: &str = "# Alpha bravo charlie delta echo foxtrot golf hotel india juliet kilo lima mike november oscar papa q";

fn codeless() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_codeless"))
}

/// A markdown file with [`HEADING`] and a few paragraphs, one per call
/// (the tests run in parallel), in a directory of this test process.
fn document() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("codeless-resize-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    static FILES: AtomicUsize = AtomicUsize::new(0);
    let path = dir.join(format!("{}.md", FILES.fetch_add(1, Ordering::Relaxed)));
    let text = format!(
        "{HEADING}\n\nA paragraph that is long enough to wrap at eighty columns but not \
         at a hundred and twenty, so that the reflow shows in every row below it.\n\n\
         Second paragraph.\n"
    );
    std::fs::write(&path, text).unwrap();
    path
}

/// The rows `codeless render` gives `file` at `size`, padded with blank
/// rows to the document's height: the screen's, less the breadcrumbs bar and the status line.
fn expected(file: &Path, size: Size) -> Vec<String> {
    let output = Command::new(codeless())
        .args(["render", "--width", &size.cols.to_string()])
        .arg(file)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    let text = String::from_utf8(output.stdout).unwrap();
    let mut rows: Vec<String> = text
        .lines()
        .take(usize::from(size.rows) - 2)
        .map(str::to_owned)
        .collect();
    rows.resize(usize::from(size.rows) - 2, String::new());
    rows
}

fn showing(expected: &[String]) -> impl Fn(&Screen) -> bool + '_ {
    move |screen| document_rows(screen) == expected
}

/// The rows of the screen between the breadcrumbs bar and the status
/// line.
fn document_rows(screen: &Screen) -> &[String] {
    let rows = screen.rows();
    &rows[1..rows.len() - 1]
}

fn viewing(file: &Path) -> Harness {
    let harness = Harness::spawn(
        codeless(),
        &[file.to_str().unwrap()],
        NARROW,
        Options::default(),
    )
    .unwrap();
    harness
        .wait_for(showing(&expected(file, NARROW)), TIMEOUT)
        .unwrap();
    harness
}

#[test]
fn resizing_the_pty_reflows_the_next_frame_to_the_new_width() {
    let file = document();
    let harness = viewing(&file);
    let narrow = harness.screen();
    assert_eq!(narrow.size(), NARROW);
    assert_ne!(narrow.rows()[1], HEADING, "wraps at 80: {narrow}");
    assert!(!narrow.rows()[2].is_empty(), "{narrow}");

    harness.resize(WIDE).unwrap();
    let wide = harness
        .wait_for(showing(&expected(&file, WIDE)), TIMEOUT)
        .unwrap();
    assert_eq!(wide.size(), WIDE);
    assert_eq!(wide.rows()[1], HEADING, "{wide}");
    assert_eq!(wide.rows()[2], "", "{wide}");
}

#[test]
fn several_quick_resizes_end_on_the_last_size() {
    let file = document();
    let harness = viewing(&file);
    for cols in [100, 60, 90, 70] {
        harness.resize(Size { cols, rows: 20 }).unwrap();
    }
    harness.resize(WIDE).unwrap();
    let screen = harness
        .wait_for(showing(&expected(&file, WIDE)), TIMEOUT)
        .unwrap();
    assert_eq!(screen.rows()[1], HEADING, "{screen}");
}

#[test]
fn a_burst_of_bytes_right_after_a_resize_leaves_the_same_screen_as_a_settled_resize() {
    let file = document();
    let want = expected(&file, WIDE);
    // Keys, an arrow and an escape sequence, in one write.
    let burst = b"jkjk\x1b[A\x1b[Bxyzjk\x1b[6~\x1b[5~";

    let settled = viewing(&file);
    settled.resize(WIDE).unwrap();
    settled.wait_for(showing(&want), TIMEOUT).unwrap();
    settled.send_raw(burst).unwrap();

    let queued = viewing(&file);
    queued.resize(WIDE).unwrap();
    queued.send_raw(burst).unwrap();

    // A frame reaches the PTY in more than one write: the rows above
    // the status line can match before the status line is drawn, so
    // the whole screen is waited for, not compared once.
    let settled = settled
        .wait_for(
            |screen| showing(&want)(screen) && !screen.rows()[screen.rows().len() - 1].is_empty(),
            TIMEOUT,
        )
        .unwrap();
    let queued = queued
        .wait_for(|screen| *screen == settled, TIMEOUT)
        .unwrap();
    assert_eq!(document_rows(&queued), want);
}

#[test]
fn a_burst_delivered_bytewise_after_a_resize_is_not_misread() {
    let file = document();
    let want = expected(&file, WIDE);
    let harness = viewing(&file);
    harness.resize(WIDE).unwrap();
    harness.send_bytewise(b"\x1b[Ajk\x1b[B").unwrap();
    let screen = harness.wait_for(showing(&want), TIMEOUT).unwrap();
    assert_eq!(document_rows(&screen), want);
    harness.send_keys("q").unwrap();
    assert_eq!(harness.wait_exit(TIMEOUT).unwrap().exit_code(), 0);
}

/// A resize as soon as the first frame is on the screen is not lost,
/// however late the viewer starts reading its input: it listens for
/// resizes before its first frame. Viewers start in parallel, so that
/// some are slow to start.
#[test]
fn a_resize_right_after_the_first_frame_is_not_lost() {
    let file = document();
    let want = expected(&file, WIDE);
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| {
                let harness = viewing(&file);
                harness.resize(WIDE).unwrap();
                let screen = harness.wait_for(showing(&want), TIMEOUT).unwrap();
                assert_eq!(screen.rows()[1], HEADING, "{screen}");
            });
        }
    });
}
