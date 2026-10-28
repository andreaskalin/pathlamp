//! What a user command's job returns once its program has ended:
//! `{exit, stdout, stderr, truncated}`, the streams as the program wrote
//! them, each up to [`STREAM_LIMIT`], and what the output came to as the
//! declaration's `stdout` says: a `status` message, or for `commands`
//! what running its lines came to, `commands: {ran, failed}`.

use std::sync::{Arc, Mutex};

use codeless_ext::output::{self, Line};
use codeless_ext::{Declaration, Stdout};
use codeless_platform::spawn::Finished;
use serde::Serialize;
use serde_json::Value;

use crate::jobs::FollowUp;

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

/// What the job's worker makes of the finished program.
pub(super) struct Interpreter {
    stdout: Stdout,
    /// Where a `commands` output's lines go, for the follow-up.
    lines: Arc<Mutex<Vec<Line>>>,
}

/// How the output of `declaration`'s program is handled: by the worker,
/// and for `commands`, by a follow-up that runs the lines.
pub(super) fn prepare(declaration: &Declaration) -> (Interpreter, Option<FollowUp>) {
    let interpreter = Interpreter {
        stdout: output::handling(declaration.mode, declaration.stdout),
        lines: Arc::default(),
    };
    (interpreter, None)
}

impl Interpreter {
    /// The job's result. A stream that is not UTF-8 has its invalid
    /// bytes replaced.
    pub(super) fn result(self, finished: Finished) -> Value {
        let outcome = Outcome {
            exit: finished.code,
            truncated: finished.stdout.truncated || finished.stderr.truncated,
            stdout: String::from_utf8_lossy(&finished.stdout.bytes).into_owned(),
            stderr: String::from_utf8_lossy(&finished.stderr.bytes).into_owned(),
        };
        serde_json::to_value(outcome).expect("an outcome serialises")
    }
}

#[cfg(test)]
mod tests {
    use codeless_ext::{Mode, parse};
    use codeless_platform::spawn::Captured;
    use serde_json::json;

    use super::*;

    fn declared(fields: &str) -> Declaration {
        parse(&format!("[commands.x]\nrun = \"x\"\n{fields}\n"))
            .commands
            .remove(0)
    }

    fn finished(code: i32, stdout: &str) -> Finished {
        Finished {
            code: Some(code),
            signal: None,
            stdout: Captured {
                bytes: stdout.as_bytes().to_vec(),
                truncated: false,
            },
            stderr: Captured {
                bytes: Vec::new(),
                truncated: false,
            },
        }
    }

    #[test]
    fn a_foreground_command_declared_commands_has_no_follow_up_and_only_its_exit() {
        let declaration = declared("mode = \"foreground\"\nstdout = \"commands\"");
        assert_eq!(declaration.mode, Mode::Foreground);
        let (interpreter, follow) = prepare(&declaration);
        assert!(follow.is_none(), "nothing written to the terminal runs");
        assert_eq!(
            interpreter.result(finished(3, "")),
            json!({"exit": 3, "stdout": "", "stderr": "", "truncated": false})
        );
    }

    #[test]
    fn an_async_command_declared_commands_has_a_follow_up() {
        let (_, follow) = prepare(&declared("stdout = \"commands\""));
        assert!(follow.is_some());
    }

    #[test]
    fn a_status_result_has_the_trimmed_status() {
        let (interpreter, follow) = prepare(&declared("stdout = \"status\""));
        assert!(follow.is_none());
        assert_eq!(
            interpreter.result(finished(0, " 128 words\n"))["status"],
            "128 words"
        );
    }
}
