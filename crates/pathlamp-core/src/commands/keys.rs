//! `keys.*`: the layered keymap. `keys.effective` shows what every key
//! does and where the binding comes from; `keys.bind` and `keys.unbind`
//! change the `user` layer; `keys.profile` swaps the profile layer;
//! `keys.feed` types keys as a terminal would and runs what they are
//! bound to; `keys.lint` checks the shipped profiles.

use super::{Open, Patience, is_put_back, with_patience};
use crate::config_files::{ConfigIssue, ConfigLoad, UserFile};
use crate::help::code;
use pathlamp_command::{
    CommandInfo, CommandSpec, Context as CommandContext, Empty, Error, Layer, RegisterError,
    Registry, Stability, format_command_string, parse_command_string,
};
use pathlamp_config::Options;
use pathlamp_keymap::{
    Bindings, Context, ContextStack, DEFAULT_PROFILE, Key, Layer as KeyLayer, Layers, LintError,
    Outcome, PROFILE_NAMES, Problem, Report, Resolution, Resolver, lint_shipped, lint_user,
    load_user, parse,
};
use pathlamp_platform::regular::with_time_of_its_own;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;
use std::time::Duration;

/// The keymap of a session: the layers plus the profiles that can be
/// swapped in, and the typing state `keys.feed` resolves keys with.
struct KeysState {
    layers: Layers,
    resolver: Resolver,
    contexts: ContextStack,
    /// The bindings a sequence pending at a reload started with; it
    /// resolves against them, and the next key after it sees the new map.
    in_flight: Option<Bindings>,
    /// What a key resolved to and could not run yet.
    awaiting: Option<Fed>,
}

impl KeysState {
    fn new() -> Self {
        let mut layers = Layers::new(pathlamp_keymap::base().layer);
        layers.set_profile(
            DEFAULT_PROFILE,
            pathlamp_keymap::profile(DEFAULT_PROFILE)
                .expect("the default profile is shipped")
                .layer,
        );
        KeysState {
            layers,
            resolver: Resolver::new(),
            contexts: ContextStack::new(),
            in_flight: None,
            awaiting: None,
        }
    }
}

#[derive(Deserialize, JsonSchema)]
struct EffectiveParams {
    /// The context to resolve: `document`, `toc`, `dir`, `results`,
    /// `prompt`, `hints`, `select`, `help`, `cursor`, `record` or `link`.
    /// Omitted: `document`.
    #[serde(default)]
    context: Option<String>,
    /// `json` (the default) or `markdown`: a cheat sheet with a table per
    /// context, aliases of a command on one row and unbound keys left out.
    /// With `markdown` and no `context`, every context gets a section.
    #[serde(default)]
    format: Format,
}

#[derive(Default, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum Format {
    #[default]
    Json,
    Markdown,
}

#[derive(Serialize, JsonSchema)]
struct EffectiveResult {
    /// The resolved bindings, sorted by `keys`. With `format=json`.
    #[serde(skip_serializing_if = "Option::is_none")]
    bindings: Option<Vec<BindingInfo>>,
    /// The cheat sheet. With `format=markdown`.
    #[serde(skip_serializing_if = "Option::is_none")]
    markdown: Option<String>,
}

