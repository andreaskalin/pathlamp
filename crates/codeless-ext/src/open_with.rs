//! Open-with rules: `[open_with.<ext>]`, keyed by a file's extension,
//! with the five fields of a `[commands.<name>]` table and no callable
//! name of its own. One rule per extension; across layers the later
//! file's replaces the earlier's ([`merge`](crate::merge), by extension).

use crate::Declarations;

/// The top-level table that holds the rules.
pub const OPEN_WITH_TABLE: &str = "open_with";

/// The rules declared in the TOML `text` of one configuration file, each
/// named by its extension.
pub fn parse(_text: &str) -> Declarations {
    Declarations::default()
}
