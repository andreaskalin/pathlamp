//! The main loop: it owns the [`Session`] (and so the dispatcher) and a
//! [`FrontEnd`], and receives everything through one channel of
//! [`Event`]s (`docs/architecture.md`, "Process model"). Input, socket
//! connections, signals, file watching and workers are threads that
//! hold a [`Sender`] from [`Runtime::sender`].
//!
//! One [`turn`](Runtime::turn):
//!
//! 1. Block until the first event arrives, or until the pending key
//!    sequence's timeout elapses, whichever is first. A key whose
//!    sequence is both a binding and a prefix arms that timeout; when it
//!    elapses first, the pending binding runs.
//! 2. Drain every event already queued, applying each in arrival order:
//!    a key goes through the session's keymap and dispatches what it
//!    resolves to, exactly as `keys.feed` does, unless the front end
//!    drops it ([`FrontEnd::drops`]); a command is dispatched
//!    and its result sent back; a request line goes through
//!    [`wire::handle_line`] and its response line, if any, is sent back;
//!    a resize is passed to the front end, and it and a resume ask for a
//!    full present; a mouse gesture is passed to the front end, which
//!    dispatches the commands it stands for at the cells it happened
//!    at ([`FrontEnd::gesture`]); a focus report is told to it, and a
//!    press with whether it came within [`FOCUS_PRESS`] after the focus
//!    did ([`Mouse::Press`]); a paste is passed to the front end
//!    too, which alone knows whether it has somewhere to put it
//!    ([`FrontEnd::paste`]); a job's worker finishing collects the
//!    finished jobs (`job.finished` is published then).
//! 3. If `session.close` ran, stop: the loop ends after the batch in
//!    hand. Otherwise the front end presents the session once.
//!
//! After the first frame and after every turn the front end sends some of
//! what it has to send between frames ([`FrontEnd::between_frames`]), and
//! says when it wants to go on. While the loop waits for the next event it
//! wakes up for that too: an event goes first, then a key sequence whose
//! time is over, then the sending. It is no turn.
//!
//! **A key whose command waits.** A key's command that needs an answer of
//! the search worker which does not come within the wait of a turn is put
//! back, and runs when the answer is there: the worker wakes the loop as
//! one of a job does. The keys, pastes, mouse gestures and focus reports after it are kept
//! behind it, and are applied in their order after it. Escape and `ctrl-c` drop them all;
//! so does another client that moves the location or the view, or closes the
//! prompt that the key was to end
//! ([`FrontEnd::overtaken`]). Commands and request lines are applied at
//! once.
//!
//! So many events between two frames give one present. No event is
//! handled by anything but the dispatcher: a key bound to
//! `session.close` and `pathlamp ctl session.close` take the same path,
//! and so does what a click stands for.
//!
//! The front end is the client's: drawing, sizes and anything a
//! terminal needs live behind [`FrontEnd`]. The loop never looks inside
//! a size; it passes it through.

use std::collections::VecDeque;
use std::io;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use pathlamp_command::Error;
use pathlamp_keymap::{Key, KeyCode, Modifiers};
use serde_json::{Value, json};

use crate::wire;
use crate::{KeyFeed, Ran, Session};

/// How long after the focus came back a press may be the one that brought
/// it: a terminal that passes that press on sends it at once.
pub const FOCUS_PRESS: Duration = Duration::from_millis(100);

/// What the loop needs from the client that shows the session.
pub trait FrontEnd {
    /// The client's size, as its events report it; opaque to the loop.
    type Size;

    /// The client's size changed to `size` (or is first told it, from
    /// [`Runtime::new`]). The next present is a full one.
    fn resize(&mut self, session: &mut Session, size: Self::Size);

    /// `key` was typed, and the session is fed it next. Returns whether it
    /// is dropped instead, one that is only held down still: nothing runs
    /// for it and nothing changes. The default drops none.
    fn drops(&mut self, _session: &mut Session, _key: Key) -> bool {
        false
    }

    /// No key came in time after those typed: what they are bound to runs
    /// next. The default changes nothing.
    fn keys_elapsed(&mut self, _session: &mut Session) {}

