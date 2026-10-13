//! The value of the option `clipboard`: which mechanism `clip.copy`
//! uses.

use std::fmt;
use std::str::FromStr;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// `auto | osc52 | native | osc52+native | command:<cmd> | off`.
///
/// `command:<cmd>` carries the command line, run without a shell: the
/// program and its arguments, split on whitespace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(try_from = "String", into = "String")]
#[schemars(with = "String")]
pub enum Policy {
    Auto,
    Osc52,
    Native,
    Osc52Native,
    Command(String),
    Off,
}

const FORMS: &str = "`auto`, `osc52`, `native`, `osc52+native`, `command:<cmd>` or `off`";

impl FromStr for Policy {
    type Err = String;

    fn from_str(text: &str) -> Result<Policy, String> {
        match text {
            "auto" => Ok(Policy::Auto),
            "osc52" => Ok(Policy::Osc52),
            "native" => Ok(Policy::Native),
            "osc52+native" => Ok(Policy::Osc52Native),
            "off" => Ok(Policy::Off),
            _ => match text.strip_prefix("command:") {
                Some(command) if !command.trim().is_empty() => {
                    Ok(Policy::Command(command.to_owned()))
                }
                Some(_) => Err(format!(
                    "`command:` needs a command line after it; the forms are {FORMS}"
                )),
                None => Err(format!("`{text}` is not a clipboard policy; use {FORMS}")),
            },
        }
    }
}

impl fmt::Display for Policy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Policy::Auto => f.write_str("auto"),
            Policy::Osc52 => f.write_str("osc52"),
            Policy::Native => f.write_str("native"),
            Policy::Osc52Native => f.write_str("osc52+native"),
            Policy::Command(command) => write!(f, "command:{command}"),
            Policy::Off => f.write_str("off"),
        }
    }
}

impl TryFrom<String> for Policy {
    type Error = String;

    fn try_from(text: String) -> Result<Policy, String> {
        text.parse()
    }
}

impl From<Policy> for String {
    fn from(policy: Policy) -> String {
        policy.to_string()
    }
}
