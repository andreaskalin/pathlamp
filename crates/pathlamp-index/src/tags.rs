//! A ctags `tags` file as a source of definitions.
//!
//! The extended format is read: header lines `!_TAG_...`, then one
//! line a tag, `name<TAB>file<TAB>address;"<TAB>fields`, the address a
//! line number or an ex pattern (`/^text$/`, with `\/` and `\\`).
//! A file that says `!_TAG_FILE_SORTED 1` is searched by bytes with a
//! bisection that reads one block a step, so a file of any size costs
//! about forty reads; any other file is read once from its start, and
//! not at all when it is larger than [`TagsFile::UNSORTED_LIMIT`].
//! (`libreadtags` is the reference of the algorithm, not a source.)
//!
//! Nothing in the file is trusted: a line that is not valid text, or
//! longer than a block, is skipped, and a pattern is looked for only
//! in a file under the tags file's own directory, with every link and
//! `..` followed. The caller still finds the name on the line before
//! it is a candidate (`Provider`).

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use pathlamp_model::{SymbolKind, SymbolRole};
use pathlamp_platform::paths;
use pathlamp_platform::sight::Sight;

use crate::{Hint, Stamp};

/// The longest line that is read; a longer one is skipped.
const BLOCK: usize = 64 << 10;
/// The most entries of one name a lookup gives.
const MOST_OF_A_NAME: usize = 200;
/// The most entries one query looks at before it gives up.
const MOST_LOOKED_AT: usize = 1000;
/// The largest source file that is read to match a pattern.
const LARGEST_SOURCE: u64 = 2 << 20;
/// The bytes of source lines one query may compare against patterns.
const SCAN_BUDGET: usize = 8 << 20;
/// The longest pattern that is matched; a longer one is not resolved.
const LONGEST_PATTERN: usize = 512;
/// The most header lines read.
const MOST_HEADERS: usize = 200;
const HEADER: &[u8] = b"!_TAG_";

/// An extended-format `tags` file.
pub struct TagsFile {
    path: PathBuf,
    stamp: Stamp,
    /// The file's modification time, when it has one.
    indexed_at: Option<SystemTime>,
    sorted: bool,
    program: Option<String>,
    /// Where the first line after the header starts.
    data: u64,
    sight: Sight,
}

/// What a line read gave.
enum Line {
    /// The line, without its newline, is in the buffer.
    Text,
    /// The line is longer than a block and was skipped; the buffer
    /// holds its start up to the first tab: its name, as far as it is
    /// known.
    Long,
}

/// Lines of a file, one block at a time, from any offset.
struct Lines {
    file: File,
    buf: Vec<u8>,
    start: usize,
    end: usize,
    /// The file offset of `buf[start]`.
    offset: u64,
}

impl Lines {
    fn new(file: File) -> Lines {
        Lines {
            file,
            buf: vec![0; BLOCK],
            start: 0,
            end: 0,
            offset: 0,
        }
    }

    fn seek(&mut self, offset: u64) -> io::Result<()> {
        self.file.seek(SeekFrom::Start(offset))?;
        self.start = 0;
        self.end = 0;
        self.offset = offset;
        Ok(())
    }

    /// The next line into `out`; `None` at the end of the file.
    fn next(&mut self, out: &mut Vec<u8>) -> io::Result<Option<Line>> {
        out.clear();
        let mut long = false;
        let mut any = false;
        loop {
            if self.start == self.end {
                let read = match self.file.read(&mut self.buf) {
                    Ok(read) => read,
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                    Err(e) => return Err(e),
                };
                if read == 0 {
                    return Ok(any.then_some(if long { Line::Long } else { Line::Text }));
                }
                self.start = 0;
                self.end = read;
            }
            any = true;
            let chunk = &self.buf[self.start..self.end];
            let newline = chunk.iter().position(|&b| b == b'\n');
            let part = &chunk[..newline.unwrap_or(chunk.len())];
            if !long {
                if out.len() + part.len() > BLOCK {
                    long = true;
                    out.truncate(out.iter().position(|&b| b == b'\t').unwrap_or(out.len()));
                } else {
                    out.extend_from_slice(part);
                }
            }
            let used = newline.map_or(chunk.len(), |at| at + 1);
            self.start += used;
            self.offset += used as u64;
            if newline.is_some() {
                return Ok(Some(if long { Line::Long } else { Line::Text }));
            }
        }
    }
}

/// The name of a tag line: what comes before the first tab.
fn name_of(line: &[u8]) -> &[u8] {
    line.split(|&b| b == b'\t').next().unwrap_or(line)
}

