//! Terminal input: the bytes from the controlling terminal, decoded
//! into keys, pastes, mouse gestures, focus reports and resizes, with the replies to
//! queries taken out and handed to [`crate::query`] on the way.
//!
//! Every byte the terminal sends goes through one [`Decoder`], from
//! start to exit, so a reply is never a keystroke: not one that comes
//! after the deadline, nor one split across reads by a slow link.
//!
//! A [`Reader`] reads on two threads of its own: one reads the device
//! ([`pathlamp_platform::tty::open_input`]), one turns `SIGWINCH` into
//! a resize, where there is such a signal; elsewhere the device itself
//! tells of a resize, in its place among the keys. [`Reader::read`]
//! decodes what they deliver. A lone `ESC` waits [`ESCAPE_TIMEOUT`] for
//! the rest of a sequence before it is the Escape key, and for as long
//! as a query is out ([`query::deadline`]), since the reply may be
//! arriving in pieces; any other incomplete sequence waits
//! [`SEQUENCE_TIMEOUT`] (or the query) and is then given up on as
//! [`Decoder::flush`] says: never typed, and the tail of a CSI sequence
//! or a graphics reply that arrives afterwards is dropped too. Keys
//! typed while the end of a graphics reply is waited for are taken for a
//! part of it, so that wait does not start over with every byte. A
//! bracketed paste waits for its end, however long.
//!
//! While a program pathlamp hands the terminal to runs, [`pause`] stops
//! the device thread from reading, so that every key reaches the
//! program, and [`resume`] lets it read again; the thread waits for the
//! device a slice at a time ([`tty::InputDevice::wait`]) rather than in
//! a read, which nothing could interrupt.
//!
//! Before a suspend ([`crate::suspend`]) pathlamp waits for the answers it
//! is owed, with the terminal still in raw mode. Keys, pastes and mouse
//! gestures that come meanwhile are dropped: they are not meant for
//! pathlamp, and cannot be given to the shell.
//!
//! Before exit, [`quiesce`] waits, still in raw mode, until the
//! terminal has been quiet for a moment, so that a reply on its way is
//! read and dropped here rather than echoed by the terminal once it is
//! back in cooked mode; [`discard`] then throws away whatever the
//! terminal sent that nobody has read, so that nothing reaches the
//! shell after pathlamp exits.

mod decode;
mod mouse;

use std::io;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Condvar, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use crossterm::event::Event;
use pathlamp_platform::console::Output;
use pathlamp_platform::signals::{self, Signal};
use pathlamp_platform::tty;

pub use decode::{Decoder, PASTE_LIMIT, Pending, Token};
pub use mouse::{Button, Cell, MouseAggregator, MouseEvent, MouseReport, Wheel, parse_sgr_mouse};

use crate::query;
use decode::CutGraphics;

/// How long a lone `ESC` waits for more before it is the Escape key.
pub const ESCAPE_TIMEOUT: Duration = Duration::from_millis(100);

/// How long an incomplete sequence waits for its next byte before it
/// is dropped.
pub const SEQUENCE_TIMEOUT: Duration = Duration::from_millis(1000);

/// How long the rest of a graphics reply that was given up on is still
/// dropped: any key typed meanwhile is dropped with it.
const TAIL_TIMEOUT: Duration = Duration::from_millis(500);

/// How long the terminal must have sent nothing before [`quiesce`]
/// returns.
pub const QUIET: Duration = Duration::from_millis(100);

/// The longest [`quiesce`] waits.
pub const QUIET_LIMIT: Duration = Duration::from_millis(500);

/// How long the device thread waits for the terminal before it looks
/// whether it is asked to pause.
const PAUSE_SLICE: Duration = Duration::from_millis(50);

/// The pause of the device thread: asked for ([`pause`]), taken, and
/// how many device threads are reading (a thread that ends is not
/// counted, whichever started first).
struct Pause {
    requested: bool,
    paused: bool,
    readers: usize,
}

