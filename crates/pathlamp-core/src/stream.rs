//! Standard input, and the pipes whose paths the reader types, as
//! documents that grow while they are written.
//!
//! Each has a stream of its own, named as its document is: `-`, or the
//! pipe's path. In a session with a change poster
//! ([`Session::set_change_poster`]), the first command that opens one
//! starts a reader thread, which does all the opening and reading, and
//! waits for the first chunk for at most one debounce window (the one
//! bounded wait at open, once per stream): the chunk is what the first
//! read finds, up to 64 KiB, or end of file. It opens what has arrived,
//! which may be nothing: a pipe that nobody writes to yet holds the
//! thread in its open. The thread appends to a
//! buffer shared with the session and, once per window with arrivals,
//! posts the name through the poster; the main loop turns that into a
//! `doc.reload`, which rebuilds the document from the whole buffer, as
//! opening it again after it was closed does.
//! A pipe is known by what it is as well as by its path: by another path
//! it is the stream there is ([`Streams::of_pipe`]), and another pipe by
//! the path of one that has ended is a new stream ([`Streams::renew`]).
//! The thread ends at end of file, or when it next reads after its stream
//! was let go of ([`Streams::forget`]), which closes the pipe. Nothing
//! joins it: it may stay
//! blocked in `open` or `read` while the process exits.
//! When standard input is a terminal no stream of it is started (P104):
//! the thread would take the keys typed to the viewer.
//!
//! A session without a poster reads standard input to its end in the
//! calling thread ([`Streams::read_to_end`]). Nothing outside this module
//! reads it for a document. Where it holds the session's requests
//! ([`Session::set_stdin_holds_requests`]), nothing is read. A pipe such
//! a session reads as it reads a file.
//!
//! [`Session::set_change_poster`]: crate::Session::set_change_poster
//! [`Session::set_stdin_holds_requests`]: crate::Session::set_stdin_holds_requests

use std::collections::HashMap;
use std::io::{self, IsTerminal, Read};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use pathlamp_model::DocumentKind;
use pathlamp_platform::fs::{Identity, Special, identity, special, stdin_metadata};
use pathlamp_platform::regular;
use pathlamp_text::{TextStore, complete_prefix_len};

/// The name of standard input.
pub(crate) const STDIN: &str = "-";

/// Whether the typed `path` is standard input: `-`, a name the system has
/// for it, or any path that leads to the pipe it is.
pub fn names_stdin(path: &str) -> bool {
    const NAMES: [&str; 3] = ["/dev/stdin", "/dev/fd/0", "/proc/self/fd/0"];
    path == STDIN
        || std::path::absolute(path)
            .is_ok_and(|path| NAMES.iter().any(|name| path.as_os_str() == *name))
        || pipe_at(path).is_some_and(|pipe| pipe.is_some() && pipe == stdin_identity())
}

/// The identity of the pipe `path` leads to, where the system gives one;
/// `None` when that is no pipe.
fn pipe_at(path: impl AsRef<Path>) -> Option<Option<Identity>> {
    let metadata = std::fs::metadata(path).ok()?;
    (special(&metadata) == Some(Special::NamedPipe)).then(|| identity(&metadata))
}

fn stdin_identity() -> Option<Identity> {
    identity(&stdin_metadata()?)
}

/// Whether `path`, symbolic links followed, is a pipe: a named one, or
/// that of a `<(command)`. Looks without opening.
pub fn leads_to_pipe(path: impl AsRef<Path>) -> bool {
    pipe_at(path).is_some()
}

/// The path that relative links and the project are taken from in the
/// document at `path`: its own, or for a pipe that is known by a file
/// descriptor's name one in the working directory, as what a command
/// prints is not in `/dev/fd`.
pub fn place_of(path: &Path) -> PathBuf {
    let of_descriptor = path.parent().is_some_and(|dir| {
        dir == Path::new("/dev/fd") || (dir.starts_with("/proc") && dir.ends_with("fd"))
    });
    match (path.file_name(), std::env::current_dir()) {
        (Some(name), Ok(here)) if of_descriptor => here.join(name),
        _ => path.to_owned(),
    }
}

/// What is called with the path of a changed document.
pub(crate) type Poster = Arc<dyn Fn(String) + Send + Sync>;

/// The size of one read of the reader thread, and so the largest first
/// chunk.
const CHUNK: usize = 64 * 1024;

/// The window within which arrivals make one post, and the longest
/// wait for the first chunk: reload's.
const WINDOW: Duration = pathlamp_fs::DEBOUNCE;

