//! What a user command's standard output comes to, as its `stdout`
//! field says: `commands`, one request per line; `status`, one message;
//! `ignore`, nothing.

use serde_json::Value;

use crate::{Mode, Stdout};

/// The most bytes kept of a `status` message.
pub const STATUS_LIMIT: usize = 4096;

/// One non-blank line of a `commands` output.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    /// Its number in the output, from 1; blank lines count.
    pub number: usize,
    /// The line as the program wrote it, without its line ending.
    pub text: String,
    pub parsed: Parsed,
}

/// What a line is.
#[derive(Debug, Clone, PartialEq)]
pub enum Parsed {
    /// A command string: `nav.goto line=3`.
    Command { method: String, params: Value },
    /// A JSON-RPC request object; its `id` is dropped.
    Request { method: String, params: Value },
    /// Neither: why not.
    Invalid(String),
}

/// The lines of a `commands` output, blank ones skipped.
pub fn lines(_stdout: &str, _truncated: bool) -> Vec<Line> {
    Vec::new()
}

/// A `status` output: trimmed, and at most [`STATUS_LIMIT`] bytes.
pub fn status(stdout: &str) -> String {
    stdout.to_owned()
}

/// `text`, cut to at most `limit` bytes on a character boundary.
pub fn cut(text: &str, _limit: usize) -> &str {
    text
}

/// How the output of a command declared with `mode` and `stdout` is
/// handled.
pub fn handling(_mode: Mode, stdout: Stdout) -> Stdout {
    stdout
}