static PAUSE: Mutex<Pause> = Mutex::new(Pause {
    requested: false,
    paused: false,
    readers: 0,
});

/// Signalled whenever [`PAUSE`] changes.
static PAUSE_CHANGED: Condvar = Condvar::new();

fn pause_state() -> MutexGuard<'static, Pause> {
    PAUSE.lock().unwrap_or_else(|e| e.into_inner())
}

/// How many [`Dropping`] there are.
static DROPPING: AtomicUsize = AtomicUsize::new(0);

/// While it lives, the keys, pastes and mouse gestures the terminal sends
/// are read and dropped; replies are taken as always.
pub(crate) struct Dropping(());

/// What is typed from now on is not for pathlamp any more, which only
/// waits to give the terminal away.
pub(crate) fn drop_keys() -> Dropping {
    DROPPING.fetch_add(1, Ordering::SeqCst);
    Dropping(())
}

impl Drop for Dropping {
    fn drop(&mut self) {
        DROPPING.fetch_sub(1, Ordering::SeqCst);
    }
}

/// When a [`Reader`] last received bytes.
static LAST_INPUT: Mutex<Option<Instant>> = Mutex::new(None);

/// What [`Reader::read`] returns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    /// A key, a paste, or a resize (to the size read when it came).
    Event(Event),
    /// A reply changed the capabilities ([`query::caps`]): what is on
    /// the screen was drawn for the old ones.
    CapsChanged,
    /// A paste the decoder cut to [`PASTE_LIMIT`]: what it kept.
    PasteCut(String),
    /// A mouse gesture: a click, a drag or a wheel tick, with its cells
    /// as the terminal counts them. What is shown there is the caller's
    /// to know.
    Mouse(MouseEvent),
    /// The terminal, or its pane, has got the focus.
    FocusIn,
    /// It has lost the focus.
    FocusOut,
}

enum Chunk {
    Bytes {
        bytes: Vec<u8>,
        /// Whether they came while there was a [`Dropping`], however much
        /// later they are decoded.
        dropped: bool,
        /// When they were read.
        came: Instant,
    },
    Resized,
    Failed(io::Error),
}

/// Reads the terminal; see the module documentation.
pub struct Reader {
    chunks: Receiver<Chunk>,
    decoder: Decoder,
    /// Since when the decoder waits for this part of a graphics reply.
    cut: Option<(CutGraphics, Instant)>,
    /// Whether what is decoded now came to be dropped.
    dropping: bool,
    /// When it came.
    came: Instant,
}

impl Reader {
    /// Opens the controlling terminal and starts reading it and
    /// listening for resizes. A resize after this returns is never
    /// lost.
    pub fn open() -> io::Result<Reader> {
        let device = tty::open_input()?;
        let resizes = match signals::listen(&[Signal::Winch]) {
            Ok(resizes) => Some(resizes),
            // No such signal on this platform: the device tells.
            Err(error) if error.kind() == io::ErrorKind::Unsupported => None,
            Err(error) => return Err(error),
        };
        let (sender, chunks) = mpsc::channel();
        start_reading(device, sender.clone())?;
        if let Some(resizes) = resizes {
            thread::Builder::new()
                .name("pathlamp-term-resize".into())
                .spawn(move || {
                    for _ in resizes {
                        if sender.send(Chunk::Resized).is_err() {
                            return;
                        }
                    }
                })?;
        }
        Ok(Reader {
            chunks,
            decoder: Decoder::default(),
            cut: None,
            dropping: false,
            came: Instant::now(),
        })
    }

