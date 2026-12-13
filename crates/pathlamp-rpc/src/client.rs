//! The client side of the control socket: finding a session, talking to
//! it, and listing the sessions that run.
//!
//! This is what `codeless ctl` is made of. It reads the runtime directory
//! and speaks newline-delimited JSON-RPC; it knows nothing of the core or
//! the terminal.

use std::fmt;
use std::fs;
use std::io::{self, BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use pathlamp_platform::ipc::{self, Stream};
use serde_json::{Value, json};

use crate::{Error, socket_path_in};

/// One running session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    /// The name that names its socket.
    pub name: String,
    /// The socket's path.
    pub socket: PathBuf,
}

/// The running sessions in `dir`: every `NAME.sock` that is live
/// ([`ipc::live`]: its lock file held, or without one someone listening,
/// asked without waiting, so a session that does not accept, suspended
/// with a full queue, holds nothing up), sorted by name. Stale socket
/// files are not listed, nor lock files.
pub fn list_sessions(dir: &Path) -> Vec<Session> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut sessions: Vec<Session> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let file = entry.file_name().into_string().ok()?;
            let name = file.strip_suffix(".sock")?.to_owned();
            let socket = entry.path();
            ipc::live(&socket).ok()?.then_some(())?;
            Some(Session { name, socket })
        })
        .collect();
    sessions.sort_by(|a, b| a.name.cmp(&b.name));
    sessions
}

/// How long `session.list` waits for the sessions' `session.info`.
pub const INFO_WAIT: Duration = Duration::from_millis(500);

/// The result of `session.list` for the sessions in `dir`: each with
/// `name` and `socket`, and `root` and `current` as its `session.info`
/// gives them. Every session is asked at once, on a thread of its own,
/// and the answers are waited for [`INFO_WAIT`] at most; a session that
/// has not answered by then, or whose answer has no `root` (an older
/// version), is listed with `name` and `socket` only. A thread still
/// waiting is left behind: it ends with its connection, or with the
/// process.
pub fn session_list_result(dir: &Path) -> Value {
    let sessions = list_sessions(dir);
    let (sender, answers) = mpsc::channel();
    for (index, session) in sessions.iter().enumerate() {
        let sender = sender.clone();
        let socket = session.socket.clone();
        thread::spawn(move || {
            let _ = sender.send((index, ask_info(&socket)));
        });
    }
    drop(sender);
    let mut infos: Vec<Option<Value>> = vec![None; sessions.len()];
    let deadline = Instant::now() + INFO_WAIT;
    while let Some(left) = deadline.checked_duration_since(Instant::now()) {
        match answers.recv_timeout(left) {
            Ok((index, info)) => infos[index] = info,
            Err(_) => break,
        }
    }
    let listed: Vec<Value> = sessions
        .into_iter()
        .zip(infos)
        .map(|(session, info)| {
            let mut entry =
                json!({"name": session.name, "socket": session.socket.to_string_lossy()});
            if let Some(info) = info
                && let Some(root) = info.get("root").filter(|root| root.is_string())
            {
                entry["root"] = root.clone();
                entry["current"] = info.get("current").cloned().unwrap_or(Value::Null);
            }
            entry
        })
        .collect();
    json!({"sessions": listed})
}

/// The result of `session.info` of the session at `socket`; `None` when
/// it cannot be asked or answers with an error.
fn ask_info(socket: &Path) -> Option<Value> {
    Client::connect(socket)
        .ok()?
        .call("session.info", json!({}))
        .ok()?
        .ok()
}

/// What the command line and environment say about which session to
/// talk to, in the order they are consulted.
#[derive(Debug, Default, Clone)]
pub struct Selection {
    /// `--socket PATH`.
    pub socket: Option<PathBuf>,
    /// `--session NAME`.
    pub session: Option<String>,
    /// `$CODELESS_SOCKET`.
    pub env_socket: Option<PathBuf>,
}

/// Why no socket could be chosen.
#[derive(Debug)]
pub enum DiscoverError {
    /// No session is running.
    NoSession,
    /// Several are, and nothing says which.
    Several(Vec<String>),
    /// `--session` gave a name that is not a plain file name.
    Name(Error),
}

