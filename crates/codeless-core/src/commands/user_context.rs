//! What a user command's program is given: its environment and its
//! standard input. None of the context variables is set yet, and any
//! codeless's own environment holds is removed, so the program never
//! sees one that is not about this session; stdin is closed.

use std::ffi::OsString;

use codeless_platform::spawn::Input;

/// The context variables of the contract (`docs/command-api.md`,
/// Extension).
const VARIABLES: [&str; 7] = [
    "CODELESS_SOCKET",
    "CODELESS_SESSION",
    "CODELESS_FILE",
    "CODELESS_LINE",
    "CODELESS_COL",
    "CODELESS_LANG",
    "CODELESS_ROOT",
];

/// The environment changes and the standard input of one run.
pub(super) struct Prepared {
    /// Variables to set (`Some`) or remove (`None`).
    pub(super) env: Vec<(OsString, Option<OsString>)>,
    pub(super) stdin: Input,
}

pub(super) fn prepare() -> Prepared {
    Prepared {
        env: VARIABLES
            .iter()
            .map(|name| (OsString::from(name), None))
            .collect(),
        stdin: Input::Closed,
    }
}