/// How an entry says where the definition is.
enum Address {
    Line(usize),
    Pattern(Pattern),
}

/// An ex pattern, as `ctags` writes it.
struct Pattern {
    text: Vec<u8>,
    /// The pattern is longer than [`LONGEST_PATTERN`]; `text` is then
    /// left empty, as it is never matched.
    oversized: bool,
    from_start: bool,
    to_end: bool,
}

impl Pattern {
    /// The pattern between its delimiters, `raw`.
    fn new(raw: &str) -> Pattern {
        // Unescaping at most halves a pattern, so this one is over the
        // limit whatever it holds: not worth decoding.
        if raw.len() > 2 * LONGEST_PATTERN + 2 {
            return Pattern {
                text: Vec::new(),
                oversized: true,
                from_start: false,
                to_end: false,
            };
        }
        let from_start = raw.starts_with('^');
        let body = raw.strip_prefix('^').unwrap_or(raw);
        let to_end = body.ends_with('$') && !body.ends_with("\\$");
        let body = if to_end {
            &body[..body.len() - 1]
        } else {
            body
        };
        let mut text = Vec::with_capacity(body.len());
        let mut chars = body.chars();
        while let Some(c) = chars.next() {
            if c == '\\' {
                match chars.next() {
                    Some(next @ ('\\' | '/' | '?' | '$')) => {
                        let mut buf = [0; 4];
                        text.extend_from_slice(next.encode_utf8(&mut buf).as_bytes());
                    }
                    Some(next) => {
                        text.push(b'\\');
                        let mut buf = [0; 4];
                        text.extend_from_slice(next.encode_utf8(&mut buf).as_bytes());
                    }
                    None => text.push(b'\\'),
                }
            } else {
                let mut buf = [0; 4];
                text.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
            }
        }
        Pattern {
            oversized: text.len() > LONGEST_PATTERN,
            text,
            from_start,
            to_end,
        }
    }

    /// Whether `line` matches, paying `line.len() + 1` of `budget` for
    /// it. `None` when the answer is not given: the pattern is longer
    /// than [`LONGEST_PATTERN`], or the line costs more than what is
    /// left, which is then used up.
    fn matches(&self, line: &[u8], budget: &mut usize) -> Option<bool> {
        if self.oversized {
            return None;
        }
        let cost = line.len() + 1;
        if cost > *budget {
            *budget = 0;
            return None;
        }
        *budget -= cost;
        Some(match (self.from_start, self.to_end) {
            (true, true) => line == self.text,
            (true, false) => line.starts_with(&self.text),
            (false, true) => line.ends_with(&self.text),
            (false, false) => self.contained_in(line),
        })
    }

    /// Whether the pattern is a substring of `line`, in time linear in
    /// the line (Knuth-Morris-Pratt).
    fn contained_in(&self, line: &[u8]) -> bool {
        let text = &self.text;
        if text.is_empty() {
            return true;
        }
        let mut fail = vec![0usize; text.len()];
        let mut k = 0;
        for i in 1..text.len() {
            while k > 0 && text[i] != text[k] {
                k = fail[k - 1];
            }
            if text[i] == text[k] {
                k += 1;
            }
            fail[i] = k;
        }
        let mut k = 0;
        for &byte in line {
            while k > 0 && byte != text[k] {
                k = fail[k - 1];
            }
            if byte == text[k] {
                k += 1;
                if k == text.len() {
                    return true;
                }
            }
        }
        false
    }
}

/// One tag line, parsed.
struct Entry {
    name: String,
    file: String,
    address: Address,
    /// From a `line:` field.
    line: Option<usize>,
    kind: SymbolKind,
}

impl Entry {
    fn parse(line: &[u8]) -> Option<Entry> {
        let line = std::str::from_utf8(line).ok()?;
        let line = line.strip_suffix('\r').unwrap_or(line);
        let mut parts = line.splitn(3, '\t');
        let name = parts.next().filter(|name| !name.is_empty())?;
        let file = parts.next().filter(|file| !file.is_empty())?;
        let rest = parts.next()?;
        let (address, after) = parse_address(rest)?;
        let mut line = None;
        let mut long = None;
        let mut letter = None;
        let fields = after.strip_prefix(";\"").unwrap_or(after);
        for field in fields.split('\t').filter(|field| !field.is_empty()) {
            match field.split_once(':') {
                Some(("kind", value)) => long = Some(kind_named(value)),
                Some(("line", value)) => line = value.parse().ok().filter(|&n| n > 0),
                Some(_) => {}
                None if field.chars().count() == 1 => letter = Some(kind_letter(field)),
                None => {}
            }
        }
        Some(Entry {
            name: name.to_owned(),
            file: file.to_owned(),
            address,
            line,
            kind: long.or(letter).unwrap_or(SymbolKind::Variable),
        })
    }
}

