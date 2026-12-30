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
//!
//! Every line the server writes, the loop's answers and its own, goes
//! through one writer, which escapes what a terminal would act on
//! ([`escape_json`]).
//!
//! # Events
//!
//! `events.subscribe` and `events.unsubscribe` are connection-level
//! (`docs/decisions.md`, P7): the dispatcher cannot know the connection,
//! so the connection thread answers them itself and never delivers them
//! to the sink. They are intercepted only for a single request object
//! (not inside a batch) and only on a server bound with
//! [`Server::bind_with_events`]; anywhere else they reach the sink and
//! the dispatcher answers `1004`.
//!
//! # Waiting for a job
//!
//! `job.wait` is connection-level too (`docs/decisions.md`, P19, P20)
//! and intercepted under the same conditions: the connection thread
//! waits on the bus for the job's `job.finished` event, so the main loop
//! never waits and every other connection is served meanwhile.
//!
//! # Waiting for a large file
//!
//! `doc.open` and `nav.goto` are delivered like any other request, but when
//! a job parses the file they opened, the connection thread waits for that
//! job in the same way, under the same conditions, and answers then
//! (`docs/decisions.md`, P128).
//!
//! # The bus
//!
//! The bus is passed in by the binary: this crate depends on
//! `pathlamp-command` (which owns [`Bus`]) but not on the core. A
//! subscription is one [`Bus::subscribe_with_handle`] receiver per pattern, drained
//! by a forwarder thread of the connection that writes `event`
//! notifications. The bus queues at most
//! [`MAX_QUEUED_EVENTS`](pathlamp_command::MAX_QUEUED_EVENTS) events per
//! subscription and drops the rest, and the forwarder writes straight to
//! the socket (no queue of its own), so a subscriber that never reads
//! holds that bound plus the socket buffers, and cannot block the main
//! loop. Replies
//! and notifications share the connection's writer, so their relative
//! order is not promised; clients use a dedicated connection for events
//! (`docs/command-api.md`, Events). A pattern subscribed twice counts
//! once; two different patterns that both match an event deliver it
//! twice. A forwarder ends when its pattern is unsubscribed or the
//! connection closes: the connection takes the subscription out of the
//! bus, which drops its sender, so the forwarder's receiver reports the
//! channel closed and the thread returns without waiting for an event.
//! The connection then joins it, after releasing the writer lock (a
//! forwarder with an event in hand waits for that lock), so once
//! `events.unsubscribe` has replied, or the connection has ended, the
//! thread is gone.

pub mod client;
pub mod lines;
mod opening;
mod wait;

use std::fmt;
use std::io::{self, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use pathlamp_command::{Bus, Error as CommandError, MAX_REQUEST_LINE, SubscriptionId};
use pathlamp_platform::dirs;
use pathlamp_platform::ipc::{self, Listener, Stream};
use pathlamp_text::escape_json;
use unicode_normalization::UnicodeNormalization;

use lines::{Line, read_bounded_line, request_too_large_response};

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

/// The longest default session name, in characters.
pub const DEFAULT_NAME_MAX: usize = 32;

/// The session name made from a project folder's name, for a session
/// started without `--session`: the folder's name is composed to NFC (so
/// a decomposed and a composed spelling give one name), then letters and
/// digits of any script (`char::is_alphanumeric`), `.`, `_` and `-`
/// stay, every other character (controls, bidi and format characters,
/// spaces, symbols, marks without a base) becomes `-`, a leading `.` or
/// `-` is dropped, at most [`DEFAULT_NAME_MAX`] characters are kept, and
/// an empty result is `pathlamp`. A folder's name is text from outside,
/// and the name becomes a file name and a word in lists an agent reads.
pub fn default_name(folder: &str) -> String {
    let plain: String = folder
        .nfc()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, '.' | '_' | '-') {
                c
            } else {
                '-'
            }
        })
        .collect();
    let name: String = plain
        .trim_start_matches(['.', '-'])
        .chars()
        .take(DEFAULT_NAME_MAX)
        .collect();
    if name.is_empty() {
        "pathlamp".to_owned()
    } else {
        name
    }
}

