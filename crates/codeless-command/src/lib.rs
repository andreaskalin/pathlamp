//! Command registry, dispatcher, parameter schemas, errors, and event bus.

mod string;

pub use string::{CommandStringError, format_command_string, parse_command_string};
