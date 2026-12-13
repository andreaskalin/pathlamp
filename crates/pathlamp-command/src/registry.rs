//! The command registry and its one entry point, [`Registry::dispatch`].
//!
//! A command is registered with a typed parameter and result: the
//! parameter and result JSON Schemas come from `schemars`, and params
//! are validated by deserialising them into the parameter type, so the
//! schema a client reads and the check the dispatcher makes cannot
//! drift apart.
//!
//! **State slots.** The registry holds at most one value per state
//! type, keyed by its `TypeId`. A domain (session, view, config)
//! inserts its own typed state with [`Registry::insert_state`] and
//! registers handlers with [`Registry::register_with_state`]; such a
//! handler is given `&mut` of that one type and nothing else, so no
//! domain can reach another's state. `dispatch` takes `&mut self`, so
//! exclusive access is proven by the borrow checker: no locks, no
//! `RefCell`, no async, no globals. A new stateful domain is one more
//! slot and more handlers; the registry's shape does not change.
//! The one exception is the event bus ([`Registry::bus`]): a shared
//! handle, behind a mutex, that publishing handlers clone at
//! registration, since events must reach subscribers on other threads.
//! Stateless (layer 1) commands use [`Registry::register`].
//!
//! **Handlers that dispatch.** A command built from other commands (a
//! layer-3 command calling layer-2 ones, `keys.feed` running what a key
//! is bound to) is registered with [`Registry::register_with_context`].
//! Its handler gets a [`Context`]: [`Context::state_mut`] for its own
//! slot, and [`Context::dispatch`], which runs another command through
//! [`Registry::dispatch`] with the same validation as an external call.
//! Both take `&mut` of the context, so the borrow checker refuses a
//! handler that holds its state across a nested dispatch:
//!
//! ```compile_fail
//! # use pathlamp_command::{CommandSpec, Context, Error, Layer, Registry, Stability};
//! # #[derive(serde::Deserialize, schemars::JsonSchema)] struct NoParams {}
//! # let mut registry = Registry::new();
//! # registry.insert_state(0u32).unwrap();
//! # let spec = CommandSpec::new("test.held", Layer::Session, Stability::Internal, "x");
//! registry.register_with_context(spec, |ctx: &mut Context<'_, u32>, _: NoParams| {
//!     let count = ctx.state_mut();
//!     ctx.dispatch("test.other", serde_json::json!({}))?;
//!     *count += 1; // the state borrow outlives the nested dispatch
//!     Ok::<_, Error>(())
//! });
//! ```
//!
//! Such handlers are stored behind an `Arc`; `dispatch` clones the
//! handle out of the command table before lending the handler the
//! registry, so the registry is never aliased. Nesting deeper than
//! [`MAX_DISPATCH_DEPTH`] is error `1000`, kind `rpc.recursion_limit`.

use std::any::{Any, TypeId, type_name};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt;
use std::marker::PhantomData;
use std::sync::Arc;

use schemars::{JsonSchema, schema_for};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use crate::string::is_snake;
use crate::{Bus, Error};

/// The layer of a command, per the Layers table of `docs/command-api.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Layer {
    /// Pure queries on files and documents; no state.
    Primitive,
    /// Navigation and everything that remembers.
    Session,
    /// What a client shows.
    View,
}

/// How far a command's signature is promised to stay the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Stability {
    Stable,
    Unstable,
    Internal,
}

/// What a command declares about itself when it is registered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandSpec {
    name: String,
    layer: Layer,
    stability: Stability,
    description: String,
}

impl CommandSpec {
    pub fn new(
        name: impl Into<String>,
        layer: Layer,
        stability: Stability,
        description: impl Into<String>,
    ) -> Self {
        CommandSpec {
            name: name.into(),
            layer,
            stability,
            description: description.into(),
        }
    }

    /// The command's name.
    pub fn name(&self) -> &str {
        &self.name
    }
}

/// A registered command's metadata, as read by self-description.
#[derive(Debug, Clone, PartialEq)]
pub struct CommandInfo {
    spec: CommandSpec,
    params_schema: Value,
    result_schema: Value,
}

impl CommandInfo {
    pub fn name(&self) -> &str {
        &self.spec.name
    }

    pub fn layer(&self) -> Layer {
        self.spec.layer
    }

