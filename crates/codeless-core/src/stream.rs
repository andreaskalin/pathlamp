//! Standard input as a document that grows while it is written.
//!
//! In a session with a change poster ([`Session::set_change_poster`]),
//! `doc.open path=-` reads what is available now, one first chunk, and
//! hands the rest of the stream to a reader thread. The thread only
//! reads and appends to a buffer shared with the session; when bytes
//! have arrived it posts `-` through the poster once per debounce
//! window, and the main loop turns that into a `doc.reload`, which
//! rebuilds the document from the whole buffer. The thread ends at end
//! of file. Nothing joins it: it may stay blocked in `read` while the
//! process exits.
//!
//! [`Session::set_change_poster`]: crate::Session::set_change_poster

use std::io::{self, Read};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use codeless_model::DocumentKind;
use codeless_text::{TextStore, complete_prefix_len};

/// What is called with the path of a changed document.
pub(crate) type Poster = Arc<dyn Fn(String) + Send + Sync>;

/// The first chunk of a stream, at most.
const FIRST_CHUNK: usize = 64 * 1024;

/// The size of one read of the reader thread.
const CHUNK: usize = 64 * 1024;

/// The window within which arrivals make one post: reload's.
const WINDOW: Duration = Duration::from_millis(100);

/// What the reader thread and the session share.
#[derive(Default)]
struct Shared {
    /// Everything that has arrived, from the first byte.
    bytes: Vec<u8>,
    /// A post is due: set by the first arrival of a window, cleared
    /// when the post is made.
    due: bool,
    /// The stream has ended.
    ended: bool,
}

/// The stream of standard input of a session, once opened.
struct Active {
    shared: Arc<Mutex<Shared>>,
    /// The kind found on the first chunk; not looked for again.
    kind: DocumentKind,
    /// How many bytes the document shows.
    shown: usize,
}

/// The slot of a session holding its standard input stream.
#[derive(Default)]
pub(crate) struct Stream {
    poster: Option<Poster>,
    active: Option<Active>,
}

/// What the session takes of the stream.
pub(crate) struct Taken {
    pub(crate) text: TextStore,
    pub(crate) kind: DocumentKind,
}

fn locked(shared: &Mutex<Shared>) -> MutexGuard<'_, Shared> {
    shared
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl Stream {
    pub(crate) fn set_poster(&mut self, poster: Poster) {
        self.poster = Some(poster);
    }

    /// Whether `doc.open path=-` should stream: a poster is set and no
    /// stream was started before.
    pub(crate) fn should_start(&self) -> bool {
        self.poster.is_some() && self.active.is_none()
    }

    /// Whether a stream is open (running or ended).
    pub(crate) fn is_open(&self) -> bool {
        self.active.is_some()
    }

    /// Reads the first chunk of standard input and starts the reader
    /// thread for the rest. Returns the text of the chunk.
    pub(crate) fn start(&mut self) -> io::Result<TextStore> {
        let poster = self
            .poster
            .clone()
            .expect("start is called when should_start says so");
        let mut first = vec![0; FIRST_CHUNK];
        let mut total = 0;
        loop {
            let wanted = FIRST_CHUNK - total;
            let n = io::stdin().lock().read(&mut first[total..])?;
            total += n;
            // End of file, a short read (nothing more is there now), or
            // the whole chunk.
            if n < wanted || total == FIRST_CHUNK {
                break;
            }
        }
        first.truncate(total);
        let shared = Arc::new(Mutex::new(Shared {
            bytes: first,
            ..Shared::default()
        }));
        let reader = Arc::clone(&shared);
        // A failed spawn leaves the document as the first chunk.
        let _ = thread::Builder::new()
            .name("stdin".to_owned())
            .spawn(move || read_rest(&reader, &poster));
        let (ready, text) = {
            let state = locked(&shared);
            let ready = complete_prefix_len(&state.bytes);
            (ready, TextStore::from_bytes(&state.bytes[..ready]))
        };
        self.active = Some(Active {
            shared,
            kind: DocumentKind::Text,
            shown: ready,
        });
        Ok(text)
    }

    /// Records the kind found on the first chunk.
    pub(crate) fn set_kind(&mut self, kind: DocumentKind) {
        if let Some(active) = &mut self.active {
            active.kind = kind;
        }
    }

    /// The text of everything that has arrived and can be decoded, when
    /// that is more than the document shows; `None` when it is not. At
    /// the end of the stream an incomplete tail is decoded as it is.
    pub(crate) fn take(&mut self) -> Option<Taken> {
        let active = self.active.as_mut()?;
        let state = locked(&active.shared);
        let ready = if state.ended {
            state.bytes.len()
        } else {
            complete_prefix_len(&state.bytes)
        };
        if ready == active.shown {
            return None;
        }
        let text = TextStore::from_bytes(&state.bytes[..ready]);
        active.shown = ready;
        Some(Taken {
            text,
            kind: active.kind,
        })
    }

    /// The text shown now, for opening `-` again while the stream is open.
    pub(crate) fn shown(&self) -> Option<Taken> {
        let active = self.active.as_ref()?;
        let state = locked(&active.shared);
        Some(Taken {
            text: TextStore::from_bytes(&state.bytes[..active.shown]),
            kind: active.kind,
        })
    }
}

/// The reader thread: reads to the end of the stream, appending to the
/// shared buffer, and arms a post for each window with arrivals.
fn read_rest(shared: &Arc<Mutex<Shared>>, poster: &Poster) {
    let mut chunk = vec![0; CHUNK];
    loop {
        let n = io::stdin().lock().read(&mut chunk).unwrap_or(0);
        let mut state = locked(shared);
        state.bytes.extend_from_slice(&chunk[..n]);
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
