//! `user.<name>`: the external programs declared in configuration
//! (`[commands.<name>]`, read from every layer by `codeless-ext`), one
//! command each. Every invocation is a job: the program is found and
//! started on the main thread, so a program that is not there is error
//! 1004 at once, and a worker waits for it. What it is given is
//! [`user_context`](super::user_context)'s, what it gives back
//! [`user_output`](super::user_output)'s.
//!
//! The set is replaced wholesale at start-up and on `config.reload`, and
//! the discovery document is built again each time.

use std::collections::BTreeMap;
use std::io;
use std::time::{Duration, Instant};

use codeless_command::{CommandSpec, Context, Error, Layer, RegisterError, Registry, Stability};
use codeless_ext::{Declaration, Mode, merge, parse, parse_duration};
use codeless_platform::spawn::{self, Output, RunSpec};
use schemars::JsonSchema;
use serde::Deserialize;

use super::fs::home_dir;
use super::{refresh_discovery, user_context, user_output};
use crate::config_files::{ConfigIssue, ConfigLoad};
use crate::jobs::{Handle, Jobs, number};

/// How long a worker waits for its program before it looks at the
/// cancellation flag and the clock again.
const SLICE: Duration = Duration::from_millis(50);

/// How long a program has to end after it is asked to, before it is
/// made to.
const KILL_GRACE: Duration = Duration::from_millis(500);

/// The declarations in effect, by command name (`user.<name>`).
#[derive(Default)]
pub(crate) struct UserCommands {
    declarations: BTreeMap<String, Declaration>,
}

#[derive(Deserialize, JsonSchema)]
struct NoParams {}

/// How the client gives the terminal to a `foreground` program and
/// takes it back: given the program's run, it releases the terminal,
/// calls the run, which returns once the program has ended, and takes
/// the terminal over again with a full redraw. An error is the
/// release's or the take-over's.
pub type Handover = Box<dyn FnMut(&mut dyn FnMut()) -> io::Result<()> + Send>;

/// The slot for the client's [`Handover`]. The core has no terminal:
/// the viewer installs one; with none (a headless session,
/// `codeless run`) a `foreground` program simply inherits codeless's
/// standard streams.
#[derive(Default)]
pub struct Handoff(Option<Handover>);

impl Handoff {
    /// Makes `handover` the one a `foreground` program runs through,
    /// replacing any before; `None` removes it.
    pub fn install(&mut self, handover: Option<Handover>) {
        self.0 = handover;
    }
}

pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.insert_state(UserCommands::default())?;
    registry.insert_state(Handoff::default())
}

/// Registers the user commands the configuration declares, at start-up;
/// their problems join the configuration's issues.
pub(crate) fn apply(registry: &mut Registry) {
    let declared = declared(
        registry
            .state_mut::<ConfigLoad>()
            .expect("the configuration slot is inserted at registration"),
    );
    install(registry, declared);
}

/// `config.reload`: replaces the user commands with those the files,
/// read again, declare.
pub(super) fn reload(ctx: &mut Context<'_, ConfigLoad>) {
    let declared = declared(ctx.state_mut());
    install(ctx.registry_mut(), declared);
}

/// The declarations of every file `config` read, the later layer
/// replacing by name; their problems are added to its issues.
fn declared(config: &mut ConfigLoad) -> Vec<Declaration> {
    let mut layers = Vec::new();
    for file in &config.files {
        let parsed = parse(&file.text);
        config
            .issues
            .extend(parsed.issues.into_iter().map(|issue| ConfigIssue {
                file: file.path.clone(),
                line: Some(issue.line),
                message: issue.message,
            }));
        layers.push(parsed.commands);
    }
    merge(layers)
}

/// Makes `declarations` the user commands: the ones registered before
/// are removed, these registered, and the discovery document rebuilt.
fn install(registry: &mut Registry, declarations: Vec<Declaration>) {
    let before: Vec<String> = slot(registry).declarations.keys().cloned().collect();
    for name in &before {
        registry.unregister(name);
    }
    let mut installed = BTreeMap::new();
    for declaration in declarations {
        let name = declaration.command();
        let spec = CommandSpec::new(
            name.clone(),
            Layer::Session,
            Stability::Unstable,
            declaration.description(),
        );
        let command = name.clone();
        let registered = registry.register_with_context(
            spec,
            move |ctx: &mut Context<'_, UserCommands>, _: NoParams| invoke(ctx, &command),
        );
        // The declaration's name passed the registry's rule at load, and
        // `user.*` is reserved for these commands: neither refusal can
        // happen, and a command that is not registered is not kept.
        if registered.is_ok() {
            installed.insert(name, declaration);
        }
    }
    slot(registry).declarations = installed;
    refresh_discovery(registry);
}