    /// The next input, waiting for it. Replies are handed to
    /// [`query::answer`] and only reported when they changed the
    /// capabilities. An error when the terminal can no longer be read.
    pub fn read(&mut self) -> io::Result<Input> {
        loop {
            for token in self.decoder.by_ref() {
                self.cut = None;
                if let Some(input) = take(token, self.dropping) {
                    return Ok(input);
                }
            }
            let chunk = match self.patience() {
                None => self.chunks.recv().map_err(|_| closed()),
                Some(wait) => match self.chunks.recv_timeout(wait) {
                    Ok(chunk) => Ok(chunk),
                    Err(RecvTimeoutError::Timeout) => {
                        let token = self.decoder.flush();
                        if let Some(input) = token.and_then(|token| take(token, self.dropping)) {
                            return Ok(input);
                        }
                        continue;
                    }
                    Err(RecvTimeoutError::Disconnected) => Err(closed()),
                },
            }?;
            match chunk {
                Chunk::Bytes {
                    bytes,
                    dropped,
                    came,
                } => {
                    self.came = came;
                    if self.dropping && !dropped {
                        // Whoever got the terminal got the rest of what was
                        // cut off, too.
                        self.decoder = Decoder::default();
                    }
                    self.dropping = dropped;
                    self.decoder.feed(&bytes);
                }
                Chunk::Resized => {
                    query::resized();
                    let size = tty::size()?;
                    return Ok(Input::Event(Event::Resize(size.cols, size.rows)));
                }
                Chunk::Failed(error) => return Err(error),
            }
        }
    }

    /// When the bytes of what [`read`](Self::read) returned last were read
    /// from the terminal, the last of them when they came in parts; however
    /// much later they were asked for.
    pub fn came(&self) -> Instant {
        self.came
    }

    /// How long to wait for more bytes before giving up on what the
    /// decoder holds back; `None` to wait for ever.
    ///
    /// It starts anew with whatever comes, but not for a graphics reply:
    /// keys would be taken for a part of it for as long as they are typed.
    fn patience(&mut self) -> Option<Duration> {
        let now = Instant::now();
        let asked = query::deadline().map_or(Duration::ZERO, |deadline| {
            deadline.saturating_duration_since(now)
        });
        let cut = self.decoder.cut_graphics();
        if self.cut.map(|(part, _)| part) != cut {
            self.cut = cut.map(|part| (part, now));
        }
        if let Some((part, since)) = self.cut {
            let left = |limit| (since + limit).saturating_duration_since(now);
            return Some(match part {
                CutGraphics::Reply => left(SEQUENCE_TIMEOUT).max(asked),
                CutGraphics::Tail => left(TAIL_TIMEOUT),
            });
        }
        let least = match self.decoder.pending() {
            Pending::Nothing => return None,
            Pending::Escape => ESCAPE_TIMEOUT,
            Pending::Sequence => SEQUENCE_TIMEOUT,
            Pending::Paste => return None,
        };
        Some(least.max(asked))
    }
}

/// Starts the device thread reading `device` into `chunks`.
fn start_reading(device: tty::InputDevice, chunks: Sender<Chunk>) -> io::Result<()> {
    // Reading from here on, so that a pause asked for before the thread
    // first runs is waited for.
    pause_state().readers += 1;
    let started = thread::Builder::new()
        .name("pathlamp-term-input".into())
        .spawn(move || {
            read(device, &chunks);
            pause_state().readers -= 1;
            PAUSE_CHANGED.notify_all();
        })
        .map(drop);
    if started.is_err() {
        pause_state().readers -= 1;
    }
    started
}

/// Waits while a pause is asked for, saying it has paused.
fn paused_while_asked() {
    let mut state = pause_state();
    if !state.requested {
        return;
    }
    state.paused = true;
    PAUSE_CHANGED.notify_all();
    while state.requested {
        state = PAUSE_CHANGED.wait(state).unwrap_or_else(|e| e.into_inner());
    }
    state.paused = false;
}

/// What `token` is for the reader's caller, if anything; only a reply is
/// taken when what came is `dropped`.
fn take(token: Token, dropped: bool) -> Option<Input> {
    match token {
        Token::Reply(reply) => query::answer(reply).then_some(Input::CapsChanged),
        _ if dropped => None,
        Token::Key(key) => Some(Input::Event(Event::Key(key))),
        Token::Paste(text) => Some(Input::Event(Event::Paste(text))),
        Token::PasteCut(text) => Some(Input::PasteCut(text)),
        Token::Mouse(event) => Some(Input::Mouse(event)),
        Token::FocusIn => Some(Input::FocusIn),
        Token::FocusOut => Some(Input::FocusOut),
        Token::Ignored => None,
    }
}

