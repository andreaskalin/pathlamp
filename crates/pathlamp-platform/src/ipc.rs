//! The local IPC endpoint: a Unix stream socket, with its own
//! [`Listener`] and [`Stream`] types so that callers need no `cfg`.
//!
//! A bound socket has mode 0600. Its path is checked against the
//! platform's `sun_path` limit before binding and never truncated.
//!
//! Starters exclude each other through an advisory `flock(2)` on
//! `.lock` in the socket's directory, one file shared by every socket
//! there, created with mode 0600 and never removed. It is held while
//! an existing socket file is probed, a stale one removed and the new
//! one bound, so that of two starters from one stale socket exactly one
//! binds; while a listener's file is renamed ([`Endpoint::rename`]),
//! checked against the sockets at the new path as a bind checks it; and
//! while a dropped listener removes its file, under its current name. A
//! listener knows its file by device and inode, which a rename keeps,
//! and never removes a file that is not that one.
//!
//! Each listener also holds an exclusive `flock(2)` on a lock file of
//! its own beside its socket, `NAME.lock` for `NAME.sock` (mode 0600),
//! taken before it binds and held while the socket lives (a lister,
//! which takes no directory lock, may hold the new lock file shared for
//! a moment: the binder tries again for up to a quarter of a second,
//! then gives up as for a live socket). The lock file
//! moves with a rename and is removed with the socket, both under the
//! directory's lock, and is known by device and inode as the socket is.
//! Whether an existing socket file is live is told by [`live`]: its
//! lock file held is live, whatever a connect says (on macOS and the
//! BSDs a suspended session with a full queue refuses connections);
//! its lock file free is stale. A socket file without a lock file (of
//! an older pathlamp) is probed with a non-blocking connect
//! ([`listening`]), so that a listener that does not accept never holds
//! the lock up: only a refused connection makes it stale, and a probe
//! that fails for another reason is returned and leaves the file alone.
//!
//! On a filesystem without `flock` support (the call fails with
//! `ENOLCK`, `EOPNOTSUPP` or `ENOSYS`) nothing is locked: starters are
//! not excluded, a lock file is created but tells nothing, and an
//! existing socket file is judged by the connect probe alone, as before
//! there were locks.
//!
//! A listener wakes its own `accept` through a [`Waker`], never through
//! its path, which another socket may have taken: on Unix a self-pipe,
//! close-on-exec, whose read end `accept` polls together with the
//! listening socket. The listening socket is non-blocking; the streams
//! `accept` returns are blocking.
//!
//! On Windows the endpoint is a named pipe, `\\.\pipe\NAME`, and
//! none of the files and locks above exist. The pipe's security
//! descriptor allows the current user, and nobody else, to connect (as
//! mode 0600 does), and remote clients are refused. The first instance
//! is created as the first of its name, so a pipe someone else made
//! first is [`io::ErrorKind::AddrInUse`], never joined; while the
//! listener lives, a new instance replaces each one a client connects
//! to. The pipe is in message mode, overlapped: a named pipe has no
//! half-close, so [`Stream::shutdown_write`] writes an empty message,
//! which the peer's read returns as end of file, and
//! [`Stream::shutdown_read`] ends a waiting read and every later one.
//! Clones of a stream share one handle. A pipe cannot be renamed, so
//! [`Endpoint::rename`] binds the new name first, as a first instance
//! with the same descriptor (a name already served is
//! [`io::ErrorKind::AddrInUse`], and the old name stays), then closes
//! the old name's waiting instance and makes `accept` wait on the new
//! name's from then on; a client connected to the old name before the
//! rename stays connected, as its instance belongs to no name once
//! connected. A pipe is gone with its last handle: a dropped
//! listener closes its instances, and [`Endpoint::remove`] does
//! nothing.

use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

#[cfg_attr(not(windows), allow(dead_code))]
mod names;

/// The longest socket path, in bytes: one less than the size of
/// `sun_path`, which also holds the terminating NUL (107 on Linux, 103
/// on macOS).
pub fn max_path_len() -> usize {
    imp::MAX_PATH_LEN
}

/// Whether someone listens at the socket file `path`, asked without
/// blocking: a connection made, or one that would have to wait (the
/// listener's accept queue is full, as for a suspended session), is
/// `true`; a connection refused, or no file, is `false` (stale); any
/// other failure is returned. Never waits for the listener.
///
/// On Linux a full queue makes a non-blocking connect fail with
/// `EAGAIN`, so it is told apart from a socket nobody listens at. On
/// macOS and the BSDs a full queue refuses the connection like a stale
/// socket does, and there is no telling them apart from a connect: a
/// session whose queue is full counts as stale there. [`live`] tells
/// them apart by the session's lock file.
pub fn listening(path: &Path) -> io::Result<bool> {
    imp::listening(path)
}

/// Whether the socket file `path` belongs to a live listener, asked
/// without blocking: its lock file (`NAME.lock` beside `NAME.sock`)
/// held by someone is `true` and free is `false`, whatever a connect
/// says; without a lock file, as [`listening`] says. A file at the lock
/// file's path that is not a regular file (a FIFO, a socket, a
/// directory) is no lock file, and is never waited on. Any failure to
/// tell is returned.
pub fn live(path: &Path) -> io::Result<bool> {
    imp::live(path)
}

/// The paths in the runtime directory `dir` where sockets may be: on
/// Unix every entry of the directory; on Windows, where `dir` is a
/// prefix of pipe names (`\\.\pipe\PREFIX`), every pipe named
/// `PREFIX\NAME`, as `dir` joined with `NAME`. An entry that cannot be
/// read is left out.
pub fn list(dir: &Path) -> io::Result<Vec<PathBuf>> {
    imp::list(dir)
}

/// A listening socket. Dropping it removes its socket file, unless the
/// file has been replaced by another one since.
pub struct Listener {
    inner: imp::Listener,
}

impl Listener {
    /// Binds a socket at `path`, with mode 0600.
    ///
    /// Binding holds the lock on `.lock` in the directory of `path`
    /// (see the module documentation), and takes the lock file of its
    /// own beside the socket before binding. An existing socket file is
    /// judged by [`live`]: when it is stale it is replaced, with its
    /// lock file; when it is live, the error is
    /// [`io::ErrorKind::AddrInUse`] and the files are left alone, as
    /// they are when the judgement fails, whose error is returned.
    /// A path longer than [`max_path_len`] is an
    /// [`io::ErrorKind::InvalidInput`] error naming the path; any other
    /// file at `path` an [`io::ErrorKind::AlreadyExists`] one.
    pub fn bind(path: &Path) -> io::Result<Listener> {
        let len = path.as_os_str().len();
        if len > max_path_len() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!(
                    "socket path {} is {len} bytes, longer than the limit of {}",
                    path.display(),
                    max_path_len()
                ),
            ));
        }
        imp::Listener::bind(path).map(|inner| Listener { inner })
    }

    /// Binds a socket at the first of `paths` that is free, as
    /// [`Listener::bind`] binds one, holding the lock of their directory
    /// (that of the first path) across them all, so that two starters
    /// given the same paths bind different ones. A path that is longer
    /// than [`max_path_len`], or where someone listens, or where a file
    /// that is not a socket is, is passed over; a stale socket is
    /// replaced. When none is free the error is of kind
    /// [`io::ErrorKind::AddrInUse`]; any other failure is returned at
    /// once.
    pub fn bind_first(paths: &[PathBuf]) -> io::Result<Listener> {
        imp::Listener::bind_first(paths).map(|inner| Listener { inner })
    }

    /// The path the socket is bound at now.
    pub fn path(&self) -> PathBuf {
        self.inner.endpoint().path()
    }

    /// A handle on the socket file and its lock file, to rename or
    /// remove them from any thread.
    pub fn endpoint(&self) -> Endpoint {
        Endpoint(self.inner.endpoint())
    }

    /// Blocks until a client connects, or until a [`Waker`] of this
    /// listener wakes it: then the error is of kind
    /// [`io::ErrorKind::Interrupted`]. The stream returned is blocking.
    pub fn accept(&self) -> io::Result<Stream> {
        self.inner.accept().map(Stream)
    }

    /// A handle that wakes a blocked [`Listener::accept`].
    pub fn waker(&self) -> Waker {
        Waker(self.inner.waker())
    }
}

/// Wakes the `accept` of the listener it came from, from any thread.
#[derive(Clone)]
pub struct Waker(imp::Waker);

impl Waker {
    /// Makes one `accept` return an [`io::ErrorKind::Interrupted`] error.
    pub fn wake(&self) {
        self.0.wake();
    }
}