fn slot(registry: &mut Registry) -> &mut UserCommands {
    registry
        .state_mut::<UserCommands>()
        .expect("the user commands slot is inserted at registration")
}

/// Runs the user command `name` as its mode says.
fn invoke(ctx: &mut Context<'_, UserCommands>, name: &str) -> Result<Handle, Error> {
    let declaration = ctx
        .state_mut()
        .declarations
        .get(name)
        .cloned()
        .ok_or_else(|| Error::unknown_method(name))?;
    match declaration.mode {
        Mode::Async | Mode::Filter => start(ctx, &declaration),
        Mode::Foreground => Err(Error::unavailable(
            "user.mode_unsupported",
            format!(
                "`{name}`: mode `{}` is not supported yet",
                declaration.mode.name()
            ),
        )),
    }
}

/// Finds and starts the program, and hands the wait for it to a job.
fn start(ctx: &mut Context<'_, UserCommands>, declaration: &Declaration) -> Result<Handle, Error> {
    let name = declaration.command();
    let argv = declaration.argv();
    let (program, args) = argv
        .split_first()
        .ok_or_else(|| missing(&name, "", "there is no program".to_owned()))?;
    let path = std::env::var_os("PATH");
    let resolved =
        spawn::resolve(program, home_dir().as_deref(), path.as_deref()).ok_or_else(|| {
            missing(
                &name,
                program,
                format!("`{name}`: no program `{program}` (a bare name is looked up on PATH)"),
            )
        })?;
    let prepared = user_context::prepare(ctx, declaration.stdin);
    let running = spawn::run(RunSpec {
        program: resolved,
        args: args.to_vec(),
        env: prepared.env,
        stdin: prepared.stdin,
        stdout: Output::Capture,
        stderr: Output::Capture,
        limit: user_output::STREAM_LIMIT,
        own_group: true,
    })
    .map_err(|error| missing(&name, program, format!("`{name}`: {error}")))?;
    let timeout = declaration
        .timeout
        .as_deref()
        .map(|written| {
            parse_duration(written)
                .map(|limit| (written.to_owned(), limit))
                .map_err(|error| Error::internal("user.bad_timeout", error.to_string()))
        })
        .transpose()?;
    let jobs = ctx
        .other_state::<Jobs>()
        .ok_or_else(|| Error::internal("rpc.missing_state", "the jobs slot is missing"))?;
    let command = name.clone();
    let (output, follow) = user_output::prepare(declaration);
    let handle = jobs.spawn(
        &name,
        Box::new(move |worker| {
            let deadline = timeout.as_ref().map(|(_, limit)| Instant::now() + *limit);
            let mut running = running;
            let wait_failed = |error: std::io::Error| {
                Error::internal(
                    "user.wait_failed",
                    format!("waiting for the program: {error}"),
                )
            };
            loop {
                // The program is ended with everything it started when the
                // job is cancelled or its time is up; a slice at a time, so
                // that neither waits for the program.
                let overdue = deadline.is_some_and(|d| Instant::now() >= d);
                if worker.is_cancelled() || overdue {
                    running.kill_group(KILL_GRACE).map_err(wait_failed)?;
                    return Err(match timeout {
                        Some((written, _)) if overdue => Error::cancelled(
                            "user.timeout",
                            format!("`{command}` did not finish within its timeout of {written}"),
                        )
                        .with_data("timeout", written.into()),
                        _ => {
                            Error::cancelled("job.cancelled", format!("`{command}` was cancelled"))
                        }
                    });
                }
                if running.wait_timeout(SLICE).map_err(wait_failed)? {
                    break;
                }
            }
            let finished = running.wait().map_err(wait_failed)?;
            Ok(output.result(finished))
        }),
    );
    if let (Some(follow), Some(number)) = (follow, number(&handle.job)) {
        jobs.after(number, follow);
    }
    Ok(handle)
}

/// Error 1004, `user.program_missing`.
fn missing(name: &str, program: &str, message: String) -> Error {
    Error::unavailable("user.program_missing", message)
        .with_data("command", name.into())
        .with_data("program", program.into())
}