/// What the reader thread and the session share.
#[derive(Default)]
struct Shared {
    /// Everything that has arrived, from the first byte.
    bytes: Vec<u8>,
    /// A post is due: set by the first arrival of a window, cleared
    /// when the post is made.
    due: bool,
    /// The first read has returned.
    first: bool,
    /// The stream has ended.
    ended: bool,
    /// Why there is nothing to read: the open failed.
    failed: Option<io::Error>,
    /// The session has let the stream go: nothing is read or posted any
    /// more.
    let_go: bool,
}

impl Shared {
    /// How many of the bytes can be decoded: an incomplete character at
    /// their end waits for its rest, until the stream has ended.
    fn ready(&self) -> usize {
        if self.ended {
            self.bytes.len()
        } else {
            complete_prefix_len(&self.bytes)
        }
    }
}

type Cell = (Mutex<Shared>, Condvar);

/// A stream of a session, once opened.
struct Active {
    shared: Arc<Cell>,
    /// What it reads, where the system tells.
    identity: Option<Identity>,
    /// The kind found on the first non-empty text; not looked for again.
    kind: Option<DocumentKind>,
    /// How many bytes the document shows.
    shown: usize,
}

impl Active {
    /// Starts the reader thread of the stream `name` and waits at most
    /// one window for its first read. The error is that of an open that
    /// failed within it.
    fn start(name: &str, poster: &Poster) -> io::Result<Active> {
        let identity = if name == STDIN {
            stdin_identity()
        } else {
            pipe_at(name).flatten()
        };
        let shared = Arc::<Cell>::default();
        let (reader, poster) = (Arc::clone(&shared), Arc::clone(poster));
        let read = name.to_owned();
        // A failed spawn leaves an empty document.
        let _ = thread::Builder::new()
            .name("stream".to_owned())
            .spawn(move || read_all(&read, &reader, &poster));
        drop(
            shared
                .1
                .wait_timeout_while(locked(&shared), WINDOW, |state| !state.first),
        );
        if let Some(error) = locked(&shared).failed.take() {
            return Err(error);
        }
        Ok(Active {
            shared,
            identity,
            kind: None,
            shown: 0,
        })
    }

    /// Everything that can be decoded, which the document shows from now
    /// on.
    fn show(&mut self) -> Taken {
        let state = locked(&self.shared);
        self.shown = state.ready();
        Taken {
            text: TextStore::from_bytes(&state.bytes[..self.shown]),
            kind: self.kind,
        }
    }
}

impl Drop for Active {
    /// The threads of the stream end without another post.
    fn drop(&mut self) {
        let mut state = locked(&self.shared);
        state.let_go = true;
        state.bytes = Vec::new();
    }
}

/// The slot of a session holding its streams, by name.
#[derive(Default)]
pub(crate) struct Streams {
    poster: Option<Poster>,
    active: HashMap<String, Active>,
    /// Standard input holds the session's requests: no document there.
    holds_requests: bool,
}

/// What the session takes of a stream.
pub(crate) struct Taken {
    pub(crate) text: TextStore,
    /// The kind found already; `None` until there is text to find it on.
    pub(crate) kind: Option<DocumentKind>,
}

