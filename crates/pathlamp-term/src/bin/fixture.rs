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
//! `q`, Ctrl-Z suspending); then `keys` (raw mode, bracketed paste, and
//! a line per input [`Reader`] gives, until `q`; then, when standard
//! input is not a terminal, what it holds) and `keys-beside-a-document`
//! (this program again with `keys`, its standard input a pipe with
//! [`DOCUMENT`]); `limit=MS`
//! (`lifecycle::limit_end` with that time), `stuck-frame` (this process is sent `SIGTERM` in the
//! middle of a frame that never ends), `held-frame=MS` (the same with a
//! frame that ends after that time, and more use of the terminal after
//! it), `held-output=MS` (the same with standard output held outside a
//! frame) and `slow-end` (it is sent
//! `SIGTERM`, with a clean-up that takes a while, and the next step
//! runs meanwhile); then prints `done` and exits.
//! It accepts `--no-query`, which the harness passes by default, and
//! ignores it.

use std::io::{self, IsTerminal, Write};
use std::process::{Command, ExitCode, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use crossterm::event::{DisableBracketedPaste, EnableBracketedPaste, Event, KeyCode, KeyModifiers};
use pathlamp_platform::signals::{self, Signal};
use pathlamp_platform::tty;
use pathlamp_term::input::{Input, Reader};
use pathlamp_term::{Overrides, detect};
use pathlamp_term::{clipboard, frame, lifecycle, mouse, suspend, title};
use pathlamp_theme::Style;

/// The hostile part of a panic message: an OSC that would set the
/// window title (ESC, BEL) and a CSI introduced by the C1 byte U+009B.
const HOSTILE: &str = "\x1b]0;pwned\x07\u{9b}31m";

/// What `hold` shows until `q` is pressed.
const HOLDING: &str = "fixture holding, q to quit";

/// What `keys-beside-a-document` puts on standard input.
const DOCUMENT: &str = "the document\n";

/// Writes `line` as a line of its own; in raw mode a newline alone does
/// not go back to the first column. Characters beyond ASCII are written
/// as their escapes, so that how a terminal draws them says nothing.
fn say(line: &str) -> io::Result<()> {
    let line: String = line
        .chars()
        .map(|c| {
            if c.is_ascii() {
                c.to_string()
            } else {
                c.escape_unicode().to_string()
            }
        })
        .collect();
    let mut stdout = io::stdout().lock();
    write!(stdout, "{line}\r\n").and_then(|()| stdout.flush())
}

/// Takes raw mode and bracketed paste, says `ready`, and writes what
/// [`Reader`] gives until `q`, then `end`.
fn report_keys() -> io::Result<()> {
    let _raw = tty::raw_mode()?;
    let mut reader = Reader::open()?;
    crossterm::execute!(io::stdout(), EnableBracketedPaste)?;
    if !io::stdin().is_terminal() {
        say("standard input is not a terminal")?;
    }
    say("ready")?;
    loop {
        match reader.read()? {
            Input::Event(Event::Key(key)) if key.code == KeyCode::Char('q') => break,
            Input::Event(Event::Key(key)) if key.modifiers == KeyModifiers::NONE => {
                say(&format!("key {:?}", key.code))?;
            }
            Input::Event(Event::Key(key)) => {
                say(&format!("key {:?} with {:?}", key.code, key.modifiers))?;
            }
            Input::Event(Event::Paste(text)) => say(&format!("paste {text:?}"))?,
            Input::Event(Event::Resize(cols, rows)) => say(&format!("resize {cols}x{rows}"))?,
            other => say(&format!("other {other:?}"))?,
        }
    }
    crossterm::execute!(io::stdout(), DisableBracketedPaste)?;
    if !io::stdin().is_terminal() {
        say(&format!("document {:?}", io::read_to_string(io::stdin())?))?;
    }
    say("end")
}

/// Runs `keys` in a process whose standard input is a pipe with
/// [`DOCUMENT`], as `type file | pathlamp` would.
fn report_keys_beside_a_document() -> io::Result<()> {
    let mut child = Command::new(std::env::current_exe()?)
        .arg("keys")
        .stdin(Stdio::piped())
        .spawn()?;
    child
        .stdin
        .take()
        .ok_or_else(|| io::Error::other("the child has no standard input"))?
        .write_all(DOCUMENT.as_bytes())?;
    let status = child.wait()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!("keys ended with {status}")))
    }
}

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

