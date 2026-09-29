//! Key notation, sequences, contexts and layered resolution.
//!
//! This is a pure crate that performs no I/O.

mod key;
mod sequence;

pub use key::{Key, KeyCode, KeyParseError, Modifiers, format, parse};
pub use sequence::{
    BindError, Bindings, DEFAULT_TIMEOUT, Lookup, MAX_COUNT, Outcome, Resolution, Resolver,
};
