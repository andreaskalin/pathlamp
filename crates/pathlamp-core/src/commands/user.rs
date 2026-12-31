//! `user.<name>`: the external programs declared in configuration
//! (`[commands.<name>]`, read from every layer by `pathlamp-ext`), one
//! command each. Every invocation is a job: the program is found and
//! started on the main thread, so a program that is not there is error
//! 1004 at once, and a worker waits for it; a `foreground` program is
//! waited for on the main thread, through the client's [`Handoff`], and
//! its job has finished when the command returns. What it is given is
//! [`user_context`](super::user_context)'s, what it gives back
//! [`user_output`](super::user_output)'s.
//!
//! The set is replaced wholesale at start-up and on `config.reload`, and
//! the discovery document is built again each time.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::ffi::OsString;
use std::io;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use pathlamp_command::{
    CommandSpec, Context, Error, Layer, NoParams, RegisterError, Registry, Stability,
};
use pathlamp_ext::send::{Call, Input as CallInput};
use pathlamp_ext::{Declaration, Declarations, Mode, Stdin, Stdout, merge, parse, parse_duration};
use pathlamp_platform::signals;
use pathlamp_platform::spawn::{self, Finished, Input, Output, RunSpec, Running};
use serde_json::Value;

use super::fs::home_dir;
use super::user_context::Opened;
use super::{Register, editor, open_with, refresh_discovery, send, user_context, user_output};
use crate::config_files::{ConfigIssue, ConfigLoad};
use crate::jobs::{Handle, Jobs, StepFollowUp, Worker, number};

/// How long a worker waits for its program before it looks at the
/// cancellation flag and the clock again.
const SLICE: Duration = Duration::from_millis(50);

/// How long a program has to end after it is asked to, before it is
/// made to.
const KILL_GRACE: Duration = Duration::from_millis(500);

/// How long the calls of one send have together, from the first one's
/// start to the last one's end.
const SEND_TIMEOUT: Duration = Duration::from_secs(10);

/// How long the call that cleans up after a send has, from its own start:
/// the send may have been stopped because its ten seconds were over.
const CLEANUP_TIMEOUT: Duration = Duration::from_secs(2);

/// The declarations in effect, by command name (`user.<name>`).
#[derive(Default)]
pub(crate) struct UserCommands {
    declarations: BTreeMap<String, Declaration>,
}

/// How the client gives the terminal to a `foreground` program and
/// takes it back: given the program's run, it releases the terminal,
/// calls the run, which returns once the program has ended, and takes
/// the terminal over again with a full redraw. An error is the
/// release's or the take-over's.
pub type Handover = Box<dyn FnMut(&mut dyn FnMut()) -> io::Result<()> + Send>;

/// The slot for the client's [`Handover`]. The core has no terminal:
/// the viewer installs one; with none (a headless session,
/// `pathlamp run`) a `foreground` program simply inherits pathlamp's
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

/// The commands pathlamp ships in the `user` namespace, each with the
/// function that registers it. A declaration of the same name replaces
/// one, for as long as it is declared.
const SHIPPED: &[(&str, Register)] = &[
    ("user.changes", super::changes::register),
    ("user.follow", super::follow::register),
    ("user.open_editor", editor::register),
    ("user.open_with", open_with::register),
    ("user.send", send::register_send),
    ("user.send_kitty", send::register_kitty),
    ("user.send_pane", send::register_pane),
    ("user.send_panes", send::register_panes),
    ("user.send_tmux", send::register_tmux),
    ("user.send_wezterm", send::register_wezterm),
    ("user.send_zellij", send::register_zellij),
];

pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.insert_state(UserCommands::default())?;
    registry.insert_state(Handoff::default())?;
    for (_, register) in SHIPPED {
        register(registry)?;
    }
    Ok(())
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
    send::apply(registry);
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
    declared_by(config, parse, |name| format!("commands.{name}"))
}

