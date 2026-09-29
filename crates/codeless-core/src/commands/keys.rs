//! `keys.*`: the layered keymap. `keys.effective` shows what every key
//! does and where the binding comes from; `keys.bind` and `keys.unbind`
//! change the `user` layer; `keys.profile` swaps the profile layer;
//! `keys.feed` types keys as a terminal would and runs what they are
//! bound to.

use codeless_command::{
    CommandSpec, Context as CommandContext, Error, Layer, RegisterError, Registry, Stability,
    format_command_string, parse_command_string,
};
use codeless_keymap::{Context, ContextStack, Key, Layers, Outcome, Resolution, Resolver, parse};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Duration;

use crate::placeholder_keymap;

/// The keymap of a session: the layers plus the profiles that can be
/// swapped in, and the typing state `keys.feed` resolves keys with.
struct KeysState {
    layers: Layers,
    profiles: Vec<(&'static str, codeless_keymap::Layer)>,
    resolver: Resolver,
    contexts: ContextStack,
}

impl KeysState {
    fn new() -> Self {
        let profiles = placeholder_keymap::profiles();
        let mut layers = Layers::new(placeholder_keymap::base());
        let (name, layer) = profiles
            .iter()
            .find(|(name, _)| *name == placeholder_keymap::DEFAULT_PROFILE)
            .expect("the default profile exists");
        layers.set_profile(*name, layer.clone());
        KeysState {
            layers,
            profiles,
            resolver: Resolver::new(),
            contexts: ContextStack::new(),
        }
    }
}

#[derive(Deserialize, JsonSchema)]
struct EffectiveParams {
    /// The context to resolve: `document`, `toc`, `dir`, `results`,
    /// `prompt`, `hints` or `select`. Omitted: `document`.
    #[serde(default)]
    context: Option<String>,
}

#[derive(Serialize, JsonSchema)]
struct EffectiveResult {
    /// The resolved bindings, sorted by `keys`.
    bindings: Vec<BindingInfo>,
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
    /// falls through to (`document` for `toc`, `dir` and `results`).
    context: String,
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

/// The commands with no result return an empty object.
#[derive(Serialize, JsonSchema)]
struct Empty {}

fn context(name: &str) -> Result<Context, Error> {
    name.parse().map_err(|_| {
        Error::invalid_params("keys.unknown_context", format!("unknown context `{name}`"))
            .with_data("context", name.into())
    })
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

/// Feeds `key` in the active context. The bindings are read afresh for
/// each key, since a command dispatched by an earlier key may have
/// changed them.
fn resolve(state: &mut KeysState, key: Key) -> Fed {
    let bindings = state.layers.bindings(state.contexts.active());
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
    fed
}

/// Sets a typed count as the `count` parameter. A binding that already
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

/// Runs the command a resolution is bound to, through `dispatch`.
fn run(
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
    if let Some(count) = resolution.count {
        apply_count(&mut params, count);
    }
    let command = format_command_string(&method, &params);
    (command, dispatch(&method, params))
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
    let fed = resolve(keys_state(registry), key);
    let mut dispatch = |method: &str, params| registry.dispatch(method, params);
    KeyFeed {
        dispatched: fed
            .resolutions
            .into_iter()
            .map(|resolution| run(&mut dispatch, resolution))
            .collect(),
        pending_timeout: fed.pending_timeout,
    }
}

/// The pending-sequence timeout elapsed: resolves the pending binding,
/// if any, and runs it through `registry`.
pub(crate) fn key_timeout(registry: &mut Registry) -> Vec<Ran> {
    let resolution = keys_state(registry).resolver.timeout();
    let mut dispatch = |method: &str, params| registry.dispatch(method, params);
    resolution
        .into_iter()
        .map(|resolution| run(&mut dispatch, resolution))
        .collect()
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

fn keys_state(registry: &mut Registry) -> &mut KeysState {
    registry
        .state_mut::<KeysState>()
        .expect("the keys slot is inserted at registration")
}

fn error_value(error: Error) -> Value {
    serde_json::to_value(error).expect("an error serialises")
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
            let context = p
                .context
                .as_deref()
                .map_or(Ok(Context::Document), context)?;
            let bindings = state
                .layers
                .effective(context)
                .into_iter()
                .map(|e| BindingInfo {
                    keys: e.notation(),
                    command: e.command,
                    origin: e.origin.to_string(),
                    context: e.context.to_string(),
                })
                .collect();
            Ok::<_, Error>(EffectiveResult { bindings })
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
    registry.register_with_state(
        CommandSpec::new(
            "keys.profile",
            Layer::Primitive,
            Stability::Unstable,
            "Makes `vi`, `emacs` or `less` the profile layer, for every context \
             at once. `base` and `user` are unchanged.",
        ),
        |state: &mut KeysState, p: ProfileParams| {
            let Some((name, layer)) = state.profiles.iter().find(|(n, _)| *n == p.name) else {
                let names: Vec<_> = state.profiles.iter().map(|(n, _)| *n).collect();
                return Err(Error::invalid_params(
                    "keys.unknown_profile",
                    format!("unknown profile `{}`; one of {}", p.name, names.join(", ")),
                )
                .with_data("name", p.name.into()));
            };
            state.layers.set_profile(*name, layer.clone());
            Ok(Empty {})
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
            let mut dispatched = Vec::new();
            for key in keys {
                for resolution in resolve(ctx.state_mut(), key).resolutions {
                    dispatched.push(run(&mut |m, p| ctx.dispatch(m, p), resolution).into());
                }
            }
            if p.wait
                && let Some(resolution) = ctx.state_mut().resolver.timeout()
            {
                dispatched.push(run(&mut |m, p| ctx.dispatch(m, p), resolution).into());
            }
            Ok::<_, Error>(FeedResult { dispatched })
        },
    )
}
