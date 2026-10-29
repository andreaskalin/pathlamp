//! `codeless serve --headless`: a session with no terminal attached.
//!
//! The core's main loop runs over `term_commands::session()` with the
//! virtual client as its front end, at the size given on the command
//! line, and the control socket hands it every request line. Two things
//! end the loop, and both are the same event: SIGTERM is turned into a
//! `session.close` command, like one received over the socket. Then the
//! socket stops accepting, the responses still owed are written, the
//! socket file is removed and the process exits 0.

use std::io;
use std::str::FromStr;
use std::sync::mpsc::Sender;
use std::thread;

use codeless_core::runtime::Event as LoopEvent;
use codeless_platform::signals::{self, Signal};
use codeless_rpc::{Server, Sink, socket_path};
use codeless_term::{Overrides, detect};
use codeless_tui::{Client, EventLoop, Size};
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
    let name = session_name.unwrap_or_else(|| std::process::id().to_string());
    let path = match socket_path(&name) {
        Ok(path) => path,
        Err(error) => return fail(&error),
    };
    // Before binding, so that a SIGTERM during start-up is not lost.
    let signals = signals::listen(&[Signal::Term])?;
    let caps = detect(&|_| None, &Overrides::default()).caps;
    let mut session = term_commands::session();
    session.set_socket(path.clone(), name.clone());
    let bus = session.registry().bus().clone();
    let event_loop = EventLoop::new(session, Client::new_virtual(caps), size);

    let sink = LoopSink(event_loop.sender());
    let mut server = match Server::bind_with_events(&path, sink, bus) {
        Ok(server) => server,
        Err(error) => return fail(&error),
    };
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

    let ran = event_loop.run();
    // Stops accepting, removes the socket file and returns once the
    // responses owed are written.
    if !server.shutdown() {
        eprintln!(
            "codeless serve: the socket at {} did not stop accepting; leaving it behind",
            server.path().display()
        );
    }
    ran.map(|_| 0)
}

fn fail(error: &dyn std::fmt::Display) -> io::Result<i32> {
    eprintln!("codeless serve: {error}");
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