/// The address at the start of `rest` and what follows it.
fn parse_address(rest: &str) -> Option<(Address, &str)> {
    let first = rest.chars().next()?;
    if first.is_ascii_digit() {
        let end = rest
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(rest.len());
        let number: usize = rest[..end].parse().ok().filter(|&n| n > 0)?;
        return Some((Address::Line(number), &rest[end..]));
    }
    if first != '/' && first != '?' {
        return None;
    }
    // Bytes, not chars: the delimiter and the backslash are ASCII, and
    // no byte of a multi-byte char is either.
    let delimiter = first as u8;
    let mut escaped = false;
    for (at, &c) in rest.as_bytes().iter().enumerate().skip(1) {
        if escaped {
            escaped = false;
        } else if c == b'\\' {
            escaped = true;
        } else if c == delimiter {
            let pattern = Pattern::new(&rest[1..at]);
            return Some((Address::Pattern(pattern), &rest[at + 1..]));
        }
    }
    None
}

/// What a kind named in full is, as the vocabulary has it.
fn kind_named(name: &str) -> SymbolKind {
    match name {
        "function" | "func" | "procedure" | "subroutine" => SymbolKind::Function,
        "method" => SymbolKind::Method,
        "class" | "struct" | "union" | "enum" | "object" => SymbolKind::Class,
        "interface" | "trait" | "protocol" => SymbolKind::Interface,
        "type" | "typedef" | "alias" => SymbolKind::Type,
        "macro" | "define" => SymbolKind::Macro,
        "constant" | "const" | "enumerator" => SymbolKind::Constant,
        "module" | "namespace" | "package" => SymbolKind::Module,
        _ => SymbolKind::Variable,
    }
}

/// What a kind of one letter is; anything else is a variable.
fn kind_letter(letter: &str) -> SymbolKind {
    match letter {
        "f" => SymbolKind::Function,
        "m" => SymbolKind::Method,
        "c" | "s" | "g" | "u" => SymbolKind::Class,
        "i" => SymbolKind::Interface,
        "t" => SymbolKind::Type,
        "d" => SymbolKind::Macro,
        "e" | "C" => SymbolKind::Constant,
        "n" | "p" | "M" => SymbolKind::Module,
        _ => SymbolKind::Variable,
    }
}

impl TagsFile {
    /// The largest file that is read whole, in bytes: the limit for a
    /// file that is not sorted, which is read from its start to its end
    /// on every query.
    pub const UNSORTED_LIMIT: u64 = 8 << 20;

