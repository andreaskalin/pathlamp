//! The `[commands.<name>]` tables of a configuration file.

/// The top-level table that holds the declarations.
pub const COMMANDS_TABLE: &str = "commands";

/// The namespace every declared command is registered in.
pub const NAMESPACE: &str = "user";

/// How a user command runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Detached from the caller; the default.
    Async,
    /// The caller waits for the result, up to the timeout.
    Filter,
    /// The program is given the terminal.
    Foreground,
}

/// What a user command's program reads on its standard input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stdin {
    Selection,
    Document,
    None,
}

/// What is done with a user command's standard output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stdout {
    Commands,
    Status,
    Ignore,
}

/// One declared command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declaration {
    /// The key of its table: `word_count` for `[commands.word_count]`.
    pub name: String,
    /// The program and its fixed arguments, as written.
    pub run: String,
    pub mode: Mode,
    /// `None` when the declaration does not say.
    pub stdin: Option<Stdin>,
    pub stdout: Stdout,
    /// The timeout as written, when given.
    pub timeout: Option<String>,
}

impl Declaration {
    /// The command's name in the registry: `user.<name>`.
    pub fn command(&self) -> String {
        todo!()
    }

    /// The program and its arguments: `run` split on whitespace.
    pub fn argv(&self) -> Vec<String> {
        todo!()
    }

    /// The command's description, which names the program.
    pub fn description(&self) -> String {
        todo!()
    }
}

/// One problem found in the declarations. It never stops the other
/// declarations of the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    /// The 1-based line the problem is on.
    pub line: usize,
    pub message: String,
}

/// The declarations of one file, and the problems in them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Declarations {
    /// In the order of the file.
    pub commands: Vec<Declaration>,
    pub issues: Vec<Issue>,
}

/// The declarations in the TOML `text` of one configuration file.
pub fn parse(_text: &str) -> Declarations {
    todo!()
}

/// The declarations in effect from those of every layer, lowest first:
/// a later layer's declaration replaces an earlier one of the same
/// name. Sorted by name.
pub fn merge(_layers: impl IntoIterator<Item = Vec<Declaration>>) -> Vec<Declaration> {
    todo!()
}
