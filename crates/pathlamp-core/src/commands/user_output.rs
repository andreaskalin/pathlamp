//! What a user command's job returns once its program has ended:
//! `{exit, stdout, stderr, truncated}`, the streams as the program wrote
//! them, each up to [`STREAM_LIMIT`], and what the output came to as the
//! declaration's `stdout` says: a `status` message, or for `commands`
//! what running its lines came to, `commands: {ran, failed}`.

use std::sync::{Arc, Mutex};

use pathlamp_command::Registry;
use pathlamp_ext::output::{self, Line, Parsed};
use pathlamp_ext::{Declaration, Stdout};
use pathlamp_platform::regular::with_time_of_its_own;
use pathlamp_platform::spawn::Finished;
use serde::Serialize;
use serde_json::Value;

use super::{Patience, with_patience};
use crate::jobs::FollowUp;
use crate::session::between_commands;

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
    /// `stdout = "status"`: the output, trimmed, its first
    /// [`STATUS_LIMIT`](output::STATUS_LIMIT) bytes.
    #[serde(skip_serializing_if = "Option::is_none")]
    status: Option<String>,
}

/// What running a `commands` output came to.
#[derive(Serialize, Default)]
struct Commands {
    /// The lines that ran without an error.
    ran: usize,
    /// The lines that did not run, or ran with an error, in order.
    failed: Vec<Failed>,
}

#[derive(Serialize)]
struct Failed {
    /// The line's number in the output, from 1.
    line: usize,
    /// The line, its first [`STATUS_LIMIT`](output::STATUS_LIMIT) bytes.
    text: String,
    /// Why it did not run, or the error it ran with.
    error: String,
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
    let follow = (interpreter.stdout == Stdout::Commands).then(|| {
        let lines = Arc::clone(&interpreter.lines);
        Box::new(move |registry: &mut Registry, mut result: Value| {
            let lines = std::mem::take(&mut *lines.lock().unwrap_or_else(|e| e.into_inner()));
            result["commands"] =
                serde_json::to_value(run(registry, lines)).expect("commands serialise");
            result
        }) as FollowUp
    });
    (interpreter, follow)
}

/// Dispatches each line in order, as a request is dispatched; a line
/// that is invalid or fails is recorded and the next one runs. The
/// results are dropped. Each runs on what the one before it left, and
/// the first on what ran before the program ended ([`between_commands`]).
fn run(registry: &mut Registry, lines: Vec<Line>) -> Commands {
    with_patience(registry, Patience::Script, |registry| {
        run_lines(registry, lines)
    })
}

fn run_lines(registry: &mut Registry, lines: Vec<Line>) -> Commands {
    let mut commands = Commands::default();
    for line in lines {
        between_commands(registry);
        let outcome = match line.parsed {
            Parsed::Command { method, params } | Parsed::Request { method, params } => {
                with_time_of_its_own(|| registry.dispatch(&method, params))
                    .map(drop)
                    .map_err(|error| error.message().to_owned())
            }
            Parsed::Invalid(why) => Err(why),
        };
        match outcome {
            Ok(()) => commands.ran += 1,
            Err(error) => commands.failed.push(Failed {
                line: line.number,
                text: output::cut(&line.text, output::STATUS_LIMIT).to_owned(),
                error,
            }),
        }
    }
    commands
}

impl Interpreter {
    /// The job's result. A stream that is not UTF-8 has its invalid
    /// bytes replaced.
    pub(super) fn result(self, finished: Finished) -> Value {
        let stdout = String::from_utf8_lossy(&finished.stdout.bytes).into_owned();
        let status = match self.stdout {
            Stdout::Status => Some(output::status(&stdout)),
            Stdout::Commands => {
                *self.lines.lock().unwrap_or_else(|e| e.into_inner()) =
                    output::lines(&stdout, finished.stdout.truncated);
                None
            }
            Stdout::Ignore => None,
        };
        let outcome = Outcome {
            exit: finished.code,
            truncated: finished.stdout.truncated || finished.stderr.truncated,
            stdout,
            stderr: String::from_utf8_lossy(&finished.stderr.bytes).into_owned(),
            status,
        };
        serde_json::to_value(outcome).expect("an outcome serialises")
    }
}

#[cfg(test)]
mod tests {
    use pathlamp_ext::{Mode, parse};
    use pathlamp_platform::spawn::Captured;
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
