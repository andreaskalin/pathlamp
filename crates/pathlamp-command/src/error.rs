//! The error every command returns, shaped as the JSON-RPC error object
//! of `docs/command-api.md`: `{"code", "message", "data": {"kind", …}}`.
//!
//! `code` is one of the constants in [`code`]. `data.kind` is a stable,
//! machine-readable `namespace.snake_case` name chosen by whoever raises
//! the error (`nav.no_history`); the dispatcher's own errors use the
//! `rpc` namespace. `message` is for humans and may change.

use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// The error codes of `docs/command-api.md`.
pub mod code {
    /// The request is not valid JSON.
    pub const PARSE_ERROR: i32 = -32700;
    /// The JSON is not a valid JSON-RPC request.
    pub const INVALID_REQUEST: i32 = -32600;
    /// No command is registered under the method name.
    pub const UNKNOWN_METHOD: i32 = -32601;
    /// The parameters do not fit the command's parameter type.
    pub const INVALID_PARAMS: i32 = -32602;
    /// Internal error: a bug.
    pub const INTERNAL: i32 = 1000;
    /// Not found: file, document, link, mark.
    pub const NOT_FOUND: i32 = 1001;
    /// Nothing to do: empty history, no match, no selection.
    pub const NOTHING_TO_DO: i32 = 1002;
    /// Not permitted: outside the root, binary file, read-only.
    pub const NOT_PERMITTED: i32 = 1003;
    /// Unavailable: capability or tool missing.
    pub const UNAVAILABLE: i32 = 1004;
    /// Cancelled or timed out.
    pub const CANCELLED: i32 = 1005;
    /// No client attached.
    pub const NO_CLIENT: i32 = 1006;
    /// Check failed: a lint or validation found problems.
    pub const CHECK_FAILED: i32 = 1007;
}

/// A command error: code, human message and machine-readable data.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Error {
    code: i32,
    message: String,
    data: ErrorData,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct ErrorData {
    kind: String,
    #[serde(flatten)]
    extra: Map<String, Value>,
}

/// The longest request line, in bytes, the line ending not counted:
/// 1 MiB (`docs/command-api.md`, "Wire protocol").
pub const MAX_REQUEST_LINE: usize = 1_048_576;

impl Error {
    fn new(code: i32, kind: impl Into<String>, message: impl Into<String>) -> Self {
        Error {
            code,
            message: message.into(),
            data: ErrorData {
                kind: kind.into(),
                extra: Map::new(),
            },
        }
    }

    /// `-32700`, kind `rpc.parse_error`.
    pub fn parse_error(message: impl Into<String>) -> Self {
        Self::new(code::PARSE_ERROR, "rpc.parse_error", message)
    }

    /// `-32600`, kind `rpc.invalid_request`.
    pub fn invalid_request(message: impl Into<String>) -> Self {
        Self::new(code::INVALID_REQUEST, "rpc.invalid_request", message)
    }

    /// `-32600`, kind `rpc.request_too_large`: a request line longer
    /// than [`MAX_REQUEST_LINE`](crate::MAX_REQUEST_LINE).
    pub fn request_too_large() -> Self {
        Self::new(
            code::INVALID_REQUEST,
            "rpc.request_too_large",
            format!("a request line is at most {MAX_REQUEST_LINE} bytes"),
        )
    }

    /// `-32601`, kind `rpc.unknown_method`, naming the method.
    pub fn unknown_method(method: &str) -> Self {
        Self::new(
            code::UNKNOWN_METHOD,
            "rpc.unknown_method",
            format!("unknown command `{method}`"),
        )
    }

    /// `-32602`. The dispatcher uses kind `rpc.invalid_params`; a handler
    /// that rejects a well-typed but unacceptable value names its own.
    pub fn invalid_params(kind: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(code::INVALID_PARAMS, kind, message)
    }

    /// `1000`: a bug.
    pub fn internal(kind: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(code::INTERNAL, kind, message)
    }

    /// `1001`: file, document, link or mark not found.
    pub fn not_found(kind: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(code::NOT_FOUND, kind, message)
    }

    /// `1002`: empty history, no match, no selection.
    pub fn nothing_to_do(kind: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(code::NOTHING_TO_DO, kind, message)
    }

    /// `1003`: outside the root, binary file, read-only.
    pub fn not_permitted(kind: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(code::NOT_PERMITTED, kind, message)
    }

    /// `1004`: capability or tool missing.
    pub fn unavailable(kind: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(code::UNAVAILABLE, kind, message)
    }

    /// `1005`: cancelled or timed out.
    pub fn cancelled(kind: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(code::CANCELLED, kind, message)
    }

    /// `1006`: a view command in a session without a client.
    pub fn no_client(kind: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(code::NO_CLIENT, kind, message)
    }

    /// `1007`: a check found problems; `data` lists them.
    pub fn check_failed(kind: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(code::CHECK_FAILED, kind, message)
    }

    /// Adds a field to `data` beside `kind`. The key `kind` itself is
    /// ignored: the kind is fixed by the constructor.
    #[must_use]
    pub fn with_data(mut self, key: impl Into<String>, value: Value) -> Self {
        let key = key.into();
        if key != "kind" {
            self.data.extra.insert(key, value);
        }
        self
    }

    pub fn code(&self) -> i32 {
        self.code
    }

    pub fn kind(&self) -> &str {
        &self.data.kind
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    /// An extra field of `data`, other than `kind`.
    pub fn data(&self, key: &str) -> Option<&Value> {
        self.data.extra.get(key)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "error {} ({}): {}",
            self.code, self.data.kind, self.message
        )
    }
}

impl std::error::Error for Error {}