fn closed() -> io::Error {
    io::Error::new(io::ErrorKind::BrokenPipe, "the terminal input closed")
}

/// Reads `device` until it fails or nobody listens, never while a
/// [`pause`] is asked for: it waits for the device a slice at a time,
/// looking for a pause between slices, and reads only what is there,
/// holding the pause's lock so that a pause cannot begin mid-read.
fn read(mut device: tty::InputDevice, chunks: &Sender<Chunk>) {
    loop {
        paused_while_asked();
        match device.wait(PAUSE_SLICE) {
            Ok(false) => continue,
            Ok(true) => {}
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => {
                let _ = chunks.send(Chunk::Failed(error));
                return;
            }
        }
        let state = pause_state();
        if state.requested {
            continue;
        }
        let result = device.read();
        drop(state);
        let outputs = match result {
            Ok(outputs) => outputs,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            // In the background. The wait would say at once that there is
            // something, for as long as nobody else takes it.
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                thread::sleep(PAUSE_SLICE);
                continue;
            }
            Err(error) => {
                let _ = chunks.send(Chunk::Failed(error));
                return;
            }
        };
        for output in outputs {
            let chunk = match output {
                Output::Bytes(bytes) => {
                    let came = Instant::now();
                    *LAST_INPUT.lock().unwrap_or_else(|e| e.into_inner()) = Some(came);
                    let dropped = DROPPING.load(Ordering::SeqCst) > 0;
                    Chunk::Bytes {
                        bytes,
                        dropped,
                        came,
                    }
                }
                Output::Resize => Chunk::Resized,
            };
            if chunks.send(chunk).is_err() {
                return;
            }
        }
    }
}

/// Waits until the terminal has sent nothing for [`QUIET`], and at
/// most [`QUIET_LIMIT`], while a [`Reader`] reads and its owner drops
/// what it reads. Returns at once when nothing was ever read or the
/// quiet has already lasted. Call it before leaving the terminal: a
/// reply arriving in cooked mode would be echoed on the screen.
pub fn quiesce() {
    let give_up = Instant::now() + QUIET_LIMIT;
    loop {
        let Some(last) = *LAST_INPUT.lock().unwrap_or_else(|e| e.into_inner()) else {
            return;
        };
        let until = (last + QUIET).min(give_up);
        let now = Instant::now();
        if now >= until {
            return;
        }
        thread::sleep(until - now);
    }
}

/// Stops the [`Reader`]'s device thread from reading the terminal, and
/// returns once it has stopped, so that keys typed from now on reach
/// whoever else reads the terminal (a program pathlamp hands it to);
/// what was read before stays queued for [`Reader::read`]. Returns at
/// once when no reader is reading. Undone by [`resume`].
pub fn pause() {
    let mut state = pause_state();
    state.requested = true;
    while state.readers > 0 && !state.paused {
        state = PAUSE_CHANGED.wait(state).unwrap_or_else(|e| e.into_inner());
    }
}

/// Lets the [`Reader`]'s device thread read the terminal again after
/// [`pause`].
pub fn resume() {
    pause_state().requested = false;
    PAUSE_CHANGED.notify_all();
}

