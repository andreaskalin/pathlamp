//! Parsing `git diff` and `git show` output into hunks and file
//! sections, and building `diff` documents from it.
//!
//! The output is read line by line. A file's section starts at its
//! `diff --git` line; within a section an `@@` line starts a hunk, and
//! the hunk's lines are then counted by its old and new lengths and
//! told apart by their marker alone, so that a line's text never makes
//! it a header. Git's `\ No newline at end of file` belongs to no side.

use std::borrow::Cow;
use std::collections::HashSet;
use std::ops::Range;

use pathlamp_model::{Block, BlockKind, Document, DocumentKind, INITIAL_REVISION, Span, SpanKind};
use pathlamp_text::{Range as TextRange, TextStore, sanitise};

/// What a line of a hunk is, by its marker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    /// `+`: a line of the new side only.
    Added,
    /// `-`: a line of the old side only.
    Removed,
    /// A space: a line of both sides.
    Context,
}

impl LineKind {
    /// The class of a line's code.
    fn class(self) -> &'static str {
        match self {
            LineKind::Added => "diff.added",
            LineKind::Removed => "diff.removed",
            LineKind::Context => "diff.context",
        }
    }

    /// The class of a line's marker.
    fn marker_class(self) -> &'static str {
        match self {
            LineKind::Added => "diff.added.marker",
            LineKind::Removed => "diff.removed.marker",
            LineKind::Context => "diff.context.marker",
        }
    }
}

/// One line of a hunk: its kind and its text, without the marker and
/// without the line feed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HunkLine {
    pub kind: LineKind,
    pub text: String,
}

/// One hunk: where it starts and how long it is on each side, as its
/// `@@` line says, and its lines in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hunk {
    pub old_start: usize,
    pub old_len: usize,
    pub new_start: usize,
    pub new_len: usize,
    pub lines: Vec<HunkLine>,
}

/// One file's part of a diff: from its `diff --git` line to the next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    /// The lines before the first hunk (`diff --git`, `index`, `---`,
    /// `+++`, `rename from`, `Binary files ... differ`, ...), without
    /// their line feeds.
    pub header: Vec<String>,
    pub hunks: Vec<Hunk>,
}

/// The one line of the document of a diff with no output.
const NO_CHANGES: &str = "no changes";

/// How many bytes git looks at to tell a binary file, and so does
/// [`diff_document_added`].
const BINARY_SNIFF: usize = 8000;

/// What a line of the output is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Role {
    /// Before the first section: `git show`'s commit header and message.
    Prelude,
    /// Any other line outside a hunk, and git's `\ No newline at end of
    /// file`.
    Meta,
    /// An `@@` line.
    Hunk,
    /// A line of a hunk.
    Line(LineKind),
}

/// The output read once: each line's range (without its terminator, a
/// CR before the LF counted with the terminator) and role, and the
/// sections.
struct Walked {
    lines: Vec<(Range<usize>, Role)>,
    sections: Vec<Section>,
}

/// Whether `line` starts a file's section.
fn starts_section(line: &str) -> bool {
    ["diff --git ", "diff --cc ", "diff --combined "]
        .iter()
        .any(|start| line.starts_with(start))
}

/// The old start and length and the new start and length of an `@@`
/// line, `@@ -<start>[,<len>] +<start>[,<len>] @@[ <heading>]`; a
/// length left out is one.
fn hunk_header(line: &str) -> Option<(usize, usize, usize, usize)> {
    let rest = line.strip_prefix("@@ -")?;
    let (old, rest) = rest.split_once(" +")?;
    let (new, heading) = rest.split_once(" @@")?;
    if !(heading.is_empty() || heading.starts_with(' ')) {
        return None;
    }
    let side = |side: &str| -> Option<(usize, usize)> {
        match side.split_once(',') {
            Some((start, len)) => Some((start.parse().ok()?, len.parse().ok()?)),
            None => Some((side.parse().ok()?, 1)),
        }
    };
    let (old_start, old_len) = side(old)?;
    let (new_start, new_len) = side(new)?;
    Some((old_start, old_len, new_start, new_len))
}

/// The kind of `line` as a line of a hunk with `old` and `new` lines
/// left on each side, if it is one. An empty line is an empty context
/// line, as git writes one under `diff.suppressBlankEmpty`.
fn hunk_line(line: &str, old: usize, new: usize) -> Option<LineKind> {
    match line.as_bytes().first() {
        Some(b'+') if new > 0 => Some(LineKind::Added),
        Some(b'-') if old > 0 => Some(LineKind::Removed),
        Some(b' ') | None if old > 0 && new > 0 => Some(LineKind::Context),
        _ => None,
    }
}