#[derive(Serialize, JsonSchema)]
struct BindingInfo {
    /// The key sequence in canonical notation.
    keys: String,
    /// The bound command string.
    command: String,
    /// The layer the binding comes from: `base`, `profile:<name>` or `user`.
    origin: String,
    /// The context holding the binding: the requested one, or the one it
    /// falls through to (`document` for `toc`, `dir`, `results`, `help` and
    /// `link`).
    context: String,
    /// A short label for the bound command string, from the label table
    /// (`profiles/labels.toml`); omitted when the table does not have it.
    #[serde(skip_serializing_if = "Option::is_none")]
    label: Option<String>,
    /// The label's group in the key sheet; omitted with `label`.
    #[serde(skip_serializing_if = "Option::is_none")]
    group: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
struct BindParams {
    /// The context to bind in.
    context: String,
    /// The key sequence in notation, such as `j`, `g g` or `ctrl-w w`.
    keys: String,
    /// The command string to run, such as `view.scroll unit=line`.
    command: String,
}

#[derive(Deserialize, JsonSchema)]
struct UnbindParams {
    /// The context to unbind in.
    context: String,
    /// The key sequence in notation.
    keys: String,
}

#[derive(Deserialize, JsonSchema)]
struct ProfileParams {
    /// The profile to activate: `vi`, `emacs` or `less`.
    name: String,
}

#[derive(Deserialize, JsonSchema)]
struct LintParams {
    /// The shipped profiles to check: `vi`, `emacs`, `less`. Omitted:
    /// all of them.
    #[serde(default)]
    profiles: Option<Vec<String>>,
}

#[derive(Serialize, JsonSchema)]
struct LintResult {
    /// The problems that fail the lint. Always empty in a result: with
    /// any, the command fails (error 1007, kind `keys.lint_failed`) and
    /// the error's `data` carries this report.
    errors: Vec<LintProblem>,
    /// For information only: chords that zellij's or tmux's default
    /// configuration takes, shipped keys that another context hides or
    /// that hide counts, and shipped keys that give way to a sequence of
    /// the `user` layer.
    info: Vec<LintProblem>,
}

#[derive(Serialize, JsonSchema)]
struct LintProblem {
    /// The profile the problem is in.
    profile: String,
    /// The context it is in.
    context: String,
    /// The command it concerns.
    command: String,
    /// What is wrong.
    problem: String,
}

impl From<Problem> for LintProblem {
    fn from(p: Problem) -> Self {
        LintProblem {
            profile: p.profile,
            context: p.context.to_string(),
            command: p.command,
            problem: p.problem,
        }
    }
}

fn context(name: &str) -> Result<Context, Error> {
    name.parse().map_err(|_| {
        Error::invalid_params("keys.unknown_context", format!("unknown context `{name}`"))
            .with_data("context", name.into())
    })
}

/// One section of the cheat sheet: a heading and a table with a row per
/// distinct command, its keys (aliases) comma-separated.
fn markdown_section(context: Context, bindings: &[pathlamp_keymap::Effective]) -> String {
    let mut rows: Vec<(&str, Vec<String>, Vec<String>)> = Vec::new();
    for e in bindings {
        let (keys, origin) = (code(&e.notation()), e.origin.to_string());
        match rows.iter_mut().find(|r| r.0 == e.command) {
            Some(row) => {
                row.1.push(keys);
                if !row.2.contains(&origin) {
                    row.2.push(origin);
                }
            }
            None => rows.push((&e.command, vec![keys], vec![origin])),
        }
    }
    let mut out = format!("## {context}\n\n| Keys | Command | Origin |\n| --- | --- | --- |\n");
    for (command, keys, origins) in rows {
        let command = code(&command.replace('|', "\\|"));
        out.push_str(&format!(
            "| {} | {command} | {} |\n",
            keys.join(", "),
            origins.join(", ")
        ));
    }
    out
}

fn sequence(notation: &str) -> Result<Vec<Key>, Error> {
    let invalid = |why: String| {
        Error::invalid_params(
            "keys.invalid_notation",
            format!("invalid key notation `{notation}`: {why}"),
        )
        .with_data("keys", notation.into())
    };
    let keys = notation
        .split_whitespace()
        .map(|k| parse(k).map_err(|e| invalid(e.to_string())))
        .collect::<Result<Vec<_>, _>>()?;
    if keys.is_empty() {
        return Err(invalid("no keys".into()));
    }
    Ok(keys)
}

#[derive(Deserialize, JsonSchema)]
struct FeedParams {
    /// The keys in notation, a space between keys: `g g`, `5 j`.
    keys: String,
    /// After the last key, let the pending-sequence timeout elapse, so a
    /// binding that is also a prefix resolves. The timeout is simulated,
    /// not slept.
    #[serde(default)]
    wait: bool,
}

#[derive(Serialize, JsonSchema)]
struct FeedResult {
    /// The commands the keys resolved to, in the order they ran.
    dispatched: Vec<Dispatched>,
}

#[derive(Serialize, JsonSchema)]
struct Dispatched {
    /// The command string that ran, with any typed count as `count`.
    command: String,
    #[serde(flatten)]
    outcome: DispatchOutcome,
}

/// How a dispatched command went: its `result`, or its `error` object.
#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum DispatchOutcome {
    Result(Value),
    Error(Value),
}

/// What feeding one key gave: the bindings it resolved, in order, and
/// the timeout to arm when the sequence left pending is also a binding.
struct Fed {
    resolutions: Vec<Resolution>,
    pending_timeout: Option<Duration>,
}

