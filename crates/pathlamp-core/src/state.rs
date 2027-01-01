//! Where what a project keeps between runs is written.

use std::path::{Path, PathBuf};
use std::time::Duration;

use pathlamp_fs::{Kept, LOCK_PATIENCE, NotWritten, read_kept, write_kept};
use serde::Serialize;
use serde::de::DeserializeOwned;

/// The state directory of the session: the user's, which its owner
/// sets ([`Session::set_state_dir`](crate::Session::set_state_dir)),
/// or none, which a new session has and for which nothing is written.
#[derive(Clone)]
pub(crate) struct StateDir {
    pub(crate) dir: Option<PathBuf>,
    /// How long a command waits for the lock of another session; past it
    /// the command writes without.
    pub(crate) patience: Duration,
}

impl Default for StateDir {
    fn default() -> StateDir {
        StateDir {
            dir: None,
            patience: LOCK_PATIENCE,
        }
    }
}

/// What is kept of kind `kind` for the project `key`, in the file
/// `<dir>/<kind>/<key>.json`, read whole.
pub(crate) fn read<T: DeserializeOwned>(dir: &Path, kind: &str, key: &str) -> Kept<T> {
    read_kept(&file(dir, kind, key), parse)
}

/// Writes `value` as what is kept of kind `kind` for the project `key`,
/// in place of what was there, as [`write_kept`] does.
pub(crate) fn write<T: Serialize + DeserializeOwned>(
    dir: &Path,
    kind: &str,
    key: &str,
    value: &T,
) -> Result<(), NotWritten> {
    let file = file(dir, kind, key);
    let bytes = serde_json::to_vec(value).map_err(|error| NotWritten::Failed {
        file: file.clone(),
        error: std::io::Error::other(error),
    })?;
    write_kept(dir, &file, &bytes, |there| parse::<T>(there).is_some())
}

fn parse<T: DeserializeOwned>(bytes: &[u8]) -> Option<T> {
    serde_json::from_slice(bytes).ok()
}

pub(crate) fn file(dir: &Path, kind: &str, key: &str) -> PathBuf {
    dir.join(kind).join(format!("{key}.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_directories_and_the_file_are_private_to_the_reader() {
        let root = tempfile::Builder::new()
            .prefix("pathlamp-state-private-")
            .tempdir()
            .unwrap();
        let dir = root.path().join("state");
        write(&dir, "bookmarks", "key", &vec![String::from("a")]).unwrap();
        for path in [
            dir.clone(),
            dir.join("bookmarks"),
            file(&dir, "bookmarks", "key"),
        ] {
            assert!(
                pathlamp_platform::private::is_private(&path).unwrap(),
                "{path:?}"
            );
        }
    }
}