fn walk(text: &str) -> Walked {
    let mut lines = Vec::new();
    let mut sections: Vec<Section> = Vec::new();
    // The lines of the open hunk left on the old and the new side.
    let (mut old, mut new) = (0usize, 0usize);
    let mut offset = 0;
    for raw in text.split_inclusive('\n') {
        let start = offset;
        offset += raw.len();
        let line = match raw.strip_suffix('\n') {
            Some(line) => line.strip_suffix('\r').unwrap_or(line),
            None => raw,
        };
        let range = start..start + line.len();
        if old > 0 || new > 0 {
            if let Some(kind) = hunk_line(line, old, new) {
                if kind != LineKind::Added {
                    old -= 1;
                }
                if kind != LineKind::Removed {
                    new -= 1;
                }
                let text = line.get(1..).unwrap_or_default().to_owned();
                if let Some(hunk) = sections.last_mut().and_then(|s| s.hunks.last_mut()) {
                    hunk.lines.push(HunkLine { kind, text });
                }
                lines.push((range, Role::Line(kind)));
                continue;
            }
            if line.starts_with('\\') {
                lines.push((range, Role::Meta));
                continue;
            }
            // Not what the `@@` line promised: the hunk ends here, and
            // the line is read as one outside it.
            (old, new) = (0, 0);
        }
        let role = if starts_section(line) {
            sections.push(Section {
                header: vec![line.to_owned()],
                hunks: Vec::new(),
            });
            Role::Meta
        } else if let Some(section) = sections.last_mut() {
            if let Some((old_start, old_len, new_start, new_len)) = hunk_header(line) {
                section.hunks.push(Hunk {
                    old_start,
                    old_len,
                    new_start,
                    new_len,
                    lines: Vec::new(),
                });
                (old, new) = (old_len, new_len);
                Role::Hunk
            } else {
                if section.hunks.is_empty() {
                    section.header.push(line.to_owned());
                }
                Role::Meta
            }
        } else {
            Role::Prelude
        };
        lines.push((range, role));
    }
    Walked { lines, sections }
}

/// `text`, git's diff output, without the sections of the files
/// `others`: those whose new path, as git names it, is one of them. The
/// asked file is `asked`; every section that is not another's stays.
///
/// The names are relative to the repository's top. A renamed file's new
/// path is what `rename to` says. Else the `diff --git` line has the path
/// twice, each with a prefix of the reader's choice before it, so the
/// path is the longest of `asked` and `others` that both end with. A
/// name between quotes is read as git writes it.
pub fn leave_out(text: &str, asked: &str, others: &HashSet<&str>) -> String {
    let mut kept = String::with_capacity(text.len());
    let mut section = String::new();
    let mut left_out = false;
    let mut in_header = false;
    for raw in text.split_inclusive('\n') {
        let line = raw.trim_end_matches(['\n', '\r']);
        if starts_section(line) {
            if !left_out {
                kept.push_str(&section);
            }
            section.clear();
            in_header = true;
            left_out = named_by(line, asked, others).is_some_and(|name| others.contains(&*name));
        } else if in_header {
            if let Some(to) = ["rename to ", "copy to "]
                .iter()
                .find_map(|start| line.strip_prefix(start))
            {
                left_out = others.contains(&*unquote(to));
            }
            in_header = !line.starts_with("@@");
        }
        section.push_str(raw);
    }
    if !left_out {
        kept.push_str(&section);
    }
    kept
}

/// The path that the first line of a section names, when it is `asked`
/// or one of `others`.
fn named_by(line: &str, asked: &str, others: &HashSet<&str>) -> Option<String> {
    for start in ["diff --cc ", "diff --combined "] {
        if let Some(name) = line.strip_prefix(start) {
            return Some(unquote(name).into_owned());
        }
    }
    let both = line.strip_prefix("diff --git ")?;
    let mut found: Option<String> = None;
    for (space, _) in both.match_indices(' ') {
        let old = unquote(&both[..space]);
        let new = unquote(&both[space + 1..]);
        let longest = new
            .char_indices()
            .map(|(at, _)| &new[at..])
            .find(|&name| (name == asked || others.contains(name)) && old.ends_with(name));
        if let Some(name) = longest
            && found.as_ref().is_none_or(|found| found.len() < name.len())
        {
            found = Some(name.to_owned());
        }
    }
    found
}

/// `name` as git wrote it: between quotes with C's escapes, or plain.
fn unquote(name: &str) -> Cow<'_, str> {
    let Some(quoted) = name
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
    else {
        return Cow::Borrowed(name);
    };
    let mut bytes = quoted.bytes();
    let mut plain = Vec::with_capacity(quoted.len());
    while let Some(byte) = bytes.next() {
        if byte != b'\\' {
            plain.push(byte);
            continue;
        }
        let Some(escaped) = bytes.next() else {
            break;
        };
        plain.push(match escaped {
            b'a' => 0x07,
            b'b' => 0x08,
            b'f' => 0x0c,
            b'n' => b'\n',
            b'r' => b'\r',
            b't' => b'\t',
            b'v' => 0x0b,
            // Three octal digits are one byte.
            b'0'..=b'3' => bytes.by_ref().take(2).fold(escaped - b'0', |byte, digit| {
                byte.wrapping_mul(8).wrapping_add(digit.wrapping_sub(b'0'))
            }),
            other => other,
        });
    }
    Cow::Owned(String::from_utf8_lossy(&plain).into_owned())
}

