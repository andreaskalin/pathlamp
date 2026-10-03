//! The control socket: a [`Server`] that reads newline-delimited
//! JSON-RPC request lines from local connections and writes back the
//! response lines.
//!
//! The server never interprets a line. It hands each one, with a reply
//! channel, to a [`Sink`] the binary supplies; the main loop runs it
//! through the core's wire layer and sends the response line back, or
//! drops the channel when there is nothing to answer (notifications).
//! So this crate depends on neither the core nor the terminal UI, and
//! connection threads never touch the session (`docs/architecture.md`,
//! "Process model"; `docs/decisions.md`, P5).
//!
//! Each connection has its own thread and is served in order: one line
//! is read, delivered, and answered before the next is read.

use std::fmt;
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::thread::{self, JoinHandle};

use codeless_platform::dirs;
use codeless_platform::ipc::{self, Listener, Stream};

/// Where request lines go: the main loop, in the binary.
pub trait Sink: Send + Sync + 'static {
    /// Delivers one request line, without its newline. The response
    /// line, if any, is sent to `reply`; dropping `reply` unanswered
    /// means there is none. Returns whether the line was delivered:
    /// `false` once the receiver is gone.
    fn deliver(&self, line: String, reply: Sender<String>) -> bool;
}

impl<F> Sink for F
where
    F: Fn(String, Sender<String>) -> bool + Send + Sync + 'static,
{
    fn deliver(&self, line: String, reply: Sender<String>) -> bool {
        self(line, reply)
    }
}

/// Why a socket could not be set up.
#[derive(Debug)]
pub enum Error {
    /// The session name is not a plain file name.
    InvalidName { name: String },
    /// The socket path is longer than the platform allows.
    PathTooLong { path: PathBuf, limit: usize },
    /// Another server listens at the path.
    AlreadyRunning { path: PathBuf },
    /// Creating the directory or binding failed.
    Io { path: PathBuf, source: io::Error },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::InvalidName { name } => write!(
                f,
                "invalid session name {name:?}: it must be a plain file name"
            ),
            Error::PathTooLong { path, limit } => write!(
                f,
                "socket path {} is {} bytes, longer than the limit of {limit}; \
                 use a shorter session name or runtime directory",
                path.display(),
                path.as_os_str().len()
            ),
            Error::AlreadyRunning { path } => {
                write!(f, "session already running at {}", path.display())
            }
            Error::Io { path, source } => write!(f, "{}: {source}", path.display()),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}

/// The socket path of `session` in this user's runtime directory
/// ([`dirs::runtime_dir`]), creating the directory if needed.
pub fn socket_path(session: &str) -> Result<PathBuf, Error> {
    let dir = dirs::runtime_dir().map_err(|source| Error::Io {
        path: PathBuf::from("runtime directory"),
        source,
    })?;
    socket_path_in(&dir, session)
}

/// The socket path of `session` in `dir`: `<dir>/<session>.sock`. The
/// name must be a plain file name: not empty, not `.` or `..`, without
/// a path separator or NUL.
pub fn socket_path_in(dir: &Path, session: &str) -> Result<PathBuf, Error> {
    let plain = !session.is_empty()
        && session != "."
        && session != ".."
        && !session.contains(['/', '\\', '\0']);
    if !plain {
        return Err(Error::InvalidName {
            name: session.to_owned(),
        });
    }
    Ok(dir.join(format!("{session}.sock")))
}

/// A listening control socket. Accepts connections on a thread of its
/// own until dropped; dropping it stops accepting and removes the
/// socket file.
pub struct Server {
    path: PathBuf,
    stop: Arc<AtomicBool>,
    accept: Option<JoinHandle<()>>,
}

impl Server {
    /// Binds the socket at `path` (see [`ipc::Listener::bind`]: mode
    /// 0600, a stale socket replaced, a live one refused) and starts
    /// serving connections, handing their lines to `sink`.
    pub fn bind(path: &Path, sink: impl Sink) -> Result<Server, Error> {
        let limit = ipc::max_path_len();
        if path.as_os_str().len() > limit {
            return Err(Error::PathTooLong {
                path: path.to_owned(),
                limit,
            });
        }
        let listener = Listener::bind(path).map_err(|source| match source.kind() {
            io::ErrorKind::AddrInUse => Error::AlreadyRunning {
                path: path.to_owned(),
            },
            _ => Error::Io {
                path: path.to_owned(),
                source,
            },
        })?;
        let stop = Arc::new(AtomicBool::new(false));
        let accept = {
            let stop = Arc::clone(&stop);
            let sink: Arc<dyn Sink> = Arc::new(sink);
            thread::spawn(move || accept(&listener, &stop, &sink))
        };
        Ok(Server {
            path: path.to_owned(),
            stop,
            accept: Some(accept),
        })
    }

    /// The path the socket is bound at.
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        // Wakes the accepting thread, which then sees `stop` and drops
        // the listener, removing the socket file. If no connection can
        // be made the thread is left blocked: joining it would hang.
        if Stream::connect(&self.path).is_ok()
            && let Some(accept) = self.accept.take()
        {
            let _ = accept.join();
        }
    }
}

/// Accepts connections until `stop`, each served on a thread of its own.
fn accept(listener: &Listener, stop: &AtomicBool, sink: &Arc<dyn Sink>) {
    loop {
        let stream = listener.accept();
        if stop.load(Ordering::SeqCst) {
            return;
        }
        if let Ok(stream) = stream {
            let sink = Arc::clone(sink);
            thread::spawn(move || {
                let _ = serve(stream, &*sink);
            });
        }
    }
}

/// Serves one connection until it closes, the sink is gone, or reading
/// or writing fails. Blank lines are skipped. A line that is not UTF-8
/// is delivered with its invalid bytes replaced, so it still gets the
/// parse error the wire layer gives.
fn serve(stream: Stream, sink: &dyn Sink) -> io::Result<()> {
    let mut writer = stream.try_clone()?;
    let mut reader = BufReader::new(stream);
    let mut line = Vec::new();
    loop {
        line.clear();
        if reader.read_until(b'\n', &mut line)? == 0 {
            return Ok(());
        }
        if line.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        let text = String::from_utf8_lossy(&line)
            .trim_end_matches(['\n', '\r'])
            .to_owned();
        let (reply, response) = mpsc::channel();
        if !sink.deliver(text, reply) {
            return Ok(());
        }
        if let Ok(mut response) = response.recv() {
            response.push('\n');
            writer.write_all(response.as_bytes())?;
            writer.flush()?;
        }
    }
}