/// The declarations of every file `config` read, as `parse` reads them
/// (`label` writes a declaration's name as the file does), the later
/// layer replacing by name. Their problems are added to the issues of
/// `config`, and so is a warning for each declaration in effect whose
/// program is not there; it is kept all the same, for the program is
/// looked up each time it runs.
pub(super) fn declared_by(
    config: &mut ConfigLoad,
    parse: fn(&str) -> Declarations,
    label: fn(&str) -> String,
) -> Vec<Declaration> {
    let mut layers = Vec::new();
    let mut parsed_files = Vec::new();
    for file in &config.files {
        let parsed = parse(&file.text);
        config
            .issues
            .extend(parsed.issues.iter().map(|issue| ConfigIssue {
                file: file.path.clone(),
                line: Some(issue.line),
                message: issue.message.clone(),
            }));
        layers.push(parsed.commands.clone());
        parsed_files.push((file.path.clone(), parsed));
    }
    let merged = merge(layers);
    for declaration in &merged {
        if found(declaration).is_some() {
            continue;
        }
        let Some((path, parsed)) = parsed_files
            .iter()
            .rev()
            .find(|(_, parsed)| parsed.commands.contains(declaration))
        else {
            continue;
        };
        config.issues.push(ConfigIssue {
            file: path.clone(),
            line: parsed.lines.get(&declaration.name).copied(),
            message: format!(
                "warning: `{}`: no program `{}` (a bare name is looked up on PATH); it is \
                 kept, and looked up each time it runs",
                label(&declaration.name),
                written_program(declaration),
            ),
        });
    }
    merged
}

/// Makes `declarations` the user commands: the ones registered before
/// are removed, a shipped command a declaration names gives way to it,
/// these are registered, a shipped command no declaration names is
/// registered again if it is not, and the discovery document is
/// rebuilt.
fn install(registry: &mut Registry, declarations: Vec<Declaration>) {
    let before: Vec<String> = slot(registry).declarations.keys().cloned().collect();
    for name in &before {
        registry.unregister(name);
    }
    let claimed: BTreeSet<String> = declarations.iter().map(Declaration::command).collect();
    for (name, _) in SHIPPED {
        if claimed.contains(*name) {
            registry.unregister(name);
        }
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
        // `user.*` holds only these commands and the shipped ones, whose
        // claimed names were unregistered above: neither refusal can
        // happen, and a command that is not registered is not kept.
        if registered.is_ok() {
            installed.insert(name, declaration);
        }
    }
    slot(registry).declarations = installed;
    for (name, register) in SHIPPED {
        if !claimed.contains(*name) && registry.command(name).is_none() {
            register(registry).expect("a shipped user command registers");
        }
    }
    refresh_discovery(registry);
}

/// Whether a declaration `[commands.<name>]` is what `user.<name>` is.
pub(super) fn is_declared(registry: &Registry, name: &str) -> bool {
    registry
        .state::<UserCommands>()
        .is_some_and(|slot| slot.declarations.contains_key(name))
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
    run_declaration(ctx.registry_mut(), &declaration, name, None, |_, follow| {
        follow
    })
}

/// Runs `declaration` as its mode says, as a job of `command` (its
/// `user.<name>`, or a hook's `hook:<event>`), for the document that was
/// `opened`, if it is for one. A `commands` output's
/// follow-up is given to `wrap`, with the job's number, and what it
/// returns is left to run; a `foreground` program has none.
pub(super) fn run_declaration(
    registry: &mut Registry,
    declaration: &Declaration,
    command: &str,
    opened: Option<Opened>,
    wrap: impl FnOnce(u64, StepFollowUp) -> StepFollowUp,
) -> Result<Handle, Error> {
    let declared = Run {
        opened,
        ..Run::of(declaration)
    };
    run(registry, &declared, command, wrap)
}

/// Runs the program `argv[0]`, found as a declared `run`'s first word
/// is, with the arguments `argv[1..]` each passed as it is, in `mode`,
/// as a job of `command`: a call a command composes, such as the
/// editor's. Its output goes nowhere, unless it has the terminal
/// (`foreground`), so that it may outlive pathlamp, and it has no timeout.
pub(super) fn run_composed(
    registry: &mut Registry,
    argv: Vec<String>,
    mode: Mode,
    stdin: Option<Stdin>,
    command: &str,
) -> Result<Handle, Error> {
    let composed = Run {
        argv,
        mode,
        stdin,
        stdout: Stdout::Ignore,
        timeout: None,
        captured: false,
        opened: None,
    };
    run(registry, &composed, command, |_, follow| follow)
}

