//! The main loop: it owns the [`Session`] (and so the dispatcher) and a
//! [`Client`], and receives everything through one channel of
//! [`Event`]s (`docs/architecture.md`, "Process model"). Input, socket
//! connections, signals, file watching and workers are threads that
//! hold a [`Sender`] from [`EventLoop::sender`].
//!
//! One [`turn`](EventLoop::turn):
//!
//! 1. Block until the first event arrives, or until the pending key
//!    sequence's timeout elapses, whichever is first. A key whose
//!    sequence is both a binding and a prefix arms that timeout; when it
//!    elapses first, the pending binding runs.
//! 2. Drain every event already queued, applying each in arrival order:
//!    a key goes through the session's keymap and dispatches what it
//!    resolves to, exactly as `keys.feed` does; a command is dispatched
//!    and its result sent back; a resize or a resume asks for a full
//!    redraw.
//! 3. If `session.close` ran, stop: the loop ends after the batch in
//!    hand. Otherwise render the view once and hand it to the client,
//!    which writes only what changed, or everything after a resume or
//!    resize.
//!
//! So many events between two frames give one redraw. No event is
//! handled by anything but the dispatcher: the `q` key and
//! `codeless ctl session.close` take the same path.

use std::io;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::Instant;

use codeless_core::Session;
use codeless_core::command::Error;
use codeless_keymap::Key;
use codeless_layout::Glyphs;
use codeless_term::suspend;
use serde_json::Value;

use crate::redraw::Requested;
use crate::view::{self, ViewState};
use crate::{Client, Size};

/// Everything the loop reacts to.
#[derive(Debug)]
pub enum Event {
    /// A key, as typed.
    Key(Key),
    /// A command to dispatch; its result is sent to `reply`, if any.
    Command {
        method: String,
        params: Value,
        reply: Option<Sender<Result<Value, Error>>>,
    },
    /// The client's size changed.
    Resize(Size),
    /// The terminal was taken back after a suspend: nothing on the
    /// screen survived.
    Resumed,
}

/// How a [`turn`](EventLoop::turn) ended.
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
    /// Something ran that may have changed the view.
    changed: bool,
    /// Nothing on the screen may be assumed.
    full: bool,
}

/// The main loop; see the module documentation.
pub struct EventLoop {
    session: Session,
    client: Client,
    sender: Sender<Event>,
    events: Receiver<Event>,
    /// When the pending key sequence resolves without another key.
    key_deadline: Option<Instant>,
}

impl EventLoop {
    /// A loop over `session`, whose view is shown by `client` at `size`.
    ///
    /// # Panics
    ///
    /// When `session` was built without [`crate::register`] among its
    /// extensions: there is no view to show.
    pub fn new(mut session: Session, client: Client, size: Size) -> Self {
        session
            .state_mut::<ViewState>()
            .expect("the session has the view extension (codeless_tui::register)")
            .attach(size);
        let (sender, events) = mpsc::channel();
        EventLoop {
            session,
            client,
            sender,
            events,
            key_deadline: None,
        }
    }

    /// Opens the file at `path` in the view, laid out with `glyphs`; see
    /// [`view::open_file`]. The next frame shows it.
    pub fn open(&mut self, path: &str, glyphs: Glyphs) -> Result<(), Error> {
        view::open_file(&mut self.session, path, glyphs)
    }

    /// The view the client shows.
    pub fn view_mut(&mut self) -> &mut ViewState {
        self.session
            .state_mut::<ViewState>()
            .expect("checked in EventLoop::new")
    }

    /// A sender for another thread to deliver events with.
    pub fn sender(&self) -> Sender<Event> {
        self.sender.clone()
    }

    /// The client showing the view.
    pub fn client(&self) -> &Client {
        &self.client
    }

    /// When the pending key sequence resolves if no key comes first;
    /// `None` when no timeout is armed.
    pub fn key_deadline(&self) -> Option<Instant> {
        self.key_deadline
    }

