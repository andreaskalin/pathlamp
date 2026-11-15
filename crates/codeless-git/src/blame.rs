//! Parsing `git blame --incremental` output into a `blame` document.

use crate::date::parse_zone;
use codeless_model::Document;
use codeless_text::TextStore;
use std::collections::HashMap;
use std::fmt;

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
        write!(f, "blame output line {}: {}: {:?}", self.line, self.message, self.text)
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
struct Block {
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
    let mut blocks: Vec<Block> = Vec::new();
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
                return Err(error("a header is <id> <source line> <result line> <lines>"));
            }
            if blocks.last().is_some_and(|b| !b.done) {
                return Err(error("a block ends with its filename line"));
            }
            metas.entry(key.to_string()).or_default();
            blocks.push(Block {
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
        let meta = metas.get_mut(&block.commit).expect("inserted with the header");
        match key {
            "author" => meta.author = Some(value.to_string()),
            "author-mail" => meta.author_mail = value.to_string(),
            "author-time" => {
                meta.author_time = value.parse().map_err(|_| error("not a number of seconds"))?;
            }
            "author-tz" => {
                meta.author_zone = parse_zone(value).ok_or_else(|| error("not a zone like +0100"))?;
            }
            "committer-time" => {
                meta.committer_time =
                    value.parse().map_err(|_| error("not a number of seconds"))?;
            }
            "summary" => meta.summary = value.to_string(),
            "previous" => {
                let (id, path) = value.split_once(' ').ok_or_else(|| error("expected <id> <path>"))?;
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

/// The `blame` document of `file_text` annotated with `ranges`: one
/// `line` block per line, whose text is `<id> <author> <date> │ <line>`.
pub fn blame_document(_path: &str, _file_text: &TextStore, _ranges: &[BlameRange]) -> Document {
    todo!()
}
