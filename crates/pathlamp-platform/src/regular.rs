//! Reading a file whose name nobody typed: a project's own settings, an
//! index, a file that a walk found. A repository can have a link to a
//! device in its place, which has no end, and an unpacked archive a named
//! pipe, whose open waits for a writer. So the file is looked at before
//! it is opened, opened so that nothing waits, and looked at again
//! through the handle: what was put in its place between the two is not
//! read either.

use std::cell::RefCell;
use std::fmt;
use std::fs::{File, Metadata, OpenOptions};
use std::io::{self, Read};
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use crate::fs::{Special, special};
use crate::links::Why;

/// Why a file that is there is not read, or not all of what it says holds;
/// or why a state file is not written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Refusal {
    /// A FIFO: opening it waits for a writer.
    NamedPipe,
    /// A socket, which cannot be read as a file.
    Socket,
    /// A character or a block device, which may have no end.
    Device,
    /// Something else that is neither a regular file nor a directory.
    Other,
    /// A regular file of more bytes than this.
    LargerThan(u64),
    /// One that has no room left in these bytes, which it shares with
    /// others.
    NoRoomIn(u64),
    /// A regular file that says it has no bytes, and gives more than
    /// anything of that kind should (`/proc/self/pagemap`).
    Endless,
    /// One of which more bytes than this would have to be read to find
    /// anything in it.
    TakesMoreThan(u64),
    /// The system does not let it be read, for this reason: no
    /// permission, or a lease that another process keeps (`WouldBlock`).
    Unreadable(io::ErrorKind),
    /// It was a named pipe when it was looked at, and is none any more.
    NoPipeNow,
    /// It is a link, or behind one, that leads away from this computer, or
    /// may: nobody asked for it, so it was not looked at.
    LeadsAway(Why),
    /// It was read, and a part of it does not hold: what its reader says
    /// of it, to go after "it".
    InPart(&'static str),
    /// It was read and could not be parsed, and is kept under another
    /// name than it had.
    Unparsed,
    /// It cannot be read, for this reason, and is therefore not written
    /// over.
    NotWritten(Blocked),
    /// The writing of it failed.
    WriteFailed(io::ErrorKind),
}

/// Why what is in the place of a state file cannot be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Blocked {
    NamedPipe,
    Socket,
    Device,
    Other,
    /// A symbolic link to what is not there.
    LinkToNothing,
    /// The system's answer: no permission, an I/O error, a directory.
    Failed(io::ErrorKind),
}

impl fmt::Display for Blocked {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Blocked::NamedPipe => Refusal::NamedPipe.fmt(f),
            Blocked::Socket => Refusal::Socket.fmt(f),
            Blocked::Device => Refusal::Device.fmt(f),
            Blocked::Other => Refusal::Other.fmt(f),
            Blocked::LinkToNothing => f.write_str("is a link to nothing"),
            Blocked::Failed(kind) => write!(f, "cannot be read: {kind}"),
        }
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refusal::NamedPipe => f.write_str("is a named pipe"),
            Refusal::Socket => f.write_str("is a socket"),
            Refusal::Device => f.write_str("is a device"),
            Refusal::Other => f.write_str("is not a regular file"),
            Refusal::LargerThan(most) => write!(f, "is larger than {most} bytes"),
            Refusal::NoRoomIn(most) => write!(
                f,
                "comes after others that fill the {most} bytes there are for all"
            ),
            Refusal::Endless => f.write_str("has no end that pathlamp can see"),
            Refusal::TakesMoreThan(most) => {
                write!(f, "takes more than {most} bytes read to be searched")
            }
            Refusal::Unreadable(io::ErrorKind::WouldBlock) => {
                f.write_str("is leased by another program, which does not give it back")
            }
            Refusal::Unreadable(kind) => write!(f, "cannot be read: {kind}"),
            Refusal::NoPipeNow => f.write_str("is no longer the named pipe that it was"),
            Refusal::LeadsAway(_) => f.write_str("leads away"),
            Refusal::InPart(what) => f.write_str(what),
            Refusal::Unparsed => f.write_str("could not be parsed"),
            Refusal::NotWritten(blocked) => blocked.fmt(f),
            Refusal::WriteFailed(kind) => write!(f, "cannot be written: {kind}"),
        }
    }
}