/// The socket file of a [`Listener`], with its lock file: where it is,
/// and the means to rename it while the listener accepts, or to remove
/// it. Cloned freely; every clone speaks of the same file.
#[derive(Clone)]
pub struct Endpoint(imp::Endpoint);

impl Endpoint {
    /// The path of the socket file now.
    pub fn path(&self) -> PathBuf {
        self.0.path()
    }

    /// Renames the socket file to `to`, and its lock file with it,
    /// under the lock of its directory: the listener goes on accepting,
    /// connections stay open, and a client connecting to `to` reaches
    /// it. `to` is the current path:
    /// nothing changes. Someone listening at `to` is an
    /// [`io::ErrorKind::AddrInUse`] error, a file there that is not a
    /// socket an [`io::ErrorKind::AlreadyExists`] one, and a path longer
    /// than [`max_path_len`] an [`io::ErrorKind::InvalidInput`] one;
    /// each leaves the files alone. A stale socket at `to` is replaced,
    /// with its lock file.
    /// The file at the current path not being this listener's (removed,
    /// or replaced) is an [`io::ErrorKind::NotFound`] error.
    ///
    /// On Windows the pipe of the new name is made first and that of the
    /// old one closed (see the module documentation); a name already
    /// served is [`io::ErrorKind::AddrInUse`], and a dropped listener
    /// [`io::ErrorKind::NotFound`].
    pub fn rename(&self, to: &Path) -> io::Result<()> {
        let len = to.as_os_str().len();
        if len > max_path_len() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!(
                    "socket path {} is {len} bytes, longer than the limit of {}",
                    to.display(),
                    max_path_len()
                ),
            ));
        }
        self.0.rename(to)
    }

    /// Removes the socket file, under the lock of its directory, when
    /// the file at the current path is still this listener's; and its
    /// lock file when that is still this listener's, releasing the lock.
    pub fn remove(&self) {
        self.0.remove();
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.inner.endpoint().remove();
    }
}

/// What a client found out about the user serving a connection.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ServerCheck {
    Ours,
    Other,
    Unknown,
}

#[cfg_attr(not(windows), allow(dead_code))]
impl ServerCheck {
    /// Why the client refuses the server, or `None` when it is ours.
    pub(crate) fn refusal(&self) -> Option<&'static str> {
        match self {
            ServerCheck::Ours => None,
            ServerCheck::Other => Some("the pipe is served by another user"),
            ServerCheck::Unknown => Some(
                "could not tell which user serves the pipe (an elevated server \
                 cannot be checked by a client that is not elevated)",
            ),
        }
    }
}

/// Whether the user of the process serving a connection is the one
/// running this client: `server_sid` is the server's user SID as text
/// (`None` when the server process or its token could not be asked),
/// `own_sid` the client's own. Only the Windows client asks: on Unix
/// the socket's directory already keeps other users out.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn server_check(server_sid: Option<&str>, own_sid: &str) -> ServerCheck {
    match server_sid {
        Some(sid) if sid == own_sid => ServerCheck::Ours,
        Some(_) => ServerCheck::Other,
        None => ServerCheck::Unknown,
    }
}

/// One connection, either end.
pub struct Stream(imp::Stream);

impl Stream {
    /// Connects to the socket at `path`.
    pub fn connect(path: &Path) -> io::Result<Stream> {
        imp::Stream::connect(path).map(Stream)
    }

    /// A second handle on the same connection, for reading on one and
    /// writing on the other.
    pub fn try_clone(&self) -> io::Result<Stream> {
        self.0.try_clone().map(Stream)
    }

    /// Ends reading: a read on any handle of this connection returns
    /// end of file once what was already received is read.
    pub fn shutdown_read(&self) -> io::Result<()> {
        self.0.shutdown_read()
    }

    /// Ends writing: the peer reads end of file once it has read
    /// everything written so far.
    pub fn shutdown_write(&self) -> io::Result<()> {
        self.0.shutdown_write()
    }
}

impl Read for Stream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.0.read(buf)
    }
}

impl Write for Stream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

#[cfg(unix)]
mod imp {
    use std::fs::{self, File, OpenOptions};
    use std::io::{self, PipeReader, PipeWriter, Read, Write};
    use std::net::Shutdown;
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::{FileTypeExt, MetadataExt, OpenOptionsExt, PermissionsExt};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    pub const MAX_PATH_LEN: usize = {
        // SAFETY: sockaddr_un is plain data; all zeroes is a valid value.
        let address: libc::sockaddr_un = unsafe { std::mem::zeroed() };
        address.sun_path.len() - 1
    };

    pub struct Listener {
        listener: UnixListener,
        endpoint: Endpoint,
        /// The read end of the self-pipe its [`Waker`] writes to.
        woken: PipeReader,
        waker: Waker,
    }

    /// Sets `O_NONBLOCK` on a descriptor.
    fn set_nonblocking(fd: &impl AsRawFd) -> io::Result<()> {
        let fd = fd.as_raw_fd();
        // SAFETY: fcntl on a descriptor the caller owns and keeps open.
        let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
        // SAFETY: as above.
        if flags < 0 || unsafe { libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) } < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    fn identity(metadata: &fs::Metadata) -> (u64, u64) {
        (metadata.dev(), metadata.ino())
    }

    /// Takes or releases an advisory lock on a file, as `flock(2)` with
    /// the operation given: the system's [`flock`], or in tests one that
    /// fails as a filesystem without `flock` does.
    type Flock = fn(&File, libc::c_int) -> io::Result<()>;

    /// Whether a failed open of a lock file means that there is no lock
    /// file to read: a missing one, or a socket there (`ENXIO` on Linux,
    /// `EOPNOTSUPP` on macOS).
    fn open_means_no_lock_file(error: &io::Error) -> bool {
        error.kind() == io::ErrorKind::NotFound
            || error
                .raw_os_error()
                .is_some_and(|code| code == libc::ENXIO || code == libc::EOPNOTSUPP)
    }

    /// Whether a failed `flock` means that the filesystem has no
    /// `flock` support.
    fn flock_unsupported(error: &io::Error) -> bool {
        error.raw_os_error().is_some_and(|code| {
            [libc::ENOLCK, libc::EOPNOTSUPP, libc::ENOTSUP, libc::ENOSYS].contains(&code)
        })
    }

    /// `flock(2)` on `file`, tried again when a signal interrupts it.
    fn flock(file: &File, operation: libc::c_int) -> io::Result<()> {
        loop {
            // SAFETY: flock on a descriptor `file` owns and keeps open.
            if unsafe { libc::flock(file.as_raw_fd(), operation) } == 0 {
                return Ok(());
            }
            let error = io::Error::last_os_error();
            if error.kind() != io::ErrorKind::Interrupted {
                return Err(error);
            }
        }
    }

    /// The lock on `.lock` in the directory of a socket, held until
    /// dropped.
    struct DirLock(File);

    impl Drop for DirLock {
        fn drop(&mut self) {
            // SAFETY: flock on a descriptor `self.0` owns. Closing the
            // file would release the lock too; this says so.
            unsafe { libc::flock(self.0.as_raw_fd(), libc::LOCK_UN) };
        }
    }

    impl DirLock {
        fn take(socket: &Path, flock: Flock) -> io::Result<DirLock> {
            let dir = match socket.parent() {
                Some(dir) if !dir.as_os_str().is_empty() => dir,
                _ => Path::new("."),
            };
            let file = OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .truncate(false)
                .mode(0o600)
                .open(dir.join(".lock"))?;
            match flock(&file, libc::LOCK_EX) {
                // Without flock support starters are not excluded.
                Err(error) if !flock_unsupported(&error) => Err(error),
                _ => Ok(DirLock(file)),
            }
        }
    }

