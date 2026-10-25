//! `search.files`: finding a file by a few characters of its path.

use std::path::Path;

use codeless_command::{CommandSpec, Context, Error, Layer, RegisterError, Registry, Stability};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::open::Open;

/// The most paths the list holds: stub.
const FILE_CAP: usize = 0;

#[derive(Deserialize, JsonSchema)]
struct FilesParams {
    /// The characters to look for, in order, in each file's path.
    pattern: String,
    /// The directory whose files are listed.
    #[serde(default)]
    path: Option<String>,
    /// Walk the tree again.
    #[serde(default)]
    refresh: bool,
    /// The most matches to give.
    #[serde(default)]
    limit: Option<usize>,
}

#[derive(Serialize, JsonSchema)]
struct Found {}

/// Lists the text files under `root`: stub.
fn list_files(
    _root: &Path,
    _base: &Path,
    _cap: usize,
    _keep_going: impl FnMut() -> bool,
    _found: impl FnMut(String),
) -> bool {
    false
}

fn find(_context: &mut Context<'_, Open>, _p: FilesParams) -> Result<Found, Error> {
    Err(Error::internal("search.unimplemented", "not yet"))
}

pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register_with_context(
        CommandSpec::new(
            "search.files",
            Layer::Session,
            Stability::Unstable,
            "Finds files by a fuzzy `pattern`.",
        ),
        find,
    )
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::*;

    /// A throwaway tree of the text files `a.txt` to `e.txt`.
    fn tree(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("cl-search-files-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        for file in ["a", "b", "c", "d", "e"] {
            fs::write(dir.join(format!("{file}.txt")), "text\n").unwrap();
        }
        fs::canonicalize(dir).unwrap()
    }

    fn listed(root: &Path, cap: usize) -> (Vec<String>, bool) {
        let mut files = Vec::new();
        let capped = list_files(root, root, cap, || true, |path| files.push(path));
        (files, capped)
    }

    #[test]
    fn the_list_stops_at_the_cap_and_says_it_is_capped() {
        let root = tree("cap");
        let (files, capped) = listed(&root, 3);
        fs::remove_dir_all(&root).unwrap();
        assert_eq!(files, ["a.txt", "b.txt", "c.txt"]);
        assert!(capped);
    }

    #[test]
    fn a_tree_that_fits_the_cap_is_listed_whole_and_not_capped() {
        let root = tree("fits");
        let (files, capped) = listed(&root, 5);
        fs::remove_dir_all(&root).unwrap();
        assert_eq!(files, ["a.txt", "b.txt", "c.txt", "d.txt", "e.txt"]);
        assert!(!capped);
    }

    #[test]
    fn the_cap_of_the_session_is_a_hundred_thousand_paths() {
        assert_eq!(FILE_CAP, 100_000);
    }
}