/// Why there is no content.
#[derive(Debug)]
pub enum Unread {
    /// The file is there and is not one to read.
    Refused(Refusal),
    /// The system's answer: no such file, no permission; and what a
    /// directory is.
    Failed(io::Error),
}

impl From<io::Error> for Unread {
    fn from(error: io::Error) -> Unread {
        Unread::Failed(error)
    }
}

impl From<Unread> for io::Error {
    fn from(unread: Unread) -> io::Error {
        match unread {
            Unread::Refused(refusal) => {
                io::Error::new(io::ErrorKind::InvalidInput, refusal.to_string())
            }
            Unread::Failed(error) => error,
        }
    }
}

/// What a regular file that says it has no bytes may have.
const ENDLESS: u64 = 16 << 20;

/// How long after an open that failed for a lease it is tried again.
const BETWEEN_TRIES: Duration = Duration::from_millis(5);

/// The bytes asked for at once. Some files of `/proc` refuse a read whose
/// length is no multiple of 8.
const BLOCK: usize = 64 * 1024;

/// How long opens may wait, all that share it together, for files that
/// another process holds a lease on, as a file server does. An open that
/// does not wait fails on such a file, and has the holder asked to give
/// it back; so it is tried again for a while.
///
/// The default is the one that all share that this thread opens for one
/// command ([`with_time_of_its_own`]), else one of its own.
#[derive(Debug, Clone)]
pub struct Patience(Arc<Mutex<Duration>>);

thread_local! {
    /// The patience of the command that this thread runs.
    static OF_THE_COMMAND: RefCell<Option<Patience>> = const { RefCell::new(None) };
}

impl Default for Patience {
    fn default() -> Patience {
        let shared = OF_THE_COMMAND.with_borrow(Clone::clone);
        shared.unwrap_or_else(Patience::whole)
    }
}

/// Runs `run`, one command, whose opens on this thread share one
/// [`Patience`]: whatever files it opens, and however many, it waits for
/// leases no longer than for one file. A command that is run by another
/// this way has a time of its own too.
pub fn with_time_of_its_own<T>(run: impl FnOnce() -> T) -> T {
    /// Puts back what was there, also after a panic.
    struct Before(Option<Patience>);
    impl Drop for Before {
        fn drop(&mut self) {
            OF_THE_COMMAND.set(self.0.take());
        }
    }
    let _before = Before(OF_THE_COMMAND.replace(Some(Patience::whole())));
    run()
}

impl Patience {
    /// All the time that there is.
    fn whole() -> Patience {
        Patience::of(Duration::from_secs(2))
    }

    fn of(left: Duration) -> Patience {
        Patience(Arc::new(Mutex::new(left)))
    }

    /// Waits a little, and says whether there was time left to.
    fn wait(&self) -> bool {
        let mut left = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if left.is_zero() {
            return false;
        }
        let began = Instant::now();
        std::thread::sleep(BETWEEN_TRIES.min(*left));
        *left = left.saturating_sub(began.elapsed());
        true
    }
}

/// Opens the regular file at `path`, symbolic links followed, for
/// reading. Nothing else is opened, and nothing waits but for a lease
/// ([`Patience`]).
pub fn open(path: &Path) -> Result<File, Unread> {
    open_within(path, &Patience::default())
}

/// [`open`] with a [`Patience`] that other opens share.
pub fn open_within(path: &Path, patience: &Patience) -> Result<File, Unread> {
    open_after(path, patience, || ())
}

/// Opens the named pipe at `path`, symbolic links followed, for reading,
/// and waits for its writer: for one that the reader typed. What is no
/// pipe when it is looked at is not opened, and what is none any more when
/// it is open is refused.
pub fn open_pipe(path: &Path) -> Result<File, Unread> {
    open_pipe_after(path, || ())
}

