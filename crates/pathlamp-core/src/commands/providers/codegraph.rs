//! The provider `codegraph`: a `.codegraph/` directory in the project
//! root and a `codegraph` program on `PATH` (P82). It answers the
//! definitions of an identifier by running `codegraph query NAME --json
//! --path ROOT --limit 200`, and its callers and callees by `codegraph
//! callers NAME ...` and `codegraph callees NAME ...` with the same
//! options, and after a list of callers or callees `codegraph status
//! --json ROOT` for the time of the last scan (staleness), and only
//! those: the program is never given a
//! name that is not an identifier, never looked for anywhere but the
//! absolute directories of `PATH`, never run with the session's
//! environment, and never left running past its time. The index is
//! codegraph's own: pathlamp opens nothing in `.codegraph/`, writes
//! nothing there and starts no scan.
//!
//! A run takes longer than a frame, so the provider answers
//! [`Answer::Later`]: in a session with a main loop it is a job, with no
//! loop it runs in the calling thread. Whatever goes wrong (the program
//! is gone, fails, runs too long or prints what is not a list of nodes)
//! is no answer, with the reason for `failed`.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use pathlamp_ext::context::{Facts, environment};
use pathlamp_index::codegraph::{
    Direction, calls_args, parse_calls, parse_query, parse_status, query_args, status_args,
};
use pathlamp_index::{Answer, Hint, Provider, Query, Tier};
use pathlamp_platform::clipboard::{Os, current_os};
use pathlamp_platform::spawn::{self, Input, Output, RunSpec};

use super::super::user::{Waited, wait_for};

/// The program's name, looked up on `PATH`.
const PROGRAM: &str = "codegraph";

/// How long one run has. A session may be given another limit
/// ([`crate::Session::set_codegraph_limit`]).
const TIMEOUT: Duration = Duration::from_secs(5);

/// The most output kept of the program's standard output: a longer one
/// is no answer.
const OUTPUT_LIMIT: usize = 1 << 20;

/// The provider of the canonical `root`, if it has a `.codegraph/`
/// directory of its own (not a link to anywhere else) and the program
/// is found on `PATH`; never on Windows ([`program_on`]).
pub(super) fn of(root: &Path, limit: Option<Duration>) -> Option<Arc<dyn Provider>> {
    let index = std::fs::symlink_metadata(root.join(".codegraph")).ok()?;
    if !index.is_dir() {
        return None;
    }
    let path = std::env::var_os("PATH");
    let program = program_on(current_os(), path.as_deref())?;
    Some(Arc::new(Codegraph {
        root: root.to_owned(),
        program,
        limit: limit.unwrap_or(TIMEOUT),
    }))
}

/// The program in the directories of `path`, on `os`. None on Windows:
/// npm installs a `codegraph.cmd` there, which starts `node` by its name,
/// and `cmd` looks for that in the working directory first, where a
/// project may have put its own.
fn program_on(os: Os, path: Option<&OsStr>) -> Option<PathBuf> {
    if os == Os::Windows {
        return None;
    }
    spawn::resolve(PROGRAM, None, path)
}

struct Codegraph {
    root: PathBuf,
    program: PathBuf,
    /// How long each run has.
    limit: Duration,
}