/// A listening control socket. Accepts connections on a thread of its
/// own until dropped; dropping it stops accepting and removes the
/// socket file.
pub struct Server {
    endpoint: ipc::Endpoint,
    stop: Arc<AtomicBool>,
    waker: ipc::Waker,
    /// The accepting thread, and the receiver of a channel whose sender
    /// it drops when it ends.
    accept: Option<(JoinHandle<()>, Receiver<()>)>,
    connections: Arc<Connections>,
}

/// How long [`Server::shutdown`] waits for connections to finish the
/// line they are handling.
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(5);

/// How long [`Server::shutdown`] waits for the accepting thread once
/// it is woken: it has nothing left to do but drop the listener.
const ACCEPT_TIMEOUT: Duration = Duration::from_secs(1);

/// The open connections: a handle on each stream, to end its reading,
/// and its thread, to wait for.
#[derive(Default)]
struct Connections {
    open: Mutex<Vec<Connection>>,
    /// How many connection threads have not ended; `ended` is notified
    /// when it falls.
    live: Mutex<usize>,
    ended: Condvar,
}

struct Connection {
    stream: Stream,
    thread: JoinHandle<()>,
}

/// Counts a connection thread out when it ends, however it ends, and
/// ends the connection: the registry's handle on the stream would
/// otherwise keep it open for the client.
struct Live(Arc<Connections>, Stream);

impl Drop for Live {
    fn drop(&mut self) {
        let _ = self.1.shutdown_write();
        *self.0.live.lock().unwrap_or_else(|e| e.into_inner()) -= 1;
        self.0.ended.notify_all();
    }
}

impl Server {
    /// Binds the socket at `path` (see [`ipc::Listener::bind`]: mode
    /// 0600, a stale socket replaced, a live one refused) and starts
    /// serving connections, handing their lines to `sink`.
    ///
    /// `events.*` requests reach the sink like any other line; use
    /// [`Server::bind_with_events`] to serve event streams.
    pub fn bind(path: &Path, sink: impl Sink) -> Result<Server, Error> {
        Server::bind_inner(path, Arc::new(sink), None)
    }

    /// Like [`Server::bind`], and also answers `events.subscribe` and
    /// `events.unsubscribe` on the connection, streaming the events
    /// published on `bus` (the session's own: `Registry::bus`).
    pub fn bind_with_events(path: &Path, sink: impl Sink, bus: Bus) -> Result<Server, Error> {
        Server::bind_inner(path, Arc::new(sink), Some(bus))
    }

    fn bind_inner(path: &Path, sink: Arc<dyn Sink>, bus: Option<Bus>) -> Result<Server, Error> {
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
        Ok(Server::start(listener, sink, bus))
    }

    /// Serves connections on `listener`, bound.
    fn start(listener: Listener, sink: Arc<dyn Sink>, bus: Option<Bus>) -> Server {
        let endpoint = listener.endpoint();
        let stop = Arc::new(AtomicBool::new(false));
        let connections = Arc::new(Connections::default());
        let waker = listener.waker();
        let (alive, done) = mpsc::channel::<()>();
        let accept = {
            let stop = Arc::clone(&stop);
            let connections = Arc::clone(&connections);
            thread::spawn(move || {
                let _alive = alive;
                accept(&listener, &stop, &sink, bus.as_ref(), &connections);
            })
        };
        Server {
            endpoint,
            stop,
            waker,
            accept: Some((accept, done)),
            connections,
        }
    }

