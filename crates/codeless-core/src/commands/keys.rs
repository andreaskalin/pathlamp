//! `keys.*`: the layered keymap. `keys.effective` shows what every key
//! does and where the binding comes from; `keys.bind` and `keys.unbind`
//! change the `user` layer; `keys.profile` swaps the profile layer.

use codeless_command::{CommandSpec, Error, Layer, RegisterError, Registry, Stability};
use codeless_keymap::{Context, Key, Layers, parse};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::placeholder_keymap;

/// The keymap of a session: the layers plus the profiles that can be
/// swapped in.
struct KeysState {
    layers: Layers,
    profiles: Vec<(&'static str, codeless_keymap::Layer)>,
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
        KeysState { layers, profiles }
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
    )
}