    pub fn stability(&self) -> Stability {
        self.spec.stability
    }

    pub fn description(&self) -> &str {
        &self.spec.description
    }

    /// The JSON Schema of the parameter object.
    pub fn params_schema(&self) -> &Value {
        &self.params_schema
    }

    /// The JSON Schema of the result.
    pub fn result_schema(&self) -> &Value {
        &self.result_schema
    }
}

/// Why a registration was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegisterError {
    /// A command of this name is already registered.
    DuplicateName(String),
    /// The name is not `namespace.verb` in lower-case snake case.
    InvalidName(String),
    /// A state slot of this type already exists.
    DuplicateState(&'static str),
    /// A stateful command was registered before its state slot.
    MissingState { method: String, state: &'static str },
}

impl fmt::Display for RegisterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RegisterError::DuplicateName(name) => {
                write!(f, "command `{name}` is already registered")
            }
            RegisterError::InvalidName(name) => write!(
                f,
                "`{name}` is not a valid command name (namespace.verb, lower-case snake case)"
            ),
            RegisterError::DuplicateState(state) => {
                write!(f, "a state slot of type `{state}` already exists")
            }
            RegisterError::MissingState { method, state } => write!(
                f,
                "command `{method}` needs state `{state}`, which is not inserted"
            ),
        }
    }
}

impl std::error::Error for RegisterError {}

type Slots = HashMap<TypeId, Box<dyn Any + Send>>;
type Handler = Box<dyn Fn(&mut Slots, Value) -> Result<Value, Error> + Send>;
type ContextHandler = Arc<dyn Fn(&mut Registry, Value) -> Result<Value, Error> + Send + Sync>;

/// How deep handlers may nest dispatches through [`Context::dispatch`].
pub const MAX_DISPATCH_DEPTH: usize = 16;

/// What a handler registered with [`Registry::register_with_context`]
/// is given: its own state slot of type `S`, and dispatch of other
/// commands through the same registry.
pub struct Context<'r, S> {
    registry: &'r mut Registry,
    state: PhantomData<fn() -> S>,
}

impl<S: 'static> Context<'_, S> {
    /// The handler's own state slot.
    pub fn state_mut(&mut self) -> &mut S {
        slot_mut(&mut self.registry.slots).expect("the slot was checked before the call")
    }

    /// The registered command called `name`, if any.
    pub fn command(&self, name: &str) -> Option<&CommandInfo> {
        self.registry.command(name)
    }

    /// Another state slot, of type `T`, if inserted. For commands whose
    /// effect spans two slots, such as `config.reload`; use sparingly.
    pub fn other_state<T: 'static>(&mut self) -> Option<&mut T> {
        self.registry.state_mut::<T>()
    }

    /// The whole registry, for a command that changes the command set
    /// (`config.reload` replacing the user commands). The running
    /// handler is held apart from the command table, so even its own
    /// entry may be replaced.
    pub fn registry_mut(&mut self) -> &mut Registry {
        self.registry
    }

    /// Runs another command, exactly as [`Registry::dispatch`] would.
    /// A nested call that would exceed [`MAX_DISPATCH_DEPTH`] is error
    /// `1000`, kind `rpc.recursion_limit`.
    pub fn dispatch(&mut self, method: &str, params: Value) -> Result<Value, Error> {
        if self.registry.depth >= MAX_DISPATCH_DEPTH {
            return Err(Error::internal(
                "rpc.recursion_limit",
                format!("dispatching `{method}` would nest deeper than {MAX_DISPATCH_DEPTH}"),
            ));
        }
        self.registry.depth += 1;
        let result = self.registry.dispatch(method, params);
        self.registry.depth -= 1;
        result
    }
}

/// A handler sees either its state slots only, or the whole registry
/// through a [`Context`]. The latter is shared, so `dispatch` can clone
/// it out of the command table before lending the handler the registry.
enum Handlers {
    Slots(Handler),
    Registry(ContextHandler),
}

struct Command {
    info: CommandInfo,
    /// The parameter names the params schema declares, or `None` when
    /// the schema admits any key.
    known_params: Option<BTreeSet<String>>,
    handler: Handlers,
}

/// Every command, and the state slots their handlers work on.
#[derive(Default)]
pub struct Registry {
    commands: BTreeMap<String, Command>,
    slots: Slots,
    /// How many [`Context::dispatch`] calls are in progress.
    depth: usize,
    bus: Bus,
}