/// [`open_pipe`], with `between` run after the first look.
fn open_pipe_after(path: &Path, between: impl FnOnce()) -> Result<File, Unread> {
    let is_pipe = |metadata: &Metadata| special(metadata) == Some(Special::NamedPipe);
    let refused = Err(Unread::Refused(Refusal::NoPipeNow));
    if !is_pipe(&std::fs::metadata(path)?) {
        return refused;
    }
    between();
    let file = File::open(path)?;
    if is_pipe(&file.metadata()?) {
        Ok(file)
    } else {
        refused
    }
}

/// What the system says to a read of a directory, in its own words.
pub fn directory_error() -> io::Error {
    io::Error::from_raw_os_error(imp::READ_OF_A_DIRECTORY)
}

/// The content of the regular file at `path`, symbolic links followed,
/// when it has at most `most` bytes, and an end ([`Refusal::Endless`]).
pub fn read(path: &Path, most: u64) -> Result<Vec<u8>, Unread> {
    read_within(path, most, &Patience::default())
}

/// [`read`] with a [`Patience`] that other opens share.
pub fn read_within(path: &Path, most: u64, patience: &Patience) -> Result<Vec<u8>, Unread> {
    read_after(path, most, patience, || ())
}

/// Gives the content of the regular file at `path`, symbolic links
/// followed, to `take` block after block, whatever its size; but it must
/// have an end ([`Refusal::Endless`]). For a caller that keeps none of it.
pub fn read_in_blocks(path: &Path, mut take: impl FnMut(&[u8])) -> Result<(), Unread> {
    let mut file = open(path)?;
    let says_its_size = file.metadata()?.len() > 0;
    let mut block = vec![0; BLOCK];
    let mut length = 0;
    loop {
        match file.read(&mut block) {
            Ok(0) => return Ok(()),
            Ok(read) => {
                length += read as u64;
                take(&block[..read]);
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error.into()),
        }
        if !says_its_size && length > ENDLESS {
            return Err(Unread::Refused(Refusal::Endless));
        }
    }
}

/// All that `file` has, which may be a pipe; a regular file must have an
/// end ([`Refusal::Endless`]).
pub fn read_all(file: File) -> Result<Vec<u8>, Unread> {
    read_to(file, u64::MAX)
}

/// Why the file at `path`, whose read ended with `error`, is not read when
/// it is a regular file; nothing for what is not there, or what is no
/// file, or in a directory that cannot be looked into.
pub fn unreadable(path: &Path, error: &io::Error) -> Option<Refusal> {
    // Most names that are tried are not there: that costs no look.
    let gone = error.kind() == io::ErrorKind::NotFound;
    (!gone && look(path).is_ok()).then(|| Refusal::Unreadable(error.kind()))
}

/// Whether [`open`] would open the file at `path`, without opening it.
pub fn look(path: &Path) -> Result<(), Unread> {
    is_regular(&std::fs::metadata(path)?)
}

/// [`open`], with `between` run after the first look.
fn open_after(path: &Path, patience: &Patience, between: impl FnOnce()) -> Result<File, Unread> {
    look(path)?;
    between();
    let file = without_waiting(path, patience)?;
    is_regular(&file.metadata()?)?;
    Ok(file)
}

/// Opens whatever is at `path`, and waits for nothing but a lease.
fn without_waiting(path: &Path, patience: &Patience) -> io::Result<File> {
    let mut options = OpenOptions::new();
    imp::without_waiting(&mut options).read(true);
    loop {
        match options.open(path) {
            Err(error) if error.kind() == io::ErrorKind::WouldBlock && patience.wait() => {}
            result => return result,
        }
    }
}

/// [`read`], with `between` run after the first look.
fn read_after(
    path: &Path,
    most: u64,
    patience: &Patience,
    between: impl FnOnce(),
) -> Result<Vec<u8>, Unread> {
    read_to(open_after(path, patience, between)?, most)
}