/// Runs the program `argv[0]` with the arguments `argv[1..]`, each passed
/// as it is, with the mode, input, output handling and timeout of `rule`,
/// as a job of `command`: a call a command composes that a declaration
/// still governs, such as an open-with rule. The output of an `async` one
/// that nothing is done with goes nowhere, as for [`run_composed`].
pub(super) fn run_rule(
    registry: &mut Registry,
    argv: Vec<String>,
    rule: &Declaration,
    command: &str,
) -> Result<Handle, Error> {
    let composed = Run {
        argv,
        captured: rule.mode != Mode::Async || rule.stdout != Stdout::Ignore,
        ..Run::of(rule)
    };
    run(registry, &composed, command, |_, follow| follow)
}

/// What a run uses: the program and its arguments, and the fields of a
/// declaration that say how it runs.
struct Run {
    argv: Vec<String>,
    mode: Mode,
    stdin: Option<Stdin>,
    stdout: Stdout,
    /// As written.
    timeout: Option<String>,
    /// Whether the result has what a program that is not `foreground`
    /// writes. That takes a pipe, and a program that writes to one after
    /// pathlamp has ended is ended by it (`SIGPIPE`).
    captured: bool,
    /// The document that it is run for, when that is not the current one as
    /// a matter of course.
    opened: Option<Opened>,
}

impl Run {
    fn of(declaration: &Declaration) -> Run {
        Run {
            argv: declaration.argv(),
            mode: declaration.mode,
            stdin: declaration.stdin,
            stdout: declaration.stdout,
            timeout: declaration.timeout.clone(),
            captured: true,
            opened: None,
        }
    }

    /// How the program's output is handled, as for a declaration with
    /// this run's mode and `stdout`.
    fn output(&self) -> (user_output::Interpreter, Option<StepFollowUp>) {
        user_output::prepare(&Declaration {
            name: String::new(),
            run: String::new(),
            mode: self.mode,
            stdin: self.stdin,
            stdout: self.stdout,
            timeout: self.timeout.clone(),
        })
    }

    /// How the output of a program that is run `async` with `stdout`
    /// ignored is made into a result: `exit`, `stdout`, `stderr` and
    /// `truncated`.
    fn output_only() -> user_output::Interpreter {
        Run {
            argv: Vec::new(),
            mode: Mode::Async,
            stdin: None,
            stdout: Stdout::Ignore,
            timeout: None,
            captured: true,
            opened: None,
        }
        .output()
        .0
    }

    /// The program as written, for an error.
    fn written_program(&self) -> String {
        self.argv.first().cloned().unwrap_or_default()
    }
}

fn run(
    registry: &mut Registry,
    run: &Run,
    command: &str,
    wrap: impl FnOnce(u64, StepFollowUp) -> StepFollowUp,
) -> Result<Handle, Error> {
    match run.mode {
        Mode::Async | Mode::Filter => start(registry, run, command, wrap),
        Mode::Foreground => foreground(registry, run, command),
    }
}

/// The program `declaration` runs, where it is found: as it is run.
fn found(declaration: &Declaration) -> Option<PathBuf> {
    resolve(&declaration.argv())
}

/// Where the program `argv[0]` is found.
fn resolve(argv: &[String]) -> Option<PathBuf> {
    let path = std::env::var_os("PATH");
    spawn::resolve(argv.first()?, home_dir().as_deref(), path.as_deref())
}

/// The program `run` runs, found, and its arguments; 1004, for a job of
/// `name`, when there is none.
fn program(run: &Run, name: &str) -> Result<(PathBuf, Vec<OsString>), Error> {
    let (program, args) = run
        .argv
        .split_first()
        .ok_or_else(|| missing(name, "", "there is no program".to_owned()))?;
    let resolved = resolve(&run.argv).ok_or_else(|| {
        missing(
            name,
            program,
            format!("`{name}`: no program `{program}` (a bare name is looked up on PATH)"),
        )
    })?;
    Ok((resolved, args.iter().map(OsString::from).collect()))
}

/// The declared `timeout`, as written and as a duration.
fn timeout(run: &Run) -> Result<Option<(String, Duration)>, Error> {
    run.timeout
        .as_deref()
        .map(|written| {
            parse_duration(written)
                .map(|limit| (written.to_owned(), limit))
                .map_err(|error| Error::internal("user.bad_timeout", error.to_string()))
        })
        .transpose()
}

