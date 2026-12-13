//! The context variables a user command's program is given, from the
//! facts about the session: which are set, and to what. A fact that does
//! not exist leaves its variable unset; none is ever set empty.

/// The context variables of the contract (`docs/command-api.md`,
/// Extension), in the order [`environment`] lists them.
pub const VARIABLES: [&str; 7] = [
    "CODELESS_SOCKET",
    "CODELESS_SESSION",
    "CODELESS_FILE",
    "CODELESS_LINE",
    "CODELESS_COL",
    "CODELESS_LANG",
    "CODELESS_ROOT",
];

/// The control socket of the session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Socket<'a> {
    pub path: &'a str,
    pub name: &'a str,
}

/// What is known about the session when a user command starts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Facts<'a> {
    /// The socket, when the session has one.
    pub socket: Option<Socket<'a>>,
    /// The current document's path, when it is a file on disk.
    pub file: Option<&'a str>,
    /// The current line and column, 1-based.
    pub position: Option<(usize, usize)>,
    /// The current document's language.
    pub language: Option<&'a str>,
    /// The project root.
    pub root: Option<&'a str>,
}

/// Every context variable with its value, `None` for one to be left
/// unset; in the order of [`VARIABLES`]. A fact that is empty counts as
/// missing.
pub fn environment(facts: &Facts<'_>) -> Vec<(&'static str, Option<String>)> {
    let text = |fact: Option<&str>| fact.filter(|text| !text.is_empty()).map(str::to_owned);
    let values = [
        text(facts.socket.map(|socket| socket.path)),
        text(facts.socket.map(|socket| socket.name)),
        text(facts.file),
        facts.position.map(|(line, _)| line.to_string()),
        facts.position.map(|(_, col)| col.to_string()),
        text(facts.language),
        text(facts.root),
    ];
    VARIABLES.into_iter().zip(values).collect()
}