    /// Keys or the key timeout resolved to commands, which ran with
    /// these outcomes, in order; called before [`dispatched`](Self::dispatched).
    /// A front end shows failures here; the default ignores them.
    fn keys_ran(&mut self, _session: &mut Session, _ran: &[Ran]) {}

    /// A key, a command, a request line or the key timeout ran: bring
    /// the client's state up to date with the session. Returns whether
    /// the next present must be a full one.
    fn dispatched(&mut self, session: &mut Session) -> bool;

    /// A command nobody waits for (no reply: the watcher's reload) is
    /// about to run. Default: nothing.
    fn unasked(&mut self, _session: &mut Session) {}

    /// Another command of the same request is next (of a batch, of the
    /// lines a user command printed, or a key of a `keys.feed` call), and
    /// what ran before it has settled: bring the client up to date, so
    /// that it runs as if sent after it. What
    /// [`dispatched`](Self::dispatched) does for the session and the
    /// keys, and what a resize or a redraw among the commands does at
    /// once; what they owe the client at the end of the request is left
    /// to `dispatched`. The default changes nothing.
    fn between_commands(_session: &mut Session) {}

    /// A mouse gesture arrived. Its cells are the client's: only the
    /// front end knows what it shows there, so it is the one to turn
    /// the gesture into commands, which it dispatches through
    /// `session` like everything else. Returns `None` when it ran
    /// nothing for the gesture. Otherwise it has brought itself up to
    /// date with the session, as [`dispatched`](Self::dispatched) does,
    /// and returns what that returns: whether the next present must be
    /// a full one. The default has no use for the mouse.
    fn gesture(&mut self, _session: &mut Session, _mouse: Mouse) -> Option<bool> {
        None
    }

    /// The terminal reported that the focus came or went: it is one that
    /// tells, and a button held is not held any more, as far as anybody
    /// knows. Nothing is shown for it. The default has no use for it.
    fn focus(&mut self, _session: &mut Session) {}

    /// The terminal pasted `text`, as the terminal sent it: it may hold
    /// line breaks and control characters. Only the front end knows
    /// whether it has somewhere to put it; what it runs for it it
    /// dispatches through `session`. Returns `None` when it ran nothing
    /// for the paste, otherwise what [`gesture`](Self::gesture) returns.
    /// The default has no use for a paste.
    fn paste(&mut self, _session: &mut Session, _text: String) -> Option<bool> {
        None
    }

    /// The terminal pasted more than its reader keeps, and `text` is
    /// what it kept: a front end that says so overrides this. Returns
    /// what [`paste`](Self::paste) returns; the default takes it as a
    /// paste.
    fn paste_cut(&mut self, session: &mut Session, text: String) -> Option<bool> {
        self.paste(session, text)
    }

    /// Where the client's cursor is, as numbers that change when it is moved
    /// in the same text; asked while a key's command waits for the search
    /// worker, before and after what another client runs: a move of the view
    /// wins as one of the location does. The default has no cursor.
    fn cursor(&mut self, _session: &mut Session) -> Option<(usize, usize)> {
        None
    }

    /// The number of the open prompt, another one for each that is opened;
    /// `None` without one. A key that is to end a prompt waits for that one
    /// only. The default has no prompt.
    fn prompt(&mut self, _session: &mut Session) -> Option<u64> {
        None
    }

    /// The end of a prompt waited for the search worker, and another
    /// command has moved the location: neither it nor the keys behind it
    /// are run. The client closes the prompt and leaves the location where
    /// it is. The default changes nothing.
    fn overtaken(&mut self, _session: &mut Session) {}

    /// Shows the session. `full` asks for a full redraw: nothing on the
    /// client's screen may be assumed.
    fn present(&mut self, session: &mut Session, full: bool) -> io::Result<()>;

    /// Writes some of what is to be sent between two frames, for a few
    /// milliseconds at most, and says when it wants to be called again. It
    /// is called after the first frame and after each turn, and is no turn
    /// itself. The default has nothing to send.
    fn between_frames(&mut self) -> io::Result<Again> {
        Ok(Again::Idle)
    }
}

