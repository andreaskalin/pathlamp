//! `pathlamp ctl`: one command (or one `--batch`, or one `--stream`) in a
//! running session, through its control socket.
//!
//! The session is found as `docs/command-api.md` says: `--socket`, then
//! `--session`, then `$PATHLAMP_SOCKET`, then the only session running.
//! Apart from `--stream` the client sends its request, reads the
//! response and exits at once. `session.list` is answered here, from the
//! runtime directory, not by the session.

use std::io;
use std::path::PathBuf;

use pathlamp_core::jobs::handle_job;
use pathlamp_core::wire::encode;
use pathlamp_platform::dirs;
use pathlamp_rpc::client::{self, Client, Selection};
use pathlamp_text::sanitise;
use serde_json::{Value, json};

use crate::{raw_text, request, usage_for, write_text};

pub const HELP: &str = "\
Finding the session, first that applies:
  1. --socket PATH
  2. --session NAME, at <runtime dir>/pathlamp/NAME.sock
  3. the PATHLAMP_SOCKET environment variable
  4. the only running session

Output is as for `pathlamp run`. With --wait, a result that is a job
handle ({\"job\":\"j12\",\"state\":\"running\"}) is followed by job.wait on the
same connection, and the job's result or error is printed instead. With
--stream, the connection stays open after the response and each line the
session sends (events) is printed as it arrives, until the session closes
it.

Exit status:
  0  success
  1  the command returned an error (the error object goes to stderr as JSON)
  2  usage error
  3  no session found, or it cannot be connected to";

#[derive(clap::Args)]
pub struct CtlArgs {
    /// The session's socket.
    #[arg(long, value_name = "PATH", conflicts_with = "session")]
    socket: Option<PathBuf>,
    /// The session's name, as given to `serve --session`.
    #[arg(long, value_name = "NAME")]
    session: Option<String>,
    /// Print a string result unquoted, an array of strings one per line.
    #[arg(long)]
    raw: bool,
    /// The whole parameter object, instead of KEY=VALUE pairs.
    #[arg(long, value_name = "JSON")]
    json: Option<String>,
    /// Read JSON-RPC 2.0 requests from stdin, one per line, and print one
    /// response per line.
    #[arg(long, conflicts_with = "stream")]
    batch: bool,
    /// Stay connected after the response, printing what the session sends.
    #[arg(long)]
    stream: bool,
    /// When the result is a job handle, wait for the job and print its
    /// result instead.
    #[arg(long, conflicts_with = "batch")]
    wait: bool,
    /// The command: namespace.verb.
    pub command: Option<String>,
    /// Parameters. VALUE is JSON when it is valid JSON, otherwise a
    /// string: count=3 is a number, path=a.md a string.
    #[arg(value_name = "KEY=VALUE")]
    params: Vec<String>,
}

/// Exit status when no session is found or it cannot be reached.
const NO_SESSION: i32 = 3;

pub fn run(args: CtlArgs) -> io::Result<i32> {
    if args.batch {
        if args.command.is_some() || args.json.is_some() || args.raw {
            return usage("--batch takes no command, parameters, --json or --raw");
        }
    } else if args.command.is_none() {
        return usage("a command is required, or --batch");
    }
    let request = match &args.command {
        Some(command) => match request::parse(command, args.json.as_deref(), &args.params) {
            Ok(request) => Some(request),
            Err(message) => return usage(&message),
        },
        None => None,
    };
    let dir = match dirs::runtime_dir() {
        Ok(dir) => dir,
        Err(error) => return no_session(&format!("no runtime directory: {error}")),
    };
    if let Some((method, _)) = &request
        && method == "session.list"
        && !args.stream
    {
        return print_result(&client::session_list_result(&dir), args.raw);
    }
    let selection = Selection {
        socket: args.socket,
        session: args.session,
        env_socket: std::env::var_os("PATHLAMP_SOCKET")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from),
    };
    let path = match client::discover(&dir, &selection) {
        Ok(path) => path,
        Err(error) => return no_session(&error.to_string()),
    };
    let mut client = match Client::connect(&path) {
        Ok(client) => client,
        Err(error) => {
            return no_session(&format!(
                "no session found: cannot connect to {}: {error}",
                path.display()
            ));
        }
    };
    match request {
        None => {
            client.batch(io::stdin().lock(), |line| {
                write_text(&mut io::stdout(), &(clean(line) + "\n"))
            })?;
            Ok(0)
        }
        Some((method, params)) => {
            let mut outcome = client.call(&method, params)?;
            if args.wait
                && let Ok(result) = &outcome
                && let Some(job) = handle_job(result)
            {
                outcome = client.call("job.wait", json!({ "job": job }))?;
            }
            let status = match outcome {
                Ok(result) => print_result(&result, args.raw)?,
                Err(error) => {
                    write_text(&mut io::stderr(), &(encode(&error) + "\n"))?;
                    1
                }
            };
            if args.stream && status == 0 {
                stream(&mut client)?;
            }
            Ok(status)
        }
    }
}

/// Prints every line the session sends until it closes the connection.
fn stream(client: &mut Client) -> io::Result<()> {
    let mut stdout = io::stdout().lock();
    while let Some(line) = client.read_line()? {
        write_text(&mut stdout, &(clean(&line) + "\n"))?;
    }
    Ok(())
}

fn print_result(result: &Value, raw: bool) -> io::Result<i32> {
    let text = match raw.then(|| raw_text(result)).flatten() {
        Some(text) => text,
        None => encode(result) + "\n",
    };
    write_text(&mut io::stdout(), &text)?;
    Ok(0)
}

/// A line from the session, as safe to print as the output of `run`:
/// JSON is re-encoded (which escapes C1 and bidi controls), anything
/// else is sanitised.
fn clean(line: &str) -> String {
    match serde_json::from_str::<Value>(line) {
        Ok(value) => encode(&value),
        Err(_) => sanitise(line).into_owned(),
    }
}

fn usage(message: &str) -> io::Result<i32> {
    usage_for("ctl", message)
}

fn no_session(message: &str) -> io::Result<i32> {
    write_text(
        &mut io::stderr(),
        &sanitise(&format!("pathlamp ctl: {message}\n")),
    )?;
    Ok(NO_SESSION)
}
