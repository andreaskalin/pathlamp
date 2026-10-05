//! `config.*`: the options registry of `codeless-config`, held as a state
//! slot. `config.set` changes a value for the running session only.

use crate::config_files::ConfigIssue;
use codeless_command::{CommandSpec, Error, Layer, RegisterError, Registry, Stability};
use codeless_config::{OptionInfo, Options};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Deserialize, JsonSchema)]
struct NameParams {
    /// The option's name, such as `tui.breadcrumbs`.
    name: String,
}

#[derive(Deserialize, JsonSchema)]
struct SetParams {
    /// The option's name.
    name: String,
    /// The new value; it must fit the option's schema.
    value: Value,
}

#[derive(Deserialize, JsonSchema)]
struct NoParams {}

#[derive(Serialize, JsonSchema)]
struct Empty {}

/// One option, as `config.list` lists it.
#[derive(Serialize, JsonSchema)]
struct OptionEntry {
    name: String,
    description: String,
    default: Value,
    /// The current value.
    value: Value,
    /// The option's JSON Schema.
    schema: Value,
}

impl From<OptionInfo> for OptionEntry {
    fn from(o: OptionInfo) -> Self {
        OptionEntry {
            name: o.name,
            description: o.description,
            default: o.default,
            value: o.value,
            schema: o.schema,
        }
    }
}

#[derive(Serialize, JsonSchema)]
struct OptionList {
    options: Vec<OptionEntry>,
}

pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.insert_state(Options::builtin())?;
    registry.insert_state(Vec::<ConfigIssue>::new())?;
    registry.register_with_state(
        CommandSpec::new(
            "config.get",
            Layer::Session,
            Stability::Unstable,
            "Returns the effective value of the option `name`. An unknown \
             option: error 1001, `config.unknown_option`.",
        ),
        |options: &mut Options, p: NameParams| options.get(&p.name).cloned(),
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "config.set",
            Layer::Session,
            Stability::Unstable,
            "Sets the option `name` to `value` for the running session; \
             nothing is written to a file. A value that does not fit the \
             option's schema: -32602, `config.invalid_value`, and the \
             option is unchanged. An unknown option: error 1001. Returns an \
             empty object.",
        ),
        |options: &mut Options, p: SetParams| {
            options.set(&p.name, p.value)?;
            Ok::<Empty, Error>(Empty {})
        },
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "config.toggle",
            Layer::Session,
            Stability::Unstable,
            "Flips the boolean option `name` and returns its new value. An \
             option that is not boolean: -32602, `config.not_boolean`; an \
             unknown option: error 1001.",
        ),
        |options: &mut Options, p: NameParams| options.toggle(&p.name),
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "config.list",
            Layer::Session,
            Stability::Unstable,
            "Lists every option, sorted by name, each with its `name`, \
             `description`, `default`, current `value` and JSON `schema`.",
        ),
        |options: &mut Options, _: NoParams| {
            Ok::<OptionList, Error>(OptionList {
                options: options.list().into_iter().map(Into::into).collect(),
            })
        },
    )?;
    Ok(())
}
