//! `codeless-term-fixture`: a fixture for codeless-term's own tests. It
//! calls `lifecycle::enter` and `lifecycle::leave` in the order its
//! arguments name them (`enter`, `leave`), then prints `done` and exits.
//! It accepts `--no-query`, which the harness passes by default, and
//! ignores it.

use std::io::{self, Write};
use std::process::ExitCode;

use codeless_term::lifecycle;

fn main() -> ExitCode {
    for step in std::env::args().skip(1) {
        let result = match step.as_str() {
            "--no-query" => Ok(()),
            "enter" => lifecycle::enter(),
            "leave" => lifecycle::leave(),
            _ => {
                eprintln!("usage: codeless-term-fixture [--no-query] [enter|leave]...");
                return ExitCode::from(2);
            }
        };
        if let Err(error) = result {
            eprintln!("codeless-term-fixture: {step}: {error}");
            return ExitCode::FAILURE;
        }
    }
    let mut stdout = io::stdout().lock();
    match write!(stdout, "done\r\n").and_then(|()| stdout.flush()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}
