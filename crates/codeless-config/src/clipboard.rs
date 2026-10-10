//! The value of the option `clipboard`: which mechanism `clip.copy`
//! uses.

use std::fmt;
use std::str::FromStr;

/// `auto | osc52 | native | command:<cmd> | off`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Policy {
    Auto,
    Osc52,
    Native,
    Command(String),
    Off,
}

impl FromStr for Policy {
    type Err = String;

    fn from_str(_text: &str) -> Result<Policy, String> {
        Err("stub".to_owned())
    }
}

impl fmt::Display for Policy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("stub")
    }
}
