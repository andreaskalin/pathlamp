//! Searching a tree: the walk, read and match behind `search.tree`.
//! The files are those [`codeless_fs::walk_typed_while`] lists (text files,
//! by the ignore rules), read one at a time and matched with a
//! [`Matcher`]; what matched goes to the caller as each file is done,
//! so nothing is buffered beyond one file. A search stops at the first
//! matching line beyond its cap. This module does I/O: it reads the
//! files it walks.

use std::path::{Path, PathBuf};

use codeless_fs::{FileTypes, WalkOptions, walk_typed_while};
use codeless_text::TextStore;

use crate::{MatchedLine, Matcher};

/// What a search read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Searched {
    /// The files read and matched, with or without a match.
    pub files: usize,
    /// A matching line beyond the cap was found: the search stopped
    /// there, having handed on the cap's worth.
    pub capped: bool,
}

/// Searches the text files under `root` with `matcher`, in walk order,
/// only those of `types` when given. `found` is given each file with a
/// matching line, as its path under `root` and its matching lines, at
/// most `cap` lines in all: the search ends at the first matching line
/// beyond them, which is not handed on. `keep_going` is asked at every
/// entry of the walk, and the search ends when it says no. A file that
/// cannot be read is left out, as the walk leaves out what it cannot
/// read: a search never fails.
pub fn search(
    root: &Path,
    options: WalkOptions,
    types: Option<&FileTypes>,
    matcher: &Matcher,
    cap: usize,
    keep_going: impl FnMut() -> bool,
    found: impl FnMut(&Path, Vec<MatchedLine>),
) -> Searched {
    read_and_match(
        walk_typed_while(root, options, types, keep_going),
        matcher,
        cap,
        found,
    )
}

/// Searches the files `paths` lists, in that order, as [`search`]
/// searches those it walks: up to `cap` matching lines, `keep_going`
/// asked before each file, and a file that cannot be read left out.
/// Nothing is checked about the files: the caller chose them.
pub fn search_list(
    paths: &[PathBuf],
    matcher: &Matcher,
    cap: usize,
    mut keep_going: impl FnMut() -> bool,
    found: impl FnMut(&Path, Vec<MatchedLine>),
) -> Searched {
    read_and_match(
        paths.iter().take_while(move |_| keep_going()).cloned(),
        matcher,
        cap,
        found,
    )
}

/// Reads and matches each of `files`, up to `cap` matching lines.
fn read_and_match(
    files: impl Iterator<Item = PathBuf>,
    matcher: &Matcher,
    cap: usize,
    mut found: impl FnMut(&Path, Vec<MatchedLine>),
) -> Searched {
    let mut searched = Searched::default();
    let mut room = cap;
    for path in files {
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        searched.files += 1;
        let mut lines = matcher.lines(&TextStore::from_bytes(&bytes));
        if lines.len() > room {
            lines.truncate(room);
            searched.capped = true;
        }
        room -= lines.len();
        if !lines.is_empty() {
            found(&path, lines);
        }
        if searched.capped {
            break;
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
            None,
            &matcher(pattern),
            usize::MAX,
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
            None,
            &regex,
            usize::MAX,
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
            None,
            &matcher("fn main"),
            usize::MAX,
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

    #[test]
    fn a_typed_search_reads_only_the_files_of_the_types() {
        let root = tree("typed");
        write(&root, "a/notes.md", b"fn main in prose\n");
        let types = FileTypes::new(&["markdown".to_owned()]).unwrap();
        let mut found = Vec::new();
        let searched = search(
            &root,
            WalkOptions::default(),
            Some(&types),
            &matcher("fn main"),
            usize::MAX,
            || true,
            |path, _| found.push(path.strip_prefix(&root).unwrap().to_path_buf()),
        );
        assert_eq!(found, [PathBuf::from("a/notes.md")]);
        assert_eq!(searched.files, 1);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_listed_search_reads_the_listed_files_in_order_and_nothing_else() {
        let root = tree("listed");
        let paths = [
            root.join("b/main.rs"),
            root.join("no/such.rs"),
            root.join("a/main.rs"),
        ];
        let mut found = Vec::new();
        let searched = search_list(
            &paths,
            &matcher("fn main"),
            usize::MAX,
            || true,
            |path, lines| {
                found.push((path.strip_prefix(&root).unwrap().to_path_buf(), lines.len()));
            },
        );
        assert_eq!(
            found,
            [
                (PathBuf::from("b/main.rs"), 2),
                (PathBuf::from("a/main.rs"), 1)
            ]
        );
        assert_eq!(searched.files, 2);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_listed_search_stops_before_the_next_file_once_keep_going_says_no() {
        let root = tree("listed-stops");
        let paths = [root.join("a/main.rs"), root.join("b/main.rs")];
        let asked = Cell::new(0);
        let mut found = 0;
        let searched = search_list(
            &paths,
            &matcher("fn main"),
            usize::MAX,
            || {
                asked.set(asked.get() + 1);
                asked.get() <= 1
            },
            |_, _| found += 1,
        );
        assert_eq!(found, 1);
        assert_eq!(searched.files, 1);
        fs::remove_dir_all(root).unwrap();
    }
    /// What a search with `cap` found, as `path:line`, and what it read.
    fn capped(root: &Path, cap: usize) -> (Vec<String>, Searched) {
        let mut found = Vec::new();
        let searched = search(
            root,
            WalkOptions::default(),
            None,
            &matcher("fn main"),
            cap,
            || true,
            |path, lines| {
                let path = path.strip_prefix(root).unwrap().to_string_lossy();
                for line in lines {
                    found.push(format!("{}:{}", path, line.line));
                }
            },
        );
        (found, searched)
    }

    #[test]
    fn a_search_hands_on_no_more_lines_than_its_cap_and_says_it_was_capped() {
        let root = tree("capped");
        // Three matching lines: a/main.rs:2, b/main.rs:1 and :3.
        let (found, searched) = capped(&root, 2);
        assert_eq!(found, ["a/main.rs:2", "b/main.rs:1"]);
        assert!(searched.capped, "{searched:?}");
        let (found, searched) = capped(&root, 1);
        assert_eq!(found, ["a/main.rs:2"]);
        assert!(searched.capped, "{searched:?}");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_search_whose_matches_fill_the_cap_exactly_is_not_capped() {
        let root = tree("exactly");
        let (found, searched) = capped(&root, 3);
        assert_eq!(found.len(), 3);
        assert!(!searched.capped, "{searched:?}");
        assert_eq!(searched.files, 3);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_capped_search_reads_no_file_after_the_one_beyond_the_cap() {
        let root = tree("stops-at-cap");
        // a/lib.rs, a/main.rs (the cap's one line), b/main.rs (beyond).
        let (_, searched) = capped(&root, 1);
        assert_eq!(searched.files, 3);
        write(&root, "c/more.rs", b"fn main() {}\n");
        let (_, searched) = capped(&root, 1);
        assert_eq!(searched.files, 3, "c/more.rs is not read");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_listed_search_stops_at_its_cap_too() {
        let root = tree("listed-capped");
        let paths = [root.join("b/main.rs"), root.join("a/main.rs")];
        let mut found = 0;
        let searched = search_list(
            &paths,
            &matcher("fn main"),
            1,
            || true,
            |_, lines| {
                found += lines.len();
            },
        );
        assert_eq!(found, 1);
        assert!(searched.capped, "{searched:?}");
        assert_eq!(searched.files, 1);
        fs::remove_dir_all(root).unwrap();
    }
}
