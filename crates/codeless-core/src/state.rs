//! Where what a project keeps between runs is written.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use codeless_platform::private;
use serde::Serialize;
use serde::de::DeserializeOwned;

/// The state directory of the session: the user's, which its owner
/// sets ([`Session::set_state_dir`](crate::Session::set_state_dir)),
/// or none, which a new session has and for which nothing is written.
#[derive(Default)]
pub(crate) struct StateDir(pub(crate) Option<PathBuf>);

/// What a command keeps of kind `kind` for the project `key`: the file
/// `<dir>/<kind>/<key>.json`, read whole. A file that is missing,
/// unreadable or malformed is `T::default()`, never an error.
pub(crate) fn read<T: DeserializeOwned + Default>(dir: &Path, kind: &str, key: &str) -> T {
    fs::read(file(dir, kind, key))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

/// Writes `value` as what is kept of kind `kind` for the project `key`,
/// creating the directory, in place of what was there: the file is
/// whole or absent at every moment, since it is written beside itself,
/// under a name of this write's own, and renamed.
pub(crate) fn write<T: Serialize>(dir: &Path, kind: &str, key: &str, value: &T) -> io::Result<()> {
    let file = file(dir, kind, key);
    private::private_dir_all(dir)?;
    if let Some(parent) = file.parent() {
        private::private_dir_all(parent)?;
    }
    let bytes = serde_json::to_vec(value).map_err(io::Error::other)?;
    private::write_private_atomic(&file, &bytes)
}

fn file(dir: &Path, kind: &str, key: &str) -> PathBuf {
    dir.join(kind).join(format!("{key}.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_directories_and_the_file_are_private_to_the_reader() {
        let root =
            std::env::temp_dir().join(format!("codeless-state-private-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let dir = root.join("state");
        write(&dir, "bookmarks", "key", &vec!["a"]).unwrap();
        for path in [
            dir.clone(),
            dir.join("bookmarks"),
            file(&dir, "bookmarks", "key"),
        ] {
            assert!(
                codeless_platform::private::is_private(&path).unwrap(),
                "{path:?}"
            );
        }
        fs::remove_dir_all(root).unwrap();
    }
}
