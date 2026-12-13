//! Parsing `git blame --incremental` output into a `blame` document.

use crate::call::GitCall;
use crate::date::{format_date, parse_zone};
use pathlamp_model::{Block, BlockKind, Document, DocumentKind, INITIAL_REVISION, Span, SpanKind};
use pathlamp_text::{
    Range, TextStore, WidthOptions, grapheme_width, graphemes, sanitise, width_of,
};
use std::collections::HashMap;
use std::fmt;
use std::path::Path;

/// What kind of commit a blamed range belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommitKind {
    /// An ordinary commit.
    Normal,
    /// A boundary commit: git marked it `boundary` (a root commit, or
    /// where `git blame` was told to stop).
    Boundary,
    /// Not committed yet: git's all-zero id.
    Uncommitted,
}

/// A run of consecutive result lines that one commit is to blame for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlameRange {
    /// The commit's full id.
    pub commit: String,
    pub kind: CommitKind,
    /// First line of the range in the blamed file, 1-based.
    pub start_line: usize,
    pub line_count: usize,
    pub author: String,
    pub author_mail: String,
    /// Seconds since the epoch.
    pub author_time: i64,
    /// Minutes east of UTC.
    pub author_zone: i32,
    pub committer_time: i64,
    pub summary: String,
    /// The commit's parent that the lines come from: its id and the
    /// file's path there.
    pub previous: Option<(String, String)>,
}

/// Input that is not `git blame --incremental` output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    /// The line of the input, 1-based.
    pub line: usize,
    /// That line's text.
    pub text: String,
    pub message: String,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "blame output line {}: {}: {:?}",
            self.line, self.message, self.text
        )
    }
}

impl std::error::Error for ParseError {}

/// What git printed about a commit, the first time it came up.
#[derive(Default)]
struct Meta {
    author: Option<String>,
    author_mail: String,
    author_time: i64,
    author_zone: i32,
    committer_time: i64,
    summary: String,
    previous: Option<(String, String)>,
    boundary: bool,
}

/// A block's header, and whether its `filename` line (the last of a
/// block) has come.
struct Header {
    line: usize,
    text: String,
    commit: String,
    start_line: usize,
    line_count: usize,
    done: bool,
}