/// Error 1005, `user.timeout`.
fn timed_out(command: &str, written: String) -> Error {
    Error::cancelled(
        "user.timeout",
        format!("`{command}` did not finish within its timeout of {written}"),
    )
    .with_data("timeout", written.into())
}

fn wait_failed(error: io::Error) -> Error {
    Error::internal(
        "user.wait_failed",
        format!("waiting for the program: {error}"),
    )
}

/// Runs a `foreground` program while the dispatch holds the main loop:
/// the one command that does, as `term.suspend` does (P69). The client's
/// [`Handover`] gives the terminal away for the run and takes it back;
/// without one the program has pathlamp's standard streams. Its stdin is
/// the terminal (or pathlamp's own, without a handover) unless the
/// declaration asks for the selection, the document or nothing. It stays
/// in pathlamp's process group, the terminal's, and pathlamp ignores
/// `SIGINT` and `SIGQUIT` meanwhile. A `timeout` ends it by its process
/// id. The result is a job that has finished: its exit status, nothing
/// captured, and no `commands` run from what it wrote to the terminal.
fn foreground(registry: &mut Registry, run: &Run, command: &str) -> Result<Handle, Error> {
    let name = command.to_owned();
    let (resolved, args) = program(run, &name)?;
    let timeout = timeout(run)?;
    let mut handover = registry
        .state_mut::<Handoff>()
        .and_then(|slot| slot.0.take());
    let prepared = user_context::prepare(registry, run.stdin, run.opened.as_ref());
    let stdin = match run.stdin {
        Some(_) => prepared.stdin,
        None if handover.is_some() => Input::Terminal,
        None => Input::Inherit,
    };
    let spec = RunSpec {
        program: resolved,
        args,
        env: prepared.env,
        stdin,
        stdout: Output::Inherit,
        stderr: Output::Inherit,
        limit: user_output::STREAM_LIMIT,
        own_group: false,
    };
    let limit = timeout.as_ref().map(|(_, limit)| *limit);
    let mut spec = Some(spec);
    let mut ran = None;
    let mut held = || {
        if let Some(spec) = spec.take() {
            ran = Some(run_held(spec, limit));
        }
    };
    // Ignored before the terminal is given away, so that no Ctrl-C finds
    // pathlamp in cooked mode unprotected. A failure is no reason not to
    // run the program.
    let handed = {
        let _ignored = signals::ignore_interrupts().ok();
        match handover.as_mut() {
            Some(handover) => handover(&mut held),
            None => {
                held();
                Ok(())
            }
        }
    };
    if let Some(slot) = registry.state_mut::<Handoff>()
        && slot.0.is_none()
    {
        slot.0 = handover;
    }
    handed.map_err(|error| {
        Error::internal(
            "user.handover_failed",
            format!("`{name}`: the terminal could not be handed over: {error}"),
        )
    })?;
    let ran = ran.ok_or_else(|| {
        Error::internal(
            "user.handover_failed",
            format!("`{name}`: the client did not run the program"),
        )
    })?;
    let outcome = match ran {
        Ran::NotStarted(error) => {
            return Err(missing(
                &name,
                &run.written_program(),
                format!("`{name}`: {error}"),
            ));
        }
        Ran::Finished(finished) => {
            let (output, _) = run.output();
            Ok(output.result(finished))
        }
        Ran::TimedOut => Err(timed_out(
            &name,
            timeout.map(|(written, _)| written).unwrap_or_default(),
        )),
        Ran::Failed(error) => Err(wait_failed(error)),
    };
    let jobs = registry
        .state_mut::<Jobs>()
        .ok_or_else(|| Error::internal("rpc.missing_state", "the jobs slot is missing"))?;
    Ok(jobs.spawn(&name, Box::new(move |_| outcome)))
}

/// The program as the declaration writes it, for an error.
fn written_program(declaration: &Declaration) -> String {
    declaration.argv().first().cloned().unwrap_or_default()
}

/// How a held run ended.
enum Ran {
    NotStarted(spawn::StartError),
    Finished(spawn::Finished),
    TimedOut,
    Failed(io::Error),
}