/// The content of `file` when it has at most `most` bytes.
fn read_to(mut file: File, most: u64) -> Result<Vec<u8>, Unread> {
    let metadata = file.metadata()?;
    let size = metadata.len();
    let (most, refusal) = if metadata.is_file() && size == 0 && most > ENDLESS {
        (ENDLESS, Refusal::Endless)
    } else {
        (most, Refusal::LargerThan(most))
    };
    if size > most {
        return Err(Unread::Refused(refusal));
    }
    // More than there is memory for is an error, as in `std::fs::read`.
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(
            usize::try_from(size)
                .unwrap_or(usize::MAX)
                .saturating_add(BLOCK),
        )
        .map_err(|_| io::Error::from(io::ErrorKind::OutOfMemory))?;
    // The size may be wrong by now, or never have been right.
    let mut length = 0;
    loop {
        bytes.resize(length + BLOCK, 0);
        match file.read(&mut bytes[length..]) {
            Ok(0) => break,
            Ok(read) => length += read,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error.into()),
        }
        if length as u64 > most {
            return Err(Unread::Refused(refusal));
        }
    }
    bytes.truncate(length);
    Ok(bytes)
}

/// Whether `metadata` is that of a file to read.
fn is_regular(metadata: &Metadata) -> Result<(), Unread> {
    if metadata.is_file() {
        Ok(())
    } else if metadata.is_dir() {
        Err(io::Error::from(io::ErrorKind::IsADirectory).into())
    } else {
        Err(Unread::Refused(match special(metadata) {
            Some(Special::NamedPipe) => Refusal::NamedPipe,
            Some(Special::Socket) => Refusal::Socket,
            Some(Special::Device) => Refusal::Device,
            None => Refusal::Other,
        }))
    }
}

/// [`open`] for a caller that has just looked at `path` itself and found
/// `looked`: the handle is looked at still.
pub fn open_seen(path: &Path, looked: &Metadata, patience: &Patience) -> Result<File, Unread> {
    is_regular(looked)?;
    let file = without_waiting(path, patience)?;
    is_regular(&file.metadata()?)?;
    Ok(file)
}

/// Opens the regular file `below` the directory `root`, for reading, when
/// no part of `below` is a symbolic link: a path that the caller has
/// followed itself is opened as it was judged, or not at all. `below` has
/// names only, no `..`.
///
/// On a Unix each part is opened in the one before it, `root` too is not a
/// link, and a link that was put in the way since the caller looked is not
/// gone through. What is left: the directories above `root` are found by
/// their names, and a directory that is moved out of `root` while this
/// goes through it is still read.
///
/// On Windows the file is opened by its name, and then asked where it is:
/// one that is not below `root` is closed and refused. What is left: the
/// look and the open went where a link that was put in the way leads, to
/// another server too, before that.
pub fn open_below(root: &Path, below: &Path) -> Result<File, Unread> {
    let file = imp::open_below(root, below, &Patience::default())?;
    is_regular(&file.metadata()?)?;
    Ok(file)
}

/// Whether `path` leads to the device that is always empty (`/dev/null`),
/// which people name to say that there is no file.
pub fn is_null_device(path: &Path) -> bool {
    imp::is_null_device(path)
}

#[cfg(unix)]
mod imp {
    use std::ffi::CString;
    use std::fs::{File, OpenOptions};
    use std::io;
    use std::os::fd::{AsRawFd, FromRawFd};
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::OpenOptionsExt;
    use std::path::{Component, Path};

    use super::Patience;

    /// A directory that is only gone through needs no right to read it,
    /// where the system can say so.
    #[cfg(target_os = "linux")]
    const THROUGH: libc::c_int = libc::O_PATH | libc::O_DIRECTORY | libc::O_NOFOLLOW;
    #[cfg(not(target_os = "linux"))]
    const THROUGH: libc::c_int = libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW;

