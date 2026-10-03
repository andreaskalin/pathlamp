//! The viewer: `codeless FILE` on a terminal.
//!
//! 1. The capabilities come from the overrides and the environment
//!    (`term.caps`); the glyph set follows their Unicode level.
//! 2. The session has core's, the terminal's and the view's commands.
//!    The document is opened into the view before the terminal is
//!    touched, so a file that cannot be read is reported on a terminal
//!    left as it was, like `codeless render` reports it.
//! 3. The terminal is entered, the input thread started (a resize
//!    since the size was read is then caught up with) and every
//!    resume from a suspend made a full redraw; then the event loop
//!    runs until the session is closed (`q`, or `session.close`).
//!    Before that, unless `--no-socket` was given, the control socket is
//!    bound (`serve --headless` builds the same server): requests from
//!    it run in the loop beside the keys. A socket that cannot be bound
//!    leaves the viewer running with a message in the status line; a
//!    session name already in use is a refusal to start.
//! 4. The terminal is left, and the socket removed. A panic, `SIGTERM` or `SIGHUP` restores it
//!    through the same routine (`codeless_term::lifecycle`).

use std::io;
use std::path::{Path, PathBuf};
use std::thread;

use codeless_command::Bus;
use codeless_core::wire::encode;
use codeless_layout::Glyphs;
use codeless_platform::signals::{self, Signal};
use codeless_platform::tty::Size as TtySize;
use codeless_rpc::{Error as SocketError, Server, socket_path};
use codeless_term::suspend;
use codeless_term::{Unicode, lifecycle};
use codeless_tui::{Client, Event, EventLoop, Size, Viewing, input};

use crate::serve::LoopSink;
use crate::term_commands;

/// Whether the viewer listens on a control socket, and as which session.
pub enum Socket {
    Off,
    /// Named, else by the process id.
    On(Option<String>),
}

impl Socket {
    pub fn new(no_socket: bool, session: Option<String>) -> Socket {
        if no_socket {
            Socket::Off
        } else {
            Socket::On(session)
        }
    }
}

/// The bound socket and what it takes to remove it on the way out.
struct Bound {
    server: Server,
    path: PathBuf,
}

/// What the socket came to: bound, left out with a message for the
/// status line, or a name taken.
enum Binding {
    Bound(Bound),
    Off,
    Failed(String),
}

/// Views the file at `path`; returns the exit status: 0 when the viewer
/// was quit, 1 when the file could not be opened (the error object goes
/// to stderr as JSON).
pub fn run(path: &str, socket: Socket) -> io::Result<i32> {
    let caps = term_commands::caps().caps;
    let glyphs = match caps.unicode {
        Unicode::Ascii => Glyphs::Ascii,
        Unicode::Utf8 => Glyphs::Unicode,
    };
    let size = codeless_platform::tty::size()?;
    let session = term_commands::session();
    let bus = session.registry().bus().clone();
    let mut event_loop = EventLoop::new(
        session,
        Client::terminal(caps),
        Size {
            width: size.cols,
            height: size.rows,
        },
    );
    if let Err(error) = event_loop.open(path, glyphs) {
        crate::write_text(&mut io::stderr(), &(encode(&error) + "\n"))?;
        return Ok(1);
    }
    let bound = match bind(&socket, &event_loop, bus) {
        Err(error)
            if matches!(
                error,
                SocketError::AlreadyRunning { .. } | SocketError::InvalidName { .. }
            ) =>
        {
            eprintln!("codeless: {error}");
            return Ok(1);
        }
        Err(error) => Binding::Failed(format!("no control socket: {error}")),
        Ok(None) => Binding::Off,
        Ok(Some(bound)) => Binding::Bound(bound),
    };
    let mut bound = match bound {
        Binding::Bound(bound) => {
            guard_removal(&bound.path)?;
            Some(bound)
        }
        Binding::Off => None,
        Binding::Failed(message) => {
            event_loop.view_mut().set_message(Some(message));
            None
        }
    };
    lifecycle::enter()?;
    let shown = show(event_loop, size);
    suspend::set_redraw(None);
    let left = lifecycle::leave();
    if let Some(bound) = bound.as_mut() {
        bound.server.shutdown();
    }
    shown.and(left).map(|()| 0)
}

/// Binds the socket of the session `socket` names, handing its lines
/// to `event_loop`; `None` when there is to be no socket.
fn bind(socket: &Socket, event_loop: &EventLoop, bus: Bus) -> Result<Option<Bound>, SocketError> {
    let Socket::On(name) = socket else {
        return Ok(None);
    };
    let name = name
        .clone()
        .unwrap_or_else(|| std::process::id().to_string());
    let path = socket_path(&name)?;
    let server = Server::bind_with_events(&path, LoopSink(event_loop.sender()), bus)?;
    Ok(Some(Bound { server, path }))
}

/// Removes the socket file on the exits that do not return here: a
/// panic, and `SIGTERM`, which `codeless_term::lifecycle` answers by
/// restoring the terminal and exiting. The two signal threads race, so
/// for `SIGTERM` this is best effort: a socket left behind is a stale
/// one, which binding replaces.
fn guard_removal(path: &Path) -> io::Result<()> {
    let signals = signals::listen(&[Signal::Term])?;
    let socket = path.to_owned();
    thread::Builder::new()
        .name("codeless-socket-signals".into())
        .spawn(move || {
            if signals.into_iter().any(|signal| signal == Signal::Term) {
                remove(&socket);
            }
        })?;
    let previous = std::panic::take_hook();
    let socket = path.to_owned();
    std::panic::set_hook(Box::new(move |info| {
        remove(&socket);
        previous(info);
    }));
    Ok(())
}

fn remove(socket: &Path) {
    let _ = std::fs::remove_file(socket);
}

/// Runs `event_loop`, laid out for the terminal size `read` at start,
/// on the entered terminal until the session closes. A resize before
/// the input thread listened is caught by reading the size again once
/// it does.
fn show(event_loop: EventLoop, read: TtySize) -> io::Result<()> {
    input::spawn(event_loop.sender())?;
    let now = codeless_platform::tty::size()?;
    if now != read {
        let _ = event_loop.sender().send(Event::Resize(Size {
            width: now.cols,
            height: now.rows,
        }));
    }
    event_loop.redraw_on_resume();
    event_loop.run().map(drop)
}
