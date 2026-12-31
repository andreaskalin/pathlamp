//! The files of a project that are left out because they are not ones to
//! read ([`Refusal`]): an `.editorconfig`, an ignore file, an index; and
//! those of which a part does not hold. So are the files of the state
//! directory that are kept aside or not written over ([`crate::kept`]).
//!
//! What reads them (a walk, a file being opened, on any thread) goes on
//! as if they were not there and has no answer to put them in, so they
//! are noted here, for the process, and a session tells its reader with
//! an [`Untold`] of its own.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};

use pathlamp_platform::links::Why;
use pathlamp_platform::paths;
use pathlamp_platform::regular::{self, Patience, Refusal, Unread};
use pathlamp_platform::sight::Sight;

/// The largest settings file that is read, in bytes. What the patterns
/// of an ignore file are made into takes hundreds of times as much.
const LARGEST: u64 = 128 << 10;

/// The bytes of all ignore files that are read for one walk.
const ALL_IGNORE_FILES: u64 = 1 << 20;

/// The bytes of all `.editorconfig` files that are read for one file.
const ALL_EDITORCONFIGS: u64 = 256 << 10;

/// A file that was left out, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeftOut {
    pub path: PathBuf,
    pub why: Refusal,
}

impl fmt::Display for LeftOut {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let path = self.path.display();
        write!(f, "{path} {}: {}", self.how(), self.because())
    }
}

impl LeftOut {
    /// What the file is, to go after its name: "is left out", or that
    /// this is so for a part of it; or what became of a state file.
    pub fn how(&self) -> &'static str {
        match self.why {
            Refusal::InPart(_) => "is left out in part",
            Refusal::Unparsed => "is kept aside",
            Refusal::NotWritten(_) => "is not written over",
            Refusal::WriteFailed(_) => "is not written",
            _ => "is left out",
        }
    }

    /// The reason, to go after [`how`](LeftOut::how) and a colon.
    pub fn because(&self) -> String {
        match self.why {
            Refusal::WriteFailed(kind) => kind.to_string(),
            why => format!("it {why}"),
        }
    }

    /// Whether it is a state file, of which each reason is told, and which
    /// is not counted with the settings files.
    pub fn of_state(&self) -> bool {
        of_state(self.why)
    }
}

fn of_state(why: Refusal) -> bool {
    matches!(
        why,
        Refusal::Unparsed | Refusal::NotWritten(_) | Refusal::WriteFailed(_)
    )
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
    note(path, why);
}

/// Notes that the file was left out that is at `path` as it is written.
fn note(path: PathBuf, why: Refusal) {
    let mut record = record();
    record.times += 1;
    let time = record.times;
    record.files.insert(path, (time, why));
}

/// The settings files that belong together, the ignore files of one walk
/// or the `.editorconfig` files above one file: they share the bytes and
/// the time there are for them.
pub(crate) struct SettingsFiles {
    /// The bytes there are for all of them.
    most: u64,
    bytes_left: u64,
    patience: Patience,
    /// By which it is told whether a file leads away.
    sight: Sight,
    full: bool,
}

impl SettingsFiles {
    pub(crate) fn ignore_files(patience: Patience) -> SettingsFiles {
        SettingsFiles::new(ALL_IGNORE_FILES, patience)
    }

    pub(crate) fn editorconfigs() -> SettingsFiles {
        SettingsFiles::new(ALL_EDITORCONFIGS, Patience::default())
    }

    fn new(most: u64, patience: Patience) -> SettingsFiles {
        SettingsFiles {
            most,
            bytes_left: most,
            patience,
            sight: Sight::default(),
            full: false,
        }
    }

    /// The same, looked at in `sight`.
    pub(crate) fn in_sight(self, sight: Sight) -> SettingsFiles {
        SettingsFiles { sight, ..self }
    }

