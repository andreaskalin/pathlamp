//! Searching a tree: the walk, read and match behind `search.tree`.
//! The files are those [`codeless_fs::walk_while`] lists (text files,
//! by the ignore rules), read one at a time and matched with a
//! [`Matcher`]; what matched goes to the caller as each file is done,
//! so nothing is buffered beyond one file. This module does I/O: it
//! reads the files it walks.

use std::path::Path;

use codeless_fs::{WalkOptions, walk_while};
use codeless_text::TextStore;

use crate::{MatchedLine, Matcher};

/// What a search read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Searched {
    /// The files read and matched, with or without a match.
    pub files: usize,
}

/// Searches the text files under `root` with `matcher`, in walk order.
/// `found` is given each file with a matching line, as its path under
/// `root` and its matching lines; `keep_going` is asked at every entry
/// of the walk, and the search ends when it says no. A file that
/// cannot be read is left out, as the walk leaves out what it cannot
/// read: a search never fails.
pub fn search(
    root: &Path,
    options: WalkOptions,
    matcher: &Matcher,
    keep_going: impl FnMut() -> bool,
    mut found: impl FnMut(&Path, Vec<MatchedLine>),
) -> Searched {
    let mut searched = Searched::default();
    for path in walk_while(root, options, keep_going) {
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        searched.files += 1;
        let lines = matcher.lines(&TextStore::from_bytes(&bytes));
        if !lines.is_empty() {
            found(&path, lines);
        }
    }
    searched
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::fs;
    use std::path::PathBuf;

    use super::*;
    use crate::{Mode, Query};

    fn dir(name: &str) -> PathBuf {
        let base = std::env::temp_dir().join(format!(
            "codeless-search-tree-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        base
    }

    fn write(root: &Path, file: &str, content: &[u8]) {
        let path = root.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    /// Two files that match, one that does not, an ignored one that
    /// would, and a binary one that would.
    fn tree(name: &str) -> PathBuf {
        let root = dir(name);
        write(&root, ".gitignore", b"build/\n");
        write(&root, "a/main.rs", b"// start\nfn main() {}\n");
        write(&root, "a/lib.rs", b"pub fn lib() {}\n");
        write(&root, "b/main.rs", b"fn main() {\n}\nfn main_too() {}\n");
        write(&root, "build/gen.rs", b"fn main() {}\n");
        write(&root, "c/blob.bin", b"fn main\0\0\0");
        root
    }

    fn matcher(pattern: &str) -> Matcher {
        Matcher::new(&Query {
            pattern: pattern.into(),
            ..Query::default()
        })
        .unwrap()
    }

    /// What `search` found, as `path:line text`, paths relative to
    /// `root`, and what it read.
    fn searched(root: &Path, pattern: &str) -> (Vec<String>, Searched) {
        let mut found = Vec::new();
        let searched = search(
            root,
            WalkOptions::default(),
            &matcher(pattern),
            || true,
            |path, lines| {
                let path = path.strip_prefix(root).unwrap().to_string_lossy();
                for line in lines {
                    found.push(format!("{}:{} {}", path, line.line, line.text));
                }
            },
        );
        (found, searched)
    }

    #[test]
    fn a_search_finds_the_matching_lines_of_every_text_file_in_walk_order() {
        let root = tree("finds");
        let (found, searched) = searched(&root, "fn main");
        assert_eq!(
            found,
            [
                "a/main.rs:2 fn main() {}",
                "b/main.rs:1 fn main() {",
                "b/main.rs:3 fn main_too() {}",
            ]
        );
        // a/lib.rs, a/main.rs, b/main.rs; not the dotfile, the ignored
        // file nor the binary one.
        assert_eq!(searched.files, 3);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_search_with_no_match_reads_every_file_and_finds_nothing() {
        let root = tree("nothing");
        let (found, searched) = searched(&root, "zebra");
        assert!(found.is_empty(), "{found:?}");
        assert_eq!(searched.files, 3);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_search_uses_the_matchers_options() {
        let root = tree("options");
        let regex = Matcher::new(&Query {
            pattern: r"^pub\s".into(),
            mode: Mode::Regex,
            ..Query::default()
        })
        .unwrap();
        let mut found = Vec::new();
        search(
            &root,
            WalkOptions::default(),
            &regex,
            || true,
            |path, _| found.push(path.strip_prefix(&root).unwrap().to_path_buf()),
        );
        assert_eq!(found, [PathBuf::from("a/lib.rs")]);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_search_stops_at_the_next_entry_once_keep_going_says_no() {
        let root = tree("stops");
        let stop = Cell::new(false);
        let mut found = 0;
        let searched = search(
            &root,
            WalkOptions::default(),
            &matcher("fn main"),
            || !stop.get(),
            |_, _| {
                found += 1;
                stop.set(true);
            },
        );
        assert_eq!(found, 1);
        assert!(searched.files < 3, "{searched:?}");
        fs::remove_dir_all(root).unwrap();
    }
}
