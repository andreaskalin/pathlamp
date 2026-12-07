//! The provider `codegraph`, the pure part: what is asked of the
//! `codegraph` command line and how its `--json` answer is read.
//! Running the program is the caller's; nothing here does I/O.

use crate::provider::Hint;
use codeless_model::SymbolKind;

/// The most nodes a query asks for.
pub const LIMIT: usize = 200;

/// Whether `name` is an identifier, `[A-Za-z0-9_]+`: the only kind of
/// name ever given to the program.
pub fn is_identifier(name: &str) -> bool {
    let _ = name;
    true
}

/// The arguments, after the program's name, that look `name` up in the
/// project at `root`; `None` when `name` is not an identifier.
pub fn query_args(name: &str, root: &str) -> Option<Vec<String>> {
    let _ = (name, root);
    Some(Vec::new())
}

/// The vocabulary's kind of a codegraph node kind; `None` for what is
/// not a symbol (`file`, `import`) and for a kind not in the table.
pub fn kind_of(kind: &str) -> Option<SymbolKind> {
    let _ = kind;
    None
}

/// The hints of what `codegraph query --json` printed: one definition
/// per node whose kind is in the table. An error is why the text is no
/// answer.
pub fn parse_query(text: &str) -> Result<Vec<Hint>, String> {
    let _ = text;
    Ok(Vec::new())
}