    /// Reads the header of the file at `path`.
    pub fn open(path: &Path) -> io::Result<TagsFile> {
        let file = File::open(path)?;
        let metadata = file.metadata()?;
        if !metadata.is_file() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "not a regular file",
            ));
        }
        let mut lines = Lines::new(file);
        let mut line = Vec::new();
        let mut sorted = false;
        let mut program = None;
        let mut data = 0;
        for _ in 0..MOST_HEADERS {
            match lines.next(&mut line)? {
                Some(Line::Text) if line.starts_with(HEADER) => {
                    data = lines.offset;
                    let text = String::from_utf8_lossy(&line);
                    let mut fields = text.split('\t');
                    match (fields.next(), fields.next()) {
                        (Some("!_TAG_FILE_SORTED"), Some(value)) => sorted = value == "1",
                        (Some("!_TAG_PROGRAM_NAME"), Some(value)) => program = Some(value.into()),
                        _ => {}
                    }
                }
                _ => break,
            }
        }
        Ok(TagsFile {
            path: path.to_owned(),
            stamp: Stamp::of(&metadata),
            indexed_at: metadata.modified().ok(),
            sorted,
            program,
            data,
            sight: Sight::default(),
        })
    }

    /// What the file looked like when it was opened.
    pub fn stamp(&self) -> Stamp {
        self.stamp
    }

    /// Whether the file is read by bisection: it says it is sorted by
    /// bytes. No header, and a case-folded sort, are not.
    pub fn sorted(&self) -> bool {
        self.sorted
    }

    /// Whether a query can be answered: false for a file that has to
    /// be read whole and is larger than [`UNSORTED_LIMIT`].
    ///
    /// [`UNSORTED_LIMIT`]: TagsFile::UNSORTED_LIMIT
    pub fn searchable(&self) -> bool {
        self.sorted || self.stamp.size <= TagsFile::UNSORTED_LIMIT
    }

    /// The `!_TAG_PROGRAM_NAME` of the header, if it has one.
    pub fn program(&self) -> Option<&str> {
        self.program.as_deref()
    }

    /// The definitions named exactly `name`. Nothing when the file
    /// cannot be read.
    pub fn lookup(&self, name: &str) -> Vec<Hint> {
        if name.is_empty() {
            return Vec::new();
        }
        self.find(name, true, MOST_OF_A_NAME).unwrap_or_default()
    }

    /// The definitions whose name starts with `text`, `limit` at most.
    pub fn prefix(&self, text: &str, limit: usize) -> Vec<Hint> {
        self.find(text, false, limit).unwrap_or_default()
    }

    fn find(&self, target: &str, exact: bool, limit: usize) -> io::Result<Vec<Hint>> {
        if limit == 0 || !self.searchable() {
            return Ok(Vec::new());
        }
        let target = target.as_bytes();
        let matches = |name: &[u8]| {
            if exact {
                name == target
            } else {
                name.starts_with(target)
            }
        };
        let mut lines = Lines::new(File::open(&self.path)?);
        let mut entries = Vec::new();
        let mut line = Vec::new();
        if self.sorted {
            let from = self.first_at_or_after(&mut lines, target)?;
            lines.seek(from)?;
            while entries.len() < MOST_LOOKED_AT {
                match lines.next(&mut line)? {
                    None => break,
                    Some(Line::Long) => {}
                    Some(Line::Text) => {
                        if !matches(name_of(&line)) {
                            break;
                        }
                        entries.extend(Entry::parse(&line));
                    }
                }
            }
        } else {
            while let Some(read) = lines.next(&mut line)? {
                if matches!(read, Line::Text)
                    && !line.starts_with(HEADER)
                    && matches(name_of(&line))
                {
                    entries.extend(Entry::parse(&line));
                    if entries.len() >= MOST_LOOKED_AT {
                        break;
                    }
                }
            }
        }
        Ok(self.hints(entries, limit))
    }

    /// The offset of the first line whose name is not before `target`,
    /// by bisection over the sorted data.
    fn first_at_or_after(&self, lines: &mut Lines, target: &[u8]) -> io::Result<u64> {
        let mut low = self.data;
        let mut high = self.stamp.size;
        let mut line = Vec::new();
        // The line at `at`, and where it ends; a line at the end
        // counts as before the target, and a line too long by what is
        // known of its name.
        let mut before = |lines: &mut Lines, at: u64| -> io::Result<(bool, u64)> {
            lines.seek(at)?;
            let read = lines.next(&mut line)?;
            let is_before = match read {
                Some(_) => name_of(&line) < target,
                None => true,
            };
            Ok((is_before, lines.offset))
        };
        while low < high {
            let mid = low + (high - low) / 2;
            lines.seek(mid)?;
            lines.next(&mut Vec::new())?;
            let next = lines.offset;
            if next >= high {
                let (is_before, end) = before(lines, low)?;
                if is_before {
                    low = end;
                } else {
                    high = low;
                }
            } else {
                let (is_before, end) = before(lines, next)?;
                if is_before {
                    low = end;
                } else {
                    high = next;
                }
            }
        }
        Ok(low)
    }

    /// The file, with the source files it names looked at in `sight`.
    pub fn with_sight(self, sight: Sight) -> TagsFile {
        TagsFile { sight, ..self }
    }

    /// The hints of `entries`, `limit` at most: those with a line, and
    /// those whose pattern matches a line of a file under the tags
    /// file's directory.
    fn hints(&self, entries: Vec<Entry>, limit: usize) -> Vec<Hint> {
        let dir = self.path.parent().unwrap_or(Path::new(""));
        let root = self
            .sight
            .canonicalize(if dir.as_os_str().is_empty() {
                Path::new(".")
            } else {
                dir
            })
            .ok();
        let mut sources: HashMap<String, Option<Vec<u8>>> = HashMap::new();
        let mut hints = Vec::new();
        let mut budget = SCAN_BUDGET;
        for entry in entries {
            if hints.len() >= limit {
                break;
            }
            let line = match (&entry.address, entry.line) {
                (_, Some(line)) => Some(line),
                (Address::Line(line), None) => Some(*line),
                (Address::Pattern(pattern), None) => root.as_deref().and_then(|root| {
                    // Nothing can be answered: do not even find the
                    // end of the first line of the source.
                    if pattern.oversized || budget == 0 {
                        return None;
                    }
                    let text = sources
                        .entry(entry.file.clone())
                        .or_insert_with(|| read_under(&self.sight, root, dir, &entry.file))
                        .as_deref()?;
                    let mut at = 0;
                    for line in text.split(|&b| b == b'\n') {
                        at += 1;
                        let line = line.strip_suffix(b"\r").unwrap_or(line);
                        match pattern.matches(line, &mut budget) {
                            Some(true) => return Some(at),
                            Some(false) => {}
                            None => return None,
                        }
                    }
                    None
                }),
            };
            if let Some(line) = line {
                hints.push(Hint {
                    path: entry.file,
                    line,
                    col: None,
                    name: entry.name,
                    kind: entry.kind,
                    role: SymbolRole::Definition,
                    indexed_at: self.indexed_at,
                });
            }
        }
        hints
    }
}

