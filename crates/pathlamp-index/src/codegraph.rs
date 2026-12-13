//! The provider `codegraph`, the pure part: what is asked of the
//! `codegraph` command line and how its `--json` answer is read.
//! Running the program is the caller's; nothing here does I/O.

use pathlamp_model::{SymbolKind, SymbolRole};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Deserialize;

use crate::provider::Hint;

/// The most nodes a query asks for.
pub const LIMIT: usize = 200;

/// Whether `name` is an identifier, `[A-Za-z0-9_]+`: the only kind of
/// name ever given to the program.
pub fn is_identifier(name: &str) -> bool {
    !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// The arguments, after the program's name, that look `name` up in the
/// project at `root`; `None` when `name` is not an identifier.
pub fn query_args(name: &str, root: &str) -> Option<Vec<String>> {
    is_identifier(name).then(|| {
        [
            "query",
            name,
            "--json",
            "--path",
            root,
            "--limit",
            &LIMIT.to_string(),
        ]
        .map(str::to_owned)
        .to_vec()
    })
}

/// The vocabulary's kind of a codegraph node kind; `None` for what is
/// not a symbol (`file`, `import`) and for a kind not in the table. A
/// kind seen on another language's project joins the table when seen.
pub fn kind_of(kind: &str) -> Option<SymbolKind> {
    Some(match kind {
        "function" => SymbolKind::Function,
        "method" => SymbolKind::Method,
        "struct" | "enum" | "class" => SymbolKind::Class,
        "trait" | "interface" => SymbolKind::Interface,
        "type_alias" => SymbolKind::Type,
        "variable" | "field" | "property" => SymbolKind::Variable,
        "enum_member" | "constant" => SymbolKind::Constant,
        "module" | "namespace" => SymbolKind::Module,
        _ => return None,
    })
}

#[derive(Deserialize)]
struct Item {
    node: Node,
}

/// The fields of a node that are read; the rest is ignored.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Node {
    kind: String,
    name: String,
    file_path: String,
    start_line: usize,
    /// Milliseconds since the epoch when the scan wrote the node.
    updated_at: Option<serde_json::Value>,
}

/// The hints of what `codegraph query --json` printed: one definition
/// per node whose kind is in the table, with no column (the node's
/// start is not the name's). An error is why the text is no answer.
pub fn parse_query(text: &str) -> Result<Vec<Hint>, String> {
    let items: Vec<Item> = serde_json::from_str(text)
        .map_err(|error| format!("the output is not a list of nodes: {error}"))?;
    let mut hints = Vec::new();
    for Item { node } in items {
        if node.start_line == 0 {
            return Err(format!("the node `{}` starts at line 0", node.name));
        }
        if let Some(kind) = kind_of(&node.kind) {
            hints.push(Hint {
                path: node.file_path,
                line: node.start_line,
                col: None,
                name: node.name,
                kind,
                role: SymbolRole::Definition,
                indexed_at: node
                    .updated_at
                    .and_then(|millis| millis.as_u64())
                    .map(|millis| UNIX_EPOCH + Duration::from_millis(millis)),
            });
        }
    }
    Ok(hints)
}