    pub fn listening(path: &Path) -> io::Result<bool> {
        let bytes = path.as_os_str().as_bytes();
        // SAFETY: sockaddr_un is plain data; all zeroes is a valid value.
        let mut address: libc::sockaddr_un = unsafe { std::mem::zeroed() };
        if bytes.len() >= address.sun_path.len() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("socket path {} is too long", path.display()),
            ));
        }
        address.sun_family = libc::AF_UNIX as libc::sa_family_t;
        for (to, from) in address.sun_path.iter_mut().zip(bytes) {
            *to = *from as libc::c_char;
        }
        // SAFETY: socket(2) with constant arguments; the result is checked
        // and then owned.
        let socket = unsafe {
            let fd = libc::socket(libc::AF_UNIX, libc::SOCK_STREAM, 0);
            if fd < 0 {
                return Err(io::Error::last_os_error());
            }
            OwnedFd::from_raw_fd(fd)
        };
        // SAFETY: fcntl on a descriptor `socket` owns.
        unsafe { libc::fcntl(socket.as_raw_fd(), libc::F_SETFD, libc::FD_CLOEXEC) };
        set_nonblocking(&socket)?;
        let len = std::mem::size_of::<libc::sockaddr_un>() as libc::socklen_t;
        // SAFETY: connect on a descriptor `socket` owns, with an address of
        // the length given.
        let connected =
            unsafe { libc::connect(socket.as_raw_fd(), (&raw const address).cast(), len) };
        if connected == 0 {
            return Ok(true);
        }
        let error = io::Error::last_os_error();
        match error.raw_os_error() {
            // Would wait for the listener: someone listens.
            Some(libc::EAGAIN | libc::EINPROGRESS | libc::EINTR) => Ok(true),
            _ if probe_means_stale(error.kind()) => Ok(false),
            _ => Err(error),
        }
    }

    /// The lock file of the socket at `socket`: `NAME.lock` beside
    /// `NAME.sock`; beside a socket whose name does not end in `.sock`
    /// (or is just `.sock`), the socket's name with `.lock` added.
    fn lock_path(socket: &Path) -> PathBuf {
        let name = socket.file_name().map_or(&[][..], |n| n.as_bytes());
        let stem = match name.strip_suffix(b".sock") {
            Some(stem) if !stem.is_empty() => stem,
            _ => name,
        };
        let mut lock = stem.to_vec();
        lock.extend_from_slice(b".lock");
        socket.with_file_name(std::ffi::OsStr::from_bytes(&lock))
    }

    /// The state of a socket's lock file.
    #[derive(PartialEq)]
    enum Lock {
        /// No lock file: a socket of an older pathlamp. Something there
        /// that is not a regular file is no lock file either.
        Absent,
        /// Nobody holds it: its listener is gone.
        Free,
        /// Its listener lives.
        Held,
    }

    /// The state of the lock file at `path`, asked without blocking: a
    /// shared lock is tried and released at once. It is opened without
    /// blocking (a FIFO would wait for a writer) and without following
    /// a link; a socket there (which cannot be opened: `ENXIO` on Linux,
    /// `EOPNOTSUPP` on macOS) or any other file
    /// that is not a regular one is [`Lock::Absent`]. Opening it or
    /// locking it failing otherwise is returned.
    fn lock_state(path: &Path, flock: Flock) -> io::Result<Lock> {
        let file = match OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(path)
        {
            Ok(file) => file,
            Err(error) if open_means_no_lock_file(&error) => return Ok(Lock::Absent),
            Err(error) => return Err(error),
        };
        if !file.metadata()?.is_file() {
            return Ok(Lock::Absent);
        }
        // Closing the file, at the end of this function, releases the
        // lock taken here.
        match flock(&file, libc::LOCK_SH | libc::LOCK_NB) {
            Ok(()) => Ok(Lock::Free),
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => Ok(Lock::Held),
            // Without flock support a lock file tells nothing.
            Err(error) if flock_unsupported(&error) => Ok(Lock::Absent),
            Err(error) => Err(error),
        }
    }

    pub fn live(path: &Path) -> io::Result<bool> {
        live_with(path, flock)
    }

    fn live_with(path: &Path, flock: Flock) -> io::Result<bool> {
        match lock_state(&lock_path(path), flock)? {
            Lock::Held => Ok(true),
            Lock::Free => Ok(false),
            Lock::Absent => listening(path),
        }
    }

    /// Removes the file at `path`; one that is not there is no error.
    fn remove_if_there(path: &Path) -> io::Result<()> {
        match fs::remove_file(path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }

    /// Makes `path` free for a socket, under the directory's lock: an
    /// existing socket that is stale ([`live`]) is removed, and its lock
    /// file with it, as is a lock file without a socket (whose listener,
    /// if it lives, lost its socket file and leaves the lock file it no
    /// longer finds as its own). A live socket is
    /// [`io::ErrorKind::AddrInUse`], a file that is not a socket
    /// [`io::ErrorKind::AlreadyExists`], a judgement that fails that
    /// error; each leaves the files alone.
    fn clear(path: &Path, flock: Flock) -> io::Result<()> {
        let lock = lock_path(path);
        let Ok(metadata) = fs::symlink_metadata(path) else {
            return remove_if_there(&lock);
        };
        if !metadata.file_type().is_socket() {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                format!("{} exists and is not a socket", path.display()),
            ));
        }
        if live_with(path, flock)? {
            return Err(io::Error::new(
                io::ErrorKind::AddrInUse,
                format!("a server already listens at {}", path.display()),
            ));
        }
        remove_if_there(path)?;
        remove_if_there(&lock)
    }

    /// Creates the lock file at `path`, mode 0600, and takes an
    /// exclusive lock on it, without blocking (it is opened without
    /// blocking too, and a file there that is not a regular one is an
    /// [`io::ErrorKind::AlreadyExists`] error). The caller holds the
    /// directory's lock and has cleared the path ([`clear`]), so the file
    /// is new, and whoever holds a lock on it is a lister ([`live`])
    /// that opened it and holds a shared lock for a moment: while
    /// `again` says so, the lock is tried again. Someone holding it
    /// still is [`io::ErrorKind::AddrInUse`].
    fn take_lock(path: &Path, flock: Flock, again: &mut dyn FnMut() -> bool) -> io::Result<File> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(path)?;
        if !file.metadata()?.is_file() {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                format!("{} exists and is not a regular file", path.display()),
            ));
        }
        loop {
            match flock(&file, libc::LOCK_EX | libc::LOCK_NB) {
                Ok(()) => return Ok(file),
                // Without flock support the lock file is kept unlocked,
                // and the socket is judged by a connect.
                Err(error) if flock_unsupported(&error) => return Ok(file),
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                    if !again() {
                        return Err(io::Error::new(
                            io::ErrorKind::AddrInUse,
                            format!("{} is held by another server", path.display()),
                        ));
                    }
                }
                Err(error) => return Err(error),
            }
        }
    }

    /// How long a binder tries again to lock the lock file it has just
    /// created while someone holds a lock on it.
    const RETRY_FOR: Duration = Duration::from_millis(250);

    /// Whether to try again, for `period` from the first call on.
    fn retrying(period: Duration) -> impl FnMut() -> bool {
        let mut until = None;
        move || {
            let now = Instant::now();
            if now >= *until.get_or_insert(now + period) {
                return false;
            }
            std::thread::sleep(Duration::from_millis(1));
            true
        }
    }

    impl Listener {
        pub fn bind(path: &Path) -> io::Result<Listener> {
            Listener::bind_with(path, flock)
        }

        /// Binds at `path`, taking every lock with `flock`.
        fn bind_with(path: &Path, flock: Flock) -> io::Result<Listener> {
            let _lock = DirLock::take(path, flock)?;
            clear(path, flock)?;
            Listener::bind_cleared(path, flock)
        }

        pub fn bind_first(paths: &[PathBuf]) -> io::Result<Listener> {
            let none_free = || io::Error::new(io::ErrorKind::AddrInUse, "every name is taken");
            let Some(first) = paths.first() else {
                return Err(none_free());
            };
            let _lock = DirLock::take(first, flock)?;
            for path in paths {
                if path.as_os_str().len() > MAX_PATH_LEN {
                    continue;
                }
                match clear(path, flock) {
                    Ok(()) => return Listener::bind_cleared(path, flock),
                    Err(error)
                        if matches!(
                            error.kind(),
                            io::ErrorKind::AddrInUse | io::ErrorKind::AlreadyExists
                        ) => {}
                    Err(error) => return Err(error),
                }
            }
            Err(none_free())
        }

        /// Takes the lock file of `path`, then binds there; [`clear`]
        /// has made `path` free and the caller holds the directory's
        /// lock. On failure the lock file taken is removed again.
        fn bind_cleared(path: &Path, flock: Flock) -> io::Result<Listener> {
            let lock_at = lock_path(path);
            let lock = take_lock(&lock_at, flock, &mut retrying(RETRY_FOR))?;
            let bound = Listener::bind_locked(path, lock);
            if bound.is_err() {
                let _ = fs::remove_file(&lock_at);
            }
            bound
        }

        /// Binds at `path`, holding `lock`, its lock file.
        fn bind_locked(path: &Path, lock: File) -> io::Result<Listener> {
            let lock_file = identity(&lock.metadata()?);
            let listener = UnixListener::bind(path)?;
            fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
            let file = identity(&fs::symlink_metadata(path)?);
            listener.set_nonblocking(true)?;
            let (woken, wake) = io::pipe()?;
            set_nonblocking(&woken)?;
            set_nonblocking(&wake)?;
            Ok(Listener {
                listener,
                endpoint: Endpoint(Arc::new(Shared {
                    state: Mutex::new(State {
                        path: path.to_owned(),
                        lock: Some(lock),
                    }),
                    file,
                    lock_file,
                })),
                woken,
                waker: Waker(Arc::new(wake)),
            })
        }

        pub fn endpoint(&self) -> Endpoint {
            self.endpoint.clone()
        }

        pub fn accept(&self) -> io::Result<Stream> {
            loop {
                let mut fds =
                    [self.listener.as_raw_fd(), self.woken.as_raw_fd()].map(|fd| libc::pollfd {
                        fd,
                        events: libc::POLLIN,
                        revents: 0,
                    });
                // SAFETY: poll on two descriptors `self` owns, through an
                // array of exactly the length passed.
                if unsafe { libc::poll(fds.as_mut_ptr(), 2, -1) } < 0 {
                    let error = io::Error::last_os_error();
                    if error.kind() == io::ErrorKind::Interrupted {
                        continue;
                    }
                    return Err(error);
                }
                if fds[1].revents != 0 {
                    self.drain();
                    return Err(io::Error::new(
                        io::ErrorKind::Interrupted,
                        "accept was woken",
                    ));
                }
                if fds[0].revents == 0 {
                    continue;
                }
                match self.listener.accept() {
                    Ok((stream, _)) => {
                        // An accepted socket inherits the listener's
                        // O_NONBLOCK on macOS and the BSDs, not on Linux.
                        stream.set_nonblocking(false)?;
                        return Ok(Stream(stream));
                    }
                    // The pending connection went away after the poll.
                    Err(error) if error.kind() == io::ErrorKind::WouldBlock => {}
                    Err(error) => return Err(error),
                }
            }
        }

        /// Empties the self-pipe, so that the next `accept` waits again.
        fn drain(&self) {
            let mut buf = [0; 64];
            while matches!((&self.woken).read(&mut buf), Ok(n) if n > 0) {}
        }

        pub fn waker(&self) -> Waker {
            self.waker.clone()
        }
    }

    /// The socket file of a listener and its lock file, shared by its
    /// [`Endpoint`]s.
    struct Shared {
        state: Mutex<State>,
        /// Device and inode of the socket file the listener created,
        /// which a rename keeps.
        file: (u64, u64),
        /// Device and inode of its lock file, which a rename keeps.
        lock_file: (u64, u64),
    }

    struct State {
        /// Where the socket file is now; changed by a rename. Its lock
        /// file is beside it ([`lock_path`]).
        path: PathBuf,
        /// The lock file, locked; `None` once removed, which released
        /// the lock.
        lock: Option<File>,
    }

    #[derive(Clone)]
    pub struct Endpoint(Arc<Shared>);

    impl Endpoint {
        fn current(&self) -> std::sync::MutexGuard<'_, State> {
            self.0.state.lock().unwrap_or_else(|e| e.into_inner())
        }

        fn is_ours(&self, path: &Path) -> bool {
            fs::symlink_metadata(path).is_ok_and(|m| identity(&m) == self.0.file)
        }

        fn is_our_lock(&self, path: &Path) -> bool {
            fs::symlink_metadata(path).is_ok_and(|m| identity(&m) == self.0.lock_file)
        }

        pub fn path(&self) -> PathBuf {
            self.current().path.clone()
        }

        pub fn rename(&self, to: &Path) -> io::Result<()> {
            // The lock of the directory starters of `to` take; the
            // directory lock is always taken before the path's mutex.
            let _lock = DirLock::take(to, flock)?;
            let mut state = self.current();
            if state.path == to {
                return Ok(());
            }
            if !self.is_ours(&state.path) {
                return Err(io::Error::new(
                    io::ErrorKind::NotFound,
                    format!(
                        "{} is no longer this session's socket",
                        state.path.display()
                    ),
                ));
            }
            clear(to, flock)?;
            let (lock_from, lock_to) = (lock_path(&state.path), lock_path(to));
            // A lock file that is no longer ours (removed by hand) is not
            // moved; the socket moves without it.
            if self.is_our_lock(&lock_from) {
                fs::rename(&lock_from, &lock_to)?;
            }
            if let Err(error) = fs::rename(&state.path, to) {
                if self.is_our_lock(&lock_to) {
                    let _ = fs::rename(&lock_to, &lock_from);
                }
                return Err(error);
            }
            state.path = to.to_owned();
            Ok(())
        }

        pub fn remove(&self) {
            let at = self.path();
            // Without the lock (its directory gone, say) the check is
            // still made: a file that is there and is ours is removed.
            let _lock = DirLock::take(&at, flock).ok();
            let mut state = self.current();
            if self.is_ours(&state.path) {
                let _ = fs::remove_file(&state.path);
            }
            let lock = lock_path(&state.path);
            if self.is_our_lock(&lock) {
                let _ = fs::remove_file(&lock);
            }
            // Closing the file releases the lock, after the files are
            // gone.
            state.lock = None;
        }
    }

    /// The write end of a listener's self-pipe, non-blocking.
    #[derive(Clone)]
    pub struct Waker(Arc<PipeWriter>);

    impl Waker {
        pub fn wake(&self) {
            // A full pipe already holds a wake that has not been seen.
            let _ = (&*self.0).write(&[1]);
        }
    }

    /// Whether a failed probe of an existing socket file means that
    /// nobody listens there: refused (stale, so the file is replaced)
    /// or not found (gone since it was seen, so the bind proceeds).
    /// Any other failure leaves the file alone.
    fn probe_means_stale(kind: io::ErrorKind) -> bool {
        matches!(
            kind,
            io::ErrorKind::ConnectionRefused | io::ErrorKind::NotFound
        )
    }

    pub fn list(dir: &Path) -> io::Result<Vec<PathBuf>> {
        Ok(fs::read_dir(dir)?
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .collect())
    }

    pub struct Stream(UnixStream);

    impl Stream {
        pub fn connect(path: &Path) -> io::Result<Stream> {
            UnixStream::connect(path).map(Stream)
        }

        pub fn try_clone(&self) -> io::Result<Stream> {
            self.0.try_clone().map(Stream)
        }

        pub fn shutdown_read(&self) -> io::Result<()> {
            self.0.shutdown(Shutdown::Read)
        }

        pub fn shutdown_write(&self) -> io::Result<()> {
            self.0.shutdown(Shutdown::Write)
        }

        pub fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            self.0.read(buf)
        }

        pub fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.0.write(buf)
        }

        pub fn flush(&mut self) -> io::Result<()> {
            self.0.flush()
        }
    }

    #[cfg(test)]
    mod tests {
        use super::{
            Listener, flock, flock_unsupported, live_with, open_means_no_lock_file,
            probe_means_stale, retrying, take_lock,
        };
        use std::fs::File;
        use std::io::{self, ErrorKind};
        use std::os::unix::net::{UnixListener, UnixStream};
        use std::time::Duration;

        /// Whether another open file description can take a shared lock
        /// on the file at `path` now; it is released at once.
        fn lockable(path: &std::path::Path) -> bool {
            let other = File::open(path).unwrap();
            match flock(&other, libc::LOCK_SH | libc::LOCK_NB) {
                Ok(()) => true,
                Err(error) if error.kind() == ErrorKind::WouldBlock => false,
                Err(error) => panic!("{error}"),
            }
        }

        // A lister (`live`) takes a shared lock on a lock file for a
        // moment, without the directory's lock: it can hold the one a
        // binder has just created across the binder's open. The lister
        // here holds it until the binder tries again.
        #[test]
        fn a_shared_lock_held_across_the_binders_open_is_waited_for() {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("s.lock");
            let lister = File::create(&path).unwrap();
            flock(&lister, libc::LOCK_SH | libc::LOCK_NB).unwrap();
            let mut lister = Some(lister);
            let mut tries = 0;
            let mut again = || {
                tries += 1;
                lister = None;
                true
            };
            let lock = take_lock(&path, flock, &mut again).unwrap();
            assert_eq!(tries, 1, "tried again once, after the lister let go");
            assert!(lister.is_none());
            assert!(!lockable(&path), "the binder holds its lock file");
            drop(lock);
        }

        #[test]
        fn a_lock_file_held_past_the_retries_is_in_use() {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("s.lock");
            let holder = File::create(&path).unwrap();
            flock(&holder, libc::LOCK_SH | libc::LOCK_NB).unwrap();
            let mut tries = 0;
            let mut again = || {
                tries += 1;
                tries < 3
            };
            let error = take_lock(&path, flock, &mut again).err().map(|e| e.kind());
            assert_eq!(error, Some(ErrorKind::AddrInUse));
            assert_eq!(tries, 3, "tried until told to stop");
        }

        // A filesystem without `flock` support is simulated by a flock
        // that fails as one does: no such filesystem can be made in a
        // test without root.

        fn no_flock(_: &File, _: libc::c_int) -> io::Result<()> {
            Err(io::Error::from_raw_os_error(libc::ENOLCK))
        }

        #[test]
        fn only_the_errors_of_a_filesystem_without_flock_mean_no_flock() {
            for code in [libc::ENOLCK, libc::EOPNOTSUPP, libc::ENOTSUP, libc::ENOSYS] {
                let error = io::Error::from_raw_os_error(code);
                assert!(flock_unsupported(&error), "{error}");
            }
            for code in [libc::EWOULDBLOCK, libc::EINTR, libc::EBADF, libc::EINVAL] {
                let error = io::Error::from_raw_os_error(code);
                assert!(!flock_unsupported(&error), "{error}");
            }
        }

        #[test]
        fn a_socket_or_a_missing_lock_file_is_no_lock_file() {
            for code in [libc::ENXIO, libc::EOPNOTSUPP] {
                let error = io::Error::from_raw_os_error(code);
                assert!(open_means_no_lock_file(&error), "{error}");
            }
            let missing = io::Error::from(ErrorKind::NotFound);
            assert!(open_means_no_lock_file(&missing), "{missing}");
            let denied = io::Error::from_raw_os_error(libc::EACCES);
            assert!(!open_means_no_lock_file(&denied), "{denied}");
        }

        #[test]
        fn without_flock_a_free_path_is_bound() {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("s.sock");
            let listener = Listener::bind_with(&path, no_flock).unwrap();
            assert_eq!(listener.endpoint().path(), path);
            UnixStream::connect(&path).unwrap();
        }

        #[test]
        fn without_flock_a_stale_socket_is_replaced_as_a_connect_says() {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("s.sock");
            drop(UnixListener::bind(&path).unwrap());
            File::create(dir.path().join("s.lock")).unwrap();
            assert!(!live_with(&path, no_flock).unwrap());
            let _listener = Listener::bind_with(&path, no_flock).unwrap();
            UnixStream::connect(&path).unwrap();
        }

        #[test]
        fn without_flock_a_socket_someone_listens_at_is_live_as_a_connect_says() {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("s.sock");
            let _listening = UnixListener::bind(&path).unwrap();
            File::create(dir.path().join("s.lock")).unwrap();
            assert!(live_with(&path, no_flock).unwrap());
            let error = Listener::bind_with(&path, no_flock).err().map(|e| e.kind());
            assert_eq!(error, Some(ErrorKind::AddrInUse));
        }

        #[test]
        fn the_binder_tries_again_for_a_bounded_time() {
            let mut again = retrying(Duration::from_millis(20));
            assert!(again(), "a held lock file is tried again");
            let mut calls = 1;
            while again() {
                calls += 1;
                assert!(calls < 10_000, "the retries end");
            }
        }

        #[test]
        fn only_a_refused_or_vanished_socket_counts_as_stale() {
            assert!(probe_means_stale(ErrorKind::ConnectionRefused));
            assert!(probe_means_stale(ErrorKind::NotFound));
            for kind in [
                ErrorKind::PermissionDenied,
                ErrorKind::WouldBlock,
                ErrorKind::Interrupted,
                ErrorKind::TimedOut,
                ErrorKind::ConnectionReset,
                ErrorKind::Other,
            ] {
                assert!(!probe_means_stale(kind), "{kind:?} is not stale");
            }
        }
    }
}