/// Starts `spec` and waits for it, at most `limit`; a program over its
/// limit is ended by its process id.
fn run_held(spec: RunSpec, limit: Option<Duration>) -> Ran {
    let mut running = match spawn::run(spec) {
        Ok(running) => running,
        Err(error) => return Ran::NotStarted(error),
    };
    let deadline = limit.map(|limit| Instant::now() + limit);
    let waited = (|| loop {
        if deadline.is_some_and(|d| Instant::now() >= d) {
            running.kill(KILL_GRACE)?;
            return Ok(false);
        }
        if running.wait_timeout(SLICE)? {
            return Ok(true);
        }
    })();
    match waited {
        Ok(true) => match running.wait() {
            Ok(finished) => Ran::Finished(finished),
            Err(error) => Ran::Failed(error),
        },
        Ok(false) => Ran::TimedOut,
        Err(error) => Ran::Failed(error),
    }
}

/// Finds and starts the program, and hands the wait for it to a job of
/// `command`.
fn start(
    registry: &mut Registry,
    run: &Run,
    command: &str,
    wrap: impl FnOnce(u64, StepFollowUp) -> StepFollowUp,
) -> Result<Handle, Error> {
    let name = command.to_owned();
    let (resolved, args) = program(run, &name)?;
    let prepared = user_context::prepare(registry, run.stdin, run.opened.as_ref());
    let output = if run.captured {
        Output::Capture
    } else {
        Output::Nowhere
    };
    let running = spawn::run(RunSpec {
        program: resolved,
        args,
        env: prepared.env,
        stdin: prepared.stdin,
        stdout: output,
        stderr: output,
        limit: user_output::STREAM_LIMIT,
        own_group: true,
    })
    .map_err(|error| missing(&name, &run.written_program(), format!("`{name}`: {error}")))?;
    let timeout = timeout(run)?;
    let jobs = registry
        .state_mut::<Jobs>()
        .ok_or_else(|| Error::internal("rpc.missing_state", "the jobs slot is missing"))?;
    let command = name.clone();
    let (output, follow) = run.output();
    let handle = jobs.spawn(
        &name,
        Box::new(move |worker| {
            let limit = timeout
                .as_ref()
                .map(|(written, limit)| (Instant::now() + *limit, written.as_str()));
            let finished = await_program(worker, running, limit, &command)?;
            Ok(output.result(finished))
        }),
    );
    if let (Some(follow), Some(number)) = (follow, number(&handle.job)) {
        jobs.after_steps(number, wrap(number, follow));
    }
    Ok(handle)
}

/// Waits for `running` a slice at a time, so that neither a
/// cancellation nor the end of its time (`limit`: when, and as written)
/// waits for it. A program that is cancelled or over its time is ended
/// with everything it started: 1005, `job.cancelled` or `user.timeout`,
/// for a job of `command`.
fn await_program(
    worker: &Worker,
    mut running: Running,
    limit: Option<(Instant, &str)>,
    command: &str,
) -> Result<Finished, Error> {
    let waited = wait_for(&mut running, limit.map(|(deadline, _)| deadline), || {
        worker.is_cancelled()
    })
    .map_err(wait_failed)?;
    match (waited, limit) {
        (Waited::Ended, _) => running.wait().map_err(wait_failed),
        (Waited::Overdue, Some((_, written))) => Err(timed_out(command, written.to_owned())),
        _ => Err(Error::cancelled(
            "job.cancelled",
            format!("`{command}` was cancelled"),
        )),
    }
}

/// How [`wait_for`] ended.
pub(super) enum Waited {
    /// The program ended by itself; [`Running::wait`] has its result.
    Ended,
    /// `cancelled` said so; the program and its group are ended.
    Cancelled,
    /// The deadline came; the program and its group are ended.
    Overdue,
}