/// Throws away input the terminal has sent and nobody has read: typed
/// ahead, or a reply still on its way when the batch was given up on.
/// Call it after leaving the terminal, as the last thing before exit.
pub fn discard() -> io::Result<()> {
    tty::discard_input()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::{KeyCode, KeyModifiers};

    /// The pause state and when the last input came are the process's: the
    /// tests that start a device thread, which changes them, or that set
    /// them, take turns.
    static PAUSING: Mutex<()> = Mutex::new(());

    #[test]
    fn a_key_and_a_paste_reach_the_caller_as_events() {
        let key = crossterm::event::KeyEvent::new(KeyCode::Char('j'), KeyModifiers::NONE);
        assert_eq!(
            take(Token::Key(key), false),
            Some(Input::Event(Event::Key(key)))
        );
        assert_eq!(
            take(Token::Paste("hi".into()), false),
            Some(Input::Event(Event::Paste("hi".into())))
        );
    }

    #[test]
    fn a_cut_paste_reaches_the_caller_said_to_be_cut() {
        assert_eq!(
            take(Token::PasteCut("hi".into()), false),
            Some(Input::PasteCut("hi".into()))
        );
    }

    #[test]
    fn a_mouse_gesture_reaches_the_caller_as_it_was_decoded() {
        let at = Cell { col: 7, row: 3 };
        for event in [
            MouseEvent::Click {
                button: Button::Left,
                at,
            },
            MouseEvent::Drag {
                button: Button::Right,
                from: at,
                to: Cell { col: 9, row: 3 },
            },
            MouseEvent::Wheel {
                direction: Wheel::Down,
                at,
            },
        ] {
            assert_eq!(take(Token::Mouse(event), false), Some(Input::Mouse(event)));
        }
    }

    #[test]
    fn the_bytes_of_a_click_and_a_wheel_tick_are_gestures_for_the_caller() {
        let mut decoder = Decoder::default();
        decoder.feed(b"\x1b[<0;9;4M\x1b[<0;9;4mj\x1b[<65;10;10M");
        let inputs: Vec<Input> = decoder
            .by_ref()
            .filter_map(|token| take(token, false))
            .collect();
        let j = crossterm::event::KeyEvent::new(KeyCode::Char('j'), KeyModifiers::NONE);
        assert_eq!(
            inputs,
            [
                Input::Mouse(MouseEvent::Click {
                    button: Button::Left,
                    at: Cell { col: 9, row: 4 },
                }),
                Input::Event(Event::Key(j)),
                Input::Mouse(MouseEvent::Wheel {
                    direction: Wheel::Down,
                    at: Cell { col: 10, row: 10 },
                }),
            ]
        );
    }

    /// The device thread's device, but a pipe.
    #[cfg(unix)]
    fn from_pipe(reader: std::io::PipeReader) -> tty::InputDevice {
        std::fs::File::from(std::os::fd::OwnedFd::from(reader)).into()
    }

    /// The bytes of the next chunk the device thread sends, if one comes
    /// within `wait`.
    #[cfg(unix)]
    fn next_bytes(chunks: &Receiver<Chunk>, wait: Duration) -> Option<Vec<u8>> {
        match chunks.recv_timeout(wait) {
            Ok(Chunk::Bytes { bytes, .. }) => Some(bytes),
            Ok(Chunk::Resized) => panic!("a resize from a pipe"),
            Ok(Chunk::Failed(error)) => panic!("{error}"),
            Err(_) => None,
        }
    }

    #[cfg(unix)]
    #[test]
    fn while_paused_the_device_thread_reads_nothing_and_after_resume_it_reads_on() {
        use std::io::Write;
        let _turn = PAUSING.lock().unwrap_or_else(|e| e.into_inner());
        let (reader, mut writer) = std::io::pipe().unwrap();
        let device = from_pipe(reader);
        let (sender, chunks) = mpsc::channel();
        start_reading(device, sender).unwrap();
        let wait = Duration::from_secs(10);
        writer.write_all(b"a").unwrap();
        assert_eq!(next_bytes(&chunks, wait).as_deref(), Some(&b"a"[..]));
        pause();
        writer.write_all(b"b").unwrap();
        assert_eq!(
            next_bytes(&chunks, Duration::from_millis(300)),
            None,
            "read while paused"
        );
        resume();
        assert_eq!(next_bytes(&chunks, wait).as_deref(), Some(&b"b"[..]));
    }

    #[test]
    fn what_is_ignored_reaches_nobody() {
        assert_eq!(take(Token::Ignored, false), None);
    }

    #[cfg(unix)]
    #[test]
    fn pause_waits_for_a_running_reader_to_acknowledge_and_not_for_one_that_is_not_running() {
        let _turn = PAUSING.lock().unwrap_or_else(|e| e.into_inner());
        let (reader, writer) = std::io::pipe().unwrap();
        let device = from_pipe(reader);
        let (sender, _chunks) = mpsc::channel();
        start_reading(device, sender).unwrap();
        pause();
        assert!(
            pause_state().paused,
            "pause returned before the reader had paused"
        );
        resume();
        // The reader ends with the pipe; then no reader is running.
        drop(writer);
        let end = Instant::now() + Duration::from_secs(10);
        while pause_state().readers > 0 {
            assert!(Instant::now() < end, "the reader did not end");
            thread::sleep(Duration::from_millis(5));
        }
        let (done, returned) = mpsc::channel();
        thread::spawn(move || {
            pause();
            let _ = done.send(());
        });
        let waited = returned.recv_timeout(Duration::from_secs(5));
        resume();
        assert!(
            waited.is_ok(),
            "pause waited for a reader that is not running"
        );
    }

    #[cfg(unix)]
    #[test]
    fn pause_still_waits_for_a_running_reader_when_an_earlier_one_ends() {
        let _turn = PAUSING.lock().unwrap_or_else(|e| e.into_inner());
        let (old_reader, old_writer) = std::io::pipe().unwrap();
        let old = from_pipe(old_reader);
        let (old_sender, old_chunks) = mpsc::channel();
        start_reading(old, old_sender).unwrap();
        let (reader, writer) = std::io::pipe().unwrap();
        let device = from_pipe(reader);
        let (sender, _chunks) = mpsc::channel();
        start_reading(device, sender).unwrap();
        // The earlier reader ends while the later one runs.
        drop(old_writer);
        let end = Instant::now() + Duration::from_secs(10);
        while !matches!(
            old_chunks.recv_timeout(Duration::from_millis(5)),
            Err(mpsc::RecvTimeoutError::Disconnected)
        ) {
            assert!(Instant::now() < end, "the earlier reader did not end");
        }
        pause();
        let paused = pause_state().paused;
        resume();
        drop(writer);
        assert!(
            paused,
            "pause returned before the running reader had paused"
        );
    }

    /// A reader of `chunks`, each with whether it came to be dropped, whose
    /// terminal then closes; what it gives until then.
    fn reads(chunks: &[(&str, bool)]) -> Vec<Input> {
        let (sender, receiver) = mpsc::channel();
        for (bytes, dropped) in chunks {
            let bytes = bytes.as_bytes().to_vec();
            let chunk = Chunk::Bytes {
                bytes,
                dropped: *dropped,
                came: Instant::now(),
            };
            sender.send(chunk).unwrap_or_else(|_| panic!("no reader"));
        }
        drop(sender);
        let mut reader = Reader {
            chunks: receiver,
            decoder: Decoder::default(),
            cut: None,
            dropping: false,
            came: Instant::now(),
        };
        std::iter::from_fn(|| reader.read().ok()).collect()
    }

    #[test]
    fn an_input_came_when_its_bytes_were_read_and_not_when_it_was_asked_for() {
        let (sender, chunks) = mpsc::channel();
        let now = Instant::now();
        let came = [now + Duration::from_secs(1), now + Duration::from_secs(2)];
        for (bytes, came) in [&b"\x1b[Ia"[..], b"b"].into_iter().zip(came) {
            let (bytes, dropped) = (bytes.to_vec(), false);
            let chunk = Chunk::Bytes {
                bytes,
                dropped,
                came,
            };
            sender.send(chunk).unwrap_or_else(|_| panic!("no reader"));
        }
        let mut reader = Reader {
            chunks,
            decoder: Decoder::default(),
            cut: None,
            dropping: false,
            came: now,
        };
        for (input, at) in [(Input::FocusIn, 0), (key('a'), 0), (key('b'), 1)] {
            assert_eq!(reader.read().unwrap(), input);
            assert_eq!(reader.came(), came[at], "{input:?}");
        }
    }

    fn key(c: char) -> Input {
        let key = crossterm::event::KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);
        Input::Event(Event::Key(key))
    }

    #[test]
    fn what_came_to_be_dropped_is_dropped_whenever_it_is_decoded() {
        let paste = "\x1b[200~text\x1b[201~";
        let click = "\x1b[<0;3;4M\x1b[<0;3;4m";
        assert_eq!(reads(&[(paste, false), (click, false)]).len(), 2);
        let dropped = [("a", false), ("q", true), (paste, true), (click, true)];
        assert_eq!(reads(&dropped), [key('a')]);
        assert_eq!(reads(&[("q", true), ("b", false)]), [key('b')]);
    }

    /// The shell got the rest of it: its end never comes.
    #[test]
    fn a_paste_of_which_the_start_was_dropped_does_not_take_the_keys_after_it() {
        let cut = "\x1b[200~for the sh";
        assert_eq!(reads(&[(cut, true), ("j", false)]), [key('j')]);
        // The control: one that is not dropped goes on.
        let rest = "ell\x1b[201~";
        let whole = Input::Event(Event::Paste("for the shell".into()));
        assert_eq!(reads(&[(cut, false), (rest, false)]), [whole]);
    }

    /// Whether the next bytes the device thread sends came to be dropped.
    #[cfg(unix)]
    fn next_is_dropped(chunks: &Receiver<Chunk>) -> bool {
        match chunks.recv_timeout(Duration::from_secs(10)) {
            Ok(Chunk::Bytes { dropped, .. }) => dropped,
            _ => panic!("no bytes"),
        }
    }

    /// As a suspend does: it waits for the answers, and takes keys again
    /// once it is over.
    #[cfg(unix)]
    #[test]
    fn keys_are_dropped_while_that_is_asked_for_and_not_after() {
        use std::io::Write;
        let _turn = PAUSING.lock().unwrap_or_else(|e| e.into_inner());
        let (reader, mut writer) = std::io::pipe().unwrap();
        let (sender, chunks) = mpsc::channel();
        start_reading(from_pipe(reader), sender).unwrap();
        let keys = drop_keys();
        writer.write_all(b"a").unwrap();
        let during = next_is_dropped(&chunks);
        drop(keys);
        writer.write_all(b"b").unwrap();
        let after = next_is_dropped(&chunks);
        // The reader ends with the pipe, before another test pauses.
        drop(writer);
        while chunks.recv_timeout(Duration::from_secs(10)).is_ok() {}
        assert_eq!((during, after), (true, false));
    }

    /// Not at all would be a loop that spins, and would give up on a
    /// sequence of which the rest is still on its way.
    #[test]
    fn a_reader_waits_without_limit_for_a_key_and_a_while_for_the_rest_of_one() {
        let (_sender, chunks) = mpsc::channel();
        let mut reader = Reader {
            chunks,
            decoder: Decoder::default(),
            cut: None,
            dropping: false,
            came: Instant::now(),
        };
        assert_eq!(reader.patience(), None);
        reader.decoder.feed(b"\x1b");
        assert_eq!(reader.decoder.next(), None);
        assert!(reader.patience() >= Some(ESCAPE_TIMEOUT));
    }

    #[test]
    fn quiesce_waits_until_the_terminal_has_been_quiet_for_a_moment() {
        let _turn = PAUSING.lock().unwrap_or_else(|e| e.into_inner());
        let last = Instant::now();
        *LAST_INPUT.lock().unwrap_or_else(|e| e.into_inner()) = Some(last);
        quiesce();
        assert!(last.elapsed() >= QUIET, "{:?}", last.elapsed());
    }
}
