//! The files of what a project keeps between runs, in the state
//! directory. Only one that is missing is empty: one that cannot be
//! parsed is copied aside before it is written over, and one that cannot
//! be read is not written over.

use std::io::{self, Read as _};
use std::path::{Path, PathBuf};

use pathlamp_platform::private;
use pathlamp_platform::regular::{self, Refusal, Unread};

use crate::left_out::leave_out;

/// What is at the place of a state file.
#[derive(Debug)]
pub enum Kept<T> {
    Missing,
    Read(T),
    /// It holds these bytes, which could not be parsed.
    Damaged(Vec<u8>),
    /// Something is there, and cannot be read: no permission, an I/O
    /// error, a directory, a pipe, a link to nothing.
    Unreadable(io::Error),
}

/// Why a state file was not written.
#[derive(Debug)]
pub enum NotWritten {
    /// What is there cannot be read, and stays.
    Unreadable { file: PathBuf, error: io::Error },
    /// The writing failed.
    Failed(io::Error),
}

impl NotWritten {
    /// For a write that no command answers for: has the sessions tell
    /// their reader of a file that is not written over.
    pub fn tell(&self) {
        if let NotWritten::Unreadable { file, error } = self {
            leave_out(file, Refusal::NotWritten(error.kind()));
        }
    }
}

impl From<io::Error> for NotWritten {
    fn from(error: io::Error) -> NotWritten {
        NotWritten::Failed(error)
    }
}

/// Reads the state file at `file`, which `parse` makes something of, or
/// nothing when it is damaged. Changes nothing.
pub fn read_kept<T>(file: &Path, parse: impl FnOnce(&[u8]) -> Option<T>) -> Kept<T> {
    let error = match regular::read(file, u64::MAX) {
        Ok(bytes) => {
            return match parse(&bytes) {
                Some(value) => Kept::Read(value),
                None => Kept::Damaged(bytes),
            };
        }
        Err(Unread::Failed(error)) => error,
        Err(refused) => refused.into(),
    };
    // A link to nothing is not found by a read, and is there all the same.
    match file.symlink_metadata() {
        Err(looked)
            if matches!(
                looked.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
            ) =>
        {
            Kept::Missing
        }
        _ => Kept::Unreadable(error),
    }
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
    if let Kept::Unreadable(error) = there {
        let file = file.to_path_buf();
        return Err(NotWritten::Unreadable { file, error });
    }
    private::private_dir_all(dir)?;
    if let Some(parent) = file.parent() {
        private::private_dir_all(parent)?;
    }
    if let Kept::Damaged(damaged) = there {
        leave_out(&keep_aside(file, &damaged)?, Refusal::Unparsed);
    }
    private::write_private_atomic(file, bytes)?;
    Ok(())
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