/// Waits for `running` a slice at a time, looking at `cancelled` and at
/// the clock between slices. A program cancelled or over `deadline` is
/// ended with everything it started (its process group, so the program
/// must have one of its own), after [`KILL_GRACE`].
pub(super) fn wait_for(
    running: &mut Running,
    deadline: Option<Instant>,
    cancelled: impl Fn() -> bool,
) -> io::Result<Waited> {
    loop {
        let overdue = deadline.is_some_and(|deadline| Instant::now() >= deadline);
        if cancelled() || overdue {
            running.kill_group(KILL_GRACE)?;
            return Ok(if overdue {
                Waited::Overdue
            } else {
                Waited::Cancelled
            });
        }
        if running.wait_timeout(SLICE)? {
            return Ok(Waited::Ended);
        }
    }
}

/// What the output of a send's first call (a list) decides.
pub(super) enum Flow {
    /// The calls after it start.
    Continue,
    /// The job ends here with this result.
    Done(Value),
    /// The calls after it start, the value after each `-t` that is
    /// `from` made `to`: a target resolved to the id of the pane it
    /// names. No other argument changes, whatever it equals.
    Retarget { from: String, to: String },
}

/// What an [`Inspect`] does with the first call's finished program.
pub(super) type Look = Box<dyn FnOnce(&Finished) -> Result<Flow, Error> + Send>;

/// A look at the first call's output, once it has exited 0, before the
/// calls after it start; an error ends the job. `limit` is the most
/// bytes of that call's stdout kept.
pub(super) struct Inspect {
    pub(super) limit: usize,
    pub(super) look: Look,
}

/// A call of a send, ready to start.
struct Step {
    spec: RunSpec,
    /// The program as written, for an error.
    program: String,
    cleanup: bool,
}

/// Runs the `calls` of one send, in order, as a job of `command`: the
/// third entry point beside [`run_composed`] and [`run_rule`], for a
/// command that gives a program bytes it was handed and runs two or
/// three programs one after the other. Each is found on the main
/// thread, so one that is not there is 1004 at once, and starts with
/// the environment of a user command ([`user_context`]); the first
/// starts on the main thread, the rest on the job's worker. A call that
/// exits nonzero (or by a signal) ends the send: the job's result is its
/// own, and the calls after it do not start. The whole send has ten
/// seconds, and then the running program is ended with its group: 1005
/// `user.timeout`; `job.cancel` does the same.
///
/// A call marked `cleanup` runs only after a send that did not come to its
/// end, whatever ended it, once, and only when what it removes may be
/// there ([`Sending::left`]). The job's end does not depend on it, and it
/// has [`CLEANUP_TIMEOUT`] of its own.
pub(super) fn run_calls(
    registry: &mut Registry,
    calls: Vec<Call>,
    command: &str,
) -> Result<Handle, Error> {
    run_calls_inspecting(registry, calls, command, None)
}

/// Like [`run_calls`], and when the first call exits 0 its output is
/// given to `inspect`, which lets the calls after it start, or ends
/// the job with a result or an error. A first call that fails ends the
/// job as it does in [`run_calls`], and `inspect` is not asked.
pub(super) fn run_calls_inspecting(
    registry: &mut Registry,
    calls: Vec<Call>,
    command: &str,
    inspect: Option<Inspect>,
) -> Result<Handle, Error> {
    run_calls_chained(registry, calls, command, inspect.into_iter().collect())
}