/// The hunks of `text`, git's unified diff output, in order.
pub fn parse(text: &str) -> Vec<Hunk> {
    sections(text)
        .into_iter()
        .flat_map(|section| section.hunks)
        .collect()
}

/// The file sections of `text`, in order.
pub fn sections(text: &str) -> Vec<Section> {
    walk(text).sections
}

/// The `diff` document `git:diff:<path>` of `text`, git's unified diff
/// output for the file `path`, whose hunks are `hunks`.
///
/// One `line` block per line of `text`. A hunk line has two spans: its
/// marker, classed `diff.added.marker`, `diff.removed.marker` or
/// `diff.context.marker`, and its code, classed `diff.added`,
/// `diff.removed` or `diff.context`. An `@@` line is one `diff.hunk`
/// span, any other line one `diff.meta` span. The lines are classed by
/// the same reading of `text` that gives [`parse`] its hunks, so
/// `hunks` is not read again. An empty `text` is the one line `no
/// changes`.
pub fn diff_document(path: &str, text: &str, _hunks: &[Hunk]) -> Document {
    let text = if text.is_empty() {
        format!("{NO_CHANGES}\n")
    } else {
        text.to_owned()
    };
    document(format!("git:diff:{path}"), path, &text, |prelude| {
        vec!["diff.meta"; prelude.len()]
    })
}

/// The `diff` document `git:diff:<path>` of a file that is all new:
/// `text`, the file's text, as one hunk of added lines.
///
/// Its text is what git prints for a new file: a `diff --git` line
/// naming the file by its name, `--- /dev/null`, `+++ b/<name>`, then
/// `@@ -0,0 +1,<lines> @@` and each line after a `+`, with git's `\ No
/// newline at end of file` after a last line with no line feed. An
/// empty file has the header and no hunk. A file with a NUL byte in its
/// first 8000 bytes, which git takes for binary, has git's `Binary
/// files /dev/null and b/<name> differ` in place of the hunk.
pub fn diff_document_added(path: &str, text: &str) -> Document {
    let name = sanitise(path.rsplit('/').next().unwrap_or(path)).into_owned();
    let mut diff = format!("diff --git a/{name} b/{name}\n");
    if text.as_bytes()[..text.len().min(BINARY_SNIFF)].contains(&0) {
        diff.push_str(&format!("Binary files /dev/null and b/{name} differ\n"));
    } else {
        diff.push_str(&format!("--- /dev/null\n+++ b/{name}\n"));
        let lines: Vec<&str> = text.split_inclusive('\n').collect();
        if !lines.is_empty() {
            let range = match lines.len() {
                1 => "1".to_owned(),
                n => format!("1,{n}"),
            };
            diff.push_str(&format!("@@ -0,0 +{range} @@\n"));
            for line in &lines {
                diff.push('+');
                diff.push_str(line);
            }
            if !text.ends_with('\n') {
                diff.push_str("\n\\ No newline at end of file\n");
            }
        }
    }
    let hunks = parse(&diff);
    diff_document(path, &diff, &hunks)
}

/// The `diff` document `id` of `text`, at `path`, its lines classed as
/// [`diff_document`] says, but for the lines before the first section:
/// `prelude` is given those, in order, and returns a class for each.
pub(crate) fn document(
    id: String,
    path: &str,
    text: &str,
    prelude: impl FnOnce(&[&str]) -> Vec<&'static str>,
) -> Document {
    let walked = walk(text);
    let prelude_lines: Vec<&str> = walked
        .lines
        .iter()
        .filter(|(_, role)| *role == Role::Prelude)
        .map(|(range, _)| &text[range.clone()])
        .collect();
    let mut prelude_classes = prelude(&prelude_lines).into_iter();
    let store = TextStore::from_bytes(text.as_bytes());
    let range_of = |range: &Range<usize>| TextRange {
        start: store
            .offset_to_pos(range.start)
            .expect("a line starts at a character boundary"),
        end: store
            .offset_to_pos(range.end)
            .expect("a line ends at a character boundary"),
    };
    let span = |range: Range<usize>, class: &str| {
        let mut span = Span::new(SpanKind::Text, range_of(&range), &text[range]);
        span.class = Some(class.to_owned());
        span
    };
    let blocks = walked
        .lines
        .into_iter()
        .map(|(range, role)| {
            let mut block = Block::new(BlockKind::Line, range_of(&range));
            block.spans = match role {
                Role::Line(kind) => {
                    // An empty context line has no marker to cover.
                    let marker = (range.start + 1).min(range.end);
                    vec![
                        span(range.start..marker, kind.marker_class()),
                        span(marker..range.end, kind.class()),
                    ]
                }
                Role::Hunk => vec![span(range, "diff.hunk")],
                Role::Meta => vec![span(range, "diff.meta")],
                Role::Prelude => {
                    let class = prelude_classes.next().unwrap_or("diff.meta");
                    vec![span(range, class)]
                }
            };
            block
        })
        .collect();
    Document::new(
        id,
        DocumentKind::Diff,
        path,
        INITIAL_REVISION,
        store,
        blocks,
    )
}