/// Feeds `key` in the active context, falling through as the stack's
/// chain says (`ContextStack::chain`). The bindings are read afresh for
/// each key, since a command dispatched by an earlier key may have
/// changed them.
fn resolve(state: &mut KeysState, key: Key) -> Fed {
    // A lone `esc` is let go of first: what it ran may have changed the
    // bindings, and the key is read in those it left.
    if state.resolver.esc_lets_go(&bindings_for(state), key) {
        state.resolver.reset();
        state.in_flight = None;
    }
    let bindings = bindings_for(state);
    let mut fed = Fed {
        resolutions: Vec::new(),
        pending_timeout: None,
    };
    for outcome in state.resolver.feed(&bindings, key) {
        match outcome {
            Outcome::Resolved(resolution) => fed.resolutions.push(resolution),
            Outcome::Pending { timeout } => fed.pending_timeout = timeout,
            Outcome::Reset | Outcome::Cancelled => {}
        }
    }
    if state.resolver.pending().is_empty() {
        state.in_flight = None;
    }
    fed
}

/// The bindings the next key is read in: those a pending sequence started
/// with, else those of the active context.
fn bindings_for(state: &KeysState) -> Bindings {
    match &state.in_flight {
        Some(in_flight) => in_flight.clone(),
        None => state.layers.bindings_in(&state.contexts.chain()),
    }
}

/// Sets a typed count as the `count` parameter (see `takes_count`: a
/// command without one drops the count, so `5 q` quits). A binding that already
/// has an integer `count` gets the product, so `5` then a key bound to
/// `count=-1` gives `count=-5`; any other `count` is left for the
/// command to reject.
fn apply_count(params: &mut Value, count: u32) {
    let Value::Object(map) = params else { return };
    let count = i64::from(count);
    match map.get("count") {
        None => {
            map.insert("count".into(), count.into());
        }
        Some(Value::Number(n)) => {
            if let Some(bound) = n.as_i64() {
                map.insert("count".into(), bound.saturating_mul(count).into());
            }
        }
        Some(_) => {}
    }
}

/// A command a key resolved to, as it ran: its command string (with
/// any typed count as `count`) and its result or error.
pub type Ran = (String, Result<Value, Error>);

/// Whether the command's parameters include `count`. A command that is
/// not registered has no schema to say so, and gets no count.
fn takes_count(info: Option<&CommandInfo>) -> bool {
    info.is_some_and(|info| {
        info.params_schema()
            .get("properties")
            .is_some_and(|properties| properties.get("count").is_some())
    })
}

/// Runs the command a resolution is bound to, through `dispatch`.
/// `info` looks a command up, to decide whether a typed count applies.
fn run(
    info: &dyn Fn(&str) -> bool,
    dispatch: &mut dyn FnMut(&str, Value) -> Result<Value, Error>,
    resolution: Resolution,
) -> Ran {
    let (method, mut params) = match parse_command_string(&resolution.command) {
        Ok(parsed) => parsed,
        Err(e) => {
            let error = Error::invalid_params(
                "keys.invalid_command",
                format!("the bound command does not parse: {e}"),
            );
            return (resolution.command, Err(error));
        }
    };
    if let Some(count) = resolution.count
        && info(&method)
    {
        apply_count(&mut params, count);
    }
    let command = format_command_string(&method, &params);
    let ran = with_time_of_its_own(|| dispatch(&method, params));
    (command, ran)
}

/// [`run`] from inside a command handler.
fn run_in(ctx: &mut CommandContext<'_, KeysState>, resolution: Resolution) -> Ran {
    let counted = parse_command_string(&resolution.command)
        .is_ok_and(|(method, _)| takes_count(ctx.command(&method)));
    run(&|_| counted, &mut |m, p| ctx.dispatch(m, p), resolution)
}

/// Sets how the commands of a `keys.feed` wait for the search worker; how
/// they did.
fn set_patience(ctx: &mut CommandContext<'_, KeysState>, patience: Patience) -> Patience {
    ctx.other_state::<Open>()
        .map(|open| open.set_patience(patience))
        .unwrap_or_default()
}

