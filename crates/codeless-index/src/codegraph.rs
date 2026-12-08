//! The provider `codegraph`, the pure part: what is asked of the
//! `codegraph` command line and how its `--json` answer is read.
//! Running the program is the caller's; nothing here does I/O.

use codeless_model::{SymbolKind, SymbolRole};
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
                indexed_at: None,
            });
        }
    }
    Ok(hints)
}

/// The arguments, after the program's name, that ask for the status of
/// the project at `root`; the path is positional there.
pub fn status_args(root: &str) -> Vec<String> {
    let _ = root;
    unimplemented!("staleness: status_args")
}

/// The time `status --json` printed as `lastIndexed`. An error is why
/// the text has none.
pub fn parse_status(text: &str) -> Result<std::time::SystemTime, String> {
    let _ = text;
    unimplemented!("staleness: parse_status")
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
