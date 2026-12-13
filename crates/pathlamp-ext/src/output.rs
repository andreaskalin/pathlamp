//! What a user command's standard output comes to, as its `stdout`
//! field says: `commands`, one request per line; `status`, one message;
//! `ignore`, nothing.

use pathlamp_command::{MAX_REQUEST_LINE, parse_command_string};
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

/// The lines of a `commands` output, blank ones skipped. Each is
/// parsed as a socket request line would be: at most
/// [`MAX_REQUEST_LINE`] bytes; a line that starts with `{` or `[` is
/// JSON, and must be one JSON-RPC request object; any other line is a
/// command string. The output of a program whose output was cut
/// (`truncated`) ends in a line that may be cut too: unless the output
/// ends with a line ending, that line is invalid.
pub fn lines(stdout: &str, truncated: bool) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut rest = stdout;
    let mut number = 0;
    while !rest.is_empty() {
        number += 1;
        let (line, ended) = match rest.split_once('\n') {
            Some((line, after)) => {
                rest = after;
                (line, true)
            }
            None => (std::mem::take(&mut rest), false),
        };
        let line = line.strip_suffix('\r').unwrap_or(line);
        if line.trim().is_empty() {
            continue;
        }
        let parsed = if truncated && !ended {
            Parsed::Invalid("the line was cut at the output limit".to_owned())
        } else {
            parse(line)
        };
        lines.push(Line {
            number,
            text: line.to_owned(),
            parsed,
        });
    }
    lines
}

fn parse(line: &str) -> Parsed {
    if line.len() > MAX_REQUEST_LINE {
        return Parsed::Invalid(format!(
            "a request line is at most {MAX_REQUEST_LINE} bytes"
        ));
    }
    let trimmed = line.trim_start();
    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        return request(trimmed);
    }
    match parse_command_string(line) {
        Ok((method, params)) => Parsed::Command { method, params },
        Err(error) => Parsed::Invalid(error.to_string()),
    }
}

/// A JSON line: one JSON-RPC 2.0 request object, as a socket takes it.
fn request(line: &str) -> Parsed {
    let invalid = |why: &str| Parsed::Invalid(why.to_owned());
    let value: Value = match serde_json::from_str(line) {
        Ok(value) => value,
        Err(error) => return Parsed::Invalid(format!("invalid JSON: {error}")),
    };
    let mut request = match value {
        Value::Object(request) => request,
        Value::Array(_) => return invalid("one request per line: a batch is not accepted"),
        _ => return invalid("a request must be a JSON object"),
    };
    if request.get("jsonrpc") != Some(&Value::from("2.0")) {
        return invalid("`jsonrpc` must be \"2.0\"");
    }
    let Some(Value::String(method)) = request.remove("method") else {
        return invalid("`method` must be a string");
    };
    let params = request.remove("params").unwrap_or(Value::Null);
    Parsed::Request { method, params }
}

/// A `status` output: trimmed, and at most [`STATUS_LIMIT`] bytes.
pub fn status(stdout: &str) -> String {
    cut(stdout.trim(), STATUS_LIMIT).trim_end().to_owned()
}

/// `text`, cut to at most `limit` bytes on a character boundary.
pub fn cut(text: &str, limit: usize) -> &str {
    if text.len() <= limit {
        return text;
    }
    let mut end = limit;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

/// How the output of a command declared with `mode` and `stdout` is
/// handled: as declared, but a `foreground` program writes to the
/// terminal, so there is nothing to handle.
pub fn handling(mode: Mode, stdout: Stdout) -> Stdout {
    match mode {
        Mode::Foreground => Stdout::Ignore,
        Mode::Async | Mode::Filter => stdout,
    }
}