#[cfg(windows)]
mod imp {
    use std::fs;
    use std::io;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use std::path::{Path, PathBuf};
    use std::ptr::{null, null_mut};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Condvar, Mutex, MutexGuard};
    use std::time::{Duration, Instant};

    use super::names::{Names, Taken};
    use windows_sys::Win32::Foundation::{
        ERROR_ACCESS_DENIED, ERROR_BROKEN_PIPE, ERROR_FILE_NOT_FOUND, ERROR_IO_PENDING,
        ERROR_MORE_DATA, ERROR_NO_DATA, ERROR_OPERATION_ABORTED, ERROR_PIPE_BUSY,
        ERROR_PIPE_CONNECTED, ERROR_PIPE_NOT_CONNECTED, ERROR_SEM_TIMEOUT, GENERIC_READ,
        GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE, LocalFree, WAIT_OBJECT_0,
    };
    use windows_sys::Win32::Security::Authorization::{
        ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
        SDDL_REVISION_1,
    };
    use windows_sys::Win32::Security::{
        GetTokenInformation, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER,
        TokenUser,
    };
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED, OPEN_EXISTING,
        PIPE_ACCESS_DUPLEX, ReadFile, SECURITY_IDENTIFICATION, SECURITY_SQOS_PRESENT, WriteFile,
    };
    use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
    use windows_sys::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, GetNamedPipeServerProcessId,
        PIPE_READMODE_MESSAGE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_MESSAGE,
        PIPE_UNLIMITED_INSTANCES, PIPE_WAIT, SetNamedPipeHandleState, WaitNamedPipeW,
    };
    use windows_sys::Win32::System::Threading::{
        CreateEventW, GetCurrentProcess, INFINITE, OpenProcess, OpenProcessToken,
        PROCESS_QUERY_LIMITED_INFORMATION, ResetEvent, SetEvent, WaitForMultipleObjects,
        WaitForSingleObject,
    };

    /// Named pipe names may be up to 256 characters.
    pub const MAX_PATH_LEN: usize = 256;

    /// Where every named pipe is.
    const PIPES: &str = r"\\.\pipe\";

    /// The size of each direction's buffer in a pipe instance.
    const BUFFER: u32 = 64 * 1024;

    /// How long a connect waits for a free instance while every one is
    /// busy (between an accept and the next instance).
    const CONNECT_WAIT: Duration = Duration::from_secs(2);

    /// How long a rename waits for an accept to close the old name's
    /// instance it waits on; the accept is woken at once, so this bound
    /// is only reached when its thread is starved.
    const RELEASE_WAIT: Duration = Duration::from_secs(1);

    fn wide(path: &Path) -> Vec<u16> {
        path.as_os_str().encode_wide().chain([0]).collect()
    }

    /// Whether `error` is the Windows error `code`.
    fn is(error: &io::Error, code: u32) -> bool {
        error.raw_os_error() == Some(code as i32)
    }

    /// A handle returned by a Win32 call, or the call's error.
    fn owned(handle: HANDLE) -> io::Result<OwnedHandle> {
        if handle.is_null() || handle == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: a valid handle, just returned to us and owned by no one
        // else.
        Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
    }

    /// A new event, manual-reset or auto-reset, not signalled.
    fn event(manual: bool) -> io::Result<OwnedHandle> {
        // SAFETY: no attributes and no name; the handle is owned at once.
        owned(unsafe { CreateEventW(null(), manual.into(), 0, null()) })
    }

    pub fn list(dir: &Path) -> io::Result<Vec<PathBuf>> {
        let prefix = dir
            .to_str()
            .and_then(|dir| dir.strip_prefix(PIPES))
            .filter(|prefix| !prefix.is_empty() && !prefix.contains('\\'))
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!("{} is no prefix of pipe names", dir.display()),
                )
            })?;
        let mut paths = Vec::new();
        for entry in fs::read_dir(PIPES)? {
            let Ok(entry) = entry else { continue };
            let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            // Pipe names are compared without regard to case.
            let under = name
                .get(..prefix.len())
                .is_some_and(|head| head.eq_ignore_ascii_case(prefix));
            let Some(rest) = under
                .then(|| name.get(prefix.len()..))
                .flatten()
                .and_then(|rest| rest.strip_prefix('\\'))
            else {
                continue;
            };
            if !rest.is_empty() && !rest.contains('\\') {
                paths.push(dir.join(rest));
            }
        }
        Ok(paths)
    }

    /// Whether a pipe of this name exists, asked without connecting:
    /// an instance free, or every instance busy, is `true`.
    pub fn listening(path: &Path) -> io::Result<bool> {
        let name = wide(path);
        // SAFETY: a NUL-terminated name that outlives the call.
        if unsafe { WaitNamedPipeW(name.as_ptr(), 1) } != 0 {
            return Ok(true);
        }
        let error = io::Error::last_os_error();
        if is(&error, ERROR_SEM_TIMEOUT) {
            Ok(true)
        } else if is(&error, ERROR_FILE_NOT_FOUND) {
            Ok(false)
        } else {
            Err(error)
        }
    }

    /// A pipe has no stale form: it is gone with its last handle.
    pub fn live(path: &Path) -> io::Result<bool> {
        listening(path)
    }

    /// A security descriptor, in the memory `LocalAlloc` gave it.
    struct Descriptor(PSECURITY_DESCRIPTOR);

    // SAFETY: the descriptor is never written after it is made; it is
    // only read, by CreateNamedPipeW, from any thread.
    unsafe impl Send for Descriptor {}
    // SAFETY: as above.
    unsafe impl Sync for Descriptor {}

    impl Drop for Descriptor {
        fn drop(&mut self) {
            // SAFETY: the descriptor was LocalAlloc'd by
            // ConvertStringSecurityDescriptorToSecurityDescriptorW and
            // is freed once.
            unsafe { LocalFree(self.0) };
        }
    }

    impl Descriptor {
        /// A descriptor whose DACL allows the current user everything,
        /// and nobody else anything: one access-allowed entry for the
        /// user's SID, protected from inherited entries.
        fn owner_only() -> io::Result<Descriptor> {
            let sddl: Vec<u16> = format!("D:P(A;;FA;;;{})", current_user_sid()?)
                .encode_utf16()
                .chain([0])
                .collect();
            let mut descriptor = null_mut();
            // SAFETY: a NUL-terminated string that outlives the call; the
            // descriptor returned is owned by the Descriptor made of it.
            let made = unsafe {
                ConvertStringSecurityDescriptorToSecurityDescriptorW(
                    sddl.as_ptr(),
                    SDDL_REVISION_1,
                    &mut descriptor,
                    null_mut(),
                )
            };
            if made == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(Descriptor(descriptor))
        }

        fn attributes(&self) -> SECURITY_ATTRIBUTES {
            SECURITY_ATTRIBUTES {
                nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
                lpSecurityDescriptor: self.0,
                bInheritHandle: 0,
            }
        }
    }

    /// The SID of the user this process runs as, in the `S-1-…` form.
    fn current_user_sid() -> io::Result<String> {
        // SAFETY: the pseudo-handle of this process, valid while it runs.
        process_user_sid(unsafe { GetCurrentProcess() })
    }

    /// The SID of the user the server end of `pipe` runs as, or `None`
    /// when its process or its token cannot be asked.
    fn server_user_sid(pipe: &OwnedHandle) -> Option<String> {
        let mut pid = 0u32;
        // SAFETY: a pipe handle the caller owns, and a place for the id.
        if unsafe { GetNamedPipeServerProcessId(pipe.as_raw_handle(), &mut pid) } == 0 {
            return None;
        }
        // SAFETY: opens a process by id for limited queries; the handle
        // is owned at once and closed when dropped.
        let process = owned(unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) });
        process_user_sid(process.ok()?.as_raw_handle()).ok()
    }

    /// Refuses a pipe whose server runs as another user: someone who
    /// created the session's pipe name first would otherwise receive
    /// what this client sends.
    fn check_server(pipe: &OwnedHandle) -> io::Result<()> {
        let own = current_user_sid()?;
        match super::server_check(server_user_sid(pipe).as_deref(), &own).refusal() {
            None => Ok(()),
            Some(why) => Err(io::Error::new(io::ErrorKind::PermissionDenied, why)),
        }
    }

    /// The SID of the user `process` runs as, in the `S-1-…` form.
    fn process_user_sid(process: HANDLE) -> io::Result<String> {
        let mut token = null_mut();
        // SAFETY: a process handle valid for the call, and a place for
        // the token handle, owned at once.
        if unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let token = owned(token)?;
        let mut needed = 0u32;
        // SAFETY: asks for the size only, as GetTokenInformation allows.
        unsafe {
            GetTokenInformation(token.as_raw_handle(), TokenUser, null_mut(), 0, &mut needed)
        };
        // u64 elements keep the TOKEN_USER in the buffer aligned.
        let mut buffer = vec![0u64; (needed as usize).div_ceil(8)];
        // SAFETY: a buffer of at least `needed` bytes, aligned for
        // TOKEN_USER.
        let got = unsafe {
            GetTokenInformation(
                token.as_raw_handle(),
                TokenUser,
                buffer.as_mut_ptr().cast(),
                needed,
                &mut needed,
            )
        };
        if got == 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: the system filled the buffer with a TOKEN_USER whose
        // SID points into the same buffer, alive while it is read.
        let sid = unsafe { (*buffer.as_ptr().cast::<TOKEN_USER>()).User.Sid };
        let mut text = null_mut();
        // SAFETY: a valid SID; on success `text` is a LocalAlloc'd
        // NUL-terminated string, read and freed here.
        unsafe {
            if ConvertSidToStringSidW(sid, &mut text) == 0 {
                return Err(io::Error::last_os_error());
            }
            let len = (0..).take_while(|&i| *text.add(i) != 0).count();
            let string = String::from_utf16_lossy(std::slice::from_raw_parts(text, len));
            LocalFree(text.cast());
            Ok(string)
        }
    }

    /// A server instance of the pipe `name`: duplex, overlapped, in
    /// message mode, refusing remote clients, with the owner-only
    /// descriptor. The `first` instance must be the first of its name,
    /// so that a pipe someone else made is refused, not joined.
    fn instance(name: &[u16], descriptor: &Descriptor, first: bool) -> io::Result<OwnedHandle> {
        let mut open = PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED;
        if first {
            open |= FILE_FLAG_FIRST_PIPE_INSTANCE;
        }
        let attributes = descriptor.attributes();
        // SAFETY: a NUL-terminated name and attributes that outlive the
        // call; the handle is owned at once.
        owned(unsafe {
            CreateNamedPipeW(
                name.as_ptr(),
                open,
                PIPE_TYPE_MESSAGE | PIPE_READMODE_MESSAGE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                PIPE_UNLIMITED_INSTANCES,
                BUFFER,
                BUFFER,
                0,
                &attributes,
            )
        })
    }

    /// The first instance of the pipe `path`: someone else's pipe of
    /// that name, or our own, is [`io::ErrorKind::AddrInUse`].
    fn first_instance(path: &Path, descriptor: &Descriptor) -> io::Result<OwnedHandle> {
        instance(&wide(path), descriptor, true).map_err(|error| {
            if is(&error, ERROR_ACCESS_DENIED) || is(&error, ERROR_PIPE_BUSY) {
                io::Error::new(
                    io::ErrorKind::AddrInUse,
                    format!("the pipe {} exists already", path.display()),
                )
            } else {
                error
            }
        })
    }

    /// Whether a client is connected to the waiting `instance`, asked
    /// with a connect that is cancelled at once when none is. A client
    /// that opens the instance after this asked, before the rename closes
    /// it, finds its connection closed.
    fn client_connected(instance: &OwnedHandle) -> io::Result<bool> {
        let handle = instance.as_raw_handle();
        let done = event(true)?;
        // SAFETY: OVERLAPPED is plain data; all zeroes is valid.
        let mut overlapped: OVERLAPPED = unsafe { std::mem::zeroed() };
        overlapped.hEvent = done.as_raw_handle();
        // SAFETY: the instance and the OVERLAPPED stay alive until the
        // operation is over: it is cancelled and waited for below.
        let connect = unsafe { ConnectNamedPipe(handle, &mut overlapped) };
        let error = io::Error::last_os_error();
        if connect != 0 || is(&error, ERROR_PIPE_CONNECTED) {
            return Ok(true);
        }
        if !is(&error, ERROR_IO_PENDING) {
            // A client that came and went (ERROR_NO_DATA), or an
            // instance that cannot be connected to: nobody to keep.
            return Ok(false);
        }
        // SAFETY: cancels the connect started above.
        unsafe { CancelIoEx(handle, &overlapped) };
        // A client that connected before the cancel ends it with success.
        Ok(finish(handle, &overlapped).is_ok())
    }

    /// What a listener shares with its endpoints: the names and the
    /// instances of its pipe, and the event a rename signals.
    struct Shared {
        names: Mutex<Names<OwnedHandle>>,
        descriptor: Descriptor,
        /// Manual-reset: set by a rename, cleared by an accept when it
        /// takes an instance, both under the lock of `names`.
        renamed: OwnedHandle,
        /// Notified by an accept when it lets go of the instance it
        /// waited on, for a rename that waits for the old one to close.
        released: Condvar,
    }

    impl Shared {
        fn names(&self) -> MutexGuard<'_, Names<OwnedHandle>> {
            self.names.lock().unwrap_or_else(|e| e.into_inner())
        }
    }

    pub struct Listener {
        shared: Arc<Shared>,
        /// One accept at a time.
        accepting: Mutex<()>,
        /// The event a pending connect signals.
        connected: OwnedHandle,
        waker: Waker,
    }

    /// How a wait for a client on an instance ended.
    enum Waited {
        Connected,
        /// The client was gone before it was accepted.
        Gone,
        Woken,
        Renamed,
        Failed(io::Error),
    }

    impl Listener {
        pub fn bind(path: &Path) -> io::Result<Listener> {
            let descriptor = Descriptor::owner_only()?;
            let first = first_instance(path, &descriptor)?;
            Ok(Listener {
                shared: Arc::new(Shared {
                    names: Mutex::new(Names::new(path.to_owned(), first)),
                    descriptor,
                    renamed: event(true)?,
                    released: Condvar::new(),
                }),
                accepting: Mutex::new(()),
                connected: event(true)?,
                waker: Waker(Arc::new(event(false)?)),
            })
        }

        pub fn bind_first(paths: &[PathBuf]) -> io::Result<Listener> {
            for path in paths {
                if path.as_os_str().len() > MAX_PATH_LEN {
                    continue;
                }
                match Listener::bind(path) {
                    Err(error) if error.kind() == io::ErrorKind::AddrInUse => {}
                    bound => return bound,
                }
            }
            Err(io::Error::new(
                io::ErrorKind::AddrInUse,
                "every name is taken",
            ))
        }

        pub fn endpoint(&self) -> Endpoint {
            Endpoint(Arc::clone(&self.shared))
        }

        /// Waits for a client on the pending instance, or for the waker,
        /// or for a rename. A connected instance is replaced by a new one
        /// of the same name before it is returned, so that the name always
        /// has an instance while the listener lives. When no new instance
        /// can be made, the connected one stays pending and the error is
        /// returned: the next accept returns it.
        ///
        /// The instance waited on is taken out of the shared names, so a
        /// rename never closes it under the wait: the rename signals
        /// `renamed`, the wait is cancelled, and the instance, of a name
        /// no longer served, is given back to be closed (or, when a client
        /// connected to it first, returned). An instance of a former name
        /// a client connected to before the rename is returned first.
        pub fn accept(&self) -> io::Result<Stream> {
            let _one = self.accepting.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                if self.waker.take() {
                    return Err(woken());
                }
                let (waiting, generation) = {
                    let mut names = self.shared.names();
                    // Cleared under the lock: a rename after the take
                    // sets it again. SAFETY: an event handle we own.
                    unsafe { ResetEvent(self.shared.renamed.as_raw_handle()) };
                    match names.take() {
                        Taken::Connected(instance) => return Stream::new(instance),
                        Taken::Waiting(instance, generation) => (instance, generation),
                        Taken::Closed => {
                            return Err(io::Error::new(
                                io::ErrorKind::NotConnected,
                                "the listener is closed",
                            ));
                        }
                    }
                };
                let waited = self.wait(&waiting);
                let mut names = self.shared.names();
                // A rename waiting for this instance to be let go wakes
                // when the lock is free: after the match below.
                self.shared.released.notify_all();
                match waited {
                    Waited::Connected => {
                        let descriptor = &self.shared.descriptor;
                        let connected = names.connected(waiting, generation, |path| {
                            instance(&wide(path), descriptor, false)
                        })?;
                        return Stream::new(connected);
                    }
                    Waited::Gone => {
                        // SAFETY: an instance this listener owns.
                        unsafe { DisconnectNamedPipe(waiting.as_raw_handle()) };
                        names.give_back(waiting, generation);
                    }
                    Waited::Renamed => names.give_back(waiting, generation),
                    Waited::Woken => {
                        names.give_back(waiting, generation);
                        return Err(woken());
                    }
                    Waited::Failed(error) => {
                        names.give_back(waiting, generation);
                        return Err(error);
                    }
                }
            }
        }

        /// Waits for a client to connect to `instance`, for the waker or
        /// for a rename; the connect is over when this returns.
        fn wait(&self, instance: &OwnedHandle) -> Waited {
            let handle = instance.as_raw_handle();
            // Cleared for this connect, which signals it when it ends.
            // SAFETY: an event handle this listener owns.
            unsafe { ResetEvent(self.connected.as_raw_handle()) };
            // SAFETY: OVERLAPPED is plain data; all zeroes is valid.
            let mut overlapped: OVERLAPPED = unsafe { std::mem::zeroed() };
            overlapped.hEvent = self.connected.as_raw_handle();
            // SAFETY: the instance and the OVERLAPPED stay alive until the
            // operation is over: below, it is waited for or cancelled and
            // waited for.
            let connect = unsafe { ConnectNamedPipe(handle, &mut overlapped) };
            let error = io::Error::last_os_error();
            if connect != 0 || is(&error, ERROR_PIPE_CONNECTED) {
                return Waited::Connected;
            }
            if !is(&error, ERROR_IO_PENDING) {
                return ended(Err(error));
            }
            // The connect comes before the rename: of the two signalled,
            // the wait returns the first.
            let events = [
                self.waker.0.as_raw_handle(),
                self.connected.as_raw_handle(),
                self.shared.renamed.as_raw_handle(),
            ];
            // SAFETY: three event handles alive for the call.
            let woke = unsafe { WaitForMultipleObjects(3, events.as_ptr(), 0, INFINITE) };
            if woke == WAIT_OBJECT_0 + 1 {
                return ended(finish(handle, &overlapped));
            }
            let failed =
                (woke != WAIT_OBJECT_0 && woke != WAIT_OBJECT_0 + 2).then(io::Error::last_os_error);
            // The connect must end before its OVERLAPPED goes.
            // SAFETY: cancels the connect started above.
            unsafe { CancelIoEx(handle, &overlapped) };
            let result = finish(handle, &overlapped);
            match (result, failed) {
                (Ok(_), _) if woke == WAIT_OBJECT_0 => {
                    // A client came first: it is returned, and the wake
                    // is kept for the next accept.
                    self.waker.wake();
                    Waited::Connected
                }
                // The wake is taken: it is this accept's.
                (Err(_), _) if woke == WAIT_OBJECT_0 => Waited::Woken,
                (_, Some(error)) => Waited::Failed(error),
                // A client came first, before the rename.
                (Ok(_), None) => Waited::Connected,
                (Err(error), None) if is(&error, ERROR_NO_DATA) => Waited::Gone,
                (Err(_), None) => Waited::Renamed,
            }
        }

        pub fn waker(&self) -> Waker {
            self.waker.clone()
        }
    }

    impl Drop for Listener {
        /// Closes every instance: an endpoint may outlive the listener,
        /// and must not keep its name served.
        fn drop(&mut self) {
            self.shared.names().close();
        }
    }

    /// How a connect that ended by itself ended: a client gone before it
    /// was accepted is told apart from other failures.
    fn ended(result: io::Result<usize>) -> Waited {
        match result {
            Ok(_) => Waited::Connected,
            Err(error) if is(&error, ERROR_NO_DATA) => Waited::Gone,
            Err(error) => Waited::Failed(error),
        }
    }

    fn woken() -> io::Error {
        io::Error::new(io::ErrorKind::Interrupted, "accept was woken")
    }

    /// Waits for the overlapped operation on `handle` to end: the bytes
    /// it moved, or its error. `ERROR_MORE_DATA` (a message longer than
    /// the buffer, whose rest the next read returns) is no error.
    fn finish(handle: HANDLE, overlapped: &OVERLAPPED) -> io::Result<usize> {
        let mut moved = 0u32;
        // SAFETY: an operation started on `handle` with `overlapped`,
        // both alive; waiting makes it end before they are dropped.
        if unsafe { GetOverlappedResult(handle, overlapped, &mut moved, 1) } != 0 {
            return Ok(moved as usize);
        }
        let error = io::Error::last_os_error();
        if is(&error, ERROR_MORE_DATA) {
            Ok(moved as usize)
        } else {
            Err(error)
        }
    }

    /// The name of a listener's pipe, which a rename changes: the new
    /// name is bound first, then the old name's waiting instance is
    /// closed. A pipe is gone with its last handle, so there is nothing
    /// to remove.
    #[derive(Clone)]
    pub struct Endpoint(Arc<Shared>);

    impl Endpoint {
        pub fn path(&self) -> PathBuf {
            self.0.names().path().to_owned()
        }

        pub fn rename(&self, to: &Path) -> io::Result<()> {
            let shared = &*self.0;
            let mut names = shared.names();
            let changed = names.rename(
                to,
                |path| first_instance(path, &shared.descriptor),
                client_connected,
            )?;
            if changed {
                // An accept waiting on the old name's instance stops,
                // and closes it before the rename returns.
                // SAFETY: an event handle the listener owns.
                unsafe { SetEvent(shared.renamed.as_raw_handle()) };
                let _ = shared
                    .released
                    .wait_timeout_while(names, RELEASE_WAIT, |names| names.holds_former());
            }
            Ok(())
        }

        pub fn remove(&self) {}
    }

    /// An auto-reset event: one wake ends one accept.
    #[derive(Clone)]
    pub struct Waker(Arc<OwnedHandle>);

    impl Waker {
        pub fn wake(&self) {
            // SAFETY: an event handle the waker owns.
            unsafe { SetEvent(self.0.as_raw_handle()) };
        }

        /// Whether a wake was waiting, which this takes.
        fn take(&self) -> bool {
            // SAFETY: as above; waiting on an auto-reset event resets it.
            unsafe { WaitForSingleObject(self.0.as_raw_handle(), 0) == WAIT_OBJECT_0 }
        }
    }

    /// One end of a connection, shared by its clones: a named pipe has
    /// no half-close, so both shutdowns live here. The pipe is in
    /// message mode: `shutdown_write` writes an empty message, which
    /// the peer's read returns as zero bytes, end of file; `shutdown_read`
    /// sets an event that ends a waiting read and makes every later one
    /// return end of file.
    struct Pipe {
        handle: OwnedHandle,
        /// Reading is over: shut down, or the peer's end of file read.
        read_over: AtomicBool,
        /// Signalled by `shutdown_read`, to end a read that waits.
        read_shut: OwnedHandle,
        write_shut: AtomicBool,
    }

    pub struct Stream(Arc<Pipe>);

    impl Stream {
        fn new(handle: OwnedHandle) -> io::Result<Stream> {
            Ok(Stream(Arc::new(Pipe {
                handle,
                read_over: AtomicBool::new(false),
                read_shut: event(true)?,
                write_shut: AtomicBool::new(false),
            })))
        }

        pub fn connect(path: &Path) -> io::Result<Stream> {
            let name = wide(path);
            let deadline = Instant::now() + CONNECT_WAIT;
            let handle = loop {
                // SAFETY: a NUL-terminated name that outlives the call;
                // the handle is owned at once. The server may identify
                // the client, not act as it.
                let opened = owned(unsafe {
                    CreateFileW(
                        name.as_ptr(),
                        GENERIC_READ | GENERIC_WRITE,
                        0,
                        null(),
                        OPEN_EXISTING,
                        FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION,
                        null_mut(),
                    )
                });
                match opened {
                    Err(error) if is(&error, ERROR_PIPE_BUSY) => {
                        let left = deadline.saturating_duration_since(Instant::now());
                        if left.is_zero() {
                            return Err(error);
                        }
                        let wait = u32::try_from(left.as_millis()).unwrap_or(u32::MAX).max(1);
                        // SAFETY: as above. Its failure is the next
                        // attempt's.
                        unsafe { WaitNamedPipeW(name.as_ptr(), wait) };
                    }
                    opened => break opened?,
                }
            };
            // Before anything is written; on refusal the handle is
            // dropped, and so closed.
            check_server(&handle)?;
            let mode = PIPE_READMODE_MESSAGE;
            // SAFETY: a pipe handle this stream owns, and a mode that
            // outlives the call.
            if unsafe { SetNamedPipeHandleState(handle.as_raw_handle(), &mode, null(), null()) }
                == 0
            {
                return Err(io::Error::last_os_error());
            }
            Stream::new(handle)
        }

        pub fn try_clone(&self) -> io::Result<Stream> {
            Ok(Stream(Arc::clone(&self.0)))
        }

        pub fn shutdown_read(&self) -> io::Result<()> {
            self.0.read_over.store(true, Ordering::SeqCst);
            // SAFETY: an event handle this stream owns.
            if unsafe { SetEvent(self.0.read_shut.as_raw_handle()) } == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        }

        pub fn shutdown_write(&self) -> io::Result<()> {
            if self.0.write_shut.swap(true, Ordering::SeqCst) {
                return Ok(());
            }
            match self.write_once(&[]) {
                // A peer that is gone has nothing left to end.
                Err(error) if gone(&error) => Ok(()),
                ended => ended.map(drop),
            }
        }

        pub fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if buf.is_empty() || self.0.read_over.load(Ordering::SeqCst) {
                return Ok(0);
            }
            match self.read_once(buf) {
                Ok(0) => {
                    self.0.read_over.store(true, Ordering::SeqCst);
                    Ok(0)
                }
                Err(error) if gone(&error) || is(&error, ERROR_OPERATION_ABORTED) => {
                    self.0.read_over.store(true, Ordering::SeqCst);
                    Ok(0)
                }
                read => read,
            }
        }

        pub fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            if self.0.write_shut.load(Ordering::SeqCst) {
                return Err(io::Error::new(
                    io::ErrorKind::BrokenPipe,
                    "the stream was shut down for writing",
                ));
            }
            // An empty write would be an empty message: end of file.
            if buf.is_empty() {
                return Ok(0);
            }
            self.write_once(buf)
        }

        pub fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }

        /// One overlapped read into `buf`, ended early by `shutdown_read`.
        fn read_once(&self, buf: &mut [u8]) -> io::Result<usize> {
            let handle = self.0.handle.as_raw_handle();
            let done = event(true)?;
            // SAFETY: OVERLAPPED is plain data; all zeroes is valid.
            let mut overlapped: OVERLAPPED = unsafe { std::mem::zeroed() };
            overlapped.hEvent = done.as_raw_handle();
            let len = u32::try_from(buf.len()).unwrap_or(u32::MAX);
            // SAFETY: `buf` and `overlapped` outlive the operation, which
            // `finish` waits for on every path below.
            let started =
                unsafe { ReadFile(handle, buf.as_mut_ptr(), len, null_mut(), &mut overlapped) };
            if started == 0 {
                let error = io::Error::last_os_error();
                if is(&error, ERROR_MORE_DATA) {
                    return finish(handle, &overlapped);
                }
                if !is(&error, ERROR_IO_PENDING) {
                    return Err(error);
                }
                let events = [done.as_raw_handle(), self.0.read_shut.as_raw_handle()];
                // SAFETY: two event handles alive for the call.
                let woke = unsafe { WaitForMultipleObjects(2, events.as_ptr(), 0, INFINITE) };
                if woke != WAIT_OBJECT_0 {
                    // Shut down (or the wait failed): the read is
                    // cancelled, and waited for below. What it read before
                    // the cancel is returned.
                    // SAFETY: cancels the read started above.
                    unsafe { CancelIoEx(handle, &overlapped) };
                }
            }
            finish(handle, &overlapped)
        }

        /// One overlapped write of `buf` (empty: the end-of-file message).
        fn write_once(&self, buf: &[u8]) -> io::Result<usize> {
            let handle = self.0.handle.as_raw_handle();
            let done = event(true)?;
            // SAFETY: OVERLAPPED is plain data; all zeroes is valid.
            let mut overlapped: OVERLAPPED = unsafe { std::mem::zeroed() };
            overlapped.hEvent = done.as_raw_handle();
            let len = u32::try_from(buf.len()).unwrap_or(u32::MAX);
            // SAFETY: `buf` and `overlapped` outlive the operation, which
            // `finish` waits for.
            let started =
                unsafe { WriteFile(handle, buf.as_ptr(), len, null_mut(), &mut overlapped) };
            if started == 0 {
                let error = io::Error::last_os_error();
                if !is(&error, ERROR_IO_PENDING) {
                    return Err(error);
                }
            }
            finish(handle, &overlapped)
        }
    }

    /// Whether `error` says that the peer has closed its end.
    fn gone(error: &io::Error) -> bool {
        is(error, ERROR_BROKEN_PIPE)
            || is(error, ERROR_NO_DATA)
            || is(error, ERROR_PIPE_NOT_CONNECTED)
    }
}

#[cfg(test)]
mod server_check_tests {
    use super::{ServerCheck, server_check};

    const OWN: &str = "S-1-5-21-1111111111-2222222222-3333333333-1001";
    const OTHER: &str = "S-1-5-21-1111111111-2222222222-3333333333-1002";

    #[test]
    fn a_server_of_the_same_user_is_ours() {
        let check = server_check(Some(OWN), OWN);
        assert_eq!(check, ServerCheck::Ours);
        assert_eq!(check.refusal(), None);
    }

    #[test]
    fn a_server_of_another_user_is_refused_as_another_users() {
        let check = server_check(Some(OTHER), OWN);
        assert_eq!(check, ServerCheck::Other);
        assert_eq!(check.refusal(), Some("the pipe is served by another user"));
    }

    #[test]
    fn a_server_that_could_not_be_asked_is_refused_as_unknown() {
        let check = server_check(None, OWN);
        assert_eq!(check, ServerCheck::Unknown);
        assert_eq!(
            check.refusal(),
            Some(
                "could not tell which user serves the pipe (an elevated server \
                 cannot be checked by a client that is not elevated)"
            )
        );
    }
}