/// The text of `file`, named relative to `dir`, when it is a regular
/// file of at most [`LARGEST_SOURCE`] bytes under the canonical `root`.
fn read_under(sight: &Sight, root: &Path, dir: &Path, file: &str) -> Option<Vec<u8>> {
    // Only a file under the root is read.
    let path = sight.canonical_under(root, &paths::join_on(sight.os(), dir, file))?;
    let metadata = path.metadata().ok()?;
    if !metadata.is_file() || metadata.len() > LARGEST_SOURCE {
        return None;
    }
    std::fs::read(path).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    /// The answer without any bound, from the standard library.
    fn plain(raw: &str, line: &str) -> bool {
        let from_start = raw.starts_with('^');
        let body = raw.strip_prefix('^').unwrap_or(raw);
        let to_end = body.ends_with('$');
        let body = body.strip_suffix('$').unwrap_or(body);
        match (from_start, to_end) {
            (true, true) => line == body,
            (true, false) => line.starts_with(body),
            (false, true) => line.ends_with(body),
            (false, false) => line.contains(body),
        }
    }

    proptest! {
        #[test]
        fn a_bounded_match_agrees_with_the_plain_one_and_keeps_its_budget(
            body in "[ab]{0,12}",
            start in any::<bool>(),
            end in any::<bool>(),
            line in "[ab]{0,40}",
            budget in 0usize..120,
        ) {
            let raw = format!(
                "{}{body}{}",
                if start { "^" } else { "" },
                if end { "$" } else { "" }
            );
            let pattern = Pattern::new(&raw);
            let mut left = budget;
            let answer = pattern.matches(line.as_bytes(), &mut left);
            prop_assert!(left <= budget);
            if let Some(found) = answer {
                prop_assert_eq!(found, plain(&raw, &line));
            }
            if budget > line.len() {
                prop_assert!(answer.is_some(), "a budget that covers the line finishes");
                prop_assert_eq!(left, budget - line.len() - 1);
            } else {
                prop_assert_eq!(answer, None);
                prop_assert_eq!(left, 0);
            }
        }

        #[test]
        fn matches_over_many_lines_never_scan_more_than_the_budget(
            lines in proptest::collection::vec("[ab]{0,30}", 0..30),
            budget in 0usize..200,
        ) {
            let pattern = Pattern::new("aab");
            let mut left = budget;
            let mut scanned = 0usize;
            for line in &lines {
                let before = left;
                if pattern.matches(line.as_bytes(), &mut left).is_none() {
                    break;
                }
                scanned += before - left;
            }
            prop_assert!(scanned <= budget);
        }
    }

    #[test]
    fn a_pattern_over_the_limit_is_not_matched() {
        let long = "a".repeat(LONGEST_PATTERN + 1);
        let mut budget = 1 << 20;
        assert_eq!(
            Pattern::new(&long).matches(long.as_bytes(), &mut budget),
            None
        );
        let fits = "a".repeat(LONGEST_PATTERN);
        assert_eq!(
            Pattern::new(&fits).matches(fits.as_bytes(), &mut budget),
            Some(true)
        );
    }

    #[test]
    fn a_line_longer_than_the_budget_is_not_matched_and_uses_it_up() {
        let mut budget = 10;
        let line = [b'a'; 64];
        assert_eq!(Pattern::new("ab").matches(&line, &mut budget), None);
        assert_eq!(budget, 0);
    }
}