impl fmt::Display for DiscoverError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DiscoverError::NoSession => write!(f, "no session found: none is running"),
            DiscoverError::Several(names) => write!(
                f,
                "several sessions are running ({}); choose one with --session NAME \
                 or --socket PATH",
                names.join(", ")
            ),
            DiscoverError::Name(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for DiscoverError {}

/// The socket to use: `--socket`, else `--session` in `dir`, else
/// `$CODELESS_SOCKET`, else the only running session in `dir`.
/// An explicit choice is not probed; connecting reports a dead one.
pub fn discover(dir: &Path, selection: &Selection) -> Result<PathBuf, DiscoverError> {
    if let Some(socket) = &selection.socket {
        return Ok(socket.clone());
    }
    if let Some(name) = &selection.session {
        return socket_path_in(dir, name).map_err(DiscoverError::Name);
    }
    if let Some(socket) = &selection.env_socket {
        return Ok(socket.clone());
    }
    let mut sessions = list_sessions(dir);
    match sessions.len() {
        0 => Err(DiscoverError::NoSession),
        1 => Ok(sessions.remove(0).socket),
        _ => Err(DiscoverError::Several(
            sessions.into_iter().map(|s| s.name).collect(),
        )),
    }
}

/// One connection to a session's socket.
pub struct Client {
    reader: BufReader<Stream>,
    writer: Stream,
    next_id: u64,
}

impl Client {
    /// Connects to the socket at `path`.
    pub fn connect(path: &Path) -> io::Result<Client> {
        let writer = Stream::connect(path)?;
        let reader = BufReader::new(writer.try_clone()?);
        Ok(Client {
            reader,
            writer,
            next_id: 1,
        })
    }

    /// Sends one line (a newline is added).
    pub fn send_line(&mut self, line: &str) -> io::Result<()> {
        crate::write_line(&mut self.writer, line)
    }

    /// Reads one line without its newline; `None` at end of file.
    pub fn read_line(&mut self) -> io::Result<Option<String>> {
        let mut line = Vec::new();
        if self.reader.read_until(b'\n', &mut line)? == 0 {
            return Ok(None);
        }
        let text = String::from_utf8_lossy(&line);
        Ok(Some(text.trim_end_matches(['\n', '\r']).to_owned()))
    }

    /// Calls `method` and returns its result, or the error object. Lines
    /// that are not the response (notifications) are skipped.
    pub fn call(&mut self, method: &str, params: Value) -> io::Result<Result<Value, Value>> {
        let id = self.next_id;
        self.next_id += 1;
        let request = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        self.send_line(&request.to_string())?;
        loop {
            let line = self.read_line()?.ok_or_else(closed)?;
            let Ok(mut response) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            if response.get("id") != Some(&json!(id)) {
                continue;
            }
            return Ok(match response.get_mut("error") {
                Some(error) => Err(error.take()),
                None => Ok(response["result"].take()),
            });
        }
    }

    /// Sends each non-blank line of `input` and hands the response line
    /// to `output`, one at a time, until `input` ends. A notification
    /// (a request object without an `id`) is sent and has no response.
    pub fn batch(
        &mut self,
        input: impl BufRead,
        mut output: impl FnMut(&str) -> io::Result<()>,
    ) -> io::Result<()> {
        for line in input.lines() {
            let line = line?;
            if line.trim().is_empty() {
                continue;
            }
            self.send_line(&line)?;
            if expects_response(&line) {
                let response = self.read_line()?.ok_or_else(closed)?;
                output(&response)?;
            }
        }
        Ok(())
    }
}

fn closed() -> io::Error {
    io::Error::new(
        io::ErrorKind::UnexpectedEof,
        "the session closed the connection",
    )
}

/// Whether the server answers `line`: not when it is a notification, or
/// a batch of nothing else. A line that is not JSON gets a parse error.
fn expects_response(line: &str) -> bool {
    let notification = |request: &Value| request.is_object() && request.get("id").is_none();
    match serde_json::from_str::<Value>(line) {
        Ok(Value::Array(items)) => !items.iter().all(notification) || items.is_empty(),
        Ok(request) => !notification(&request),
        Err(_) => true,
    }
}