    pub fn open_below(root: &Path, below: &Path, patience: &Patience) -> io::Result<File> {
        // Not by `OpenOptions`: with musl it takes `O_PATH` out of the
        // flags, as a part of the way of access.
        let root = CString::new(root.as_os_str().as_bytes())?;
        let mut at = open_at(libc::AT_FDCWD, &root, THROUGH)?;
        let mut parts = below.components().peekable();
        while let Some(part) = parts.next() {
            let Component::Normal(name) = part else {
                return Err(io::ErrorKind::InvalidInput.into());
            };
            let name = CString::new(name.as_bytes())?;
            if parts.peek().is_some() {
                at = open_in(&at, &name, THROUGH)?;
                continue;
            }
            let last = libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_NOCTTY;
            loop {
                match open_in(&at, &name, last) {
                    Err(error) if error.kind() == io::ErrorKind::WouldBlock && patience.wait() => {}
                    result => return result,
                }
            }
        }
        // `below` names nothing: the root itself.
        Err(io::ErrorKind::IsADirectory.into())
    }

    fn open_in(directory: &File, name: &CString, flags: libc::c_int) -> io::Result<File> {
        open_at(directory.as_raw_fd(), name, flags)
    }

    /// `openat`, again when a signal comes in between. `directory` is open
    /// or `AT_FDCWD`.
    fn open_at(directory: libc::c_int, name: &CString, flags: libc::c_int) -> io::Result<File> {
        loop {
            // SAFETY: the caller keeps the descriptor open, and `name` is a
            // string that ends in a NUL.
            let opened = unsafe { libc::openat(directory, name.as_ptr(), flags | libc::O_CLOEXEC) };
            if opened >= 0 {
                // SAFETY: a new descriptor that nothing else has.
                return Ok(unsafe { File::from_raw_fd(opened) });
            }
            let error = io::Error::last_os_error();
            if error.kind() != io::ErrorKind::Interrupted {
                return Err(error);
            }
        }
    }

    pub const READ_OF_A_DIRECTORY: i32 = libc::EISDIR;

    /// The open of a pipe does not wait for its writer, and that of a
    /// terminal does not make it the process's own. The standard library
    /// has the handle closed in a program that is started.
    pub fn without_waiting(options: &mut OpenOptions) -> &mut OpenOptions {
        options.custom_flags(libc::O_NONBLOCK | libc::O_NOCTTY)
    }

    pub fn is_null_device(path: &Path) -> bool {
        std::fs::canonicalize(path).is_ok_and(|real| real == Path::new("/dev/null"))
    }
}

#[cfg(windows)]
mod imp {
    use std::ffi::OsString;
    use std::fs::{File, OpenOptions};
    use std::io;
    use std::os::windows::ffi::OsStringExt;
    use std::os::windows::io::AsRawHandle;
    use std::path::{Path, PathBuf};

    use windows_sys::Win32::Storage::FileSystem::GetFinalPathNameByHandleW;

    use super::Patience;