impl From<Ran> for Dispatched {
    fn from((command, result): Ran) -> Self {
        let outcome = match result {
            Ok(result) => DispatchOutcome::Result(result),
            Err(error) => DispatchOutcome::Error(error_value(error)),
        };
        Dispatched { command, outcome }
    }
}

/// What [`feed_key`] did: the commands the key ran, and the timeout the
/// caller arms when the key left a sequence pending that is also a
/// binding. When it elapses with no further key, the caller calls
/// [`key_timeout`].
pub struct KeyFeed {
    pub dispatched: Vec<Ran>,
    pub pending_timeout: Option<Duration>,
}

/// Feeds one key to the session's keys state, as `keys.feed` does for
/// each of its keys, and runs what it resolves to through `registry`.
pub(crate) fn feed_key(registry: &mut Registry, key: Key) -> KeyFeed {
    if let Some(follow) = registry.state_mut::<super::follow::Follow>() {
        follow.key();
    }
    let fed = resolve(keys_state(registry), key);
    run_fed(registry, fed)
}

/// The commands that a key does not wait for longer than a turn may: when
/// the search worker has no answer yet they are put back
/// ([`Patience::Key`]). Each changes nothing before it has the answer.
/// Another command that runs one of them waits for it.
const PUT_BACK: [&str; 9] = [
    "prompt.accept",
    "search.accept",
    "search.filter_lines",
    "search.matches",
    "search.next",
    "search.prev",
    "search.start",
    "search.update",
    "view.column",
];

/// Runs what a key resolved to through `registry`. When a command is put
/// back, it and those after it are kept for [`run_awaiting`].
fn run_fed(registry: &mut Registry, fed: Fed) -> KeyFeed {
    let counted = counted_commands(registry, &fed.resolutions);
    let mut dispatch = |method: &str, params| {
        if PUT_BACK.contains(&method) {
            with_patience(registry, Patience::Key, |registry| {
                registry.dispatch(method, params)
            })
        } else {
            registry.dispatch(method, params)
        }
    };
    let mut dispatched = Vec::new();
    let mut awaiting = None;
    let mut left = fed.resolutions.into_iter();
    while let Some(resolution) = left.next() {
        let ran = run(&|m| counted.contains(m), &mut dispatch, resolution.clone());
        if ran.1.as_ref().is_err_and(is_put_back) {
            awaiting = Some(Fed {
                resolutions: std::iter::once(resolution).chain(left).collect(),
                pending_timeout: fed.pending_timeout,
            });
            break;
        }
        dispatched.push(ran);
    }
    let waits = awaiting.is_some();
    keys_state(registry).awaiting = awaiting;
    if let Some(open) = registry.state_mut::<Open>() {
        open.set_awaited(waits, !dispatched.is_empty());
    }
    KeyFeed {
        dispatched,
        pending_timeout: fed.pending_timeout.filter(|_| !waits),
    }
}

/// Runs what waits for the search worker once more, as far as it can now.
pub(crate) fn run_awaiting(registry: &mut Registry) -> KeyFeed {
    let awaiting = keys_state(registry).awaiting.take();
    let nothing = Fed {
        resolutions: Vec::new(),
        pending_timeout: None,
    };
    run_fed(registry, awaiting.unwrap_or(nothing))
}

/// Whether what waits for the search worker is the end of a prompt.
pub(crate) fn awaits_prompt(registry: &Registry) -> bool {
    let state = registry.state::<KeysState>();
    let awaiting = state.and_then(|state| state.awaiting.as_ref());
    let first = awaiting.and_then(|fed| fed.resolutions.first());
    let words = first.map(|first| parse_command_string(&first.command));
    words.is_some_and(|words| words.is_ok_and(|(method, _)| method == "prompt.accept"))
}

/// Drops what waits for the search worker. Whether that is the end of a
/// prompt, which is then still open.
pub(crate) fn drop_awaiting(registry: &mut Registry) -> bool {
    if let Some(open) = registry.state_mut::<Open>() {
        open.stop_awaiting();
    }
    let accepts = awaits_prompt(registry);
    keys_state(registry).awaiting = None;
    accepts
}

/// The methods of `resolutions` that are registered with a `count`
/// parameter.
fn counted_commands(registry: &Registry, resolutions: &[Resolution]) -> HashSet<String> {
    resolutions
        .iter()
        .filter_map(|r| {
            parse_command_string(&r.command)
                .ok()
                .map(|(method, _)| method)
        })
        .filter(|method| takes_count(registry.command(method)))
        .collect()
}

