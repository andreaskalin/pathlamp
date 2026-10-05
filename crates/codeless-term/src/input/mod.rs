//! Terminal input: the bytes from the controlling terminal, decoded
//! into keys, pastes and resizes, with the replies to queries taken out
//! and handed to [`crate::query`] on the way.
//!
//! Every byte the terminal sends goes through one [`Decoder`], from
//! start to exit, so a reply is never a keystroke: not one that comes
//! after the deadline, nor one split across reads by a slow link.
//!
//! A [`Reader`] reads on two threads of its own: one reads the device
//! ([`codeless_platform::tty::open_input`]), one turns `SIGWINCH` into
//! a resize. [`Reader::read`] decodes what they deliver. A lone `ESC`
//! waits [`ESCAPE_TIMEOUT`] for the rest of a sequence before it is the
//! Escape key, and for as long as a query batch is out, since the
//! reply may be arriving in pieces; any other incomplete sequence
//! waits [`SEQUENCE_TIMEOUT`] (or the batch) and is then dropped.
//!
//! [`discard`] throws away whatever the terminal sent that nobody has
//! read, so that nothing reaches the shell after codeless exits.

mod decode;

use std::io::{self, Read};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use codeless_platform::signals::{self, Signal};
use codeless_platform::tty;
use crossterm::event::Event;

pub use decode::{Decoder, Pending, Token};

use crate::query;

/// How long a lone `ESC` waits for more before it is the Escape key.
pub const ESCAPE_TIMEOUT: Duration = Duration::from_millis(100);

/// How long an incomplete sequence waits for its next byte before it
/// is dropped.
pub const SEQUENCE_TIMEOUT: Duration = Duration::from_millis(1000);

/// What [`Reader::read`] returns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    /// A key, a paste, or a resize (to the size read when it came).
    Event(Event),
    /// A reply changed the capabilities ([`query::caps`]): what is on
    /// the screen was drawn for the old ones.
    CapsChanged,
}

enum Chunk {
    Bytes(Vec<u8>),
    Resized,
    Failed(io::Error),
}

/// Reads the terminal; see the module documentation.
pub struct Reader {
    chunks: Receiver<Chunk>,
    decoder: Decoder,
}

impl Reader {
    /// Opens the controlling terminal and starts reading it and
    /// listening for resizes. A resize after this returns is never
    /// lost.
    pub fn open() -> io::Result<Reader> {
        let device = tty::open_input()?;
        let resizes = signals::listen(&[Signal::Winch])?;
        let (sender, chunks) = mpsc::channel();
        let reads = sender.clone();
        thread::Builder::new()
            .name("codeless-term-input".into())
            .spawn(move || read(device, &reads))?;
        thread::Builder::new()
            .name("codeless-term-resize".into())
            .spawn(move || {
                for _ in resizes {
                    if sender.send(Chunk::Resized).is_err() {
                        return;
                    }
                }
            })?;
        Ok(Reader {
            chunks,
            decoder: Decoder::default(),
        })
    }

    /// The next input, waiting for it. Replies are handed to
    /// [`query::answer`] and only reported when they changed the
    /// capabilities. An error when the terminal can no longer be read.
    pub fn read(&mut self) -> io::Result<Input> {
        loop {
            for token in self.decoder.by_ref() {
                if let Some(input) = take(token) {
                    return Ok(input);
                }
            }
            let chunk = match self.patience() {
                None => self.chunks.recv().map_err(|_| closed()),
                Some(wait) => match self.chunks.recv_timeout(wait) {
                    Ok(chunk) => Ok(chunk),
                    Err(RecvTimeoutError::Timeout) => {
                        if let Some(input) = self.decoder.flush().and_then(take) {
                            return Ok(input);
                        }
                        continue;
                    }
                    Err(RecvTimeoutError::Disconnected) => Err(closed()),
                },
            }?;
            match chunk {
                Chunk::Bytes(bytes) => self.decoder.feed(&bytes),
                Chunk::Resized => {
                    let size = tty::size()?;
                    return Ok(Input::Event(Event::Resize(size.cols, size.rows)));
                }
                Chunk::Failed(error) => return Err(error),
            }
        }
    }

    /// How long to wait for more bytes before giving up on what the
    /// decoder holds back; `None` to wait for ever.
    fn patience(&self) -> Option<Duration> {
        let least = match self.decoder.pending() {
            Pending::Nothing => return None,
            Pending::Escape => ESCAPE_TIMEOUT,
            Pending::Sequence => SEQUENCE_TIMEOUT,
        };
        let batch = query::deadline().map_or(Duration::ZERO, |deadline| {
            deadline.saturating_duration_since(Instant::now())
        });
        Some(least.max(batch))
    }
}

/// What `token` is for the reader's caller, if anything.
fn take(token: Token) -> Option<Input> {
    match token {
        Token::Key(key) => Some(Input::Event(Event::Key(key))),
        Token::Paste(text) => Some(Input::Event(Event::Paste(text))),
        Token::Reply(reply) => query::answer(reply).then_some(Input::CapsChanged),
        Token::Ignored => None,
    }
}

fn closed() -> io::Error {
    io::Error::new(io::ErrorKind::BrokenPipe, "the terminal input closed")
}

/// Reads `device` until it fails or nobody listens.
fn read(mut device: impl Read, chunks: &Sender<Chunk>) {
    let mut buffer = [0; 4096];
    loop {
        let chunk = match device.read(&mut buffer) {
            Ok(0) => Chunk::Failed(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "the terminal input ended",
            )),
            Ok(n) => Chunk::Bytes(buffer[..n].to_vec()),
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => Chunk::Failed(error),
        };
        let failed = matches!(chunk, Chunk::Failed(_));
        if chunks.send(chunk).is_err() || failed {
            return;
        }
    }
}

/// Throws away input the terminal has sent and nobody has read: typed
/// ahead, or a reply still on its way when the batch was given up on.
/// Call it after leaving the terminal, as the last thing before exit.
pub fn discard() -> io::Result<()> {
    tty::discard_input()
}