    /// Binds the first free of the names `base`, `base-2`, … `base-99`
    /// in `dir` (all under the directory's lock, so that two servers
    /// starting at once get different names), else the process id as
    /// the name, as [`Server::bind`] binds a socket; with a `bus`, as
    /// [`Server::bind_with_events`]. A name that is taken, or whose path
    /// is too long for a socket, is passed over. `base` is a plain file
    /// name ([`default_name`] makes one).
    pub fn bind_free(
        dir: &Path,
        base: &str,
        sink: impl Sink,
        bus: Option<Bus>,
    ) -> Result<Server, Error> {
        let first = socket_path_in(dir, base)?;
        let mut paths = vec![first.clone()];
        for n in 2..=LAST_SUFFIX {
            paths.push(socket_path_in(dir, &format!("{base}-{n}"))?);
        }
        let sink: Arc<dyn Sink> = Arc::new(sink);
        match Listener::bind_first(&paths) {
            Ok(listener) => Ok(Server::start(listener, sink, bus)),
            Err(source) if source.kind() == io::ErrorKind::AddrInUse => {
                let path = socket_path_in(dir, &std::process::id().to_string())?;
                Server::bind_inner(&path, sink, bus)
            }
            Err(source) => Err(Error::Io {
                path: first,
                source,
            }),
        }
    }

    /// The path the socket is bound at now.
    pub fn path(&self) -> PathBuf {
        self.endpoint.path()
    }

    /// The session name its path gives: the file name without `.sock`.
    pub fn name(&self) -> String {
        name_of(&self.path())
    }

    /// A handle that renames or removes the socket file from any thread.
    pub fn handle(&self) -> Handle {
        Handle {
            endpoint: self.endpoint.clone(),
        }
    }
}

/// The last suffix [`Server::bind_free`] tries: `NAME-99`.
const LAST_SUFFIX: u32 = 99;

/// The session name of a socket path: its file name without `.sock`.
fn name_of(path: &Path) -> String {
    let file = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    match file.strip_suffix(".sock") {
        Some(name) => name.to_owned(),
        None => file,
    }
}

/// The socket file of a [`Server`], from any thread: to rename it while
/// the server runs, or to remove it on an exit that does not drop the
/// server (a signal, a panic).
#[derive(Clone)]
pub struct Handle {
    endpoint: ipc::Endpoint,
}

impl Handle {
    /// The path of the socket file now.
    pub fn path(&self) -> PathBuf {
        self.endpoint.path()
    }

    /// Renames the session to `name`: its socket file becomes
    /// `NAME.sock` in the same directory, the server goes on accepting
    /// and connections stay open. The current name changes nothing. A
    /// name that is not a plain file name is [`Error::InvalidName`], one
    /// whose path is too long [`Error::PathTooLong`], the name of a
    /// running session, or one whose socket path holds a file that is
    /// not a socket, [`Error::AlreadyRunning`]. Returns the new path.
    pub fn rename(&self, name: &str) -> Result<PathBuf, Error> {
        let current = self.endpoint.path();
        let dir = current.parent().unwrap_or(Path::new("."));
        let path = socket_path_in(dir, name)?;
        let limit = ipc::max_path_len();
        if path.as_os_str().len() > limit {
            return Err(Error::PathTooLong { path, limit });
        }
        self.endpoint
            .rename(&path)
            .map_err(|source| match source.kind() {
                // Someone listens there, or another file holds the name.
                io::ErrorKind::AddrInUse | io::ErrorKind::AlreadyExists => {
                    Error::AlreadyRunning { path: path.clone() }
                }
                _ => Error::Io {
                    path: path.clone(),
                    source,
                },
            })?;
        Ok(path)
    }

    /// Removes the socket file, if it is still this server's.
    pub fn remove(&self) {
        self.endpoint.remove();
    }
}