/// The arguments, after the program's name, that ask for the status of
/// the project at `root`; the path is positional there.
pub fn status_args(root: &str) -> Vec<String> {
    ["status", "--json", root].map(str::to_owned).to_vec()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Status {
    last_indexed: Option<String>,
}

/// The time `status --json` printed as `lastIndexed`. An error is why
/// the text has none.
pub fn parse_status(text: &str) -> Result<SystemTime, String> {
    let status: Status = serde_json::from_str(text)
        .map_err(|error| format!("the output is not a status: {error}"))?;
    let stamp = status
        .last_indexed
        .ok_or_else(|| "the status has no `lastIndexed`".to_owned())?;
    utc(&stamp).ok_or_else(|| format!("`lastIndexed` is not a UTC time: {stamp:?}"))
}

/// The time of `YYYY-MM-DDTHH:MM:SS[.fraction]Z`, which is how the
/// program writes a time; any other form, and a date that is not on
/// the calendar, is `None`. The workspace has no date crate.
fn utc(text: &str) -> Option<SystemTime> {
    let (date, rest) = text.split_once('T')?;
    let clock = rest.strip_suffix('Z')?;
    let (clock, fraction) = match clock.split_once('.') {
        Some((clock, fraction)) => (clock, Some(fraction)),
        None => (clock, None),
    };
    let number = |part: &str, width: usize| -> Option<u64> {
        (part.len() == width && part.bytes().all(|b| b.is_ascii_digit()))
            .then(|| part.parse().ok())?
    };
    let mut date = date.split('-');
    let (year, month, day) = (
        number(date.next()?, 4)?,
        number(date.next()?, 2)?,
        number(date.next()?, 2)?,
    );
    let mut clock = clock.split(':');
    let (hour, minute, second) = (
        number(clock.next()?, 2)?,
        number(clock.next()?, 2)?,
        number(clock.next()?, 2)?,
    );
    if date.next().is_some() || clock.next().is_some() || hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let longest = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return None,
    };
    if !(1..=longest).contains(&day) || year < 1970 {
        return None;
    }
    // Days from 1970-01-01: whole years, then the months before this
    // one, then the days.
    let year_days = |y: u64| 365 * y + y / 4 - y / 100 + y / 400;
    let mut days = year_days(year - 1) - year_days(1969) + day - 1;
    for before in 1..month {
        days += match before {
            1 | 3 | 5 | 7 | 8 | 10 => 31,
            4 | 6 | 9 | 11 => 30,
            _ if leap => 29,
            _ => 28,
        };
    }
    let nanos = match fraction {
        None => 0,
        Some(digits) if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) => {
            // The first nine digits, padded on the right.
            let kept: String = digits.chars().take(9).collect();
            format!("{kept:0<9}").parse::<u32>().ok()?
        }
        Some(_) => return None,
    };
    let seconds = days * 86_400 + hour * 3600 + minute * 60 + second;
    Some(UNIX_EPOCH + Duration::new(seconds, nanos))
}

/// Which way a call question goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// What calls the function.
    Callers,
    /// What the function calls.
    Callees,
}

/// The arguments, after the program's name, that ask for the callers
/// or callees of `name` in the project at `root`; `None` when `name`
/// is not an identifier.
pub fn calls_args(direction: Direction, name: &str, root: &str) -> Option<Vec<String>> {
    let subcommand = match direction {
        Direction::Callers => "callers",
        Direction::Callees => "callees",
    };
    is_identifier(name).then(|| {
        [
            subcommand,
            name,
            "--json",
            "--path",
            root,
            "--limit",
            &LIMIT.to_string(),
        ]
        .map(str::to_owned)
        .to_vec()
    })
}

/// What `callers --json` or `callees --json` listed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    /// One definition per node whose kind is in the table.
    pub hints: Vec<Hint>,
    /// How many more the program counted than it listed.
    pub unlisted: usize,
}

/// A caller or callee: a node without the `node` wrapper of `query`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Peer {
    kind: String,
    name: String,
    file_path: String,
    start_line: usize,
}

/// The whole output: the lists are the union over every definition of
/// the name, cut at the limit.
#[derive(Deserialize)]
struct CallsOutput {
    callers: Option<Vec<Peer>>,
    callees: Option<Vec<Peer>>,
    total: Option<usize>,
    truncated: Option<bool>,
}

/// What `callers --json` or `callees --json` printed. An error is why
/// the text is no answer: it is no JSON object, as when the symbol is
/// not found, or it has no list.
pub fn parse_calls(direction: Direction, text: &str) -> Result<Listed, String> {
    let output: CallsOutput = serde_json::from_str(text)
        .map_err(|error| format!("the output is not a list of calls: {error}"))?;
    let (peers, word) = match direction {
        Direction::Callers => (output.callers, "callers"),
        Direction::Callees => (output.callees, "callees"),
    };
    let peers = peers.ok_or_else(|| format!("the output has no `{word}` list"))?;
    let counted = peers.len();
    let mut hints = Vec::new();
    for peer in peers {
        if peer.start_line == 0 {
            return Err(format!("the node `{}` starts at line 0", peer.name));
        }
        if let Some(kind) = kind_of(&peer.kind) {
            hints.push(Hint {
                path: peer.file_path,
                line: peer.start_line,
                col: None,
                name: peer.name,
                kind,
                role: SymbolRole::Definition,
                indexed_at: None,
            });
        }
    }
    let unlisted = match (output.truncated, output.total) {
        (Some(true), Some(total)) => total.saturating_sub(counted),
        _ => 0,
    };
    Ok(Listed { hints, unlisted })
}