/// The pending-sequence timeout elapsed: the pending binding, if any, and
/// nothing is typed any more.
fn elapse(state: &mut KeysState) -> Option<Resolution> {
    state.in_flight = None;
    state.resolver.timeout()
}

/// The pending-sequence timeout elapsed: resolves the pending binding,
/// if any, and runs it through `registry`.
pub(crate) fn key_timeout(registry: &mut Registry) -> Vec<Ran> {
    let resolutions = elapse(keys_state(registry)).into_iter().collect();
    let fed = Fed {
        resolutions,
        pending_timeout: None,
    };
    run_fed(registry, fed).dispatched
}

/// The count and keys typed so far and not yet resolved, for display
/// (`2g`, `gg`); empty when nothing is pending.
pub(crate) fn pending(registry: &Registry) -> String {
    registry
        .state::<KeysState>()
        .expect("the keys slot is inserted at registration")
        .resolver
        .pending()
}

/// The active key contexts, for the client to change; the typing state
/// is reset, so a half-typed sequence cannot complete in another context.
pub(crate) fn contexts_mut(registry: &mut Registry) -> &mut ContextStack {
    let state = keys_state(registry);
    state.resolver.reset();
    state.in_flight = None;
    &mut state.contexts
}

/// The active key contexts, as [`contexts_mut`] gives them, with what is
/// typed kept: a count goes on, and a sequence begun ends by the bindings
/// it began with.
pub(crate) fn contexts_mut_keeping_typed(registry: &mut Registry) -> &mut ContextStack {
    let state = keys_state(registry);
    if !state.resolver.pending_keys().is_empty() {
        freeze_pending(state);
    }
    &mut state.contexts
}

/// The `user` layer the `[keys.<context>]` tables of `file` make, and
/// the problems in them. A binding to a command string that does not
/// parse or names a command that is not registered is skipped. No file
/// is an empty layer.
fn user_layer(
    file: Option<&UserFile>,
    command: &dyn Fn(&str) -> Option<()>,
) -> (KeyLayer, Vec<ConfigIssue>) {
    let Some(file) = file else {
        return (KeyLayer::new(), Vec::new());
    };
    let command_ok = |text: &str| {
        let (method, _) = parse_command_string(text)
            .map_err(|e| format!("the command `{text}` does not parse: {e}"))?;
        command(&method).ok_or_else(|| format!("unknown command `{method}`"))
    };
    let user = load_user(&file.text, &command_ok);
    let issues = user
        .issues
        .into_iter()
        .map(|i| ConfigIssue {
            file: file.path.clone(),
            line: Some(i.line),
            message: i.message,
        })
        .collect();
    (user.layer, issues)
}

/// The name the option `keys.profile` holds.
fn profile_option(options: &Options) -> String {
    options
        .get("keys.profile")
        .ok()
        .and_then(Value::as_str)
        .unwrap_or(DEFAULT_PROFILE)
        .to_owned()
}

/// Makes the profile layer the one the option `keys.profile` names, when
/// it is not that already. A sequence pending now still resolves against
/// the bindings it started with.
fn follow_option(state: &mut KeysState, name: &str) {
    if state.layers.profile_name() == Some(name) {
        return;
    }
    let Some(loaded) = pathlamp_keymap::profile(name) else {
        return;
    };
    freeze_pending(state);
    state.layers.set_profile(name, loaded.layer);
}

/// Keeps the bindings a pending sequence started with, so that a change
/// of layers does not reach it.
fn freeze_pending(state: &mut KeysState) {
    if !state.resolver.pending().is_empty() && state.in_flight.is_none() {
        state.in_flight = Some(state.layers.bindings_in(&state.contexts.chain()));
    }
}

/// Makes the keymap follow the option `keys.profile` after `config.set`.
pub(crate) fn follow_profile_option(ctx: &mut CommandContext<'_, ConfigLoad>) {
    let name = profile_option(&ctx.state_mut().options);
    if let Some(state) = ctx.other_state::<KeysState>() {
        follow_option(state, &name);
    }
}