impl Server {
    /// Shuts the server down, once the lines in hand are answered:
    ///
    /// 1. stops accepting and removes the socket file: the accepting
    ///    thread is woken through the listener's [`ipc::Waker`], not
    ///    through the path, which another socket may have taken, and is
    ///    waited for up to a second;
    /// 2. ends the reading of every open connection, so each ends after
    ///    the line it is handling;
    /// 3. waits, for a bounded time, for those connections to write
    ///    and flush the responses they owe.
    ///
    /// A line not yet read is not answered; the client reads end of
    /// file. Event streams stop with their connection: a notification
    /// being written finishes first. Does nothing after the first call.
    ///
    /// Returns `false` when the accepting thread did not end within a
    /// second: it is left behind with the listener, and the socket file
    /// is removed here instead (when it is still this server's), so that
    /// no client finds a socket nobody will serve. `true` otherwise.
    pub fn shutdown(&mut self) -> bool {
        self.stop.store(true, Ordering::SeqCst);
        // The accepting thread wakes, sees `stop` and drops the
        // listener, removing the socket file if it is still its own.
        let accepted = match self.accept.take() {
            Some((thread, done)) => {
                self.waker.wake();
                join_within(&done, thread, ACCEPT_TIMEOUT)
            }
            None => true,
        };
        if !accepted {
            self.endpoint.remove();
        }
        let open = std::mem::take(&mut *lock_plain(&self.connections.open));
        for connection in &open {
            let _ = connection.stream.shutdown_read();
        }
        let live = lock_plain(&self.connections.live);
        let (live, waited) = self
            .connections
            .ended
            .wait_timeout_while(live, SHUTDOWN_TIMEOUT, |live| *live > 0)
            .unwrap_or_else(|e| e.into_inner());
        drop(live);
        if !waited.timed_out() {
            for connection in open {
                let _ = connection.thread.join();
            }
        }
        accepted
    }
}

/// Waits up to `bound` for a thread to end, then joins it. `done` is
/// the receiver of a channel whose sender the thread drops when it
/// ends, however it ends. Returns `true` when the thread ended; on a
/// timeout the handle is dropped (the thread is detached) and the
/// result is `false`.
fn join_within(done: &Receiver<()>, thread: JoinHandle<()>, bound: Duration) -> bool {
    if done.recv_timeout(bound) == Err(RecvTimeoutError::Timeout) {
        return false;
    }
    let _ = thread.join();
    true
}

fn lock_plain<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

