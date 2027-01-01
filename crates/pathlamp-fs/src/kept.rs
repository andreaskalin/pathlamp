//! The files of what a project keeps between runs, in the state
//! directory. Only one that is missing is empty: one that cannot be
//! parsed is copied aside before it is written over, and one that cannot
//! be read is not written over.

use std::io::{self, Read as _};
use std::path::{Path, PathBuf};
use std::time::Duration;

use pathlamp_platform::private::{self, Lock};
use pathlamp_platform::regular::{self, Blocked, Refusal, Unread};

use crate::left_out::leave_out;

/// What is at the place of a state file.
#[derive(Debug)]
pub enum Kept<T> {
    Missing,
    Read(T),
    /// It holds these bytes, which could not be parsed.
    Damaged(Vec<u8>),
    /// Something is there, and cannot be read.
    Unreadable(Blocked),
}

/// Why a state file was not written.
#[derive(Debug)]
pub enum NotWritten {
    /// What is there cannot be read, and stays.
    Unreadable { file: PathBuf, why: Blocked },
    /// The writing failed.
    Failed { file: PathBuf, error: io::Error },
}

impl NotWritten {
    /// For a write that no command answers for: has the sessions tell
    /// their reader of it.
    pub fn tell(&self) {
        match self {
            NotWritten::Unreadable { file, why } => leave_out(file, Refusal::NotWritten(*why)),
            NotWritten::Failed { file, error } => {
                leave_out(file, Refusal::WriteFailed(error.kind()));
            }
        }
    }
}

/// How long a command waits for another session to have written, unless
/// its owner says otherwise.
pub const LOCK_PATIENCE: Duration = Duration::from_millis(50);

/// Takes the lock of what is kept of kind `kind` under the state
/// directory `dir`, the file `<dir>/<kind>.lock`, which is to be held
/// from the reading of such a file until it is written again, so that no
/// other session writes between. Waits `patience` at most
/// ([`LOCK_PATIENCE`] for a command); `None` is to go on without, as
/// [`private::lock`] says.
pub fn lock_kept(dir: &Path, kind: &str, patience: Duration) -> Option<Lock> {
    private::private_dir_all(dir).ok()?;
    private::lock(&dir.join(format!("{kind}.lock")), patience)
}

/// Reads the state file at `file`, which `parse` makes something of, or
/// nothing when it is damaged. Changes nothing.
pub fn read_kept<T>(file: &Path, parse: impl FnOnce(&[u8]) -> Option<T>) -> Kept<T> {
    let unread = match regular::read(file, u64::MAX) {
        Ok(bytes) => {
            return match parse(&bytes) {
                Some(value) => Kept::Read(value),
                None => Kept::Damaged(bytes),
            };
        }
        Err(unread) => unread,
    };
    // A link to nothing is not found by a read, and is there all the same.
    let looked = file.symlink_metadata();
    if let Err(error) = &looked
        && matches!(
            error.kind(),
            io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
        )
    {
        return Kept::Missing;
    }
    Kept::Unreadable(match unread {
        Unread::Refused(Refusal::NamedPipe) => Blocked::NamedPipe,
        Unread::Refused(Refusal::Socket) => Blocked::Socket,
        Unread::Refused(Refusal::Device) => Blocked::Device,
        Unread::Refused(_) => Blocked::Other,
        Unread::Failed(error)
            if error.kind() == io::ErrorKind::NotFound
                && looked.is_ok_and(|there| there.is_symlink()) =>
        {
            Blocked::LinkToNothing
        }
        Unread::Failed(error) => Blocked::Failed(error.kind()),
    })
}

/// Writes `bytes` as the state file at `file` below the state directory
/// `dir`, creating the directories, private to the reader. The file is
/// whole or absent at every moment. What is there and `parses` does not
/// take is first copied beside it, and the sessions tell their reader.
pub fn write_kept(
    dir: &Path,
    file: &Path,
    bytes: &[u8],
    parses: impl FnOnce(&[u8]) -> bool,
) -> Result<(), NotWritten> {
    let there = read_kept(file, |bytes| parses(bytes).then_some(()));
    if let Kept::Unreadable(why) = there {
        let file = file.to_path_buf();
        return Err(NotWritten::Unreadable { file, why });
    }
    replace(dir, file, bytes, there).map_err(|error| {
        let file = file.to_path_buf();
        NotWritten::Failed { file, error }
    })
}

/// Writes `bytes` over what was found `there`.
fn replace(dir: &Path, file: &Path, bytes: &[u8], there: Kept<()>) -> io::Result<()> {
    private::private_dir_all(dir)?;
    if let Some(parent) = file.parent() {
        private::private_dir_all(parent)?;
    }
    if let Kept::Damaged(damaged) = there {
        leave_out(&keep_aside(file, &damaged)?, Refusal::Unparsed);
    }
    private::write_private_atomic(file, bytes)
}

/// Copies `bytes`, what `file` holds, to `<file>.damaged`, or when that
/// name is taken to `<file>.damaged.2` and so on; a name that has these
/// bytes already is the copy, and nothing is written: a write that fails
/// time after time would else add one each time. It is a copy and no
/// rename: nothing is replaced under either name, and what another
/// session has just written at `file` is not moved away as damaged.
fn keep_aside(file: &Path, bytes: &[u8]) -> io::Result<PathBuf> {
    let mut number = 1_u64;
    loop {
        let mut name = file.file_name().unwrap_or_default().to_os_string();
        name.push(".damaged");
        if number > 1 {
            name.push(format!(".{number}"));
        }
        let aside = file.with_file_name(name);
        match private::write_private_new(&aside, bytes) {
            Ok(()) => return Ok(aside),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                if holds(&aside, bytes) {
                    return Ok(aside);
                }
                number += 1;
            }
            Err(error) => return Err(error),
        }
    }
}

/// Whether `path` is a regular file, and no link to one, that holds
/// `bytes`. No more is read of it than that takes.
fn holds(path: &Path, bytes: &[u8]) -> bool {
    let (Some(dir), Some(name)) = (path.parent(), path.file_name()) else {
        return false;
    };
    let Ok(file) = regular::open_below(dir, Path::new(name)) else {
        return false;
    };
    let size = bytes.len() as u64;
    if !file.metadata().is_ok_and(|there| there.len() == size) {
        return false;
    }
    let mut there = Vec::new();
    file.take(size + 1).read_to_end(&mut there).is_ok() && there == bytes
}