impl Provider for Codegraph {
    fn name(&self) -> &'static str {
        "codegraph"
    }

    fn tier(&self) -> Tier {
        Tier::External
    }

    fn answer(&self, query: &Query) -> Answer {
        match query {
            Query::Definitions(name) | Query::Callers(name) | Query::Callees(name)
                if self.args(query, name).is_some() =>
            {
                Answer::Later
            }
            _ => Answer::None,
        }
    }

    fn later(&self, query: &Query) -> Result<Vec<Hint>, String> {
        self.later_counted(query).map(|(hints, _)| hints)
    }

    fn later_counted(&self, query: &Query) -> Result<(Vec<Hint>, usize), String> {
        let (Query::Definitions(name) | Query::Callers(name) | Query::Callees(name)) = query else {
            return Ok((Vec::new(), 0));
        };
        let args = self
            .args(query, name)
            .ok_or_else(|| "the name is not an identifier".to_owned())?;
        let text = self.run(args)?;
        let direction = match query {
            Query::Callers(_) => Direction::Callers,
            Query::Callees(_) => Direction::Callees,
            _ => {
                // The query is fuzzy: only the nodes of the name asked
                // for are definitions of it.
                let hints = parse_query(&text)?;
                let named = hints.into_iter().filter(|hint| hint.name == *name);
                return Ok((named.collect(), 0));
            }
        };
        let mut listed = parse_calls(direction, &text)?;
        // A caller or callee has no time of its own: the index's last
        // scan is the next best. A status that fails or has no time
        // leaves the entries with none; it is no reason to fail.
        if !listed.hints.is_empty() {
            let indexed_at = self
                .root
                .to_str()
                .and_then(|root| self.run(status_args(root)).ok())
                .and_then(|text| parse_status(&text).ok());
            for hint in &mut listed.hints {
                hint.indexed_at = hint.indexed_at.or(indexed_at);
            }
        }
        Ok((listed.hints, listed.unlisted))
    }
}

impl Codegraph {
    /// What the program prints to standard output when run with `args`,
    /// within the time and output limits.
    fn run(&self, args: Vec<String>) -> Result<String, String> {
        let mut running = spawn::run(RunSpec {
            program: self.program.clone(),
            args: args.into_iter().map(OsString::from).collect(),
            env: child_environment(),
            stdin: Input::Closed,
            stdout: Output::Capture,
            stderr: Output::Capture,
            limit: OUTPUT_LIMIT,
            own_group: true,
        })
        .map_err(|error| format!("could not start: {error}"))?;
        match wait_for(&mut running, Some(Instant::now() + self.limit), || false)
            .map_err(|error| format!("waiting for the program: {error}"))?
        {
            Waited::Ended => {}
            Waited::Overdue | Waited::Cancelled => {
                return Err(format!("timed out after {} s", self.limit.as_secs()));
            }
        }
        let finished = running
            .wait()
            .map_err(|error| format!("waiting for the program: {error}"))?;
        match (finished.code, finished.signal) {
            (Some(0), _) => {}
            (Some(code), _) => return Err(format!("exited with status {code}")),
            (None, Some(signal)) => return Err(format!("ended by signal {signal}")),
            (None, None) => return Err("ended without a status".to_owned()),
        }
        if finished.stdout.truncated {
            return Err("printed more than 1 MiB".to_owned());
        }
        String::from_utf8(finished.stdout.bytes).map_err(|_| "the output is not UTF-8".to_owned())
    }

    /// The arguments that ask for `query` about `name`, when it is an
    /// identifier.
    fn args(&self, query: &Query, name: &str) -> Option<Vec<String>> {
        let root = self.root.to_str()?;
        match query {
            Query::Callers(_) => calls_args(Direction::Callers, name, root),
            Query::Callees(_) => calls_args(Direction::Callees, name, root),
            _ => query_args(name, root),
        }
    }
}

/// The program's environment changes: every context variable of a user
/// command removed, so it never sees the session's socket or position,
/// and `DO_NOT_TRACK` set, so that reading a file here never makes it
/// send usage data the reader did not ask for.
fn child_environment() -> Vec<(OsString, Option<OsString>)> {
    let mut env: Vec<(OsString, Option<OsString>)> = environment(&Facts::default())
        .into_iter()
        .map(|(name, value)| (OsString::from(name), value.map(OsString::from)))
        .collect();
    env.push((OsString::from("DO_NOT_TRACK"), Some(OsString::from("1"))));
    env
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn on_windows_the_program_is_not_used_even_when_it_is_there() {
        let temp = tempfile::tempdir().unwrap();
        // A name for each system the test may run on: a copy of this
        // test's own executable, which is never started.
        let exe = std::env::current_exe().unwrap();
        for name in [PROGRAM, "codegraph.exe"] {
            std::fs::copy(&exe, temp.path().join(name)).unwrap();
        }
        let path = Some(temp.path().as_os_str());
        assert!(program_on(Os::Unix, path).is_some());
        assert_eq!(program_on(Os::Windows, path), None);
    }
}