impl Drop for Server {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Accepts connections until `stop`, each served on a thread of its own.
fn accept(
    listener: &Listener,
    stop: &Arc<AtomicBool>,
    sink: &Arc<dyn Sink>,
    bus: Option<&Bus>,
    connections: &Arc<Connections>,
) {
    loop {
        let stream = listener.accept();
        if stop.load(Ordering::SeqCst) {
            return;
        }
        let Ok(stream) = stream else { continue };
        let (Ok(handle), Ok(closer)) = (stream.try_clone(), stream.try_clone()) else {
            continue;
        };
        let sink = Arc::clone(sink);
        let bus = bus.cloned();
        let stop = Arc::clone(stop);
        *lock_plain(&connections.live) += 1;
        let live = Live(Arc::clone(connections), closer);
        let thread = thread::spawn(move || {
            let _live = live;
            let _ = serve(stream, &*sink, bus, &stop);
        });
        let mut open = lock_plain(&connections.open);
        open.retain(|connection| !connection.thread.is_finished());
        open.push(Connection {
            stream: handle,
            thread,
        });
    }
}

/// The server's end of a connection, to write to.
struct Writer(Stream);

impl Writer {
    /// Writes the finished JSON text `json` as one line, safe to write to a
    /// terminal. Everything the server sends goes through here.
    fn send(&mut self, json: &str) -> io::Result<()> {
        write_line(&mut self.0, &escape_json(json))
    }
}

/// The connection's writer, shared by the serving thread (replies) and
/// the event forwarders (notifications). Whole lines are written under
/// the lock, so they never interleave.
type SharedWriter = Arc<Mutex<Writer>>;

/// Writes one line and its newline, then flushes, the line as it is: for
/// the client. The server writes through [`Writer::send`].
fn write_line(writer: &mut Stream, line: &str) -> io::Result<()> {
    let mut bytes = Vec::with_capacity(line.len() + 1);
    bytes.extend_from_slice(line.as_bytes());
    bytes.push(b'\n');
    writer.write_all(&bytes)?;
    writer.flush()
}

/// Serves one connection until it closes, the sink is gone, or reading
/// or writing fails. Blank lines are skipped. A line longer than
/// [`MAX_REQUEST_LINE`] is answered with `rpc.request_too_large` and
/// discarded unread. A line that is not UTF-8
/// is delivered with its invalid bytes replaced, so it still gets the
/// parse error the wire layer gives.
fn serve(stream: Stream, sink: &dyn Sink, bus: Option<Bus>, stop: &AtomicBool) -> io::Result<()> {
    let writer: SharedWriter = Arc::new(Mutex::new(Writer(stream.try_clone()?)));
    let mut reader = BufReader::new(stream);
    let mut events = bus.map(|bus| Events::new(bus, Arc::clone(&writer)));
    let mut line = Vec::new();
    loop {
        match read_bounded_line(&mut reader, &mut line, MAX_REQUEST_LINE)? {
            Line::Eof => return Ok(()),
            Line::TooLong => {
                lock_plain(&writer).send(&request_too_large_response())?;
                continue;
            }
            Line::Complete => {}
        }
        if line.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        let text = String::from_utf8_lossy(&line)
            .trim_end_matches(['\n', '\r'])
            .to_owned();
        let request: Option<serde_json::Value> = serde_json::from_str(&text).ok();
        let handled = request
            .as_ref()
            .zip(events.as_mut())
            .and_then(|(request, events)| {
                events
                    .handle(request)
                    .or_else(|| wait::handle(request, &events.bus, sink, stop))
                    .or_else(|| opening::handle(request, &text, &events.bus, sink, stop))
            });
        let response = match handled {
            Some(response) => response,
            None => {
                let (reply, response) = mpsc::channel();
                if !sink.deliver(text, reply) {
                    return Ok(());
                }
                response.recv().ok()
            }
        };
        if let Some(response) = response {
            lock_plain(&writer).send(&response)?;
        }
    }
}

/// One connection's event subscriptions.
struct Events {
    bus: Bus,
    writer: SharedWriter,
    /// The subscribed patterns, one forwarder each.
    active: Vec<Forwarder>,
}

/// The thread that writes one pattern's events to the connection.
struct Forwarder {
    pattern: String,
    /// Its subscription on the bus; taking it out ends the thread.
    subscription: SubscriptionId,
    /// Checked under the writer lock before each write.
    live: Arc<AtomicBool>,
    thread: JoinHandle<()>,
}

impl Drop for Events {
    fn drop(&mut self) {
        self.stop(|_| true);
    }
}

impl Events {
    fn new(bus: Bus, writer: SharedWriter) -> Events {
        Events {
            bus,
            writer,
            active: Vec::new(),
        }
    }

    /// Handles `line` if it is a single `events.*` request. The outer
    /// `Option` is whether it was handled; the inner is the response
    /// line, absent for a notification.
    fn handle(&mut self, request: &serde_json::Value) -> Option<Option<String>> {
        let method = request.get("method")?.as_str()?;
        if method != "events.subscribe" && method != "events.unsubscribe" {
            return None;
        }
        let result = if method == "events.subscribe" {
            self.subscribe(request.get("params"))
        } else {
            self.unsubscribe(request.get("params"))
        };
        let Some(id) = request.get("id").cloned() else {
            return Some(None);
        };
        let response = match result {
            Ok(()) => serde_json::json!({"jsonrpc": "2.0", "id": id, "result": {}}),
            Err(error) => serde_json::json!({"jsonrpc": "2.0", "id": id, "error": error}),
        };
        Some(Some(response.to_string()))
    }

    fn subscribe(&mut self, params: Option<&serde_json::Value>) -> Result<(), CommandError> {
        let patterns = patterns(params)?.ok_or_else(|| {
            CommandError::invalid_params("events.invalid_params", "`patterns` is required")
        })?;
        for pattern in patterns {
            if self.active.iter().any(|f| f.pattern == pattern) {
                continue;
            }
            let (receiver, subscription) = self.bus.subscribe_with_handle(&pattern);
            let live = Arc::new(AtomicBool::new(true));
            let writer = Arc::clone(&self.writer);
            let flag = Arc::clone(&live);
            let thread = thread::spawn(move || {
                while let Ok(event) = receiver.recv() {
                    let notification = serde_json::json!({
                        "jsonrpc": "2.0",
                        "method": "event",
                        "params": {"name": event.name, "seq": event.seq, "data": event.data},
                    });
                    let mut writer = lock_plain(&writer);
                    // Checked under the writer lock: once `events.unsubscribe`
                    // has replied, nothing more is written for it.
                    if !flag.load(Ordering::SeqCst)
                        || writer.send(&notification.to_string()).is_err()
                    {
                        return;
                    }
                }
            });
            self.active.push(Forwarder {
                pattern,
                subscription,
                live,
                thread,
            });
        }
        Ok(())
    }

