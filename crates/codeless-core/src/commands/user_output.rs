//! What a user command's job returns once its program has ended:
//! `{exit, stdout, stderr, truncated}`, the streams as the program wrote
//! them, each up to [`STREAM_LIMIT`].

use codeless_platform::spawn::Finished;
use serde::Serialize;
use serde_json::Value;

/// The most bytes kept of each of the program's streams.
pub(super) const STREAM_LIMIT: usize = 1 << 20;

#[derive(Serialize)]
struct Outcome {
    /// The exit code; `null` when a signal ended the program.
    exit: Option<i32>,
    stdout: String,
    stderr: String,
    /// Either stream was longer than [`STREAM_LIMIT`] and was cut.
    truncated: bool,
}

/// The job's result. A stream that is not UTF-8 has its invalid bytes
/// replaced.
pub(super) fn result(finished: Finished) -> Value {
    let outcome = Outcome {
        exit: finished.code,
        truncated: finished.stdout.truncated || finished.stderr.truncated,
        stdout: String::from_utf8_lossy(&finished.stdout.bytes).into_owned(),
        stderr: String::from_utf8_lossy(&finished.stderr.bytes).into_owned(),
    };
    serde_json::to_value(outcome).expect("an outcome serialises")
}
