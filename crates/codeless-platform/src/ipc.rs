//! The local IPC endpoint: a Unix stream socket, with its own
//! [`Listener`] and [`Stream`] types so that callers need no `cfg`.
//!
//! A bound socket has mode 0600. Its path is checked against the
//! platform's `sun_path` limit before binding and never truncated. On
//! Windows none of this exists yet (it will be a named pipe); every
//! function returns an [`io::ErrorKind::Unsupported`] error.

use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

/// The longest socket path, in bytes: one less than the size of
/// `sun_path`, which also holds the terminating NUL (107 on Linux, 103
/// on macOS).
pub fn max_path_len() -> usize {
    imp::MAX_PATH_LEN
}

/// A listening socket. Dropping it removes its socket file, unless the
/// file has been replaced by another one since.
pub struct Listener {
    inner: imp::Listener,
    path: PathBuf,
}

impl Listener {
    /// Binds a socket at `path`, with mode 0600.
    ///
    /// An existing socket file is probed by connecting to it: when no
    /// one listens it is stale and is replaced; when someone does, the
    /// error is [`io::ErrorKind::AddrInUse`] and the file is left alone.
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
        imp::Listener::bind(path).map(|inner| Listener {
            inner,
            path: path.to_owned(),
        })
    }

    /// The path the socket is bound at.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Blocks until a client connects.
    pub fn accept(&self) -> io::Result<Stream> {
        self.inner.accept().map(Stream)
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.inner.remove(&self.path);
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
    use std::fs;
    use std::io::{self, Read, Write};
    use std::net::Shutdown;
    use std::os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::Path;

    pub const MAX_PATH_LEN: usize = {
        // SAFETY: sockaddr_un is plain data; all zeroes is a valid value.
        let address: libc::sockaddr_un = unsafe { std::mem::zeroed() };
        address.sun_path.len() - 1
    };

    pub struct Listener {
        listener: UnixListener,
        /// Device and inode of the socket file this listener created.
        file: (u64, u64),
    }

    fn identity(metadata: &fs::Metadata) -> (u64, u64) {
        (metadata.dev(), metadata.ino())
    }

    impl Listener {
        pub fn bind(path: &Path) -> io::Result<Listener> {
            if let Ok(metadata) = fs::symlink_metadata(path) {
                if !metadata.file_type().is_socket() {
                    return Err(io::Error::new(
                        io::ErrorKind::AlreadyExists,
                        format!("{} exists and is not a socket", path.display()),
                    ));
                }
                match UnixStream::connect(path) {
                    Ok(_) => {
                        return Err(io::Error::new(
                            io::ErrorKind::AddrInUse,
                            format!("a server already listens at {}", path.display()),
                        ));
                    }
                    Err(error) if !probe_means_stale(error.kind()) => return Err(error),
                    Err(_) => {}
                }
                fs::remove_file(path)?;
            }
            let listener = UnixListener::bind(path)?;
            fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
            let file = identity(&fs::symlink_metadata(path)?);
            Ok(Listener { listener, file })
        }

        pub fn accept(&self) -> io::Result<Stream> {
            self.listener.accept().map(|(stream, _)| Stream(stream))
        }

        pub fn remove(&self, path: &Path) {
            if fs::symlink_metadata(path).is_ok_and(|m| identity(&m) == self.file) {
                let _ = fs::remove_file(path);
            }
        }
    }

    /// Whether a failed probe of an existing socket file means that
    /// nobody listens there: refused (stale, so the file is replaced)
    /// or not found (gone since it was seen, so the bind proceeds).
    /// Any other failure leaves the file alone.
    fn probe_means_stale(_kind: io::ErrorKind) -> bool {
        true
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
        use super::probe_means_stale;
        use std::io::ErrorKind;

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
    use std::convert::Infallible;
    use std::io;
    use std::path::Path;

    /// Named pipe names may be up to 256 characters.
    pub const MAX_PATH_LEN: usize = 256;

    fn unsupported() -> io::Error {
        io::Error::new(
            io::ErrorKind::Unsupported,
            "local sockets are not supported on Windows yet",
        )
    }

    pub struct Listener(Infallible);

    impl Listener {
        pub fn bind(_path: &Path) -> io::Result<Listener> {
            Err(unsupported())
        }

        pub fn accept(&self) -> io::Result<Stream> {
            match self.0 {}
        }

        pub fn remove(&self, _path: &Path) {
            match self.0 {}
        }
    }

    pub struct Stream(Infallible);

    impl Stream {
        pub fn connect(_path: &Path) -> io::Result<Stream> {
            Err(unsupported())
        }

        pub fn try_clone(&self) -> io::Result<Stream> {
            match self.0 {}
        }

        pub fn shutdown_read(&self) -> io::Result<()> {
            match self.0 {}
        }

        pub fn shutdown_write(&self) -> io::Result<()> {
            match self.0 {}
        }

        pub fn read(&mut self, _buf: &mut [u8]) -> io::Result<usize> {
            match self.0 {}
        }

        pub fn write(&mut self, _buf: &[u8]) -> io::Result<usize> {
            match self.0 {}
        }

        pub fn flush(&mut self) -> io::Result<()> {
            match self.0 {}
        }
    }
}