/// When a front end wants [`FrontEnd::between_frames`] called again. The
/// loop does not sleep past it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Again {
    /// More waits to be sent; what has happened meanwhile goes first.
    Now,
    /// There is something to write then, and nothing before. Whoever says
    /// the same time again once it has come is called after the next event.
    At(Instant),
    /// Nothing, until another frame is drawn.
    Idle,
}

/// The time a loop goes by, in place of the real one: for the tests of when
/// it wakes up, which then wait for nothing.
#[doc(hidden)]
pub trait Clock {
    /// What time it is.
    fn now(&self) -> Instant;

    /// No event is there, and the loop would sleep until `until`, or for
    /// ever without one. Before this returns that time is made to come, or
    /// an event is sent to the loop; else it is called once more.
    fn sleep(&mut self, until: Option<Instant>);
}

/// Everything the loop reacts to. `S` is the front end's size.
#[derive(Debug)]
pub enum Event<S> {
    /// A key, as typed.
    Key(Key),
    /// A command to dispatch; its result is sent to `reply`, if any.
    Command {
        method: String,
        params: Value,
        reply: Option<Sender<Result<Value, Error>>>,
    },
    /// A JSON-RPC request line (an object or a batch array); the
    /// response line is sent to `reply`, and nothing when every request
    /// in it was a notification.
    Line { line: String, reply: Sender<String> },
    /// The client's size changed.
    Resize(S),
    /// The client was taken back after a suspend: nothing on its screen
    /// survived.
    Resumed,
    /// A job's worker finished; the loop collects its outcome. Workers
    /// post this through the waker [`Runtime::new`] gives the session.
    JobFinished,
    /// A mouse gesture, with the cells it happened at. The loop never
    /// looks inside a cell; it passes the gesture to the front end.
    Mouse(Mouse),
    /// The terminal reports that it, or its pane, has `gained` the focus
    /// or lost it. No key and no gesture. `at` is when it sent the report;
    /// `None` when nobody noted that.
    Focus { gained: bool, at: Option<Instant> },
    /// A terminal paste, as the terminal sent it. The loop never looks
    /// inside it; it passes it to the front end.
    Paste(String),
    /// A terminal paste too long to keep whole: what was kept of it.
    /// Passed on as [`Paste`](Self::Paste) is, said to be cut.
    PasteCut(String),
}

/// A mouse button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Middle,
    Right,
}

/// A mouse gesture. Cells are 1-based, as the terminal counts them: the
/// top left cell is column 1, row 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mouse {
    /// A button was pressed, and what becomes of it is still to come. Not
    /// told of every press: only of one that may have brought the focus
    /// back, and of the next when nothing came of one before it.
    Press {
        /// When the terminal sent it; `None` when nobody noted that.
        at: Option<Instant>,
        /// It brought the focus back, and a click of it was made for that
        /// alone. The loop decides this; whoever sends it says `false`.
        brings_focus: bool,
    },
    /// Pressed and released at one cell.
    Click {
        button: MouseButton,
        col: u16,
        row: u16,
    },
    /// Pressed at `from` and released at `to`, another cell.
    Drag {
        button: MouseButton,
        from: (u16, u16),
        to: (u16, u16),
    },
    /// The pointer moved to `to` with the button held since the press
    /// at `from`; the release is still to come.
    Motion {
        button: MouseButton,
        from: (u16, u16),
        to: (u16, u16),
    },
    /// One tick of the wheel.
    Wheel { down: bool, col: u16, row: u16 },
}

/// How a [`turn`](Runtime::turn) ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Turn {
    /// The loop goes on.
    Continue,
    /// `session.close` ran: the loop is over.
    Closed,
}

/// What a batch of events asks of the next frame.
#[derive(Default)]
struct Batch {
    /// Something ran that may have changed what is shown.
    changed: bool,
    /// Nothing on the screen may be assumed.
    full: bool,
}

impl Batch {
    /// The front end took a paste: `pasted` is what it returned.
    fn pasted(&mut self, pasted: Option<bool>) {
        if let Some(full) = pasted {
            self.changed = true;
            self.full |= full;
        }
    }
}

/// What the reader stood at when something else ran while a key's command
/// waited.
struct Stand {
    /// Of the session's location.
    generation: u64,
    cursor: Option<(usize, usize)>,
    prompt: Option<u64>,
}

