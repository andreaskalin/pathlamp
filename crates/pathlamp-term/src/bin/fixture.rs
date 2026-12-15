//! `pathlamp-term-fixture`: a fixture for pathlamp-term's own tests. It
//! calls `lifecycle::enter` and `lifecycle::leave` in the order its
//! arguments name them (`enter`, `leave`), and the mouse functions
//! (`mouse`: `mouse::allow(true)`; `mouse-on`, `mouse-off`:
//! `mouse::set`), the lifecycle switch (`in-place`:
//! `lifecycle::configure(false, true)`; `no-paste`:
//! `lifecycle::configure(true, false)`) and `print`, which writes the
//! line `before`, and `frame`, which draws `frame` on the second row and
//! `status` on the last, `worker-panic`, which panics in a spawned
//! thread and waits for it to end, and `panic`, which panics on the main
//! thread; `hostile-worker-panic` and `hostile-panic` do the same with a
//! message that holds ESC, BEL and a C1 byte ([`HOSTILE`]), the worker
//! on a thread named `hostile-worker` and numbered from 1 per run; then
//! `title-allow` (`title::allow(true)`), `title=TEXT` (`title::set`
//! with `TEXT`) and `hold` (`lifecycle::hold` with [`HOLDING`] until
//! `q`, Ctrl-Z suspending); then prints `done` and exits.
//! It accepts `--no-query`, which the harness passes by default, and
//! ignores it.

use std::io::{self, Write};
use std::process::ExitCode;
use std::sync::atomic::{AtomicUsize, Ordering};

use pathlamp_term::{lifecycle, mouse, title};

/// The hostile part of a panic message: an OSC that would set the
/// window title (ESC, BEL) and a CSI introduced by the C1 byte U+009B.
const HOSTILE: &str = "\x1b]0;pwned\x07\u{9b}31m";

/// What `hold` shows until `q` is pressed.
const HOLDING: &str = "fixture holding, q to quit";

/// How many `hostile-worker-panic` steps have run.
static HOSTILE_WORKERS: AtomicUsize = AtomicUsize::new(0);

/// Panics on a thread named `hostile-worker` with the message
/// `hostile worker N <HOSTILE> end`, and waits for it to end.
fn hostile_worker_panic() {
    let n = HOSTILE_WORKERS.fetch_add(1, Ordering::SeqCst) + 1;
    let worker = std::thread::Builder::new()
        .name("hostile-worker".into())
        .spawn(move || panic!("hostile worker {n} {HOSTILE} end"))
        .expect("the worker thread starts");
    assert!(worker.join().is_err(), "the worker did not panic");
}

/// `frame` on the second row, `status` on the last.
fn draw_frame() -> io::Result<()> {
    let last = pathlamp_platform::tty::size()?.rows.saturating_sub(1);
    let mut stdout = io::stdout().lock();
    crossterm::execute!(
        stdout,
        crossterm::cursor::MoveTo(0, 1),
        crossterm::style::Print("frame"),
        crossterm::cursor::MoveTo(0, last),
        crossterm::style::Print("status")
    )
}

fn main() -> ExitCode {
    for step in std::env::args().skip(1) {
        let result = match step.as_str() {
            "--no-query" => Ok(()),
            "enter" => lifecycle::enter(),
            "leave" => lifecycle::leave(),
            "mouse" => {
                mouse::allow(true);
                Ok(())
            }
            "in-place" => {
                lifecycle::configure(false, true);
                Ok(())
            }
            "no-paste" => {
                lifecycle::configure(true, false);
                Ok(())
            }
            "print" => {
                let mut stdout = io::stdout().lock();
                write!(stdout, "before\r\n").and_then(|()| stdout.flush())
            }
            "frame" => draw_frame(),
            "worker-panic" => {
                let worker = std::thread::spawn(|| panic!("a worker panics"));
                assert!(worker.join().is_err(), "the worker did not panic");
                Ok(())
            }
            "panic" => panic!("the main thread panics"),
            "hostile-worker-panic" => {
                hostile_worker_panic();
                Ok(())
            }
            "hostile-panic" => panic!("hostile main {HOSTILE} end"),
            "mouse-on" => mouse::set(true).map(drop).map_err(io::Error::other),
            "mouse-off" => mouse::set(false).map(drop).map_err(io::Error::other),
            "title-allow" => {
                title::allow(true);
                Ok(())
            }
            "hold" => lifecycle::hold(HOLDING, 'q'),
            _ if step.starts_with("title=") => title::set(&step["title=".len()..]),
            _ => {
                eprintln!(
                    "usage: pathlamp-term-fixture [--no-query] [enter|leave|mouse|mouse-on|mouse-off|in-place|no-paste|print|frame|worker-panic|panic|hostile-worker-panic|hostile-panic|title-allow|title=TEXT|hold]..."
                );
                return ExitCode::from(2);
            }
        };
        if let Err(error) = result {
            eprintln!("pathlamp-term-fixture: {step}: {error}");
            return ExitCode::FAILURE;
        }
    }
    let mut stdout = io::stdout().lock();
    match write!(stdout, "done\r\n").and_then(|()| stdout.flush()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}
