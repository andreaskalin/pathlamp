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
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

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

/// How long to wait for a response to be written once the loop is over.
const DRAIN_TIMEOUT: Duration = Duration::from_secs(5);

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
    let session = term_commands::session();
    let bus = session.registry().bus().clone();
    let event_loop = EventLoop::new(session, Client::new_virtual(caps), size);

    let owed = Arc::new(Mutex::new(Vec::new()));
    let sink = LoopSink {
        sender: event_loop.sender(),
        owed: Arc::clone(&owed),
    };
    let server = match Server::bind_with_events(&path, sink, bus) {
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
    // Stops accepting and removes the socket file; then every response
    // handed out is written before the process ends.
    drop(server);
    let owed = std::mem::take(&mut *owed.lock().expect("no panic holds the lock"));
    for forwarder in owed {
        let _ = forwarder.join();
    }
    ran.map(|_| 0)
}

fn fail(error: &dyn std::fmt::Display) -> io::Result<i32> {
    eprintln!("codeless serve: {error}");
    Ok(1)
}

/// Delivers socket lines to the loop, and keeps track of the responses
/// the loop gives, until the connection has written them.
struct LoopSink {
    sender: Sender<LoopEvent<Size>>,
    owed: Arc<Mutex<Vec<JoinHandle<()>>>>,
}

impl Sink for LoopSink {
    fn deliver(&self, line: String, reply: Sender<String>) -> bool {
        let (answer, response) = mpsc::channel();
        if self
            .sender
            .send(LoopEvent::Line {
                line,
                reply: answer,
            })
            .is_err()
        {
            return false;
        }
        let forwarder = thread::spawn(move || {
            // Disconnected without a response: a notification, or the
            // loop ended first.
            if let Ok(response) = response.recv()
                && reply.send(response).is_ok()
            {
                written(&reply);
            }
        });
        let mut owed = self.owed.lock().expect("no panic holds the lock");
        owed.retain(|forwarder| !forwarder.is_finished());
        owed.push(forwarder);
        true
    }
}

/// Returns once the connection has written the response sent to
/// `reply`. The connection drops its end of the channel after writing,
/// or on failing to; until then a send succeeds, and what such a send
/// leaves in the channel is never read.
fn written(reply: &Sender<String>) {
    let give_up = Instant::now() + DRAIN_TIMEOUT;
    while reply.send(String::new()).is_ok() && Instant::now() < give_up {
        thread::yield_now();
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