/// The main loop; see the module documentation.
pub struct Runtime<F: FrontEnd> {
    session: Session,
    front_end: F,
    sender: Sender<Event<F::Size>>,
    events: Receiver<Event<F::Size>>,
    /// When the pending key sequence resolves without another key.
    key_deadline: Option<Instant>,
    /// The keys, pastes, gestures and focus reports behind a key whose command waits.
    behind: VecDeque<Event<F::Size>>,
    /// When the front end wants to send more.
    again: Again,
    /// When the focus came, until it goes or a button is pressed.
    focus_came: Option<Instant>,
    /// `None` for the real time.
    clock: Option<Box<dyn Clock + Send>>,
}

/// What ends the wait of the loop.
enum Wake<S> {
    Event(Event<S>),
    /// No key came in time after those typed.
    KeyTimeout,
}

/// Whether `key` ends what waits: Escape or `ctrl-c`.
fn ends_waiting(key: Key) -> bool {
    match key.code {
        KeyCode::Esc => key.mods == Modifiers::default(),
        KeyCode::Char('c') => key.mods.ctrl && !key.mods.alt,
        _ => false,
    }
}

impl<F: FrontEnd> Runtime<F> {
    /// A loop over `session`, shown by `front_end`, which is told its
    /// `size` first.
    pub fn new(mut session: Session, mut front_end: F, size: F::Size) -> Self
    where
        F::Size: Send + 'static,
    {
        front_end.resize(&mut session, size);
        session.set_between_commands(F::between_commands);
        let (sender, events) = mpsc::channel();
        let waker = sender.clone();
        session.set_job_waker(move || {
            // A worker that outlives the loop has nobody to tell.
            let _ = waker.send(Event::JobFinished);
        });
        let changes = sender.clone();
        session.set_change_poster(move |path| {
            // The watcher outliving the loop has nobody to tell either.
            let _ = changes.send(Event::Command {
                method: "doc.reload".to_owned(),
                params: json!({"path": path}),
                reply: None,
            });
        });
        Runtime {
            session,
            front_end,
            sender,
            events,
            key_deadline: None,
            behind: VecDeque::new(),
            again: Again::Idle,
            focus_came: None,
            clock: None,
        }
    }

    /// Goes by `clock` from now on.
    #[doc(hidden)]
    pub fn set_clock(&mut self, clock: impl Clock + Send + 'static) {
        self.clock = Some(Box::new(clock));
    }

    fn now(&self) -> Instant {
        self.clock
            .as_ref()
            .map_or_else(Instant::now, |clock| clock.now())
    }

    /// A sender for another thread to deliver events with. Sending fails
    /// once the loop is gone.
    pub fn sender(&self) -> Sender<Event<F::Size>> {
        self.sender.clone()
    }

    /// The session the loop owns, for changing between turns.
    pub fn session_mut(&mut self) -> &mut Session {
        &mut self.session
    }

    /// The front end showing the session.
    pub fn front_end(&self) -> &F {
        &self.front_end
    }

    /// The front end, for changing between turns.
    pub fn front_end_mut(&mut self) -> &mut F {
        &mut self.front_end
    }

    /// When the pending key sequence resolves if no key comes first;
    /// `None` when no timeout is armed.
    pub fn key_deadline(&self) -> Option<Instant> {
        self.key_deadline
    }

    /// Presents in full, as for the first frame, and begins to send what is
    /// to be sent after it.
    pub fn draw(&mut self) -> io::Result<()> {
        self.front_end.present(&mut self.session, true)?;
        self.send()
    }

    /// Lets the front end send, and notes when it wants to go on.
    fn send(&mut self) -> io::Result<()> {
        self.again = self.front_end.between_frames()?;
        Ok(())
    }

    /// Draws the first frame, then turns until the session is closed.
    /// Returns the front end.
    pub fn run(mut self) -> io::Result<F> {
        self.draw()?;
        while self.turn()? == Turn::Continue {}
        Ok(self.front_end)
    }

