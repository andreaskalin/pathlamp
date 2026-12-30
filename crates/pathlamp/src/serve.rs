//! `pathlamp serve --headless`: a session with no terminal attached.
//!
//! The core's main loop runs over `term_commands::loop_session()` with the
//! virtual client as its front end, at the size given on the command
//! line, and the control socket hands it every request line. Without
//! `--session` the session is named after the project folder of the
//! working directory, `NAME-2` when that is taken ([`bind`]). Two things
//! end the loop, and both are the same event: SIGTERM (where there are
//! signals; not on Windows) is turned into a `session.close` command,
//! like one received over the socket. Then the
//! socket stops accepting, the responses still owed are written, the
//! socket file is removed and the process exits 0. SIGHUP, SIGINT and
//! SIGQUIT end the process themselves; only the gits that still run are
//! ended before that.

use std::io;
use std::str::FromStr;
use std::sync::mpsc::Sender;
use std::thread;

use pathlamp_command::Bus;
use pathlamp_core::runtime::Event as LoopEvent;
use pathlamp_core::{RenameError, Renamer, Session};
use pathlamp_platform::dirs;
use pathlamp_platform::signals::{self, Signal};
use pathlamp_rpc::{Error as SocketError, Handle, Server, Sink, default_name, socket_path};
use pathlamp_term::{Overrides, detect};
use pathlamp_tui::{Client, EventLoop, Size};
use serde_json::json;

use crate::term_commands;

/// A `WIDTHxHEIGHT` size in cells, both at least 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SizeArg(pub Size);

impl FromStr for SizeArg {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, String> {
        let bad = || format!("{text:?} is not a size: expected WIDTHxHEIGHT, such as 100x30");
        let (width, height) = text.split_once('x').ok_or_else(bad)?;
        let cells = |part: &str| part.parse::<u16>().ok().filter(|&n| n > 0);
        match (cells(width), cells(height)) {
            (Some(width), Some(height)) => Ok(SizeArg(Size { width, height })),
            _ => Err(bad()),
        }
    }
}

/// Runs the headless server until the session is closed; the exit status.
pub fn run(session_name: Option<String>, size: Size) -> io::Result<i32> {
    // Before binding, so that a SIGTERM during start-up is not lost.
    let signals = match optional(signals::listen(&[Signal::Term])) {
        Ok(signals) => signals,
        Err(error) => return fail(&error),
    };
    let ends = [Signal::Hup, Signal::Int, Signal::Quit];
    if let Err(error) = signals::before_an_end_by(&ends, crate::before_a_signal_ends_us) {
        return fail(&error);
    }
    let caps = detect(&|_| None, &Overrides::default()).caps;
    let mut session = term_commands::loop_session();
    crate::tell_left_out(&mut session);
    let bus = session.registry().bus().clone();
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps), size);

    let sink = LoopSink(event_loop.sender());
    let mut server = match bind(
        session_name.as_deref(),
        None,
        sink,
        bus,
        event_loop.session_mut(),
    ) {
        Ok(server) => server,
        Err(error) => return fail(&error),
    };
    #[cfg(debug_assertions)]
    crate::debug_hooks::panic_at("serve");
    if let Some(signals) = signals {
        let closer = event_loop.sender();
        thread::spawn(move || {
            for signal in signals {
                if signal == Signal::Term {
                    let _ = closer.send(LoopEvent::Command {
                        method: "session.close".to_owned(),
                        params: json!({}),
                        reply: None,
                    });
                    return;
                }
            }
        });
    }

    let ran = event_loop.run();
    // Stops accepting, removes the socket file and returns once the
    // responses owed are written.
    if !server.shutdown() {
        crate::say(
            "pathlamp serve",
            &format!(
                "the socket at {} did not stop accepting; leaving it behind",
                server.path().display()
            ),
        );
    }
    ran.map(|_| 0)
}

/// Binds the session's socket and tells the session: as `name`, else
/// as the first free of the default name made from the project folder
/// (that of `file`, else of the working directory, as `fs.root` finds
/// it), `NAME-2`, … ([`Server::bind_free`]). The session gets the
/// socket's name and path, and a renamer for `session.rename`.
pub fn bind(
    name: Option<&str>,
    file: Option<&str>,
    sink: LoopSink,
    bus: Bus,
    session: &mut Session,
) -> Result<Server, SocketError> {
    let server = match name {
        Some(name) => Server::bind_with_events(&socket_path(name)?, sink, bus)?,
        None => {
            let dir = dirs::runtime_dir().map_err(|source| SocketError::Io {
                path: "runtime directory".into(),
                source,
            })?;
            Server::bind_free(&dir, &project_name(session, file), sink, Some(bus))?
        }
    };
    session.set_socket(server.path(), server.name());
    session.set_renamer(renamer(server.handle()));
    Ok(server)
}

/// The default session name: [`default_name`] of the last part of the
/// project root of `file`, else of the working directory.
fn project_name(session: &mut Session, file: Option<&str>) -> String {
    let params = match file {
        Some(file) => json!({ "path": file }),
        None => json!({}),
    };
    let root = session
        .dispatch("fs.root", params)
        .ok()
        .and_then(|result| result["root"].as_str().map(std::path::PathBuf::from));
    let folder = root
        .as_deref()
        .and_then(std::path::Path::file_name)
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    default_name(&folder)
}

/// What `session.rename` renames the socket file of `handle` with.
fn renamer(handle: Handle) -> Renamer {
    Box::new(move |name| {
        handle.rename(name).map_err(|error| match error {
            SocketError::InvalidName { .. } | SocketError::PathTooLong { .. } => {
                RenameError::InvalidName(error.to_string())
            }
            SocketError::AlreadyRunning { .. } => {
                RenameError::Taken(format!("the session name {name:?} is taken"))
            }
            SocketError::Io { .. } => RenameError::Failed(error.to_string()),
        })
    })
}

/// The signal listener, or `None` where the platform has no signals
/// (Windows): the server then runs without SIGTERM. Any other failure
/// is returned.
fn optional<T>(listened: io::Result<T>) -> io::Result<Option<T>> {
    match listened {
        Ok(listener) => Ok(Some(listener)),
        Err(error) if error.kind() == io::ErrorKind::Unsupported => Ok(None),
        Err(error) => Err(error),
    }
}

fn fail(error: &dyn std::fmt::Display) -> io::Result<i32> {
    crate::say("pathlamp serve", &error);
    Ok(1)
}

/// Delivers socket lines to the loop.
pub struct LoopSink(pub Sender<LoopEvent<Size>>);

impl Sink for LoopSink {
    fn deliver(&self, line: String, reply: Sender<String>) -> bool {
        self.0.send(LoopEvent::Line { line, reply }).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_signals_on_the_platform_the_server_runs_without_them() {
        let unsupported = io::Error::new(io::ErrorKind::Unsupported, "no signals");
        assert!(optional::<()>(Err(unsupported)).unwrap().is_none());
        assert_eq!(optional(Ok(7)).unwrap(), Some(7));
        let denied = io::Error::new(io::ErrorKind::PermissionDenied, "denied");
        let error = optional::<()>(Err(denied)).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
    }

    #[test]
    fn a_size_is_width_x_height_in_cells() {
        assert_eq!(
            "100x30".parse::<SizeArg>().unwrap().0,
            Size {
                width: 100,
                height: 30
            }
        );
        for bad in [
            "", "100", "100x", "x30", "0x30", "100x0", "-1x3", "axb", "1x2x3",
        ] {
            assert!(bad.parse::<SizeArg>().is_err(), "{bad:?}");
        }
    }
}