fn is_hex_id(word: &str) -> bool {
    matches!(word.len(), 40 | 64) && word.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Parse what `git blame --incremental` wrote to stdout: the ranges
/// sorted by their first line.
pub fn parse_incremental(output: &[u8]) -> Result<Vec<BlameRange>, ParseError> {
    let text = String::from_utf8_lossy(output);
    let mut metas: HashMap<String, Meta> = HashMap::new();
    let mut blocks: Vec<Header> = Vec::new();
    let mut last = (0, "");
    for (i, line) in text.lines().enumerate() {
        let number = i + 1;
        last = (number, line);
        let error = |message: &str| ParseError {
            line: number,
            text: line.to_string(),
            message: message.to_string(),
        };
        let (key, value) = line.split_once(' ').unwrap_or((line, ""));
        if is_hex_id(key) {
            let fields: Vec<&str> = value.split(' ').collect();
            let numbers: Vec<usize> = fields.iter().filter_map(|f| f.parse().ok()).collect();
            if fields.len() != 3 || numbers.len() != 3 {
                return Err(error(
                    "a header is <id> <source line> <result line> <lines>",
                ));
            }
            if blocks.last().is_some_and(|b| !b.done) {
                return Err(error("a block ends with its filename line"));
            }
            metas.entry(key.to_string()).or_default();
            blocks.push(Header {
                line: number,
                text: line.to_string(),
                commit: key.to_string(),
                start_line: numbers[1],
                line_count: numbers[2],
                done: false,
            });
            continue;
        }
        let Some(block) = blocks.last_mut().filter(|b| !b.done) else {
            return Err(error("expected a header line"));
        };
        let meta = metas
            .get_mut(&block.commit)
            .expect("inserted with the header");
        match key {
            "author" => meta.author = Some(value.to_string()),
            "author-mail" => meta.author_mail = value.to_string(),
            "author-time" => {
                meta.author_time = value
                    .parse()
                    .map_err(|_| error("not a number of seconds"))?;
            }
            "author-tz" => {
                meta.author_zone =
                    parse_zone(value).ok_or_else(|| error("not a zone like +0100"))?;
            }
            "committer-time" => {
                meta.committer_time = value
                    .parse()
                    .map_err(|_| error("not a number of seconds"))?;
            }
            "summary" => meta.summary = value.to_string(),
            "previous" => {
                let (id, path) = value
                    .split_once(' ')
                    .ok_or_else(|| error("expected <id> <path>"))?;
                meta.previous = Some((id.to_string(), path.to_string()));
            }
            "boundary" => meta.boundary = true,
            "filename" => block.done = true,
            _ => {}
        }
    }
    if let Some(block) = blocks.last().filter(|b| !b.done) {
        return Err(ParseError {
            line: last.0,
            text: last.1.to_string(),
            message: format!("input ends inside the block of line {}", block.line),
        });
    }
    let mut ranges = Vec::with_capacity(blocks.len());
    for block in blocks {
        let meta = &metas[&block.commit];
        let Some(author) = meta.author.clone() else {
            return Err(ParseError {
                line: block.line,
                text: block.text,
                message: "no author printed for this commit".to_string(),
            });
        };
        let kind = if block.commit.bytes().all(|b| b == b'0') {
            CommitKind::Uncommitted
        } else if meta.boundary {
            CommitKind::Boundary
        } else {
            CommitKind::Normal
        };
        ranges.push(BlameRange {
            commit: block.commit,
            kind,
            start_line: block.start_line,
            line_count: block.line_count,
            author,
            author_mail: meta.author_mail.clone(),
            author_time: meta.author_time,
            author_zone: meta.author_zone,
            committer_time: meta.committer_time,
            summary: meta.summary.clone(),
            previous: meta.previous.clone(),
        });
    }
    ranges.sort_by_key(|r| r.start_line);
    Ok(ranges)
}

/// The widest the author column gets, in cells.
const AUTHOR_CELLS: usize = 20;

/// The author as the column shows it: sanitised, and cut to at most
/// `AUTHOR_CELLS` cells without splitting a grapheme.
fn author_cell(author: &str) -> String {
    let author = sanitise(author);
    let options = WidthOptions::default();
    let mut out = String::new();
    let mut used = 0;
    for g in graphemes(&author) {
        let w = grapheme_width(g, options);
        if used + w > AUTHOR_CELLS {
            break;
        }
        used += w;
        out.push_str(g);
    }
    out
}

/// The `blame` document of `file_text` annotated with `ranges`: one
/// `line` block per line, whose text is `<id> <author> <date> │ <line>`.
///
/// The spans of a line cover it, all of kind `text`: the gutter's
/// `blame.id`, `blame.author` and `blame.date` (each with the space
/// after it), the `rule` separator, and the line itself last, empty on
/// an empty line. The author column is as wide as the widest author
/// shown, at most 20 cells. A line no range covers has a blank gutter;
/// a range past the last line is dropped.
pub fn blame_document(path: &str, file_text: &TextStore, ranges: &[BlameRange]) -> Document {
    let lines = if file_text.text().is_empty() {
        0
    } else {
        file_text.line_count()
    };
    let mut owner: Vec<Option<usize>> = vec![None; lines];
    for (i, range) in ranges.iter().enumerate() {
        let first = range.start_line.max(1);
        let end = range
            .start_line
            .saturating_add(range.line_count)
            .min(lines + 1);
        for line in first..end {
            owner[line - 1].get_or_insert(i);
        }
    }
    let options = WidthOptions::default();
    let cells: Vec<String> = ranges.iter().map(|r| author_cell(&r.author)).collect();
    let width = owner
        .iter()
        .flatten()
        .map(|&i| width_of(&cells[i], options))
        .max()
        .unwrap_or(0);

    let mut text = String::new();
    // Per line: the classed pieces of the gutter, then the line.
    let mut pieces: Vec<Vec<(Option<&'static str>, usize, usize)>> = Vec::with_capacity(lines);
    for (n, owner) in owner.iter().enumerate() {
        let mut line = Vec::new();
        let mut push = |text: &mut String, class, piece: &str| {
            let start = text.len();
            text.push_str(piece);
            line.push((class, start, text.len()));
        };
        let (id, author, date) = match owner {
            Some(i) => {
                let i = *i;
                let r = &ranges[i];
                let id: String = if r.kind == CommitKind::Uncommitted {
                    "0".repeat(8)
                } else {
                    r.commit.chars().take(8).collect()
                };
                let pad = width - width_of(&cells[i], options);
                (
                    format!("{id:<8}"),
                    format!("{}{}", cells[i], " ".repeat(pad)),
                    format_date(r.author_time, r.author_zone),
                )
            }
            None => (" ".repeat(8), " ".repeat(width), " ".repeat(10)),
        };
        push(&mut text, Some("blame.id"), &format!("{id} "));
        push(&mut text, Some("blame.author"), &format!("{author} "));
        push(&mut text, Some("blame.date"), &format!("{date} "));
        push(&mut text, Some("rule"), "│ ");
        push(&mut text, None, file_text.line_text(n + 1).unwrap_or(""));
        text.push('\n');
        pieces.push(line);
    }

    let store = TextStore::from_bytes(text.as_bytes());
    let pos = |offset| store.offset_to_pos(offset).expect("a character boundary");
    let blocks = pieces
        .iter()
        .map(|line| {
            let range = |start, end| Range {
                start: pos(start),
                end: pos(end),
            };
            let mut block = Block::new(
                BlockKind::Line,
                range(line[0].1, line.last().expect("five pieces").2),
            );
            for &(class, start, end) in line {
                let mut span = Span::new(SpanKind::Text, range(start, end), &text[start..end]);
                span.class = class.map(str::to_string);
                block.spans.push(span);
            }
            block
        })
        .collect();
    Document::new(
        format!("git:blame:{path}"),
        DocumentKind::Blame,
        path,
        INITIAL_REVISION,
        store,
        blocks,
    )
}

/// The call that blames the file `path` (absolute) of the work tree
/// whose root is `root`, run in the file's directory: `blame
/// --incremental --no-textconv`, then `--ignore-revs-file=` and the
/// absolute path of `.git-blame-ignore-revs` at `root` when
/// `ignore_revs` says that file exists, then `--` and the file's name.
pub fn blame_call(path: &Path, root: &Path, ignore_revs: bool) -> GitCall {
    let mut args: Vec<String> = ["blame", "--incremental", "--no-textconv"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    if ignore_revs {
        let file = root.join(".git-blame-ignore-revs");
        args.push(format!("--ignore-revs-file={}", file.display()));
    }
    args.push("--".to_owned());
    args.push(
        path.file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default(),
    );
    GitCall { args }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(call: &GitCall) -> Vec<&str> {
        call.args.iter().map(String::as_str).collect()
    }

    #[test]
    fn blame_call_without_an_ignore_file_blames_the_file_name_incrementally() {
        let call = blame_call(
            Path::new("/w/repo/src/main.rs"),
            Path::new("/w/repo"),
            false,
        );
        assert_eq!(
            args(&call),
            ["blame", "--incremental", "--no-textconv", "--", "main.rs"]
        );
    }

    #[test]
    fn blame_call_names_the_ignore_revs_file_at_the_root_by_its_absolute_path_when_it_exists() {
        let call = blame_call(Path::new("/w/repo/src/main.rs"), Path::new("/w/repo"), true);
        assert_eq!(
            args(&call),
            [
                "blame",
                "--incremental",
                "--no-textconv",
                "--ignore-revs-file=/w/repo/.git-blame-ignore-revs",
                "--",
                "main.rs",
            ]
        );
    }

    #[test]
    fn blame_call_flags_the_ignore_file_exactly_when_it_exists() {
        for root_file in [
            Path::new("/w/repo/a.txt"),
            Path::new("/w/repo/deep/er/b.rs"),
        ] {
            let with = blame_call(root_file, Path::new("/w/repo"), true);
            let without = blame_call(root_file, Path::new("/w/repo"), false);
            let flagged = |call: &GitCall| {
                call.args
                    .iter()
                    .filter(|a| a.starts_with("--ignore-revs-file"))
                    .count()
            };
            assert_eq!(flagged(&with), 1, "{with:?}");
            assert_eq!(flagged(&without), 0, "{without:?}");
            // Everything else is the same, in the same order.
            let rest: Vec<&String> = with
                .args
                .iter()
                .filter(|a| !a.starts_with("--ignore-revs-file"))
                .collect();
            assert_eq!(rest, without.args.iter().collect::<Vec<_>>());
            assert!(!without.args.is_empty());
        }
    }

    #[test]
    fn a_file_name_that_looks_like_an_option_comes_after_the_double_dash() {
        let call = blame_call(Path::new("/w/repo/-p"), Path::new("/w/repo"), false);
        let args = args(&call);
        assert_eq!(args.last(), Some(&"-p"), "{args:?}");
        let dash = args.iter().position(|a| *a == "--");
        assert_eq!(dash, Some(args.len() - 2), "{args:?}");
    }
}