fn locked(shared: &Cell) -> MutexGuard<'_, Shared> {
    shared
        .0
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl Streams {
    pub(crate) fn set_holds_requests(&mut self) {
        self.holds_requests = true;
    }

    pub(crate) fn set_poster(&mut self, poster: Poster) {
        self.poster = Some(poster);
    }

    /// Whether the stream `name` is open (running or ended).
    pub(crate) fn is_open(&self, name: &str) -> bool {
        self.active.contains_key(name)
    }

    /// Whether the stream `name` has ended; `None` when it is not open.
    pub(crate) fn is_complete(&self, name: &str) -> Option<bool> {
        let active = self.active.get(name)?;
        Some(locked(&active.shared).ended)
    }

    /// The text to open the document `name` with: everything that has
    /// arrived and can be decoded, possibly nothing, also what arrived
    /// while it was closed. The first call starts the stream, or is an
    /// error, starting and reading nothing, when that is standard input
    /// and a terminal, or a path that cannot be opened. `None` in a
    /// session that does not stream.
    pub(crate) fn open(&mut self, name: &str) -> Option<io::Result<Taken>> {
        let poster = self.poster.as_ref()?;
        if !self.active.contains_key(name) {
            if name == STDIN && io::stdin().is_terminal() {
                return Some(Err(io::Error::other("standard input is a terminal")));
            }
            match Active::start(name, poster) {
                Ok(active) => self.active.insert(name.to_owned(), active),
                Err(error) => return Some(Err(error)),
            };
        }
        self.active.get_mut(name).map(|active| Ok(active.show()))
    }

    /// The name of the stream of the pipe that `path` leads to, whatever
    /// path it was opened by; `None` when there is none.
    pub(crate) fn of_pipe(&self, path: &str) -> Option<&str> {
        let pipe = pipe_at(path)?;
        let is_it = |(name, active): &(&String, &Active)| match &pipe {
            Some(_) => active.identity == pipe,
            None => *name == path,
        };
        self.active
            .iter()
            .find(is_it)
            .map(|(name, _)| name.as_str())
    }

    /// Lets the stream `name` go when it has ended and another pipe is at
    /// that path now.
    pub(crate) fn renew(&mut self, name: &str) {
        if let Some(active) = self.active.get(name)
            && locked(&active.shared).ended
            && pipe_at(name).is_some_and(|pipe| pipe != active.identity)
        {
            self.forget(name);
        }
    }

    /// Lets the stream `name` go; its thread ends when it next reads.
    pub(crate) fn forget(&mut self, name: &str) {
        self.active.remove(name);
    }

    /// Whether standard input and pipes are read as they arrive: a poster
    /// is set.
    pub(crate) fn is_streaming(&self) -> bool {
        self.poster.is_some()
    }

    /// Standard input read to its end, in the calling thread: a second
    /// read finds it empty, as `cat -` does. `None`, reading nothing, in
    /// a session that streams it, where only the reader thread reads. An
    /// error, reading nothing, when it holds the session's requests.
    pub(crate) fn read_to_end(&self) -> Option<io::Result<TextStore>> {
        if self.is_streaming() {
            return None;
        }
        if self.holds_requests {
            return Some(Err(io::Error::other("standard input holds the requests")));
        }
        let mut bytes = Vec::new();
        let read = io::stdin().read_to_end(&mut bytes);
        Some(read.map(|_| TextStore::from_bytes(&bytes)))
    }

    /// Records the kind found on the first non-empty text of `name`.
    pub(crate) fn set_kind(&mut self, name: &str, kind: DocumentKind) {
        if let Some(active) = self.active.get_mut(name) {
            active.kind.get_or_insert(kind);
        }
    }

    /// The text of everything that has arrived on `name` and can be
    /// decoded, when that is more than the document shows; `None` when it
    /// is not.
    pub(crate) fn take(&mut self, name: &str) -> Option<Taken> {
        let active = self.active.get_mut(name)?;
        let ready = locked(&active.shared).ready();
        (ready != active.shown).then(|| active.show())
    }
}

/// What the stream `name` reads: opening a pipe waits for its writer.
fn source(name: &str) -> io::Result<Box<dyn Read>> {
    if name == STDIN {
        return Ok(Box::new(io::stdin()));
    }
    Ok(Box::new(regular::open_pipe(Path::new(name))?))
}

