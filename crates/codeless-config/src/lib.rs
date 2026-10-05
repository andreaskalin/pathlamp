//! The options registry: every configuration option typed, defaulted and
//! described. It is the built-in-defaults layer and the in-memory
//! get/set/toggle mechanism; reading files and layering come later.
//!
//! Like the command registry, an option's type carries its JSON Schema
//! (via `schemars`) and is also what validates a value: a value is
//! accepted exactly when it deserialises as that type. Pure: no I/O.

use std::collections::BTreeMap;

use codeless_command::Error;
use schemars::JsonSchema;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

mod file;

pub use file::{Issue, config_file};

/// One option as `config.list` reports it.
#[derive(Debug, Clone, PartialEq)]
pub struct OptionInfo {
    pub name: String,
    pub description: String,
    pub default: Value,
    pub value: Value,
    /// The option's JSON Schema.
    pub schema: Value,
}

struct Entry {
    description: String,
    default: Value,
    value: Value,
    schema: Value,
    accepts: fn(&Value) -> bool,
}

/// The registered options with their current values.
pub struct Options {
    entries: BTreeMap<String, Entry>,
}

fn accepts<T: DeserializeOwned>(value: &Value) -> bool {
    serde_json::from_value::<T>(value.clone()).is_ok()
}

impl Options {
    /// The options of this build, every one at its default.
    pub fn builtin() -> Self {
        let mut options = Options {
            entries: BTreeMap::new(),
        };
        options.register(
            "config.dir",
            None::<String>,
            "The directory configuration files are read from. Unset: \
             `$XDG_CONFIG_HOME/codeless`, or `~/.config/codeless`.",
        );
        options.register(
            "tui.breadcrumbs",
            true,
            "Show the breadcrumbs bar at the top of the terminal UI.",
        );
        options.register(
            "view.wrap",
            true,
            "Wrap long lines to the width of the view.",
        );
        options
    }

    fn register<T>(&mut self, name: &str, default: T, description: &str)
    where
        T: Serialize + DeserializeOwned + JsonSchema,
    {
        let default = serde_json::to_value(default).expect("an option default serialises");
        let schema =
            serde_json::to_value(schemars::schema_for!(T)).expect("an option schema serialises");
        let previous = self.entries.insert(
            name.to_owned(),
            Entry {
                description: description.to_owned(),
                value: default.clone(),
                default,
                schema,
                accepts: accepts::<T>,
            },
        );
        assert!(previous.is_none(), "option `{name}` registered twice");
    }

    fn entry(&self, name: &str) -> Result<&Entry, Error> {
        self.entries
            .get(name)
            .ok_or_else(|| Error::not_found("config.unknown_option", format!("no option `{name}`")))
    }

    /// The effective value of `name`; 1001 when there is no such option.
    pub fn get(&self, name: &str) -> Result<&Value, Error> {
        self.entry(name).map(|e| &e.value)
    }

    /// Sets `name` for the running session. A value that does not fit
    /// the option's type is `-32602` and changes nothing; an unknown
    /// name is 1001.
    pub fn set(&mut self, name: &str, value: Value) -> Result<(), Error> {
        let entry = self.entry(name)?;
        if !(entry.accepts)(&value) {
            return Err(Error::invalid_params(
                "config.invalid_value",
                format!("`{value}` is not a valid value for `{name}`"),
            ));
        }
        self.entries
            .get_mut(name)
            .expect("the entry was found above")
            .value = value;
        Ok(())
    }

    /// Flips a boolean option and returns the new value. An option
    /// that is not boolean is `-32602`; an unknown name is 1001.
    pub fn toggle(&mut self, name: &str) -> Result<bool, Error> {
        let entry = self.entry(name)?;
        let Value::Bool(current) = entry.value else {
            return Err(Error::invalid_params(
                "config.not_boolean",
                format!("`{name}` is not a boolean option"),
            ));
        };
        let new = !current;
        self.entries
            .get_mut(name)
            .expect("the entry was found above")
            .value = Value::Bool(new);
        Ok(new)
    }

    /// Every option, sorted by name.
    pub fn list(&self) -> Vec<OptionInfo> {
        self.entries
            .iter()
            .map(|(name, e)| OptionInfo {
                name: name.clone(),
                description: e.description.clone(),
                default: e.default.clone(),
                value: e.value.clone(),
                schema: e.schema.clone(),
            })
            .collect()
    }
}
