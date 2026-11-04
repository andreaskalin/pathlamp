//! Open-with rules: `[open_with.<ext>]`, keyed by a file's extension,
//! with the five fields of a `[commands.<name>]` table and no callable
//! name of its own. One rule per extension; across layers the later
//! file's replaces the earlier's ([`merge`](crate::merge), by extension).

use crate::declare::{Check, Declarations, Table, parse_table};

/// The top-level table that holds the rules.
pub const OPEN_WITH_TABLE: &str = "open_with";

/// The rules declared in the TOML `text` of one configuration file, each
/// named by its extension. Text that is not TOML declares nothing and is
/// not reported here.
pub fn parse(text: &str) -> Declarations {
    parse_table(
        text,
        &Table {
            name: OPEN_WITH_TABLE,
            label: |ext| format!("{OPEN_WITH_TABLE}.{ext}"),
            check: |ext, _| {
                if is_extension(ext) {
                    Check::Valid
                } else {
                    Check::Invalid(format!(
                        "`{OPEN_WITH_TABLE}.{ext}` is not an extension as a rule is keyed: \
                         write it lower case, without the dot, of letters and digits, \
                         such as `[{OPEN_WITH_TABLE}.pdf]`"
                    ))
                }
            },
            values_are_options: false,
        },
    )
}

/// Whether `key` has the shape of a rule's key: one or more lower-case
/// ASCII letters or digits.
fn is_extension(key: &str) -> bool {
    !key.is_empty()
        && key
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
}