    /// Waits for events, applies every one queued, and presents once;
    /// see the module documentation. The front end sends while this waits,
    /// and once at the end.
    pub fn turn(&mut self) -> io::Result<Turn> {
        let mut batch = Batch::default();
        let wake = self.wait()?;
        self.session.new_turn();
        match wake {
            Wake::Event(event) => self.apply(event, &mut batch),
            Wake::KeyTimeout => {
                self.key_deadline = None;
                self.front_end.keys_elapsed(&mut self.session);
                let ran = self.session.key_timeout();
                self.front_end.keys_ran(&mut self.session, &ran);
                self.dispatched(&mut batch);
                self.go_on(&mut batch);
            }
        }
        while let Ok(event) = self.events.try_recv() {
            self.apply(event, &mut batch);
        }
        if self.session.is_closed() {
            return Ok(Turn::Closed);
        }
        if batch.changed || batch.full {
            self.front_end.present(&mut self.session, batch.full)?;
        }
        self.send()?;
        Ok(Turn::Continue)
    }

    /// Waits for the next event or the end of the key timeout, whichever is
    /// first; the front end sends meanwhile, when it wants to.
    fn wait(&mut self) -> io::Result<Wake<F::Size>> {
        loop {
            if let Ok(event) = self.events.try_recv() {
                return Ok(Wake::Event(event));
            }
            let is_due = |due: Instant| due <= self.now();
            if self.key_deadline.is_some_and(is_due) {
                return Ok(Wake::KeyTimeout);
            }
            let send_at = match self.again {
                Again::Idle => None,
                Again::At(at) if !is_due(at) => Some(at),
                told => {
                    self.send()?;
                    if told != Again::Now && self.again == told {
                        // Its own clock says that the time is still to come
                        // (a virtual client's may stand still), and only the
                        // front end can know when: after the next event.
                        self.again = Again::Idle;
                    }
                    continue;
                }
            };
            let until = self.key_deadline.into_iter().chain(send_at).min();
            if let Some(event) = self.sleep(until) {
                return Ok(Wake::Event(event));
            }
        }
    }

    /// Sleeps until `until`, or for ever without one, and no longer than
    /// until an event comes. `None` may be too early.
    fn sleep(&mut self, until: Option<Instant>) -> Option<Event<F::Size>> {
        if let Some(clock) = &mut self.clock {
            clock.sleep(until);
            return None;
        }
        let Some(until) = until else {
            return Some(self.events.recv().expect("the loop holds a sender"));
        };
        let time = until.saturating_duration_since(Instant::now());
        match self.events.recv_timeout(time) {
            Ok(event) => Some(event),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => unreachable!("the loop holds a sender"),
        }
    }

    /// Applies `event`, or keeps it behind the key whose command waits, and
    /// then what waits, as far as it can.
    fn apply(&mut self, mut event: Event<F::Size>, batch: &mut Batch) {
        // By when the terminal sent them, however long the loop was busy or
        // keeps them behind a key; else by when they are taken here.
        match &mut event {
            Event::Focus { gained, at } => {
                self.focus_came = gained.then(|| at.unwrap_or_else(|| self.now()));
            }
            Event::Mouse(Mouse::Press { at, brings_focus }) => {
                let at = at.unwrap_or_else(|| self.now());
                let came = self.focus_came.take();
                *brings_focus = came.is_some_and(|came| at <= came + FOCUS_PRESS);
            }
            _ => {}
        }
        match event {
            Event::Key(key) if self.session.search_awaited() && ends_waiting(key) => {
                self.behind.clear();
                // The key ends the prompt that was to end, too.
                if self.session.drop_awaiting() {
                    self.apply_now(Event::Key(key), batch);
                } else {
                    self.dispatched(batch);
                }
            }
            Event::Key(_)
            | Event::Paste(_)
            | Event::PasteCut(_)
            | Event::Mouse(_)
            | Event::Focus { .. }
                if self.session.search_awaited() =>
            {
                self.behind.push_back(event);
            }
            event @ (Event::Command { .. } | Event::Line { .. } | Event::JobFinished)
                if self.session.search_awaited() =>
            {
                // What a job leaves may lay the view out anew: no move.
                let moves = !matches!(event, Event::JobFinished);
                let before = self.stand();
                self.apply_now(event, batch);
                self.look_overtaken(&before, moves, batch);
            }
            event => self.apply_now(event, batch),
        }
        self.go_on(batch);
    }