    /// Makes every resume from a suspend a [`Event::Resize`] with the
    /// size read again, then an [`Event::Resumed`]: a full redraw at the
    /// current size. For the terminal client.
    pub fn redraw_on_resume(&self) {
        let sender = self.sender();
        suspend::set_redraw(Some(Box::new(move |size| {
            // The loop is gone when sending fails: nothing to redraw.
            let _ = sender.send(Event::Resize(Size {
                width: size.cols,
                height: size.rows,
            }));
            let _ = sender.send(Event::Resumed);
            Ok(())
        })));
    }

    /// Draws the whole view, as for the first frame.
    pub fn draw(&mut self) -> io::Result<()> {
        self.present(true)
    }

    /// Draws the first frame, then turns until the session is closed.
    /// Returns the client, with the redraws of a virtual one.
    pub fn run(mut self) -> io::Result<Client> {
        self.draw()?;
        while self.turn()? == Turn::Continue {}
        Ok(self.client)
    }

    /// Waits for events, applies every one queued, and redraws once;
    /// see the module documentation.
    pub fn turn(&mut self) -> io::Result<Turn> {
        let mut batch = Batch::default();
        match self.next_event() {
            Some(event) => self.apply(event, &mut batch),
            None => {
                self.key_deadline = None;
                self.session.key_timeout();
                self.sync_pending();
                batch.changed = true;
            }
        }
        while let Ok(event) = self.events.try_recv() {
            self.apply(event, &mut batch);
        }
        if self.session.is_closed() {
            return Ok(Turn::Closed);
        }
        if batch.changed || batch.full {
            self.present(batch.full)?;
        }
        Ok(Turn::Continue)
    }

    /// The next event, or `None` when the key timeout elapsed first.
    fn next_event(&mut self) -> Option<Event> {
        let Some(deadline) = self.key_deadline else {
            return Some(self.events.recv().expect("the loop holds a sender"));
        };
        match self
            .events
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
        {
            Ok(event) => Some(event),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => unreachable!("the loop holds a sender"),
        }
    }

    fn apply(&mut self, event: Event, batch: &mut Batch) {
        match event {
            Event::Key(key) => {
                let fed = self.session.feed_key(key);
                self.key_deadline = fed.pending_timeout.map(|timeout| Instant::now() + timeout);
                self.sync_pending();
                batch.changed = true;
                self.take_redraw_request(batch);
            }
            Event::Command {
                method,
                params,
                reply,
            } => {
                let result = self.session.dispatch(&method, params);
                if let Some(reply) = reply {
                    // A caller that stopped waiting does not stop the loop.
                    let _ = reply.send(result);
                }
                self.sync_pending();
                batch.changed = true;
                self.take_redraw_request(batch);
            }
            Event::Resize(told) => self.reattach(told, batch),
            Event::Resumed => batch.full = true,
        }
    }

    /// Gives the view the keys pending in the keymap, for its status
    /// line.
    fn sync_pending(&mut self) {
        let pending = self.session.pending_keys();
        self.view_mut().set_pending(pending);
    }

    /// Attaches the size the client has now (`told` is only what the
    /// event said, see [`Client::current_size`]) and asks for a full
    /// redraw. Every resize takes this path, whatever the old size was.
    fn reattach(&mut self, told: Size, batch: &mut Batch) {
        let size = self.client.current_size(told);
        self.view_mut().attach(size);
        batch.full = true;
    }

    /// If `view.redraw` ran, does what a resize does at the size the
    /// client has now.
    fn take_redraw_request(&mut self, batch: &mut Batch) {
        let requested = self
            .session
            .state_mut::<Requested>()
            .is_some_and(Requested::take);
        if requested {
            let told = self.view_mut().size().expect("attached in EventLoop::new");
            self.reattach(told, batch);
        }
    }

    fn present(&mut self, full: bool) -> io::Result<()> {
        let view = self.view_mut();
        let size = view.size().expect("attached in EventLoop::new");
        let buffer = view::render(view, size);
        self.client.present(buffer, full)
    }
}