    fn unsubscribe(&mut self, params: Option<&serde_json::Value>) -> Result<(), CommandError> {
        match patterns(params)? {
            None => self.stop(|_| true),
            Some(patterns) => self.stop(|p| patterns.iter().any(|q| q == p)),
        }
        Ok(())
    }

    /// Ends the subscriptions whose pattern satisfies `which`, and waits
    /// for their forwarders to end. The flags are cleared and the bus
    /// subscriptions taken out under the writer lock, so a forwarder
    /// mid-write finishes first and none writes afterwards; the threads
    /// are joined once the lock is released, since a forwarder with an
    /// event in hand waits for it.
    fn stop(&mut self, which: impl Fn(&str) -> bool) {
        let (stopped, kept): (Vec<Forwarder>, Vec<Forwarder>) = std::mem::take(&mut self.active)
            .into_iter()
            .partition(|f| which(&f.pattern));
        self.active = kept;
        {
            let _writing = lock_plain(&self.writer);
            for forwarder in &stopped {
                forwarder.live.store(false, Ordering::SeqCst);
                self.bus.unsubscribe(forwarder.subscription);
            }
        }
        for forwarder in stopped {
            let _ = forwarder.thread.join();
        }
    }
}

/// The `patterns` parameter: absent, or an array of strings.
fn patterns(params: Option<&serde_json::Value>) -> Result<Option<Vec<String>>, CommandError> {
    let invalid = |message: &str| CommandError::invalid_params("events.invalid_params", message);
    let Some(value) = params.and_then(|p| p.get("patterns")) else {
        return Ok(None);
    };
    let Some(list) = value.as_array() else {
        return Err(invalid("`patterns` must be an array of strings"));
    };
    list.iter()
        .map(|p| p.as_str().map(str::to_owned))
        .collect::<Option<Vec<_>>>()
        .map(Some)
        .ok_or_else(|| invalid("`patterns` must be an array of strings"))
}

#[cfg(test)]
mod tests {
    use super::join_within;
    use std::sync::mpsc;
    use std::thread;
    use std::time::Duration;

    /// A harness limit, not a behaviour.
    const HARNESS: Duration = Duration::from_secs(5);

    /// Runs `join_within` on a thread, so that a version without a
    /// bound fails the test instead of hanging it.
    fn joined(
        done: mpsc::Receiver<()>,
        thread: thread::JoinHandle<()>,
        bound: Duration,
    ) -> Result<bool, mpsc::RecvTimeoutError> {
        let (result, answer) = mpsc::channel();
        thread::spawn(move || {
            let _ = result.send(join_within(&done, thread, bound));
        });
        answer.recv_timeout(HARNESS)
    }

    #[test]
    fn a_thread_that_never_ends_is_given_up_on_within_the_bound() {
        let (alive, done) = mpsc::channel::<()>();
        let (hold, held) = mpsc::channel::<()>();
        let thread = thread::spawn(move || {
            let _alive = alive;
            let _ = held.recv();
        });
        let result = joined(done, thread, Duration::from_millis(100));
        drop(hold);
        assert_eq!(result, Ok(false));
    }

    #[test]
    fn a_thread_that_has_ended_is_joined_at_once() {
        let (alive, done) = mpsc::channel::<()>();
        let thread = thread::spawn(move || drop(alive));
        // A bound far over the harness limit: only an immediate answer passes.
        let result = joined(done, thread, Duration::from_secs(600));
        assert_eq!(result, Ok(true));
    }
}