    /// The content of the settings file at `path`, one of the directory
    /// `dir`, which is the reader's own, when there is one. One
    /// that is not to be read, or that the system does not let be read, is
    /// noted as left out, and so is one that leads away from `dir`, which is
    /// not looked at; what cannot be opened as a file (a directory, a
    /// link to nothing) is as no file. One for
    /// which there are not enough bytes left is left out; a smaller one
    /// after it may still be read.
    pub(crate) fn read(&mut self, dir: &Path, path: &Path) -> Option<Vec<u8>> {
        if let Some(why) = self.sight.leads(path, dir).away() {
            // Whether there is one that may not be looked at, nobody knows.
            if why != Why::Unseen {
                // The real path of its directory may be behind the link.
                note(paths::plain(path.to_path_buf()), Refusal::LeadsAway(why));
            }
            return None;
        }
        let read = regular::read_within(path, LARGEST, &self.patience);
        let read = read.and_then(
            |bytes| match self.bytes_left.checked_sub(bytes.len() as u64) {
                Some(left) => {
                    self.bytes_left = left;
                    Ok(bytes)
                }
                None => {
                    self.full = true;
                    Err(Unread::Refused(Refusal::NoRoomIn(self.most)))
                }
            },
        );
        noted(path, read)
    }

    /// Whether one was left out because of the others.
    pub(crate) fn are_full(&self) -> bool {
        self.full
    }
}

/// What was `read` of the file at `path`, which is noted when it is there
/// and was not read.
fn noted(path: &Path, read: Result<Vec<u8>, Unread>) -> Option<Vec<u8>> {
    let why = match read {
        Ok(bytes) => return Some(bytes),
        Err(Unread::Refused(why)) => Some(why),
        Err(Unread::Failed(error)) => regular::unreadable(path, &error),
    };
    if let Some(why) = why {
        leave_out(path, why);
    }
    None
}

/// What is remembered of a file that was told of.
fn told_as(path: &Path, why: Refusal) -> (PathBuf, Option<Refusal>) {
    (path.to_path_buf(), of_state(why).then_some(why))
}

/// The files left out since it was made that it has not told yet.
#[derive(Debug)]
pub struct Untold {
    /// The number of the last time that was looked at.
    seen: u64,
    /// A state file is told again for another reason.
    told: HashSet<(PathBuf, Option<Refusal>)>,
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
    /// last left out, each only the first time; a state file the first
    /// time for each reason.
    pub fn take(&mut self) -> Vec<LeftOut> {
        let record = record();
        if record.times == self.seen {
            return Vec::new();
        }
        let mut files: Vec<(u64, LeftOut)> = record
            .files
            .iter()
            .filter(|(path, (time, why))| {
                *time > self.seen && !self.told.contains(&told_as(path, *why))
            })
            .map(|(path, (time, why))| {
                let (path, why) = (path.clone(), *why);
                (*time, LeftOut { path, why })
            })
            .collect();
        self.seen = record.times;
        drop(record);
        files.sort_by_key(|(time, _)| *time);
        let files: Vec<LeftOut> = files.into_iter().map(|(_, file)| file).collect();
        let told = files.iter().map(|file| told_as(&file.path, file.why));
        self.told.extend(told);
        files
    }
}

#[cfg(test)]
mod tests {
    use std::io;
    use std::sync::Arc;

    use pathlamp_platform::links::Node;
    use pathlamp_platform::os::Os;
    use pathlamp_platform::sight::Look;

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

    /// A disk where nothing may be looked at.
    struct Denied;

    impl Look for Denied {
        fn exists(&self, _: &Path) -> bool {
            false
        }

        fn canonicalize(&self, _: &Path) -> io::Result<PathBuf> {
            Err(io::ErrorKind::PermissionDenied.into())
        }

        fn node(&self, _: &Path) -> io::Result<Node> {
            Err(io::ErrorKind::PermissionDenied.into())
        }
    }

    /// Nobody knows whether there is one, as in a directory that cannot be
    /// looked into.
    #[test]
    fn a_settings_file_that_may_not_be_looked_at_is_not_told_of() {
        let (_temp, dir) = dir();
        let file = dir.join(".editorconfig");
        std::fs::write(&file, "root = true\n").unwrap();
        let mut untold = Untold::new();
        let sight = Sight::new(Os::Windows, Arc::new(Denied));
        let mut files = SettingsFiles::editorconfigs().in_sight(sight);
        assert_eq!(files.read(&dir, &file), None);
        assert_eq!(told(&mut untold, &dir), []);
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
        let file = LeftOut {
            why: Refusal::InPart("has a long line"),
            ..file
        };
        assert_eq!(
            file.to_string(),
            "/a/.gitignore is left out in part: it has a long line"
        );
    }
}
