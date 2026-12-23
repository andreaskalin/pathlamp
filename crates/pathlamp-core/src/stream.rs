//! Standard input as a document that grows while it is written.
//!
//! In a session with a change poster ([`Session::set_change_poster`]),
//! the first command that opens `-` starts a reader thread, which does
//! all the reading, and waits for the first chunk for at most one
//! debounce window (the one bounded wait at open, once per stream): the
//! chunk is what the first read finds, up to 64 KiB, or end of file. It
//! opens what has arrived, which may be nothing. The thread appends to a
//! buffer shared with the session and, once per window with arrivals,
//! posts `-` through the poster; the main loop turns that into a
//! `doc.reload`, which rebuilds the document from the whole buffer, as
//! opening `-` again after it was closed does.
//! The thread ends at end of file. Nothing joins it: it may stay
//! blocked in `read` while the process exits.
//! When standard input is a terminal no stream is started (P104): the
//! thread would take the keys typed to the viewer.
//!
//! A session without a poster reads standard input to its end in the
//! calling thread ([`Stream::read_to_end`]). Nothing outside this module
//! reads it for a document. Where it holds the session's requests
//! ([`Session::set_stdin_holds_requests`]), nothing is read.
//!
//! [`Session::set_change_poster`]: crate::Session::set_change_poster
//! [`Session::set_stdin_holds_requests`]: crate::Session::set_stdin_holds_requests

use std::io::{self, IsTerminal, Read};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use pathlamp_model::DocumentKind;
use pathlamp_text::{TextStore, complete_prefix_len};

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

/// The stream of standard input of a session, once opened.
struct Active {
    shared: Arc<Cell>,
    /// The kind found on the first non-empty text; not looked for again.
    kind: Option<DocumentKind>,
    /// How many bytes the document shows.
    shown: usize,
}

impl Active {
    /// Starts the reader thread and waits at most one window for its
    /// first read.
    fn start(poster: &Poster) -> Active {
        let shared = Arc::<Cell>::default();
        let (reader, poster) = (Arc::clone(&shared), Arc::clone(poster));
        // A failed spawn leaves an empty document.
        let _ = thread::Builder::new()
            .name("stdin".to_owned())
            .spawn(move || read_all(&reader, &poster));
        drop(
            shared
                .1
                .wait_timeout_while(locked(&shared), WINDOW, |state| !state.first),
        );
        Active {
            shared,
            kind: None,
            shown: 0,
        }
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

/// The slot of a session holding its standard input stream.
#[derive(Default)]
pub(crate) struct Stream {
    poster: Option<Poster>,
    active: Option<Active>,
    /// Standard input holds the session's requests: no document there.
    holds_requests: bool,
}

/// What the session takes of the stream.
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

impl Stream {
    pub(crate) fn set_holds_requests(&mut self) {
        self.holds_requests = true;
    }

    pub(crate) fn set_poster(&mut self, poster: Poster) {
        self.poster = Some(poster);
    }

    /// Whether a stream is open (running or ended).
    pub(crate) fn is_open(&self) -> bool {
        self.active.is_some()
    }

    /// Whether the stream has ended; `None` when none is open.
    pub(crate) fn is_complete(&self) -> Option<bool> {
        let active = self.active.as_ref()?;
        Some(locked(&active.shared).ended)
    }

    /// The text to open `-` with: everything that has arrived and can
    /// be decoded, possibly nothing, also what arrived while `-` was
    /// closed. The first call starts the stream, or is an error,
    /// starting and reading nothing, when standard input is a terminal.
    /// `None` in a session that does not stream.
    pub(crate) fn open(&mut self) -> Option<io::Result<Taken>> {
        let poster = self.poster.as_ref()?;
        if self.active.is_none() && io::stdin().is_terminal() {
            return Some(Err(io::Error::other("standard input is a terminal")));
        }
        Some(Ok(self
            .active
            .get_or_insert_with(|| Active::start(poster))
            .show()))
    }

    /// Whether standard input is read as it arrives: a poster is set.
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

    /// Records the kind found on the first non-empty text.
    pub(crate) fn set_kind(&mut self, kind: DocumentKind) {
        if let Some(active) = &mut self.active {
            active.kind.get_or_insert(kind);
        }
    }

    /// The text of everything that has arrived and can be decoded, when
    /// that is more than the document shows; `None` when it is not.
    pub(crate) fn take(&mut self) -> Option<Taken> {
        let active = self.active.as_mut()?;
        let ready = locked(&active.shared).ready();
        (ready != active.shown).then(|| active.show())
    }
}

/// The reader thread: reads to the end of the stream, appending to the
/// shared buffer, and arms a post for each window with arrivals.
fn read_all(shared: &Arc<Cell>, poster: &Poster) {
    let mut chunk = vec![0; CHUNK];
    loop {
        let n = io::stdin().lock().read(&mut chunk).unwrap_or(0);
        let mut state = locked(shared);
        state.bytes.extend_from_slice(&chunk[..n]);
        state.first = true;
        shared.1.notify_all();
        if n == 0 {
            state.ended = true;
        }
        if !state.due {
            state.due = true;
            let (shared, poster) = (Arc::clone(shared), Arc::clone(poster));
            // A thread per window: the reader goes on reading meanwhile.
            let armed = thread::Builder::new().spawn(move || {
                thread::sleep(WINDOW);
                locked(&shared).due = false;
                poster("-".to_owned());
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
    fn silent() -> (Stream, Arc<Cell>) {
        let shared = Arc::<Cell>::default();
        let stream = Stream {
            poster: Some(Arc::new(|_| {})),
            active: Some(Active {
                shared: Arc::clone(&shared),
                kind: None,
                shown: 0,
            }),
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
        assert_eq!(text(stream.open().map(Result::unwrap)).unwrap(), "caf");
        assert_eq!(text(stream.take()), None, "it is shown already");
        arrive(&shared, b"\xa9 au lait");
        assert_eq!(text(stream.take()).unwrap(), "café au lait");
    }

    #[test]
    fn opening_again_after_the_end_shows_a_cut_character_too() {
        let (mut stream, shared) = silent();
        arrive(&shared, b"caf\xc3");
        locked(&shared).ended = true;
        assert_eq!(
            text(stream.open().map(Result::unwrap)).unwrap(),
            "caf\u{fffd}"
        );
        assert_eq!(text(stream.take()), None, "nothing is left to show");
        assert_eq!(
            text(stream.open().map(Result::unwrap)).unwrap(),
            "caf\u{fffd}"
        );
    }

    #[test]
    fn a_session_that_streams_never_reads_standard_input_to_its_end() {
        let never_opened = Stream {
            poster: Some(Arc::new(|_| {})),
            active: None,
            holds_requests: false,
        };
        assert!(never_opened.read_to_end().is_none());
        assert!(silent().0.read_to_end().is_none());
    }

    #[test]
    fn standard_input_that_holds_the_requests_is_not_read() {
        let mut stream = Stream::default();
        stream.set_holds_requests();
        let error = stream.read_to_end().unwrap().err().unwrap();
        assert_eq!(error.to_string(), "standard input holds the requests");
    }
}
