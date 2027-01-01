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
//! `q`, Ctrl-Z suspending) and `hold-as-the-viewer` (the same line until
//! `q`, with the keys from [`Reader`], as the viewer has them: `hold` reads
//! them through crossterm, which on macOS waits inside a read, so that a
//! continue in the background stops the process again); then `keys` (raw
//! mode, bracketed paste, and a line per input [`Reader`] gives, until `q`; then, when standard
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
//! The steps for pictures: `cell=WxH` (from then on the frames of the
//! fixture are for a terminal with pictures and cells of that size),
//! `text-frame` (a frame without pictures), `picture` (a frame with one,
//! sent to its end), `half-picture` (a frame with one of 3 MB, and one
//! turn of sending it), `term-in-a-turn` and `tstp-in-a-turn`
//! ([`send_beside_a_signal`]), and `show` ([`show_pictures`]).
//! The steps for a panic while the lock of the terminal is held:
//! `frame-worker-panic` (another thread panics in the middle of a frame,
//! which goes on) and `turn-worker-panic=BYTES` (the same in the turns of
//! sending a picture, once that many bytes are written),
//! `turn-panic=BYTES` (there the main thread panics), `frame-panic`
//! (the main thread panics in the middle of a frame), `cut-frame-panic`
//! (the same in the middle of a sequence) and `caught-frame-panic` (the
//! next step runs all the same); `clean-up` registers one that says that
//! it runs. The main thread panics while another one holds the lock in
//! `panic-beside-a-frame` (one that ends), `panic-beside-a-stuck-frame`
//! (one that never does) and `panic-beside-a-resume`; `panic-limit=MS` is
//! `lifecycle::limit_panic` with that time. In `panic-beside-a-late-frame`
//! that other frame ends once the terminal is given back past it, and the
//! process when a line is typed. `signal-in-panic` sends this process
//! `SIGTERM` in the hook of the next panic, and `panic-in-the-end` panics in
//! a frame during the clean-up of an end by `SIGTERM` that was forced past
//! it, which ends when a line is typed. `suspended-panic` panics while the
//! terminal is given back by a suspend, and then resumes.
//! The steps for a process that is stopped and continued: `pid` writes the
//! line `pid N`, `stopped-frame` stops the process in the middle of a
//! frame, as `SIGSTOP` does, and `stops=N` stops it that many times on
//! another thread, which says each time that it goes on. `two-stops` sends
//! the process `SIGTSTP`, and once more while the terminal is given back
//! for the first, which holding standard output draws out; it goes on when
//! the process has the terminal again.
//! The steps for a take-over that has the lock of the terminal but comes no
//! further, since another thread holds standard output, and that goes on
//! once the terminal was given back past it: `panic-beside-a-stalled-resume`
//! (the main thread panics when a line is typed, and catches it) and
//! `stalled-enter` (the main thread enters; a signal then ends the process).
//! Raw mode is on again once it has come that far.
//! `fail-writing` and `fail-raw-mode` make the next giving back fail, in
//! what it writes or in switching raw mode off, and `fail-mouse-off` in
//! switching mouse reporting off alone; `failing-leave` leaves and expects
//! the failure.
//! `suspend-panic` suspends as Ctrl-Z does and panics at once when that
//! returns, and `slow-clean-up` has each panic take a while after the
//! terminal is given back. `stalled-tstp` holds standard output, sends this
//! process `SIGTSTP`, and `SIGTERM` once that one waits for the output.
//! `released-tstp` does the same and then lets the output go.
//! `failed-resume` gives the terminal back as a suspend does and resumes
//! twice: first without a file descriptor to be had, which raw mode needs
//! when standard input is not the terminal, and then with one.
//! It accepts `--no-query`, which the harness passes by default, and
//! ignores it.