/// The reader thread: opens the stream `name` and reads to its end,
/// appending to the shared buffer, and arms a post for each window with
/// arrivals.
fn read_all(name: &str, shared: &Arc<Cell>, poster: &Poster) {
    let mut source = match source(name) {
        Ok(source) => source,
        Err(error) => {
            let mut state = locked(shared);
            state.failed = Some(error);
            state.first = true;
            state.ended = true;
            shared.1.notify_all();
            return;
        }
    };
    let mut chunk = vec![0; CHUNK];
    loop {
        if locked(shared).let_go {
            return;
        }
        let n = source.read(&mut chunk).unwrap_or(0);
        let mut state = locked(shared);
        if state.let_go {
            return;
        }
        state.bytes.extend_from_slice(&chunk[..n]);
        state.first = true;
        shared.1.notify_all();
        if n == 0 {
            state.ended = true;
        }
        if !state.due {
            state.due = true;
            let (shared, poster) = (Arc::clone(shared), Arc::clone(poster));
            let name = name.to_owned();
            // A thread per window: the reader goes on reading meanwhile.
            let armed = thread::Builder::new().spawn(move || {
                thread::sleep(WINDOW);
                let mut state = locked(&shared);
                state.due = false;
                let let_go = state.let_go;
                drop(state);
                if !let_go {
                    poster(name);
                }
            });
            if armed.is_err() {
                state.due = false;
            }
        }
        if n == 0 {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stream opened before anything had arrived, whose reader thread
    /// the test stands in for.
    fn silent() -> (Streams, Arc<Cell>) {
        let shared = Arc::<Cell>::default();
        let stream = Streams {
            poster: Some(Arc::new(|_| {})),
            active: HashMap::from([(
                STDIN.to_owned(),
                Active {
                    shared: Arc::clone(&shared),
                    identity: None,
                    kind: None,
                    shown: 0,
                },
            )]),
            holds_requests: false,
        };
        (stream, shared)
    }

    fn arrive(shared: &Cell, bytes: &[u8]) {
        locked(shared).bytes.extend_from_slice(bytes);
    }

    fn text(taken: Option<Taken>) -> Option<String> {
        taken.map(|taken| taken.text.text().to_owned())
    }

    #[test]
    fn opening_again_holds_a_cut_character_back_until_the_rest_arrives() {
        let (mut stream, shared) = silent();
        arrive(&shared, b"caf\xc3");
        assert_eq!(text(stream.open(STDIN).map(Result::unwrap)).unwrap(), "caf");
        assert_eq!(text(stream.take(STDIN)), None, "it is shown already");
        arrive(&shared, b"\xa9 au lait");
        assert_eq!(text(stream.take(STDIN)).unwrap(), "café au lait");
    }

    #[test]
    fn opening_again_after_the_end_shows_a_cut_character_too() {
        let (mut stream, shared) = silent();
        arrive(&shared, b"caf\xc3");
        locked(&shared).ended = true;
        assert_eq!(
            text(stream.open(STDIN).map(Result::unwrap)).unwrap(),
            "caf\u{fffd}"
        );
        assert_eq!(text(stream.take(STDIN)), None, "nothing is left to show");
        assert_eq!(
            text(stream.open(STDIN).map(Result::unwrap)).unwrap(),
            "caf\u{fffd}"
        );
    }

    #[test]
    fn a_session_that_streams_never_reads_standard_input_to_its_end() {
        let never_opened = Streams {
            poster: Some(Arc::new(|_| {})),
            active: HashMap::new(),
            holds_requests: false,
        };
        assert!(never_opened.read_to_end().is_none());
        assert!(silent().0.read_to_end().is_none());
    }

    #[test]
    fn standard_input_that_holds_the_requests_is_not_read() {
        let mut stream = Streams::default();
        stream.set_holds_requests();
        let error = stream.read_to_end().unwrap().err().unwrap();
        assert_eq!(error.to_string(), "standard input holds the requests");
    }

    /// A session that streams, and posts to nobody.
    fn streaming() -> Streams {
        Streams {
            poster: Some(Arc::new(|_| {})),
            ..Streams::default()
        }
    }

    /// Opens `name` and waits for all of it.
    fn all_of(streams: &mut Streams, name: &str) -> String {
        streams.open(name).unwrap().unwrap();
        while streams.is_complete(name) != Some(true) {
            thread::sleep(Duration::from_millis(5));
        }
        text(streams.open(name).map(Result::unwrap)).unwrap()
    }

    #[test]
    fn each_path_has_a_stream_of_its_own() {
        let dir = tempfile::tempdir().unwrap();
        let [one, two] = ["one", "two"].map(|name| {
            let path = dir.path().join(name);
            std::fs::write(&path, name).unwrap();
            path.to_str().unwrap().to_owned()
        });
        let mut streams = streaming();
        assert_eq!(all_of(&mut streams, &one), "one");
        assert!(!streams.is_open(&two));
        assert_eq!(streams.is_complete(&two), None);
        assert_eq!(all_of(&mut streams, &two), "two");
        assert_eq!(all_of(&mut streams, &one), "one");
        assert!(!streams.is_open(STDIN));
    }

    #[test]
    fn a_path_that_cannot_be_opened_is_an_error_and_no_stream() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("gone");
        let name = path.to_str().unwrap();
        let mut streams = streaming();
        let error = streams.open(name).unwrap().err().unwrap();
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
        assert!(!streams.is_open(name));
        std::fs::write(&path, "there now").unwrap();
        assert_eq!(all_of(&mut streams, name), "there now");
    }

    #[test]
    fn the_names_the_system_has_for_standard_input_name_it() {
        assert!(names_stdin("-"));
        for name in [
            "./-",
            "",
            "stdin",
            "/dev/fd/01",
            "/dev/fd/10",
            "/dev/stdout",
        ] {
            assert!(!names_stdin(name), "{name}");
        }
        for name in ["/dev/stdin", "/dev/fd/0", "/proc/self/fd/0", "/dev/./stdin"] {
            // Where these are absolute paths.
            assert_eq!(names_stdin(name), Path::new(name).is_absolute(), "{name}");
        }
    }

    #[test]
    fn a_pipe_known_by_a_file_descriptor_is_in_the_working_directory() {
        let here = std::env::current_dir().unwrap();
        for pipe in ["/dev/fd/63", "/proc/self/fd/63", "/proc/12/fd/63"] {
            assert_eq!(place_of(Path::new(pipe)), here.join("63"), "{pipe}");
        }
        for other in ["-", "/p/a.md", "/p/fd/63", "/dev/fd", "/proc/cpuinfo"] {
            assert_eq!(place_of(Path::new(other)), Path::new(other));
        }
    }
}
