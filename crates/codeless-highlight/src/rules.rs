//! Rule files: what a definition and a reference look like in the
//! scopes of one language's syntax, as TOML data. A loader that takes
//! text, and the shipped files embedded in the binary.

use std::fmt;

/// One language's rules, parsed.
#[derive(Debug, Clone, Default)]
pub struct Rules {}

/// Why a rule file did not parse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuleErrorKind {
    /// The text is not valid TOML.
    Syntax(String),
    /// A key the format does not have.
    UnknownKey(String),
    /// A `kind` outside the symbol vocabulary.
    UnknownKind(String),
    /// A `scope`, `within` or `ignore.scopes` entry that is no scope.
    BadScope(String),
    /// A rule lacks its `scope` or its `kind`.
    MissingKey(&'static str),
    /// A value is not of the type named.
    BadValue(&'static str),
}

/// A parse failure, naming the file and the 1-based line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleError {
    pub file: String,
    pub line: usize,
    pub kind: RuleErrorKind,
}

impl fmt::Display for RuleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}, line {}", self.file, self.line)
    }
}

impl std::error::Error for RuleError {}

impl Rules {
    /// Parses rule file `text`. `file` names it in errors.
    pub fn parse(file: &str, _text: &str) -> Result<Rules, RuleError> {
        Err(RuleError {
            file: file.to_string(),
            line: 0,
            kind: RuleErrorKind::Syntax(String::new()),
        })
    }
}
