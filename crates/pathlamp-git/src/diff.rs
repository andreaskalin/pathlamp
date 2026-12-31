//! Parsing `git diff` and `git show` output into hunks and file
//! sections, and building `diff` documents from it.
//!
//! The output is read line by line. A file's section starts at its
//! `diff --git` line; within a section an `@@` line starts a hunk, and
//! the hunk's lines are then counted by its old and new lengths and
//! told apart by their marker alone, so that a line's text never makes
//! it a header. Git's `\ No newline at end of file` belongs to no side.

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

/// What the lines that start a file's part of git's patch begin with.
const SECTION_STARTS: [&str; 4] = [
    "diff --git ",
    "diff --cc ",
    "diff --combined ",
    "* Unmerged path ",
];

/// Whether `line` starts a file's section of a document.
fn starts_section(line: &str) -> bool {
    SECTION_STARTS[..3]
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

/// A file of git's answer, as one of its raw entries names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Changed<'a> {
    /// From the top of the work tree, any bytes; of a renamed or copied
    /// file, the new path.
    pub path: &'a [u8],
    pub deleted: bool,
}

/// The patch of `answer`, git's output for
/// [`diff_call`](crate::call::diff_call), without the sections of the
/// files that `left_out` says.
///
/// The answer is git's raw entries (`--patch-with-raw -z`), which name
/// the files byte for byte, then the patch, whose sections come in the
/// same order: one for each entry, two for a change of the type, which is
/// a removal and an addition. When they do not match up, as for output
/// that was cut, the whole patch is given: better a file too many than a
/// change lost.
pub fn patch_without(answer: &[u8], left_out: impl Fn(Changed<'_>) -> bool) -> Vec<u8> {
    let mut rest = answer;
    // What becomes of each section, in order.
    let mut out: Vec<bool> = Vec::new();
    while rest.first() == Some(&b':') {
        // An entry that was cut off has no patch after it.
        let Some((status, path)) = raw_entry(&mut rest) else {
            return Vec::new();
        };
        let changed = Changed {
            path,
            deleted: status == b'D',
        };
        let sections = if status == b'T' { 2 } else { 1 };
        out.extend(std::iter::repeat_n(left_out(changed), sections));
    }
    // A NUL ends the entries.
    let patch = rest.strip_prefix(b"\0").unwrap_or(rest);
    let starts: Vec<usize> = patch
        .split_inclusive(|&byte| byte == b'\n')
        .scan(0, |offset, line| {
            let start = *offset;
            *offset += line.len();
            Some((start, line))
        })
        .filter(|(_, line)| {
            SECTION_STARTS
                .iter()
                .any(|s| line.starts_with(s.as_bytes()))
        })
        .map(|(start, _)| start)
        .collect();
    if starts.len() != out.len() {
        return patch.to_vec();
    }
    let ends = starts.iter().skip(1).copied().chain([patch.len()]);
    let mut kept = patch[..starts.first().copied().unwrap_or(patch.len())].to_vec();
    for ((&start, end), left_out) in starts.iter().zip(ends).zip(out) {
        if !left_out {
            kept.extend_from_slice(&patch[start..end]);
        }
    }
    kept
}

/// The status letter and the (new) path of the raw entry at the start of
/// `rest`, which is moved past it: `:<modes and ids> <status>`, NUL, the
/// path, NUL, and for a rename or a copy the new path, NUL.
fn raw_entry<'a>(rest: &mut &'a [u8]) -> Option<(u8, &'a [u8])> {
    let mut field = || {
        let end = rest.iter().position(|&byte| byte == 0)?;
        let field = &rest[..end];
        *rest = &rest[end + 1..];
        Some(field)
    };
    let status = *field()?.rsplit(|&byte| byte == b' ').next()?.first()?;
    let mut path = field()?;
    if matches!(status, b'R' | b'C') {
        path = field()?;
    }
    Some((status, path))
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
