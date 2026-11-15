//! Searching a tree: the walk, read and match behind `search.tree`.
//! The files are those [`codeless_fs::walk_typed_while`] lists (text files,
//! by the ignore rules), read one at a time and matched with a
//! [`Matcher`]; what matched goes to the caller as each file is done,
//! so nothing is buffered beyond one file. A file is matched line by
//! line, so that memory stays at one line whatever its size; only a
//! pattern that can match a newline reads a file whole. A file over
//! the size limit is counted and not opened. A search stops at the
//! first matching line beyond its cap. This module does I/O: it reads
//! the files it walks.

use std::io::{self, BufRead};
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
    /// The files over the size limit, not opened.
    pub skipped_large: usize,
}

/// What bounds a search.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// The most matching lines handed on.
    pub cap: usize,
    /// The largest file read, in bytes; `0` for no limit.
    pub max_file_size: u64,
}

impl Limits {
    pub fn new(cap: usize, max_file_size: u64) -> Self {
        Limits { cap, max_file_size }
    }
}

/// Searches the text files under `root` with `matcher`, in walk order,
/// only those of `types` when given. `found` is given each file with a
/// matching line, as its path under `root` and its matching lines, at
/// most `limits.cap` lines in all: the search ends at the first matching line
/// beyond them, which is not handed on. `keep_going` is asked at every
/// entry of the walk, and the search ends when it says no. A file that
/// cannot be read is left out, as the walk leaves out what it cannot
/// read: a search never fails.
pub fn search(
    root: &Path,
    options: WalkOptions,
    types: Option<&FileTypes>,
    matcher: &Matcher,
    limits: Limits,
    keep_going: impl FnMut() -> bool,
    found: impl FnMut(&Path, Vec<MatchedLine>),
) -> Searched {
    read_and_match(
        walk_typed_while(root, options, types, keep_going),
        matcher,
        limits,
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
    limits: Limits,
    mut keep_going: impl FnMut() -> bool,
    found: impl FnMut(&Path, Vec<MatchedLine>),
) -> Searched {
    read_and_match(
        paths.iter().take_while(move |_| keep_going()).cloned(),
        matcher,
        limits,
        found,
    )
}

/// Splits a reader into lines, one at a time, as [`TextStore`] splits
/// a text: at `\n`, `\r\n` and a lone `\r`. It holds one line.
struct LineReader<R: BufRead> {
    reader: R,
    line: Vec<u8>,
}

impl<R: BufRead> LineReader<R> {
    fn new(reader: R) -> Self {
        LineReader {
            reader,
            line: Vec::new(),
        }
    }

    /// The next line with its terminator, `None` at the end.
    fn next_line(&mut self) -> io::Result<Option<&[u8]>> {
        self.line.clear();
        loop {
            let buf = self.reader.fill_buf()?;
            if buf.is_empty() {
                break;
            }
            if self.line.last() == Some(&b'\r') {
                // A CR ends the line, with a LF that follows it.
                if buf[0] == b'\n' {
                    self.line.push(b'\n');
                    self.reader.consume(1);
                }
                break;
            }
            match buf.iter().position(|&b| b == b'\n' || b == b'\r') {
                Some(i) => {
                    let lf = buf[i] == b'\n';
                    self.line.extend_from_slice(&buf[..=i]);
                    self.reader.consume(i + 1);
                    if lf {
                        break;
                    }
                }
                None => {
                    let n = buf.len();
                    self.line.extend_from_slice(buf);
                    self.reader.consume(n);
                }
            }
        }
        Ok((!self.line.is_empty()).then_some(&self.line[..]))
    }

    /// The bytes the line buffer has room for.
    #[cfg(test)]
    fn capacity(&self) -> usize {
        self.line.capacity()
    }
}

/// Matches the lines of `reader` one at a time, with the line numbers,
/// offsets and columns they have in the whole text. Gives the matching
/// lines, at most `room`, and whether there were more: the reading
/// stops at the first one beyond. For a matcher that
/// [`is_line_bound`](Matcher::is_line_bound).
fn stream_lines(
    reader: impl BufRead,
    matcher: &Matcher,
    room: usize,
) -> io::Result<(Vec<MatchedLine>, bool)> {
    let mut source = LineReader::new(reader);
    let mut found = Vec::new();
    let (mut before, mut offset) = (0, 0);
    while let Some(bytes) = source.next_line()? {
        let store = TextStore::from_bytes(bytes);
        for mut line in matcher.lines(&store) {
            line.line += before;
            for range in &mut line.ranges {
                for pos in [&mut range.start, &mut range.end] {
                    pos.line += before;
                    pos.offset += offset;
                }
            }
            found.push(line);
        }
        if found.len() > room {
            found.truncate(room);
            return Ok((found, true));
        }
        before += 1;
        offset += store.text().len();
    }
    Ok((found, false))
}

/// The lines of the file at `path` that `matcher` matches in, at most
/// `room`, and whether there were more: line by line when it can, the
/// whole file when a match may span lines.
fn match_file(path: &Path, matcher: &Matcher, room: usize) -> io::Result<(Vec<MatchedLine>, bool)> {
    if matcher.is_line_bound() {
        return stream_lines(
            io::BufReader::new(std::fs::File::open(path)?),
            matcher,
            room,
        );
    }
    let bytes = std::fs::read(path)?;
    let mut lines = matcher.lines(&TextStore::from_bytes(&bytes));
    let beyond = lines.len() > room;
    lines.truncate(room);
    Ok((lines, beyond))
}

/// Reads and matches each of `files`, up to `limits.cap` matching lines;
/// a file over `limits.max_file_size` is counted and not opened.
fn read_and_match(
    files: impl Iterator<Item = PathBuf>,
    matcher: &Matcher,
    limits: Limits,
    mut found: impl FnMut(&Path, Vec<MatchedLine>),
) -> Searched {
    let mut searched = Searched::default();
    let mut room = limits.cap;
    for path in files {
        let Ok(metadata) = std::fs::metadata(&path) else {
            continue;
        };
        if limits.max_file_size != 0 && metadata.len() > limits.max_file_size {
            searched.skipped_large += 1;
            continue;
        }
        let Ok((lines, beyond)) = match_file(&path, matcher, room) else {
            continue;
        };
        searched.files += 1;
        searched.capped = beyond;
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
            Limits::new(usize::MAX, 0),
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
            Limits::new(usize::MAX, 0),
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
            Limits::new(usize::MAX, 0),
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
            Limits::new(usize::MAX, 0),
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
            Limits::new(usize::MAX, 0),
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
            Limits::new(usize::MAX, 0),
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
            Limits::new(cap, 0),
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
            Limits::new(1, 0),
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

    /// A reader that makes its lines as they are asked for, `lines` of
    /// `line` each, and counts the bytes it has handed out: the whole
    /// text never exists.
    struct Endless {
        line: &'static [u8],
        lines: usize,
        at: usize,
        served: usize,
    }

    impl io::Read for Endless {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let chunk = self.fill_buf()?;
            let n = chunk.len().min(buf.len());
            buf[..n].copy_from_slice(&chunk[..n]);
            self.consume(n);
            Ok(n)
        }
    }

    impl BufRead for Endless {
        fn fill_buf(&mut self) -> io::Result<&[u8]> {
            if self.lines == 0 {
                return Ok(&[]);
            }
            Ok(&self.line[self.at..])
        }

        fn consume(&mut self, amount: usize) {
            self.served += amount;
            self.at += amount;
            if self.at == self.line.len() {
                self.at = 0;
                self.lines -= 1;
            }
        }
    }

    #[test]
    fn reading_a_file_line_by_line_holds_one_line_not_the_file() {
        // 2 000 000 lines, 16 MB, which the reader never holds: its
        // buffer grows to the longest line (8 bytes) and stays there.
        let mut source = LineReader::new(Endless {
            line: b"a line\r\n",
            lines: 2_000_000,
            at: 0,
            served: 0,
        });
        let mut count = 0;
        while let Some(line) = source.next_line().unwrap() {
            assert_eq!(line, b"a line\r\n");
            count += 1;
        }
        assert_eq!(count, 2_000_000);
        assert_eq!(source.reader.served, 16_000_000);
        assert!(source.capacity() <= 64, "{}", source.capacity());
    }

    fn lines_of(bytes: &[u8]) -> Vec<Vec<u8>> {
        let mut source = LineReader::new(bytes);
        let mut lines = Vec::new();
        while let Some(line) = source.next_line().unwrap() {
            lines.push(line.to_vec());
        }
        lines
    }

    #[test]
    fn the_line_reader_splits_where_a_text_store_does() {
        assert_eq!(lines_of(b""), Vec::<Vec<u8>>::new());
        assert_eq!(lines_of(b"a\nb"), [b"a\n".to_vec(), b"b".to_vec()]);
        assert_eq!(
            lines_of(b"a\r\nb\r\n"),
            [b"a\r\n".to_vec(), b"b\r\n".to_vec()]
        );
        assert_eq!(lines_of(b"a\rb\r"), [b"a\r".to_vec(), b"b\r".to_vec()]);
        assert_eq!(lines_of(b"\n\n"), [b"\n".to_vec(), b"\n".to_vec()]);
    }

    #[test]
    fn a_crlf_split_across_two_buffers_is_one_terminator() {
        let reader = io::BufReader::with_capacity(1, &b"a\r\nb\r\n"[..]);
        let mut source = LineReader::new(reader);
        assert_eq!(source.next_line().unwrap().unwrap(), b"a\r\n");
        assert_eq!(source.next_line().unwrap().unwrap(), b"b\r\n");
        assert!(source.next_line().unwrap().is_none());
    }

    #[test]
    fn matching_stops_reading_a_file_once_the_budget_is_used() {
        // An endless supply of matching lines: reading all of it would
        // take 8 GB; the matching stops at the line beyond the budget.
        let mut source = Endless {
            line: b"fn main\n",
            lines: 1_000_000_000,
            at: 0,
            served: 0,
        };
        let (lines, beyond) = stream_lines(&mut source, &matcher("fn main"), 3).unwrap();
        assert_eq!(lines.iter().map(|l| l.line).collect::<Vec<_>>(), [1, 2, 3]);
        assert!(beyond);
        assert!(source.served <= 4 * 8 + 8, "{}", source.served);
    }

    #[test]
    fn a_file_with_exactly_the_budget_in_matches_is_not_beyond_it() {
        let (lines, beyond) =
            stream_lines(&b"x\nfn main\ny\nfn main\n"[..], &matcher("fn main"), 2).unwrap();
        assert_eq!(lines.len(), 2);
        assert!(!beyond);
    }

    /// What `matching` of the whole text gives, for comparison.
    fn whole(bytes: &[u8], matcher: &Matcher) -> Vec<MatchedLine> {
        matcher.lines(&TextStore::from_bytes(bytes))
    }

    #[test]
    fn streamed_matches_have_the_lines_offsets_and_columns_of_the_whole_text() {
        let text = b"\xc3\xa9 fn main\r\n\xff skip\r\nfn main fn main\n\nlast fn main";
        let matcher = matcher("fn main");
        let (streamed, beyond) = stream_lines(&text[..], &matcher, usize::MAX).unwrap();
        assert!(!beyond);
        assert_eq!(streamed, whole(text, &matcher));
        assert_eq!(streamed.len(), 3);
    }

    proptest::proptest! {
        #[test]
        fn streamed_matches_equal_those_of_the_whole_text_for_line_bound_patterns(
            pieces in proptest::collection::vec(
                proptest::sample::select(vec![
                    &b"a"[..], b"b", b"ab", b" ", b"\n", b"\r\n", b"\xc3\xa9", b"\xff", b"fn ",
                ]),
                0..40,
            ),
            pattern in proptest::sample::select(vec![
                "a", "ab", "b$", "^a", "a.b", "[ab]+b", r"\bab", "a|b", "\u{e9}", r"\S+", "fn",
            ]),
            regex in proptest::bool::ANY,
            room in 1usize..6,
        ) {
            let text = pieces.concat();
            let matcher = Matcher::new(&Query {
                pattern: pattern.into(),
                mode: if regex { Mode::Regex } else { Mode::Plain },
                ..Query::default()
            }).unwrap();
            proptest::prop_assert!(matcher.is_line_bound());
            let (all, beyond) = stream_lines(&text[..], &matcher, usize::MAX).unwrap();
            let expected = whole(&text, &matcher);
            proptest::prop_assert_eq!(&all, &expected);
            proptest::prop_assert!(!beyond);
            let (few, beyond) = stream_lines(&text[..], &matcher, room).unwrap();
            proptest::prop_assert_eq!(beyond, expected.len() > room);
            proptest::prop_assert_eq!(&few[..], &expected[..expected.len().min(room)]);
        }
    }

    /// A file of `size` bytes whose first line matches `fn main`.
    fn sparse(root: &Path, file: &str, size: u64) -> PathBuf {
        let path = root.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, b"fn main\n").unwrap();
        fs::OpenOptions::new()
            .write(true)
            .open(&path)
            .unwrap()
            .set_len(size)
            .unwrap();
        path
    }

    #[test]
    fn a_file_over_the_limit_is_counted_and_never_opened() {
        let root = dir("large-listed");
        // 4 GiB, sparse: reading it would be seen at once.
        let big = sparse(&root, "big.dat", 4 << 30);
        write(&root, "small.rs", b"fn main\n");
        let paths = [big, root.join("small.rs")];
        let mut found = Vec::new();
        let searched = search_list(
            &paths,
            &matcher("fn main"),
            Limits::new(usize::MAX, 1 << 20),
            || true,
            |path, _| found.push(path.file_name().unwrap().to_owned()),
        );
        assert_eq!(found, ["small.rs"]);
        assert_eq!(searched.skipped_large, 1);
        assert_eq!(searched.files, 1);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_tree_search_skips_the_files_over_the_limit_and_counts_them() {
        let root = dir("large-walk");
        write(&root, "a.rs", b"fn main\n");
        write(&root, "b.rs", b"fn main\nfn main and more text\n");
        let mut found = Vec::new();
        let searched = search(
            &root,
            WalkOptions::default(),
            None,
            &matcher("fn main"),
            Limits::new(usize::MAX, 10),
            || true,
            |path, _| found.push(path.strip_prefix(&root).unwrap().to_path_buf()),
        );
        assert_eq!(found, [PathBuf::from("a.rs")]);
        assert_eq!(searched.skipped_large, 1);
        assert_eq!(searched.files, 1);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_file_of_exactly_the_limit_is_searched_and_zero_means_no_limit() {
        let root = dir("limit-edge");
        write(&root, "a.rs", b"fn main\n");
        for (limit, files, skipped) in [(8, 1, 0), (7, 0, 1), (0, 1, 0)] {
            let searched = search(
                &root,
                WalkOptions::default(),
                None,
                &matcher("fn main"),
                Limits::new(usize::MAX, limit),
                || true,
                |_, _| {},
            );
            assert_eq!(
                (searched.files, searched.skipped_large),
                (files, skipped),
                "{limit}"
            );
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_pattern_that_can_match_a_newline_finds_a_match_across_lines() {
        let root = dir("across");
        write(&root, "a.txt", b"x\nfoo\nbar\ny\n");
        let regex = Matcher::new(&Query {
            pattern: r"foo\s+bar".into(),
            mode: Mode::Regex,
            ..Query::default()
        })
        .unwrap();
        assert!(!regex.is_line_bound());
        let mut found = Vec::new();
        search(
            &root,
            WalkOptions::default(),
            None,
            &regex,
            Limits::new(usize::MAX, 0),
            || true,
            |_, lines| found = lines.iter().map(|l| l.line).collect(),
        );
        assert_eq!(found, [2, 3]);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_file_with_a_line_break_pattern_over_the_limit_is_skipped_too() {
        let root = dir("across-large");
        write(&root, "a.txt", b"foo\nbar\n");
        let searched = search(
            &root,
            WalkOptions::default(),
            None,
            &matcher("foo\nbar"),
            Limits::new(usize::MAX, 4),
            || true,
            |_, _| panic!("read"),
        );
        assert_eq!(searched.skipped_large, 1);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_streamed_search_stops_at_the_cap_inside_a_file() {
        let root = dir("stream-cap");
        let text = "fn main\n".repeat(50);
        write(&root, "a.rs", text.as_bytes());
        let mut found = 0;
        let searched = search(
            &root,
            WalkOptions::default(),
            None,
            &matcher("fn main"),
            Limits::new(7, 0),
            || true,
            |_, lines| found += lines.len(),
        );
        assert_eq!(found, 7);
        assert!(searched.capped);
        fs::remove_dir_all(root).unwrap();
    }
}