/// Draws a frame that never ends, as one the terminal does not take,
/// and ends this process with `SIGTERM` meanwhile.
fn draw_stuck_frame() -> io::Result<()> {
    let caps = detect(&|_| None, &Overrides::default()).caps;
    frame::draw_terminal(&caps, |_| {
        signals::send(std::process::id(), Signal::Term)?;
        loop {
            thread::park();
        }
    })
    .map(drop)
}

/// Draws a frame that takes `hold`, as one the terminal does not take
/// for that long, and sends this process `SIGTERM` in it. Then uses the
/// terminal in every way a viewer does, for longer than the clean-up of
/// that end takes.
fn draw_held_frame(hold: Duration) -> io::Result<()> {
    lifecycle::on_signal_exit(|| thread::sleep(Duration::from_millis(1000)));
    let caps = detect(&|_| None, &Overrides::default()).caps;
    frame::draw_terminal(&caps, |frame| {
        signals::send(std::process::id(), Signal::Term)?;
        thread::sleep(hold);
        frame.put(0, 0, "held frame over", &Style::default())
    })?;
    let end = Instant::now() + Duration::from_secs(4);
    let mut said = false;
    while Instant::now() < end {
        frame::draw_terminal(&caps, |frame| {
            frame.put(0, 1, "late frame", &Style::default())
        })?;
        let _ = mouse::set(false);
        let _ = mouse::set(true);
        title::set("late title")?;
        let _ = clipboard::copy("late copy", false);
        let _ = suspend::suspend();
        if !said {
            // Past the lock, which is not what this is about.
            tty::unlocked_output()?.write_all(b"used it all\r\n")?;
            said = true;
        }
        thread::sleep(Duration::from_millis(5));
    }
    Ok(())
}

/// Whether the main thread has gone on during the clean-up of
/// [`end_slowly`].
static WENT_ON: AtomicBool = AtomicBool::new(false);

/// Sends this process `SIGTERM` and returns once the terminal is given
/// back, while the clean-up still runs: it waits until this has written
/// `going on` and returned, and then for the next step to do its harm.
fn end_slowly() -> io::Result<()> {
    lifecycle::on_signal_exit(|| {
        let limit = Instant::now() + Duration::from_secs(10);
        while !WENT_ON.load(Ordering::SeqCst) && Instant::now() < limit {
            thread::sleep(Duration::from_millis(1));
        }
        thread::sleep(Duration::from_millis(300));
    });
    signals::send(std::process::id(), Signal::Term)?;
    while lifecycle::entered() {
        thread::sleep(Duration::from_millis(1));
    }
    say("going on")?;
    WENT_ON.store(true, Ordering::SeqCst);
    Ok(())
}

/// Sends this process `SIGTERM` and holds standard output for `hold`, so
/// that what gives the terminal back has the lock of the terminal but
/// comes no further.
fn hold_output(hold: Duration) -> io::Result<()> {
    lifecycle::on_signal_exit(|| thread::sleep(Duration::from_millis(1000)));
    let output = io::stdout().lock();
    signals::send(std::process::id(), Signal::Term)?;
    thread::sleep(hold);
    drop(output);
    thread::sleep(Duration::from_secs(4));
    Ok(())
}

/// The `MS` of a step.
fn millis(text: &str) -> Duration {
    Duration::from_millis(text.parse().expect("a number of milliseconds"))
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
            "stuck-frame" => draw_stuck_frame(),
            "slow-end" => end_slowly(),
            "hold" => lifecycle::hold(HOLDING, 'q'),
            "keys" => report_keys(),
            "keys-beside-a-document" => report_keys_beside_a_document(),
            _ if step.starts_with("limit=") => {
                lifecycle::limit_end(Some(millis(&step["limit=".len()..])));
                Ok(())
            }
            _ if step.starts_with("held-frame=") => {
                draw_held_frame(millis(&step["held-frame=".len()..]))
            }
            _ if step.starts_with("held-output=") => {
                hold_output(millis(&step["held-output=".len()..]))
            }
            _ if step.starts_with("title=") => title::set(&step["title=".len()..]),
            _ => {
                eprintln!(
                    "usage: pathlamp-term-fixture [--no-query] [enter|leave|mouse|mouse-on|mouse-off|in-place|no-paste|print|frame|worker-panic|panic|hostile-worker-panic|hostile-panic|title-allow|title=TEXT|limit=MS|stuck-frame|held-frame=MS|held-output=MS|slow-end|hold|keys|keys-beside-a-document]..."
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