/// Makes the `[keys.<context>]` tables of the user configuration file
/// the `user` layer, at startup; the problems join the configuration's
/// issues, like any other problem in the file.
pub(crate) fn apply_user_file(registry: &mut Registry) {
    let file = registry
        .state::<ConfigLoad>()
        .and_then(|config| config.user_file.clone());
    let profile = registry
        .state::<ConfigLoad>()
        .map(|config| profile_option(&config.options));
    let (layer, issues) = user_layer(file.as_ref(), &|m| registry.command(m).map(|_| ()));
    let state = keys_state(registry);
    if let Some(profile) = profile {
        follow_option(state, &profile);
    }
    state.layers.set_user(layer);
    if let Some(config) = registry.state_mut::<ConfigLoad>() {
        config.issues.extend(issues);
    }
}

/// `config.reload`, once the configuration is read again: replaces the
/// whole `user` layer with the file's `[keys.<context>]` tables, and the
/// profile layer follows the option `keys.profile`. A
/// sequence pending now still resolves against the bindings it started
/// with. The key problems join the configuration's issues, after the
/// reload refreshed them.
pub(crate) fn reload_user_file(ctx: &mut CommandContext<'_, ConfigLoad>) {
    let file = ctx.state_mut().user_file.clone();
    let (layer, issues) = user_layer(file.as_ref(), &|m| ctx.command(m).map(|_| ()));
    ctx.state_mut().issues.extend(issues);
    let profile = profile_option(&ctx.state_mut().options);
    if let Some(state) = ctx.other_state::<KeysState>() {
        freeze_pending(state);
        follow_option(state, &profile);
        state.layers.set_user(layer);
    }
}

fn keys_state(registry: &mut Registry) -> &mut KeysState {
    registry
        .state_mut::<KeysState>()
        .expect("the keys slot is inserted at registration")
}

fn error_value(error: Error) -> Value {
    serde_json::to_value(error).expect("an error serialises")
}

/// The result of a lint with no errors; with any, the command's error,
/// which carries the whole report in its `data`.
fn lint_result(report: Report) -> Result<LintResult, Error> {
    let convert = |problems: Vec<Problem>| -> Vec<LintProblem> {
        problems.into_iter().map(Into::into).collect()
    };
    let result = LintResult {
        errors: convert(report.errors),
        info: convert(report.info),
    };
    if result.errors.is_empty() {
        return Ok(result);
    }
    let data = serde_json::to_value(&result).expect("a report serialises");
    Err(Error::check_failed(
        "keys.lint_failed",
        format!("{} keymap lint error(s)", result.errors.len()),
    )
    .with_data("errors", data["errors"].clone())
    .with_data("info", data["info"].clone()))
}

pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.insert_state(KeysState::new())?;
    registry.register_with_state(
        CommandSpec::new(
            "keys.effective",
            Layer::Primitive,
            Stability::Unstable,
            "Lists the resolved key bindings of a context, each with the layer \
             it comes from (`base`, `profile:<name>`, `user`). A context that \
             falls through to `document` also lists document's bindings, \
             marked with `context`.",
        ),
        |state: &mut KeysState, p: EffectiveParams| {
            if let Format::Markdown = p.format {
                let sections: Vec<String> = match p.context.as_deref() {
                    Some(name) => {
                        let c = context(name)?;
                        vec![markdown_section(c, &state.layers.effective(c))]
                    }
                    None => Context::ALL
                        .into_iter()
                        .map(|c| {
                            let own: Vec<_> = state
                                .layers
                                .effective(c)
                                .into_iter()
                                .filter(|e| e.context == c)
                                .collect();
                            markdown_section(c, &own)
                        })
                        .collect(),
                };
                return Ok(EffectiveResult {
                    bindings: None,
                    markdown: Some(sections.join("\n")),
                });
            }
            let context = p
                .context
                .as_deref()
                .map_or(Ok(Context::Document), context)?;
            let bindings = state
                .layers
                .effective(context)
                .into_iter()
                .map(|e| {
                    let label = pathlamp_keymap::labels().get(&e.command);
                    BindingInfo {
                        keys: e.notation(),
                        origin: e.origin.to_string(),
                        context: e.context.to_string(),
                        label: label.map(|l| l.label.clone()),
                        group: label.map(|l| l.group.clone()),
                        command: e.command,
                    }
                })
                .collect();
            Ok::<_, Error>(EffectiveResult {
                bindings: Some(bindings),
                markdown: None,
            })
        },
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "keys.bind",
            Layer::Primitive,
            Stability::Unstable,
            "Binds a key sequence to a command string in the `user` layer of a \
             context, replacing any user binding of the same sequence.",
        ),
        |state: &mut KeysState, p: BindParams| {
            let (context, keys) = (context(&p.context)?, sequence(&p.keys)?);
            state
                .layers
                .bind(context, &keys, p.command)
                .expect("a parsed sequence is not empty");
            Ok::<_, Error>(Empty {})
        },
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "keys.unbind",
            Layer::Primitive,
            Stability::Unstable,
            "Unbinds a key sequence in a context, changing only the `user` layer. \
             A user binding of the sequence is removed, so a lower layer's binding \
             shows again; with none, the lower layers' binding is hidden.",
        ),
        |state: &mut KeysState, p: UnbindParams| {
            let (context, keys) = (context(&p.context)?, sequence(&p.keys)?);
            state
                .layers
                .unbind(context, &keys)
                .expect("a parsed sequence is not empty");
            Ok::<_, Error>(Empty {})
        },
    )?;
    registry.register_with_context(
        CommandSpec::new(
            "keys.profile",
            Layer::Primitive,
            Stability::Unstable,
            "Makes `vi`, `emacs` or `less` the profile layer, for every context \
             at once. `base` and `user` are unchanged. It sets the option \
             `keys.profile`, which the keymap follows, so `config.set` and \
             `config.reload` swap the profile too.",
        ),
        |ctx: &mut CommandContext<'_, KeysState>, p: ProfileParams| {
            if pathlamp_keymap::profile(&p.name).is_none() {
                return Err(Error::invalid_params(
                    "keys.unknown_profile",
                    format!(
                        "unknown profile `{}`; one of {}",
                        p.name,
                        PROFILE_NAMES.join(", ")
                    ),
                )
                .with_data("name", p.name.into()));
            }
            if let Some(config) = ctx.other_state::<ConfigLoad>() {
                config
                    .options
                    .set("keys.profile", Value::String(p.name.clone()))?;
            }
            follow_option(ctx.state_mut(), &p.name);
            Ok(Empty {})
        },
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "keys.lint",
            Layer::Primitive,
            Stability::Unstable,
            "Checks the shipped profiles, each layered on `base`, against the \
             key rules: every command has a path without Ctrl or Alt, the \
             movements one off the navigation cluster, no forbidden chord as a \
             sole binding, `ctrl-h` and `backspace` agree, no duplicate keys, \
             every key of a `give_way` list bound where it is listed, \
             and every bound command string has a label in the label table \
             (no unused label but those the table keeps for a reader's own keys, no unknown group). Returns a list for \
             information: the chords zellij and tmux take, and each shipped \
             key that gives way to a sequence of the `user` layer that begins \
             with it, among others; \
             fails with kind `keys.lint_failed` and the report in `data` when \
             there are errors.",
        ),
        |state: &mut KeysState, p: LintParams| {
            let names = p.profiles.unwrap_or_default();
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            let mut report = lint_shipped(&names).map_err(|e| match e {
                LintError::UnknownProfile(name) => Error::invalid_params(
                    "keys.unknown_profile",
                    format!("{}", LintError::UnknownProfile(name.clone())),
                )
                .with_data("name", name.into()),
                LintError::Load(e) => Error::internal("keys.lint_failed", e.to_string()),
            })?;
            report.info.extend(lint_user(&names, state.layers.user()));
            lint_result(report)
        },
    )?;
    registry.register_with_context(
        CommandSpec::new(
            "keys.feed",
            Layer::Session,
            Stability::Unstable,
            "Feeds keys in notation (`g g`, `5 j`) as if typed, in the active \
             context, and dispatches each command they resolve to, a typed \
             count as its `count`. Returns every dispatched command string with \
             its result or error; a sequence left pending dispatches nothing \
             and is continued by the next `keys.feed`. `wait=true` then lets \
             the pending-sequence timeout elapse, simulated rather than slept.",
        ),
        |ctx: &mut CommandContext<'_, KeysState>, p: FeedParams| {
            let keys = sequence(&p.keys)?;
            if !keys.is_empty()
                && let Some(follow) = ctx.other_state::<super::follow::Follow>()
            {
                follow.key();
            }
            // Each key finds what the one before it searched for.
            let patience = set_patience(ctx, Patience::Script);
            let mut dispatched = Vec::new();
            for key in keys {
                // Each key is read in the key context the command or key
                // before it left, as a key typed after it is.
                crate::session::between_commands(ctx.registry_mut());
                for resolution in resolve(ctx.state_mut(), key).resolutions {
                    dispatched.push(run_in(ctx, resolution).into());
                }
            }
            if p.wait
                && let Some(resolution) = elapse(ctx.state_mut())
            {
                dispatched.push(run_in(ctx, resolution).into());
            }
            set_patience(ctx, patience);
            Ok::<_, Error>(FeedResult { dispatched })
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn problem(command: &str) -> Problem {
        Problem {
            profile: "vi".into(),
            context: Context::Document,
            command: command.into(),
            problem: "no path without ctrl or alt".into(),
        }
    }

    #[test]
    fn a_report_with_errors_is_an_error_carrying_the_report() {
        let report = Report {
            errors: vec![problem("search.next")],
            info: vec![problem("nav.back")],
        };
        let error = lint_result(report).err().expect("errors fail the command");
        assert_eq!(error.code(), 1007);
        assert_eq!(error.kind(), "keys.lint_failed");
        assert_eq!(error.data("errors").unwrap()[0]["command"], "search.next");
        assert_eq!(error.data("errors").unwrap()[0]["context"], "document");
        assert_eq!(error.data("info").unwrap()[0]["command"], "nav.back");
    }

    #[test]
    fn a_report_with_only_information_is_a_result() {
        let report = Report {
            errors: vec![],
            info: vec![problem("nav.back")],
        };
        let result = lint_result(report).ok().unwrap();
        assert!(result.errors.is_empty());
        assert_eq!(result.info.len(), 1);
    }

    /// The text of the first code span of `line`, read by CommonMark's
    /// rule: a run of N backticks opens it, the next run of exactly N
    /// closes it, and one space is stripped on each side when both are
    /// there and the content is not all spaces.
    fn first_span(line: &str) -> String {
        let bytes = line.as_bytes();
        let run_at = |from: usize| bytes[from..].iter().take_while(|b| **b == b'`').count();
        let open = line.find('`').expect("a code span");
        let n = run_at(open);
        let start = open + n;
        let mut j = start;
        while j < bytes.len() {
            if bytes[j] == b'`' {
                let m = run_at(j);
                if m == n {
                    let body = &line[start..j];
                    let padded = body.starts_with(' ')
                        && body.ends_with(' ')
                        && !body.trim_matches(' ').is_empty();
                    return if padded {
                        &body[1..body.len() - 1]
                    } else {
                        body
                    }
                    .to_owned();
                }
                j += m;
            } else {
                j += 1;
            }
        }
        panic!("no code span in {line}");
    }

    fn binding(keys: &[&str]) -> pathlamp_keymap::Effective {
        pathlamp_keymap::Effective {
            context: Context::Document,
            keys: keys
                .iter()
                .map(|k| pathlamp_keymap::parse(k).unwrap())
                .collect(),
            command: "mark.jump".into(),
            origin: pathlamp_keymap::Origin::Base,
        }
    }

    #[test]
    fn a_key_with_a_backtick_reads_back_in_the_key_table() {
        for keys in [&["`"][..], &["`", "a"], &["m", "`"], &["a"]] {
            let notation = binding(keys).notation();
            let table = markdown_section(Context::Document, &[binding(keys)]);
            let row = table.lines().last().unwrap();
            let cell = row.trim_start_matches("| ").split(" | ").next().unwrap();
            assert_eq!(first_span(cell), notation, "{row}");
        }
    }

    #[test]
    fn a_key_without_a_backtick_stays_in_single_backticks() {
        let table = markdown_section(Context::Document, &[binding(&["g", "g"])]);
        assert!(table.contains("| `g g` | `mark.jump` |"), "{table}");
    }

    #[test]
    fn a_span_without_a_backtick_is_in_single_backticks() {
        assert_eq!(code("g g"), "`g g`");
    }

    #[test]
    fn a_span_holding_a_backtick_is_fenced_longer_and_padded_at_the_edges() {
        assert_eq!(code("`"), "`` ` ``");
        assert_eq!(code("` a"), "`` ` a ``");
        assert_eq!(code("a `"), "`` a ` ``");
        assert_eq!(code("a``b"), "```a``b```");
    }
}
