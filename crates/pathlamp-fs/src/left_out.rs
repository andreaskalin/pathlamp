//! The files of a project that are left out because they are not ones to
//! read ([`Refusal`]): an `.editorconfig`, an ignore file, an index.
//!
//! What reads them (a walk, a file being opened, on any thread) goes on
//! as if they were not there and has no answer to put them in, so they
//! are noted here, for the process, and a session tells its reader with
//! an [`Untold`] of its own.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};

use pathlamp_platform::paths;
use pathlamp_platform::regular::{self, Refusal, Unread};

/// The largest settings file that is read, in bytes.
const LARGEST_SETTINGS: u64 = 1 << 20;

/// A file that was left out, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeftOut {
    pub path: PathBuf,
    pub why: Refusal,
}

impl fmt::Display for LeftOut {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} is left out: it {}", self.path.display(), self.why)
    }
}

/// The files left out by this process, each with the number of the last
/// time, which counts them all.
#[derive(Default)]
struct Record {
    times: u64,
    files: HashMap<PathBuf, (u64, Refusal)>,
}

static RECORD: LazyLock<Mutex<Record>> = LazyLock::new(Mutex::default);

fn record() -> MutexGuard<'static, Record> {
    RECORD.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Notes that the file at `path` was left out.
pub fn leave_out(path: &Path, why: Refusal) {
    // The file itself may be a link, which is the one to name.
    let place = path.parent().and_then(|dir| paths::canonicalize(dir).ok());
    let path = match (place, path.file_name()) {
        (Some(dir), Some(name)) => dir.join(name),
        _ => path.to_path_buf(),
    };
    let mut record = record();
    record.times += 1;
    let time = record.times;
    record.files.insert(path, (time, why));
}

/// The content of the settings file at `path`, when there is one. One
/// that is not to be read is noted as left out; what cannot be opened
/// as a file (a directory, a link to nothing) is as no file.
pub(crate) fn settings(path: &Path) -> Option<Vec<u8>> {
    match regular::read(path, LARGEST_SETTINGS) {
        Ok(bytes) => Some(bytes),
        Err(Unread::Refused(why)) => {
            leave_out(path, why);
            None
        }
        Err(Unread::Failed(_)) => None,
    }
}

/// The files left out since it was made that it has not told yet.
#[derive(Debug)]
pub struct Untold {
    /// The number of the last time that was looked at.
    seen: u64,
    told: HashSet<PathBuf>,
}

impl Untold {
    /// Tells what is left out from now on.
    #[allow(clippy::new_without_default)]
    pub fn new() -> Untold {
        Untold {
            seen: record().times,
            told: HashSet::new(),
        }
    }

    /// The files left out since the last call, in the order they were
    /// last left out, each only the first time.
    pub fn take(&mut self) -> Vec<LeftOut> {
        let record = record();
        if record.times == self.seen {
            return Vec::new();
        }
        let mut files: Vec<(u64, LeftOut)> = record
            .files
            .iter()
            .filter(|(path, (time, _))| *time > self.seen && !self.told.contains(*path))
            .map(|(path, (time, why))| {
                let (path, why) = (path.clone(), *why);
                (*time, LeftOut { path, why })
            })
            .collect();
        self.seen = record.times;
        drop(record);
        files.sort_by_key(|(time, _)| *time);
        let files: Vec<LeftOut> = files.into_iter().map(|(_, file)| file).collect();
        self.told.extend(files.iter().map(|file| file.path.clone()));
        files
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What `untold` tells of the files in `dir`: tests beside this one
    /// may leave out others.
    fn told(untold: &mut Untold, dir: &Path) -> Vec<LeftOut> {
        let mut told = untold.take();
        told.retain(|file| file.path.starts_with(dir));
        told
    }

    fn dir() -> (tempfile::TempDir, PathBuf) {
        let handle = tempfile::Builder::new()
            .prefix("pathlamp-left-out-")
            .tempdir()
            .unwrap();
        let path = paths::canonicalize(handle.path()).unwrap();
        (handle, path)
    }

    #[test]
    fn each_file_is_told_once_to_each_that_asks() {
        let (_temp, dir) = dir();
        let (a, b) = (dir.join("a"), dir.join("b"));
        let mut first = Untold::new();
        assert_eq!(told(&mut first, &dir), []);
        leave_out(&a, Refusal::Device);
        leave_out(&b, Refusal::LargerThan(8));
        leave_out(&a, Refusal::Device);
        let paths = |told: Vec<LeftOut>| -> Vec<PathBuf> {
            told.into_iter().map(|file| file.path).collect()
        };
        assert_eq!(paths(told(&mut first, &dir)), [b.clone(), a.clone()]);
        leave_out(&a, Refusal::Device);
        assert_eq!(told(&mut first, &dir), []);

        // One made later knows nothing of before, and tells what is left
        // out again.
        let mut second = Untold::new();
        assert_eq!(told(&mut second, &dir), []);
        leave_out(&b, Refusal::NamedPipe);
        assert_eq!(paths(told(&mut second, &dir)), [b]);
        assert_eq!(told(&mut first, &dir), []);
    }

    #[test]
    fn a_file_has_one_path_whatever_it_was_reached_by() {
        let (_temp, dir) = dir();
        std::fs::create_dir(dir.join("sub")).unwrap();
        let mut untold = Untold::new();
        leave_out(&dir.join("sub/../a"), Refusal::Socket);
        leave_out(&dir.join("a"), Refusal::Socket);
        assert_eq!(
            told(&mut untold, &dir),
            [LeftOut {
                path: dir.join("a"),
                why: Refusal::Socket
            }]
        );
    }

    #[test]
    fn a_message_has_the_path_and_the_reason() {
        let file = LeftOut {
            path: PathBuf::from("/a/.gitignore"),
            why: Refusal::NamedPipe,
        };
        assert_eq!(
            file.to_string(),
            "/a/.gitignore is left out: it is a named pipe"
        );
    }
}