/// Like [`run_calls_inspecting`], with one inspection for each of the
/// first calls, in order: each is given the output of its call, once
/// that has exited 0, before the call after it starts.
pub(super) fn run_calls_chained(
    registry: &mut Registry,
    calls: Vec<Call>,
    command: &str,
    inspects: Vec<Inspect>,
) -> Result<Handle, Error> {
    let limits: Vec<usize> = inspects.iter().map(|inspect| inspect.limit).collect();
    let looks: VecDeque<Look> = inspects.into_iter().map(|inspect| inspect.look).collect();
    let name = command.to_owned();
    let begun = Instant::now();
    let prepared = user_context::prepare(registry, None, None);
    let mut steps = Vec::new();
    for (index, call) in calls.into_iter().enumerate() {
        let shape = Run {
            argv: call.argv,
            mode: Mode::Async,
            stdin: None,
            stdout: Stdout::Ignore,
            timeout: None,
            captured: true,
            opened: None,
        };
        let (resolved, args) = program(&shape, &name)?;
        steps.push(Step {
            spec: RunSpec {
                program: resolved,
                args,
                env: prepared.env.clone(),
                stdin: match call.input {
                    CallInput::Nothing => Input::Closed,
                    CallInput::Body(body) => Input::Bytes(body.as_str().as_bytes().to_vec()),
                    CallInput::Return => Input::Bytes(b"\r".to_vec()),
                },
                stdout: Output::Capture,
                stderr: Output::Capture,
                limit: limits
                    .get(index)
                    .copied()
                    .unwrap_or(user_output::STREAM_LIMIT),
                own_group: true,
            },
            program: shape.written_program(),
            cleanup: call.cleanup,
        });
    }
    let (cleanups, steps): (Vec<Step>, Vec<Step>) =
        steps.into_iter().partition(|step| step.cleanup);
    let mut steps = steps.into_iter();
    let first = steps
        .next()
        .ok_or_else(|| Error::internal("user.no_calls", format!("`{name}` has nothing to run")))?;
    let running = spawn::run(first.spec)
        .map_err(|error| missing(&name, &first.program, format!("`{name}`: {error}")))?;
    let jobs = registry
        .state_mut::<Jobs>()
        .ok_or_else(|| Error::internal("rpc.missing_state", "the jobs slot is missing"))?;
    let mut sending = Sending {
        command: name.clone(),
        deadline: begun + SEND_TIMEOUT,
        steps,
        looks,
        left: false,
    };
    Ok(jobs.spawn(
        &name,
        Box::new(move |worker| {
            let result = sending.run(worker, running);
            if sending.left {
                clean_up(cleanups);
            }
            result
        }),
    ))
}

/// The calls of a send whose first one runs.
struct Sending {
    command: String,
    deadline: Instant,
    /// The calls after it, without those that clean up.
    steps: std::vec::IntoIter<Step>,
    /// The inspections of the first calls that have not ended.
    looks: VecDeque<Look>,
    /// Whether what a cleanup call removes may be there: the first of the
    /// send's own calls (after those inspected) makes it, and the send
    /// has not come to its end.
    left: bool,
}

impl Sending {
    /// Waits for `running` and runs the calls after it: the result of the
    /// one that ended the send.
    fn run(&mut self, worker: &Worker, mut running: Running) -> Result<Value, Error> {
        let written = format!("{} s", SEND_TIMEOUT.as_secs());
        let limit = Some((self.deadline, written.as_str()));
        loop {
            let look = self.looks.pop_front();
            let makes = look.is_none() && !self.left;
            self.left = look.is_none();
            let finished = await_program(worker, running, limit, &self.command)?;
            if finished.code != Some(0) {
                // One that says it failed has made nothing; one that a
                // signal ended may have.
                if makes && finished.code.is_some() {
                    self.left = false;
                }
                return Ok(Run::output_only().result(finished));
            }
            if let Some(look) = look {
                match look(&finished)? {
                    Flow::Continue => {}
                    Flow::Done(result) => return Ok(result),
                    Flow::Retarget { from, to } => self.retarget(&from, &to),
                }
            }
            let Some(next) = self.steps.next() else {
                self.left = false;
                return Ok(Run::output_only().result(finished));
            };
            running = spawn::run(next.spec).map_err(|error| {
                let message = format!("`{}`: {error}", self.command);
                missing(&self.command, &next.program, message)
            })?;
        }
    }

    /// See [`Flow::Retarget`].
    fn retarget(&mut self, from: &str, to: &str) {
        for step in self.steps.as_mut_slice() {
            let mut after_flag = false;
            for arg in &mut step.spec.args {
                if after_flag && *arg == *from {
                    *arg = to.into();
                }
                after_flag = arg == "-t";
            }
        }
    }
}

/// Runs the cleanup calls `steps` of a send, whose job may be over
/// already. There is nobody to tell of a failure.
fn clean_up(steps: Vec<Step>) {
    for step in steps {
        if let Ok(mut running) = spawn::run(step.spec) {
            let deadline = Instant::now() + CLEANUP_TIMEOUT;
            let _ = wait_for(&mut running, Some(deadline), || false);
        }
    }
}

/// Error 1004, `user.program_missing`.
pub(super) fn missing(name: &str, program: &str, message: String) -> Error {
    Error::unavailable("user.program_missing", message)
        .with_data("command", name.into())
        .with_data("program", program.into())
}