    fn stand(&mut self) -> Stand {
        Stand {
            generation: self.session.generation(),
            cursor: self.front_end.cursor(&mut self.session),
            prompt: self.front_end.prompt(&mut self.session),
        }
    }

    /// Drops what waits when what ran since `before` has moved the reader, or
    /// has closed the prompt that is to end or opened another. `moves` says
    /// that a cursor elsewhere is such a move; not where the location moved or
    /// the text was replaced, of which the session itself knows what it was.
    fn look_overtaken(&mut self, before: &Stand, moves: bool, batch: &mut Batch) {
        if !self.session.search_awaited() {
            return;
        }
        let now = self.stand();
        let steered = moves && now.generation == before.generation && now.cursor != before.cursor;
        let same_prompt = now.prompt == before.prompt;
        let ended = self.session.awaits_prompt() && !same_prompt;
        if !(steered || ended || self.session.search_overtaken()) {
            return;
        }
        self.behind.clear();
        if self.session.drop_awaiting() && same_prompt {
            self.front_end.overtaken(&mut self.session);
        }
        self.dispatched(batch);
    }

    /// Runs the command that waits, if it can be run now, and applies the
    /// keys behind it, until one of them waits.
    fn go_on(&mut self, batch: &mut Batch) {
        loop {
            if !self.session.search_awaited() {
                let Some(event) = self.behind.pop_front() else {
                    return;
                };
                self.apply_now(event, batch);
                continue;
            }
            // The client follows the match before the command runs.
            if self.session.collect_search() {
                self.dispatched(batch);
            }
            let fed = self.session.run_awaiting();
            let waits = self.session.search_awaited();
            if !waits || !fed.dispatched.is_empty() {
                self.fed(fed, batch);
            }
            if waits {
                return;
            }
        }
    }

    /// The session was fed a key, or ran what waited.
    fn fed(&mut self, fed: KeyFeed, batch: &mut Batch) {
        self.key_deadline = fed.pending_timeout.map(|timeout| self.now() + timeout);
        self.front_end.keys_ran(&mut self.session, &fed.dispatched);
        self.dispatched(batch);
    }

    fn apply_now(&mut self, event: Event<F::Size>, batch: &mut Batch) {
        match event {
            Event::Key(key) => {
                if self.front_end.drops(&mut self.session, key) {
                    return;
                }
                let fed = self.session.feed_key(key);
                self.fed(fed, batch);
            }
            Event::Command {
                method,
                params,
                reply,
            } => {
                if reply.is_none() {
                    self.front_end.unasked(&mut self.session);
                }
                let result = self.session.dispatch(&method, params);
                if let Some(reply) = reply {
                    // A caller that stopped waiting does not stop the loop.
                    let _ = reply.send(result);
                }
                self.dispatched(batch);
            }
            Event::Line { line, reply } => {
                if let Some(response) = wire::handle_line(&mut self.session, line) {
                    // A caller that stopped waiting does not stop the loop.
                    let _ = reply.send(response);
                }
                self.dispatched(batch);
            }
            Event::Resize(size) => {
                self.front_end.resize(&mut self.session, size);
                batch.full = true;
            }
            Event::Resumed => batch.full = true,
            Event::Mouse(mouse) => {
                if let Some(full) = self.front_end.gesture(&mut self.session, mouse) {
                    batch.changed = true;
                    batch.full |= full;
                }
            }
            Event::Focus { .. } => self.front_end.focus(&mut self.session),
            Event::Paste(text) => {
                // A paste is not a key: the pending sequence has no
                // timeout left to wait for.
                self.key_deadline = None;
                let pasted = self.front_end.paste(&mut self.session, text);
                batch.pasted(pasted);
            }
            Event::PasteCut(text) => {
                self.key_deadline = None;
                let pasted = self.front_end.paste_cut(&mut self.session, text);
                batch.pasted(pasted);
            }
            Event::JobFinished => {
                self.session.collect_jobs();
                self.dispatched(batch);
            }
        }
    }

    /// Something ran: the front end catches up, and the next present
    /// happens.
    fn dispatched(&mut self, batch: &mut Batch) {
        batch.changed = true;
        if self.front_end.dispatched(&mut self.session) {
            batch.full = true;
        }
    }
}