use std::cell::{Cell, LazyCell};
use std::fs::File;
use std::io::{self, IsTerminal, Write};
use std::panic;
use std::process::{Command, ExitCode, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use crossterm::event::{DisableBracketedPaste, EnableBracketedPaste, Event, KeyCode, KeyModifiers};
use pathlamp_platform::signals::{self, Signal};
use pathlamp_platform::tty;
use pathlamp_term::input::{Input, Reader};
use pathlamp_term::pictures::{Next, Part, Picture, Placement};
use pathlamp_term::{Caps, CellSize, Images, Overrides, detect};
use pathlamp_term::{clipboard, frame, lifecycle, mouse, pictures, suspend, title};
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

/// Says [`HOLDING`] and takes keys from [`Reader`] until `q`.
fn hold_as_the_viewer() -> io::Result<()> {
    let mut reader = Reader::open()?;
    say(HOLDING)?;
    loop {
        if let Input::Event(Event::Key(key)) = reader.read()?
            && key.code == KeyCode::Char('q')
        {
            return Ok(());
        }
    }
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
    frame::draw_terminal(&caps(), |_| {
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
    let caps = caps();
    let late = small_picture();
    frame::draw_terminal(&caps, |frame| {
        signals::send(std::process::id(), Signal::Term)?;
        thread::sleep(hold);
        frame.put(0, 0, "held frame over", &Style::default())
    })?;
    let end = Instant::now() + Duration::from_secs(4);
    let mut said = false;
    while Instant::now() < end {
        frame::draw_terminal(&caps, |frame| {
            frame.pictures(&[placement(&late, 4, 2)])?;
            frame.put(0, 1, "late frame", &Style::default())
        })?;
        pictures::send()?;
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

/// The cell size of `cell=WxH`.
static CELL: OnceLock<CellSize> = OnceLock::new();

/// What the frames are drawn for: a terminal with pictures after
/// `cell=WxH`.
fn caps() -> Caps {
    let mut caps = detect(&|_| None, &Overrides::default()).caps;
    if let Some(cell) = CELL.get() {
        caps.images = Images::Kitty;
        caps.cell_size = Some(*cell);
    }
    caps
}

fn set_cell(text: &str) {
    let (width, height) = text.split_once('x').expect("WxH");
    let _ = CELL.set(CellSize {
        width: width.parse().expect("a width"),
        height: height.parse().expect("a height"),
    });
}

/// A picture of noise in shades of one colour, `cols` by `rows` cells;
/// not compressed, so its size is that of its pixels.
fn picture(cols: u16, rows: u16, colour: [u8; 3]) -> Picture {
    let cell = CELL.get().copied().unwrap_or(CellSize {
        width: 10,
        height: 20,
    });
    let width = u32::from(cols) * u32::from(cell.width);
    let height = u32::from(rows) * u32::from(cell.height);
    let mut noise = 1u32;
    let mut pixels = Vec::new();
    for _ in 0..height {
        // The row is not filtered.
        pixels.extend([0]);
        for _ in 0..width {
            noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let shade = 128 + (noise >> 25);
            pixels.extend(colour.map(|part| (u32::from(part) * shade / 255) as u8));
        }
    }
    Picture::new(png(width, height, &pixels), width, height)
}

/// A PNG of 24 bit pixels, each row after its filter byte.
fn png(width: u32, height: u32, rows: &[u8]) -> Vec<u8> {
    let mut header = Vec::new();
    header.extend(width.to_be_bytes());
    header.extend(height.to_be_bytes());
    header.extend([8, 2, 0, 0, 0]);
    // A zlib stream of stored blocks.
    let mut data = vec![0x78, 0x01];
    let mut blocks = rows.chunks(0xffff).peekable();
    while let Some(block) = blocks.next() {
        let length = block.len() as u16;
        data.push(u8::from(blocks.peek().is_none()));
        data.extend(length.to_le_bytes());
        data.extend((!length).to_le_bytes());
        data.extend(block);
    }
    let (a, b) = rows.iter().fold((1u32, 0u32), |(a, b), byte| {
        let a = (a + u32::from(*byte)) % 65521;
        (a, (b + a) % 65521)
    });
    data.extend(((b << 16) | a).to_be_bytes());
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    for (kind, content) in [(b"IHDR", header), (b"IDAT", data), (b"IEND", Vec::new())] {
        png.extend((content.len() as u32).to_be_bytes());
        let start = png.len();
        png.extend(kind);
        png.extend(content);
        let crc = !png[start..].iter().fold(!0u32, |crc, byte| {
            (0..8).fold(crc ^ u32::from(*byte), |crc, _| {
                (crc >> 1) ^ (0xedb8_8320 & (crc & 1).wrapping_neg())
            })
        });
        png.extend(crc.to_be_bytes());
    }
    png
}

/// Twelve cells by four.
fn small_picture() -> Picture {
    picture(12, 4, [255, 80, 80])
}

/// About 3 MB with cells of 10 by 20 pixels.
fn large_picture() -> Picture {
    picture(100, 50, [80, 120, 255])
}

/// At most 24 columns and 8 rows of `picture`, from its top left corner.
fn placement(picture: &Picture, x: u16, y: u16) -> Placement {
    let cell = CELL.get().copied().unwrap_or(CellSize {
        width: 10,
        height: 20,
    });
    let cells = |pixels: u32, cell: u16| (pixels / u32::from(cell)) as u16;
    Placement {
        picture: picture.clone(),
        x,
        y,
        part: Part {
            x: 0,
            y: 0,
            cols: cells(picture.width(), cell.width).min(24),
            rows: cells(picture.height(), cell.height).min(8),
        },
    }
}

/// A frame that shows `text` and `shown`.
fn draw_pictures(text: &str, clear: bool, shown: &[Placement]) -> io::Result<()> {
    frame::draw_terminal(&caps(), |frame| {
        if clear {
            frame.clear()?;
        }
        frame.put(0, 0, text, &Style::default())?;
        frame.pictures(shown)
    })
    .map(drop)
}

/// Panics on another thread and waits for it to end.
fn worker_panic() {
    let worker = thread::spawn(|| panic!("a worker panics"));
    assert!(worker.join().is_err(), "the worker did not panic");
}

/// Draws a frame in the middle of which another thread panics.
fn draw_beside_a_worker_panic() -> io::Result<()> {
    frame::draw_terminal(&caps(), |frame| {
        frame.put(0, 0, "the frame begins", &Style::default())?;
        worker_panic();
        frame.put(0, 1, "the frame goes on", &Style::default())
    })
    .map(drop)
}

/// Draws a frame, as one update where the terminal can, that panics once
/// it has written some text and `more`.
fn panic_in_a_frame(more: &str) -> io::Result<()> {
    let mut caps = caps();
    caps.synchronized_output = true;
    frame::draw_terminal(&caps, |frame| {
        frame.put(0, 1, "half a frame", &Style::default())?;
        if !more.is_empty() {
            // The thread that draws has this lock already.
            let mut stdout = io::stdout().lock();
            stdout.write_all(more.as_bytes())?;
            stdout.flush()?;
        }
        panic!("the main thread panics in a frame")
    })
    .map(drop)
}

/// As a caller that survives its own panic, or has something to do as it
/// unwinds.
fn catch_a_panic_in_a_frame() {
    let caught = panic::catch_unwind(|| panic_in_a_frame(""));
    assert!(caught.is_err(), "the frame did not panic");
}

/// The start of a hyperlink, which a terminal reads on to its end.
const HALF_A_LINK: &str = "\x1b]8;;https://example.org/half";

/// How long another thread keeps the lock once the main thread is about to
/// panic: long enough for that to find it held.
const HOLD: Duration = Duration::from_millis(500);

/// Panics while another thread draws a frame, which ends after [`HOLD`].
/// Once the terminal is given back, that thread draws another one.
fn panic_beside_a_frame() -> ! {
    let (holds, held) = mpsc::channel();
    let (panics, panicking) = mpsc::channel();
    let (given_back, go_on) = mpsc::channel();
    let (tried, late) = mpsc::channel();
    let (given_back, late) = (Mutex::new(given_back), Mutex::new(late));
    lifecycle::on_panic(move || {
        let _ = given_back.lock().map(|given_back| given_back.send(()));
        let late = late.lock().expect("one panic");
        let _: Result<(), _> = late.recv_timeout(Duration::from_secs(10));
    });
    thread::spawn(move || -> io::Result<()> {
        let caps = caps();
        frame::draw_terminal(&caps, |frame| {
            frame.put(0, 0, "the other frame begins", &Style::default())?;
            let _ = holds.send(());
            let _: Result<(), _> = panicking.recv();
            thread::sleep(HOLD);
            frame.put(0, 1, "the other frame ends", &Style::default())
        })?;
        let _: Result<(), _> = go_on.recv();
        draw_pictures("late frame", true, &[])?;
        let _ = tried.send(());
        Ok(())
    });
    held.recv().expect("the other thread draws");
    panics.send(()).expect("the other thread waits");
    panic!("the main thread panics beside another")
}

/// Panics while another thread is in the middle of a sequence of a frame
/// that never ends, and says before the message how long that took.
fn panic_beside_a_stuck_frame() -> ! {
    let (holds, held) = mpsc::channel();
    thread::spawn(move || {
        frame::draw_terminal(&caps(), |frame| {
            frame.put(0, 0, "the other frame begins", &Style::default())?;
            let mut stdout = io::stdout().lock();
            stdout.write_all(HALF_A_LINK.as_bytes())?;
            stdout.flush()?;
            let _ = holds.send(());
            loop {
                thread::park();
            }
        })
    });
    held.recv().expect("the other thread draws");
    let start = Instant::now();
    lifecycle::on_panic(move || eprintln!("waited {} ms", start.elapsed().as_millis()));
    panic!("the main thread panics beside another")
}

/// Panics while another thread draws a frame, which ends once the terminal
/// was given back past it. Says so, and then waits for a line.
fn panic_beside_a_late_frame() -> ! {
    let (holds, held) = mpsc::channel();
    let (given_back, go_on) = mpsc::channel();
    let (ends, ended) = mpsc::channel();
    let (given_back, ended) = (Mutex::new(given_back), Mutex::new(ended));
    lifecycle::on_panic(move || {
        let _ = given_back.lock().map(|given_back| given_back.send(()));
        let ended = ended.lock().expect("one panic");
        let _: Result<(), _> = ended.recv_timeout(Duration::from_secs(10));
        eprintln!("it is over");
        let _ = io::stdin().read_line(&mut String::new());
    });
    thread::spawn(move || -> io::Result<()> {
        frame::draw_terminal(&caps(), |frame| {
            // Left in the buffer of standard output.
            frame.put(0, 0, "the other frame begins", &Style::default())?;
            let _ = holds.send(());
            let _: Result<(), _> = go_on.recv();
            frame.put(0, 1, "the other frame ends", &Style::default())
        })?;
        let _ = ends.send(());
        Ok(())
    });
    held.recv().expect("the other thread draws");
    panic!("the main thread panics beside another")
}

/// Sends this process `SIGTERM` in the hook of the next panic, and gives the
/// signal thread time to receive it there.
fn signal_in_the_next_panic() {
    lifecycle::on_panic(|| {
        let _ = signals::send(std::process::id(), Signal::Term);
        thread::sleep(Duration::from_millis(200));
    });
}

/// Panics between a suspend and its resume, which comes before the process
/// has ended. It is called here, as the signal thread does for a
/// `SIGCONT`, so that it is surely after the panic and before the end.
fn panic_while_suspended() -> io::Result<()> {
    suspend::give_back_only()?;
    let caught = panic::catch_unwind(|| panic!("the main thread panics suspended"));
    assert!(caught.is_err());
    suspend::resume()
}

/// Panics in a frame once the terminal is given back past it for
/// `SIGTERM`, whose clean-up then waits for a line.
fn panic_in_the_end() -> io::Result<()> {
    let (given_back, go_on) = mpsc::channel();
    lifecycle::on_signal_exit(move || {
        let _ = given_back.send(());
        let _ = io::stdin().read_line(&mut String::new());
    });
    frame::draw_terminal(&caps(), |_| {
        signals::send(std::process::id(), Signal::Term)?;
        let _: Result<(), _> = go_on.recv();
        panic!("the main thread panics in the end")
    })
    .map(drop)
}

/// Panics while the signal thread takes the terminal again for a
/// `SIGCONT`, whose redraw ends after [`HOLD`].
fn panic_beside_a_resume() -> io::Result<()> {
    let (holds, held) = mpsc::channel();
    let (panics, panicking) = mpsc::channel();
    suspend::set_redraw(Some(Box::new(move |_| {
        let _ = holds.send(());
        let _: Result<(), _> = panicking.recv();
        thread::sleep(HOLD);
        say("drawn again")
    })));
    signals::send(std::process::id(), Signal::Cont)?;
    held.recv().expect("the signal thread draws");
    panics.send(()).expect("the signal thread waits");
    panic!("the main thread panics beside another")
}

/// Stops this process, without a suspend, in the middle of a frame that is
/// one update for the terminal.
fn stop_in_a_frame() -> io::Result<()> {
    let mut caps = caps();
    caps.synchronized_output = true;
    frame::draw_terminal(&caps, |frame| {
        frame.put(0, 1, "half a frame", &Style::default())?;
        // The thread that draws has this lock already.
        io::stdout().flush()?;
        signals::stop_process_group()?;
        frame.put(0, 2, "the other half", &Style::default())
    })
    .map(drop)
}

/// Holds standard output, says so, and panics once a line is typed. A resume
/// that came meanwhile has written nothing yet, and goes on after it. Once
/// that is over, waits for a line again.
fn panic_beside_a_stalled_resume() -> io::Result<()> {
    suspend::set_redraw(Some(Box::new(|_| say("drawn again"))));
    let caught = panic::catch_unwind(|| {
        let mut output = io::stdout().lock();
        let _ = output.write_all(b"output held\r\n");
        let _ = output.flush();
        let _ = io::stdin().read_line(&mut String::new());
        panic!("the main thread panics beside a resume")
    });
    assert!(caught.is_err());
    // Waits for the lock, which the resume has to its end.
    let entered = lifecycle::entered();
    eprintln!("the resume is over, entered: {entered}");
    io::stdin().read_line(&mut String::new()).map(drop)
}

/// Enters while another thread holds standard output, which it does until
/// the clean-up of an end by a signal. That lasts until the entering is over.
fn enter_stalled() -> io::Result<()> {
    let (holds, held) = mpsc::channel();
    let (release, released) = mpsc::channel::<()>();
    thread::spawn(move || {
        let mut output = io::stdout().lock();
        let _ = output.write_all(b"output held\r\n");
        let _ = output.flush();
        let _ = holds.send(());
        let _ = released.recv();
    });
    lifecycle::on_signal_exit(move || {
        let _ = release.send(());
        // Waits for the lock, which the main thread has as it enters.
        let entered = lifecycle::entered();
        eprintln!("the entering is over, entered: {entered}");
    });
    held.recv().expect("the other thread holds it");
    lifecycle::enter()?;
    loop {
        thread::park();
    }
}

/// Stops this process `times` times, on a thread that is not the main one,
/// to which the system prefers to deliver the signal.
fn stop_beside_the_main_thread(times: usize) -> io::Result<()> {
    let stopping = thread::spawn(move || {
        (1..=times).try_for_each(|time| {
            signals::stop_process_group()?;
            say(&format!("goes on {time}."))?;
            // A stop that is still to come is not to be taken for the next.
            thread::sleep(Duration::from_millis(5));
            Ok(())
        })
    });
    stopping.join().expect("it does not panic")
}

/// Two requests to stop, the second received before the first has stopped
/// the process, and handled after that.
fn stop_for_two_signals() -> io::Result<()> {
    // Time for the signal thread to receive the one, and for the system to
    // deliver the other.
    let a_while = Duration::from_millis(100);
    {
        let _output = io::stdout().lock();
        for _ in 0..2 {
            signals::send(std::process::id(), Signal::Tstp)?;
            thread::sleep(a_while);
        }
    }
    // Waits for the lock, which the signal thread has until the process is
    // continued.
    while !lifecycle::entered() {
        thread::sleep(Duration::from_millis(5));
    }
    thread::sleep(a_while);
    Ok(())
}

/// Panics at once when a suspend returns, whose resume is still to come on
/// its own thread.
fn panic_after_a_suspend() -> io::Result<()> {
    suspend::suspend().map_err(io::Error::other)?;
    panic!("the main thread panics after a suspend")
}

/// Has a `SIGTSTP` wait for standard output, with the lock of the terminal,
/// and then sends this process `SIGTERM`. With `is_released` the output is
/// taken again soon after, long before the end gives up waiting for it.
fn stop_stalled(is_released: bool) -> io::Result<()> {
    let (holds, held) = mpsc::channel();
    let (release, released) = mpsc::channel::<()>();
    thread::spawn(move || {
        let _output = io::stdout().lock();
        let _ = holds.send(());
        let _ = released.recv();
    });
    held.recv().expect("the other thread holds it");
    signals::send(std::process::id(), Signal::Tstp)?;
    // Time to handle it: nothing says that it waits.
    thread::sleep(Duration::from_millis(200));
    signals::send(std::process::id(), Signal::Term)?;
    if is_released {
        thread::sleep(Duration::from_millis(200));
        let _ = release.send(());
    }
    loop {
        thread::park();
    }
}

/// A `leave` that is to fail.
fn failing_leave() -> io::Result<()> {
    match lifecycle::leave() {
        Ok(()) => Err(io::Error::other("leaving did not fail")),
        Err(_) => say("leaving failed"),
    }
}

/// Resumes when the terminal cannot be opened, and again when it can.
fn resume_after_a_failure() -> io::Result<()> {
    suspend::give_back_only()?;
    let mut files = Vec::new();
    while let Ok(file) = File::open("/dev/null") {
        files.push(file);
    }
    let first = suspend::resume();
    drop(files);
    assert!(first.is_err(), "there was a descriptor left");
    say("the first resume failed")?;
    suspend::resume()?;
    say(&format!("entered: {}", lifecycle::entered()))
}

/// Standard output that calls `then` once `left` bytes are written and on
/// their way to the terminal, wherever in a sequence that is.
struct Interrupted<'a> {
    out: io::StdoutLock<'static>,
    left: &'a Cell<Option<usize>>,
    then: fn(),
}

impl Write for Interrupted<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let Some(left) = self.left.get() else {
            return self.out.write(bytes);
        };
        let written = self.out.write(&bytes[..left.min(bytes.len())])?;
        self.left.set(Some(left - written));
        if written == left {
            self.out.flush()?;
            self.left.set(None);
            (self.then)();
        }
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.out.flush()
    }
}

/// Shows the small picture and sends it to its end, with a call of `then`
/// once `bytes` of it are written.
fn send_interrupted(bytes: usize, then: fn()) -> io::Result<()> {
    assert!(bytes > 0, "nothing is written yet");
    draw_pictures("a picture", false, &[placement(&small_picture(), 4, 2)])?;
    let left = Cell::new(Some(bytes));
    while pictures::send_through(|out| Interrupted {
        out,
        left: &left,
        then,
    })? == Next::Now
    {}
    match left.get() {
        None => Ok(()),
        Some(left) => Err(io::Error::other(format!("{left} bytes too few"))),
    }
}

/// Begins to send the large picture, sends this process a signal by `then`
/// once `bytes` of it are written, and goes on sending until the terminal
/// is given back.
fn send_beside_a_signal(bytes: usize, then: fn()) -> io::Result<()> {
    draw_pictures("a picture", false, &[placement(&large_picture(), 4, 2)])?;
    let left = Cell::new(Some(bytes));
    while pictures::send_through(|out| Interrupted {
        out,
        left: &left,
        then,
    })? == Next::Now
    {}
    Ok(())
}

/// Sends this process `signal`, in a turn of sending, and returns once the
/// signal thread wants the terminal for it.
fn signal_and_wait(signal: Signal) {
    signals::send(std::process::id(), signal).expect("the signal is sent");
    let limit = Instant::now() + Duration::from_secs(10);
    while !lifecycle::is_wished_for() && Instant::now() < limit {
        thread::sleep(Duration::from_millis(1));
    }
}

/// How much of the picture is written when the signal comes.
const BEFORE_THE_SIGNAL: usize = 10_000;

/// Shows the small picture and reads keys until `q`: `j` and `k` move it
/// a row down and up, `b` shows the large one beside it or takes it away,
/// `p` panics and Ctrl-Z suspends. The first row says how many keys and
/// resumes there were, in a frame drawn right after each.
fn show_pictures() -> io::Result<()> {
    static RESUMED: AtomicUsize = AtomicUsize::new(0);
    suspend::set_redraw(Some(Box::new(|_| {
        RESUMED.fetch_add(1, Ordering::SeqCst);
        Ok(())
    })));
    let (small, large) = (small_picture(), LazyCell::new(large_picture));
    let (mut y, mut both, mut keys) = (2, false, 0);
    let mut drawn = None;
    loop {
        let resumed = RESUMED.load(Ordering::SeqCst);
        if drawn != Some((resumed, keys)) {
            let mut shown = vec![placement(&small, 4, y)];
            if both {
                shown.push(placement(&large, 40, 2));
            }
            let clear = drawn.is_none_or(|(before, _)| before != resumed);
            draw_pictures(&format!("keys {keys} resumed {resumed}"), clear, &shown)?;
            drawn = Some((resumed, keys));
        }
        // A resume is seen by looking, at least this often.
        let look = Duration::from_millis(20);
        let wait = match pictures::send()? {
            // Not zero, with which crossterm does not look at all.
            Next::Now => Duration::from_millis(5),
            Next::At(at) => at.saturating_duration_since(Instant::now()).min(look),
            Next::Idle => look,
        };
        if !crossterm::event::poll(wait)? {
            continue;
        }
        let Event::Key(key) = crossterm::event::read()? else {
            continue;
        };
        match key.code {
            KeyCode::Char('q') => break,
            KeyCode::Char('p') => panic!("the main thread panics"),
            KeyCode::Char('z') if key.modifiers == KeyModifiers::CONTROL => {
                suspend::suspend().map_err(io::Error::other)?;
                continue;
            }
            KeyCode::Char('j') => y += 1,
            KeyCode::Char('k') => y = y.saturating_sub(1),
            KeyCode::Char('b') => both = !both,
            _ => {}
        }
        keys += 1;
    }
    suspend::set_redraw(None);
    Ok(())
}

/// The `MS` of a step.
fn millis(text: &str) -> Duration {
    Duration::from_millis(text.parse().expect("a number of milliseconds"))
}

/// The `BYTES` of a step.
fn count(text: &str) -> usize {
    text.parse().expect("a number of bytes")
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
                worker_panic();
                Ok(())
            }
            "clean-up" => {
                lifecycle::on_panic(|| eprintln!("the clean-up runs"));
                Ok(())
            }
            "frame-panic" => panic_in_a_frame(""),
            "cut-frame-panic" => panic_in_a_frame(HALF_A_LINK),
            "panic-beside-a-frame" => panic_beside_a_frame(),
            "panic-beside-a-stuck-frame" => panic_beside_a_stuck_frame(),
            "panic-beside-a-late-frame" => panic_beside_a_late_frame(),
            "signal-in-panic" => {
                signal_in_the_next_panic();
                Ok(())
            }
            "panic-in-the-end" => panic_in_the_end(),
            "suspended-panic" => panic_while_suspended(),
            "panic-beside-a-resume" => panic_beside_a_resume(),
            "pid" => say(&format!("pid {}", std::process::id())),
            "stopped-frame" => stop_in_a_frame(),
            "panic-beside-a-stalled-resume" => panic_beside_a_stalled_resume(),
            "stalled-enter" => enter_stalled(),
            "failed-resume" => resume_after_a_failure(),
            "fail-writing" => {
                lifecycle::fail_once(lifecycle::Fails::GivingBack);
                Ok(())
            }
            "fail-raw-mode" => {
                lifecycle::fail_once(lifecycle::Fails::RawModeOff);
                Ok(())
            }
            "fail-mouse-off" => {
                lifecycle::fail_once(lifecycle::Fails::MouseOff);
                Ok(())
            }
            "failing-leave" => failing_leave(),
            "suspend-panic" => panic_after_a_suspend(),
            "slow-clean-up" => {
                lifecycle::on_panic(|| thread::sleep(Duration::from_millis(100)));
                Ok(())
            }
            "stalled-tstp" => stop_stalled(false),
            "released-tstp" => stop_stalled(true),
            "caught-frame-panic" => {
                catch_a_panic_in_a_frame();
                Ok(())
            }
            "frame-worker-panic" => draw_beside_a_worker_panic(),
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
            "text-frame" => draw_pictures("text only", false, &[]),
            "picture" => draw_pictures("a picture", false, &[placement(&small_picture(), 4, 2)])
                .and_then(|()| {
                    while pictures::send()? == Next::Now {}
                    Ok(())
                }),
            "half-picture" => draw_pictures(
                "half a picture",
                false,
                &[placement(&large_picture(), 4, 2)],
            )
            .and_then(|()| pictures::send().map(drop)),
            "term-in-a-turn" => {
                send_beside_a_signal(BEFORE_THE_SIGNAL, || signal_and_wait(Signal::Term)).map(
                    |()| loop {
                        // The signal ends the process.
                        thread::park();
                    },
                )
            }
            "tstp-in-a-turn" => {
                send_beside_a_signal(BEFORE_THE_SIGNAL, || signal_and_wait(Signal::Tstp))
            }
            "show" => show_pictures(),
            "hold" => lifecycle::hold(HOLDING, 'q'),
            "hold-as-the-viewer" => hold_as_the_viewer(),
            "keys" => report_keys(),
            "keys-beside-a-document" => report_keys_beside_a_document(),
            _ if step.starts_with("cell=") => {
                set_cell(&step["cell=".len()..]);
                Ok(())
            }
            _ if step.starts_with("limit=") => {
                lifecycle::limit_end(millis(&step["limit=".len()..]));
                Ok(())
            }
            _ if step.starts_with("panic-limit=") => {
                lifecycle::limit_panic(millis(&step["panic-limit=".len()..]));
                Ok(())
            }
            _ if step.starts_with("held-frame=") => {
                draw_held_frame(millis(&step["held-frame=".len()..]))
            }
            _ if step.starts_with("held-output=") => {
                hold_output(millis(&step["held-output=".len()..]))
            }
            "two-stops" => stop_for_two_signals(),
            _ if step.starts_with("stops=") => {
                stop_beside_the_main_thread(count(&step["stops=".len()..]))
            }
            _ if step.starts_with("turn-panic=") => {
                send_interrupted(count(&step["turn-panic=".len()..]), || {
                    panic!("the main thread panics in a turn")
                })
            }
            _ if step.starts_with("turn-worker-panic=") => {
                send_interrupted(count(&step["turn-worker-panic=".len()..]), worker_panic)
            }
            _ if step.starts_with("title=") => title::set(&step["title=".len()..]),
            _ => {
                eprintln!(
                    "usage: pathlamp-term-fixture [--no-query] [enter|leave|mouse|mouse-on|mouse-off|in-place|no-paste|print|frame|worker-panic|panic|hostile-worker-panic|hostile-panic|title-allow|title=TEXT|limit=MS|stuck-frame|held-frame=MS|held-output=MS|slow-end|cell=WxH|text-frame|picture|half-picture|term-in-a-turn|tstp-in-a-turn|clean-up|frame-panic|cut-frame-panic|caught-frame-panic|panic-beside-a-frame|panic-beside-a-stuck-frame|panic-beside-a-late-frame|signal-in-panic|panic-in-the-end|suspended-panic|panic-beside-a-resume|pid|stopped-frame|stops=N|two-stops|panic-beside-a-stalled-resume|stalled-enter|failed-resume|released-tstp|panic-limit=MS|frame-worker-panic|turn-panic=BYTES|turn-worker-panic=BYTES|show|hold|keys|keys-beside-a-document]..."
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