impl Registry {
    pub fn new() -> Self {
        Self::default()
    }

    /// The session's event bus. A registration function clones it into
    /// the handlers that publish; see [`Bus`].
    pub fn bus(&self) -> &Bus {
        &self.bus
    }

    /// Registers a stateless command.
    pub fn register<P, R, F>(&mut self, spec: CommandSpec, handler: F) -> Result<(), RegisterError>
    where
        P: DeserializeOwned + JsonSchema,
        R: Serialize + JsonSchema,
        F: Fn(P) -> Result<R, Error> + Send + 'static,
    {
        self.insert_command::<P, R>(
            spec,
            Handlers::Slots(Box::new(move |_, params| call(&handler, params))),
        )
    }

    /// Registers a command whose handler works on the state slot of
    /// type `S`, which must already be inserted.
    pub fn register_with_state<S, P, R, F>(
        &mut self,
        spec: CommandSpec,
        handler: F,
    ) -> Result<(), RegisterError>
    where
        S: Send + 'static,
        P: DeserializeOwned + JsonSchema,
        R: Serialize + JsonSchema,
        F: Fn(&mut S, P) -> Result<R, Error> + Send + 'static,
    {
        if !self.slots.contains_key(&TypeId::of::<S>()) {
            return Err(RegisterError::MissingState {
                method: spec.name,
                state: type_name::<S>(),
            });
        }
        self.insert_command::<P, R>(
            spec,
            Handlers::Slots(Box::new(move |slots, params| {
                let state = slot_mut::<S>(slots).ok_or_else(|| {
                    Error::internal(
                        "rpc.missing_state",
                        format!("state `{}` is missing", type_name::<S>()),
                    )
                })?;
                call(|p| handler(state, p), params)
            })),
        )
    }

    /// Registers a command whose handler works on the state slot of
    /// type `S` and may dispatch other commands through its [`Context`].
    pub fn register_with_context<S, P, R, F>(
        &mut self,
        spec: CommandSpec,
        handler: F,
    ) -> Result<(), RegisterError>
    where
        S: Send + 'static,
        P: DeserializeOwned + JsonSchema,
        R: Serialize + JsonSchema,
        F: Fn(&mut Context<'_, S>, P) -> Result<R, Error> + Send + Sync + 'static,
    {
        if !self.slots.contains_key(&TypeId::of::<S>()) {
            return Err(RegisterError::MissingState {
                method: spec.name,
                state: type_name::<S>(),
            });
        }
        self.insert_command::<P, R>(
            spec,
            Handlers::Registry(Arc::new(move |registry, params| {
                let mut context = Context {
                    registry,
                    state: PhantomData,
                };
                call(|p| handler(&mut context, p), params)
            })),
        )
    }

    /// Inserts the state slot of type `S`. There is one slot per type.
    pub fn insert_state<S: Send + 'static>(&mut self, state: S) -> Result<(), RegisterError> {
        let id = TypeId::of::<S>();
        if self.slots.contains_key(&id) {
            return Err(RegisterError::DuplicateState(type_name::<S>()));
        }
        self.slots.insert(id, Box::new(state));
        Ok(())
    }