    pub fn open_below(root: &Path, below: &Path, patience: &Patience) -> io::Result<File> {
        let file = super::open_within(&root.join(below), patience)?;
        if crate::paths::below(&where_is(&file)?, root).is_none() {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        Ok(file)
    }

    /// The path of an open file, with every link followed.
    fn where_is(file: &File) -> io::Result<PathBuf> {
        let mut path = vec![0_u16; 512];
        loop {
            let room = u32::try_from(path.len()).unwrap_or(u32::MAX);
            // SAFETY: the handle is open for as long as `file` is borrowed,
            // and `path` has the room that is said.
            let length = unsafe {
                GetFinalPathNameByHandleW(file.as_raw_handle(), path.as_mut_ptr(), room, 0)
            } as usize;
            if length == 0 {
                return Err(io::Error::last_os_error());
            }
            // With too little room it is what there has to be.
            if length < path.len() {
                return Ok(OsString::from_wide(&path[..length]).into());
            }
            path.resize(length, 0);
        }
    }

    /// `ERROR_ACCESS_DENIED`, which the open gives.
    pub const READ_OF_A_DIRECTORY: i32 = 5;

    pub fn without_waiting(options: &mut OpenOptions) -> &mut OpenOptions {
        options
    }

    pub fn is_null_device(path: &Path) -> bool {
        let is = |name: &str| path.as_os_str().eq_ignore_ascii_case(name);
        is("NUL") || is(r"\\.\NUL")
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::*;

    fn dir() -> (tempfile::TempDir, PathBuf) {
        let handle = tempfile::Builder::new()
            .prefix("pl-regular-")
            .tempdir()
            .unwrap();
        let path = handle.path().to_owned();
        (handle, path)
    }

    fn file(dir: &Path, bytes: usize) -> PathBuf {
        let file = dir.join("file");
        fs::write(&file, vec![b'x'; bytes]).unwrap();
        file
    }

    #[track_caller]
    fn assert_refused<T: fmt::Debug>(result: Result<T, Unread>, refusal: Refusal) {
        match result {
            Err(Unread::Refused(found)) => assert_eq!(found, refusal),
            other => panic!("{other:?}"),
        }
    }

    #[track_caller]
    fn assert_failed<T: fmt::Debug>(result: Result<T, Unread>, kind: io::ErrorKind) {
        match result {
            Err(Unread::Failed(error)) => assert_eq!(error.kind(), kind),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_file_of_the_most_bytes_is_read_and_one_byte_more_is_refused() {
        let (_temp, dir) = dir();
        assert_eq!(read(&file(&dir, 10), 10).unwrap(), b"xxxxxxxxxx");
        assert_refused(read(&file(&dir, 11), 10), Refusal::LargerThan(10));
        assert!(open(&file(&dir, 11)).is_ok());
    }

    /// Files whose size the system does not tell.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_file_that_has_more_than_its_size_says_is_read_no_further() {
        let path = Path::new("/proc/self/status");
        assert_eq!(fs::metadata(path).unwrap().len(), 0);
        assert_refused(read(path, 10), Refusal::LargerThan(10));
    }

    /// The kernel answers a read of a length that is no multiple of 8
    /// with an error, so this is also about how it is read.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_file_without_a_size_or_an_end_is_refused_and_a_small_one_read() {
        let endless = Path::new("/proc/self/pagemap");
        assert_eq!(fs::metadata(endless).unwrap().len(), 0);
        for most in [ENDLESS + 1, u64::MAX] {
            assert_refused(read(endless, most), Refusal::Endless);
        }
        for most in [10, 100_000, ENDLESS] {
            assert_refused(read(endless, most), Refusal::LargerThan(most));
        }
        assert_refused(read_all(File::open(endless).unwrap()), Refusal::Endless);
        let small = read(Path::new("/proc/self/status"), u64::MAX).unwrap();
        assert!(small.starts_with(b"Name:"));
    }

    #[test]
    fn a_directory_and_a_missing_file_are_errors_and_not_refused() {
        let (_temp, dir) = dir();
        assert_failed(read(&dir, 10), io::ErrorKind::IsADirectory);
        assert_failed(open(&dir), io::ErrorKind::IsADirectory);
        assert_failed(read(&dir.join("gone"), 10), io::ErrorKind::NotFound);
    }

    #[test]
    fn only_a_regular_file_that_is_there_is_unreadable() {
        let (_temp, dir) = dir();
        let denied = io::Error::from(io::ErrorKind::PermissionDenied);
        let gone = io::Error::from(io::ErrorKind::NotFound);
        let path = file(&dir, 1);
        let why = unreadable(&path, &denied).unwrap();
        assert_eq!(why.to_string(), "cannot be read: permission denied");
        assert_eq!(unreadable(&path, &gone), None);
        assert_eq!(unreadable(&dir.join("gone"), &denied), None);
        assert_eq!(unreadable(&dir, &denied), None);
    }

    #[test]
    fn a_file_that_grows_after_the_look_is_refused() {
        let (_temp, dir) = dir();
        let path = file(&dir, 1);
        let grow = || fs::write(&path, [b'x'; 11]).unwrap();
        assert_refused(
            read_after(&path, 10, &Patience::default(), grow),
            Refusal::LargerThan(10),
        );
    }

    /// By whether they are one, not by the time that they take.
    #[test]
    fn what_a_command_opens_shares_its_time_and_another_has_its_own() {
        let same = |one: &Patience, other: &Patience| Arc::ptr_eq(&one.0, &other.0);
        assert!(!same(&Patience::default(), &Patience::default()));
        with_time_of_its_own(|| {
            let shared = Patience::default();
            assert!(same(&shared, &Patience::default()));
            with_time_of_its_own(|| assert!(!same(&shared, &Patience::default())));
            assert!(same(&shared, &Patience::default()));
            let elsewhere = std::thread::spawn(Patience::default).join().unwrap();
            assert!(!same(&shared, &elsewhere));
        });
        assert!(!same(&Patience::default(), &Patience::default()));
    }

    #[test]
    fn a_directory_is_told_as_the_system_tells_it() {
        let (_temp, dir) = dir();
        let read = File::open(&dir).and_then(|mut file| file.read(&mut [0; 8]));
        assert_eq!(directory_error().to_string(), read.unwrap_err().to_string());
    }

    #[cfg(unix)]
    mod unix {
        use std::ffi::CString;
        use std::os::unix::ffi::OsStrExt;
        use std::os::unix::fs::symlink;
        use std::os::unix::net::UnixListener;

        use super::*;

        fn pipe(path: &Path) {
            let name = CString::new(path.as_os_str().as_bytes()).unwrap();
            // SAFETY: mkfifo with a NUL-terminated path that lives across the call.
            let made = unsafe { libc::mkfifo(name.as_ptr(), 0o600) };
            assert_eq!(made, 0, "{}", io::Error::last_os_error());
        }

        #[test]
        fn a_link_to_a_regular_file_is_read() {
            let (_temp, dir) = dir();
            file(&dir, 3);
            symlink("file", dir.join("link")).unwrap();
            assert_eq!(read(&dir.join("link"), 10).unwrap(), b"xxx");
        }

        /// As long as it is read whole: a pipe says it has no bytes too.
        #[test]
        fn a_pipe_of_any_length_is_read_when_it_is_open() {
            let (_temp, dir) = dir();
            let path = dir.join("pipe");
            pipe(&path);
            let length = usize::try_from(ENDLESS).unwrap() + 1;
            let writer = {
                let path = path.clone();
                std::thread::spawn(move || fs::write(path, vec![b'x'; length]).unwrap())
            };
            let read = read_all(File::open(&path).unwrap());
            assert_eq!(read.unwrap().len(), length);
            writer.join().unwrap();
        }

        #[test]
        fn a_pipe_is_opened_as_one_only_when_it_is_one_at_the_look_and_the_open() {
            let (_temp, dir) = dir();
            let (path, plain) = (dir.join("pipe"), file(&dir, 3));
            pipe(&path);
            let writer = {
                let path = path.clone();
                std::thread::spawn(move || fs::write(path, "late").unwrap())
            };
            let read = open_pipe(&path).and_then(read_all);
            assert_eq!(read.unwrap(), b"late");
            writer.join().unwrap();
            assert_refused(open_pipe(&plain), Refusal::NoPipeNow);
            assert_failed(open_pipe(&dir.join("gone")), io::ErrorKind::NotFound);
            let exchange = || fs::rename(&plain, &path).unwrap();
            assert_refused(open_pipe_after(&path, exchange), Refusal::NoPipeNow);
        }

        /// A lease on `path`, given back after `held` (`None`: when the
        /// handle is dropped).
        #[cfg(target_os = "linux")]
        fn lease(path: &Path, held: Option<Duration>) -> Option<File> {
            use std::os::fd::AsRawFd;
            /// Of `<fcntl.h>`, not in `libc`: the signal that says the
            /// lease is asked back, SIGIO by default, which would end us.
            const F_SETSIG: i32 = 10;
            let file = File::options().read(true).write(true).open(path).unwrap();
            for (command, value) in [(F_SETSIG, libc::SIGURG), (libc::F_SETLEASE, libc::F_WRLCK)] {
                let set = || {
                    // SAFETY: fcntl with integer arguments on an open descriptor.
                    let set = unsafe { libc::fcntl(file.as_raw_fd(), command, value) };
                    (set == 0)
                        .then_some(())
                        .ok_or_else(io::Error::last_os_error)
                };
                // A program that a test beside this one starts has the file
                // open too until it runs, and as long there is no lease.
                let began = Instant::now();
                let mut done = set();
                while began.elapsed() < Duration::from_secs(10)
                    && matches!(&done, Err(error) if error.kind() == io::ErrorKind::WouldBlock)
                {
                    std::thread::sleep(Duration::from_millis(1));
                    done = set();
                }
                done.unwrap();
            }
            let Some(held) = held else {
                return Some(file);
            };
            std::thread::spawn(move || {
                std::thread::sleep(held);
                drop(file);
            });
            None
        }

        #[cfg(target_os = "linux")]
        #[test]
        fn a_file_whose_lease_is_given_back_is_read() {
            let (_temp, dir) = dir();
            let path = file(&dir, 3);
            lease(&path, Some(Duration::from_millis(100)));
            assert_eq!(read(&path, 10).unwrap(), b"xxx");
        }

        /// The first takes all the time there is, the second none.
        #[cfg(target_os = "linux")]
        #[test]
        fn files_whose_leases_are_kept_are_waited_for_together() {
            let (_temp, dir) = dir();
            // Long enough that a busy machine does not hold the second open for it.
            let time = Duration::from_secs(2);
            let patience = Patience::of(time);
            let mut took = Vec::new();
            for name in ["a", "b"] {
                let path = dir.join(name);
                fs::write(&path, "x").unwrap();
                let _held = lease(&path, None);
                let began = std::time::Instant::now();
                assert_failed(open_within(&path, &patience), io::ErrorKind::WouldBlock);
                took.push(began.elapsed());
            }
            assert!(took[0] >= time, "{took:?}");
            assert!(took[1] < time, "{took:?}");
        }

        #[test]
        fn a_pipe_a_socket_and_a_device_are_refused_also_through_a_link() {
            let (_temp, dir) = dir();
            pipe(&dir.join("pipe"));
            let _bound = UnixListener::bind(dir.join("socket")).unwrap();
            for (target, refusal) in [
                (dir.join("pipe"), Refusal::NamedPipe),
                (dir.join("socket"), Refusal::Socket),
                (PathBuf::from("/dev/null"), Refusal::Device),
            ] {
                let link = dir.join("link");
                symlink(&target, &link).unwrap();
                for path in [&target, &link] {
                    assert_refused(open(path), refusal);
                    assert_refused(read(path, 10), refusal);
                }
                fs::remove_file(&link).unwrap();
            }
        }

        #[test]
        fn the_null_device_is_known_through_a_link_and_no_other_is() {
            let (_temp, dir) = dir();
            symlink("/dev/null", dir.join("null")).unwrap();
            assert!(is_null_device(Path::new("/dev/null")));
            assert!(is_null_device(&dir.join("null")));
            assert!(!is_null_device(Path::new("/dev/zero")));
            assert!(!is_null_device(&file(&dir, 0)));
            assert!(!is_null_device(&dir.join("gone")));
        }

        /// The first look finds a regular file; the open, which would
        /// wait for ever for a pipe's writer, finds what took its place.
        #[test]
        fn what_takes_the_place_of_the_file_after_the_look_is_refused() {
            let (_temp, dir) = dir();
            let path = file(&dir, 3);
            pipe(&dir.join("pipe"));
            for (target, refusal) in [
                (dir.join("pipe"), Refusal::NamedPipe),
                (PathBuf::from("/dev/null"), Refusal::Device),
            ] {
                fs::write(dir.join("new"), "x").unwrap();
                fs::rename(dir.join("new"), &path).unwrap();
                let exchange = || {
                    fs::remove_file(&path).unwrap();
                    symlink(&target, &path).unwrap();
                };
                assert_refused(
                    read_after(&path, 10, &Patience::default(), exchange),
                    refusal,
                );
            }
        }
    }
}