    /// The state slot of type `S`, if inserted.
    pub fn state<S: 'static>(&self) -> Option<&S> {
        self.slots.get(&TypeId::of::<S>())?.downcast_ref()
    }

    /// The state slot of type `S` for changing between dispatches.
    pub fn state_mut<S: 'static>(&mut self) -> Option<&mut S> {
        slot_mut(&mut self.slots)
    }

    /// The registered command called `name`, if any.
    pub fn command(&self, name: &str) -> Option<&CommandInfo> {
        self.commands.get(name).map(|command| &command.info)
    }

    /// Removes the command `name`; `false` when there is none.
    pub fn unregister(&mut self, name: &str) -> bool {
        self.commands.remove(name).is_some()
    }

    /// Replaces the parameter schema of the registered command `name`
    /// (and with it the parameter names `dispatch` accepts); `false`
    /// when there is no such command. For a command whose parameter
    /// values depend on what a configuration names.
    pub fn set_params_schema(&mut self, name: &str, schema: Value) -> bool {
        let Some(command) = self.commands.get_mut(name) else {
            return false;
        };
        command.known_params = declared_params(&schema);
        command.info.params_schema = schema;
        true
    }

    /// Whether `name` is a valid command name: `namespace.verb`, two
    /// segments, each a lower-case ASCII letter followed by lower-case
    /// letters, digits or underscores.
    pub fn is_valid_name(name: &str) -> bool {
        matches!(name.split_once('.'), Some((namespace, verb)) if is_snake(namespace) && is_snake(verb))
    }

    /// Every registered command, ordered by name.
    pub fn commands(&self) -> impl Iterator<Item = &CommandInfo> {
        self.commands.values().map(|command| &command.info)
    }

    /// Runs one command. `params` must be an object; `null` (omitted
    /// params) means an empty object. Returns the handler's result, or
    /// `-32601` for an unknown method, `-32602` for params that do not
    /// fit the command's parameter type (kind `rpc.unknown_param` for
    /// keys the parameter type does not declare, listed in `data.keys`),
    /// or the handler's own error.
    pub fn dispatch(&mut self, method: &str, params: Value) -> Result<Value, Error> {
        let command = self
            .commands
            .get(method)
            .ok_or_else(|| Error::unknown_method(method))?;
        let params = match params {
            Value::Null => Value::Object(Map::new()),
            Value::Object(_) => params,
            _ => {
                return Err(Error::invalid_params(
                    "rpc.invalid_params",
                    format!("parameters of `{method}` must be a named object"),
                ));
            }
        };
        if let (Some(known), Value::Object(map)) = (&command.known_params, &params) {
            let unknown: Vec<&String> = map.keys().filter(|k| !known.contains(*k)).collect();
            if !unknown.is_empty() {
                let names: Vec<String> = unknown.iter().map(|k| format!("`{k}`")).collect();
                return Err(Error::invalid_params(
                    "rpc.unknown_param",
                    format!("`{method}` has no parameter {}", names.join(", ")),
                )
                .with_data(
                    "keys",
                    Value::from(unknown.into_iter().cloned().collect::<Vec<_>>()),
                ));
            }
        }
        match &command.handler {
            Handlers::Slots(handler) => handler(&mut self.slots, params),
            Handlers::Registry(handler) => {
                let handler = Arc::clone(handler);
                handler(self, params)
            }
        }
    }

    fn insert_command<P: JsonSchema, R: JsonSchema>(
        &mut self,
        spec: CommandSpec,
        handler: Handlers,
    ) -> Result<(), RegisterError> {
        if !Self::is_valid_name(&spec.name) {
            return Err(RegisterError::InvalidName(spec.name));
        }
        if self.commands.contains_key(&spec.name) {
            return Err(RegisterError::DuplicateName(spec.name));
        }
        let info = CommandInfo {
            params_schema: schema_for!(P).to_value(),
            result_schema: schema_for!(R).to_value(),
            spec,
        };
        let known_params = declared_params(&info.params_schema);
        self.commands.insert(
            info.spec.name.clone(),
            Command {
                info,
                known_params,
                handler,
            },
        );
        Ok(())
    }
}

/// Deserialises `params`, calls `handler`, serialises its result.
fn call<P, R>(handler: impl FnOnce(P) -> Result<R, Error>, params: Value) -> Result<Value, Error>
where
    P: DeserializeOwned,
    R: Serialize,
{
    let params = serde_json::from_value(params)
        .map_err(|e| Error::invalid_params("rpc.invalid_params", e.to_string()))?;
    let result = handler(params)?;
    serde_json::to_value(result).map_err(|e| Error::internal("rpc.invalid_result", e.to_string()))
}

/// The keys an object schema declares, or `None` when the schema admits
/// any key: it is not an object schema, or it allows additional
/// properties.
fn declared_params(schema: &Value) -> Option<BTreeSet<String>> {
    if schema
        .get("additionalProperties")
        .is_some_and(|a| a != &Value::Bool(false))
    {
        return None;
    }
    match schema.get("properties") {
        Some(Value::Object(properties)) => Some(properties.keys().cloned().collect()),
        _ if schema.get("type") == Some(&Value::from("object")) => Some(BTreeSet::new()),
        _ => None,
    }
}

fn slot_mut<S: 'static>(slots: &mut Slots) -> Option<&mut S> {
    slots.get_mut(&TypeId::of::<S>())?.downcast_mut()
}
